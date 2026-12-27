//! The interactive views `mif-mcp` serves as MCP Apps
//! (`io.modelcontextprotocol/ui`).
//!
//! A view is an HTML page a host shows beside a tool's result. There is one
//! page, built from `ui/` to a single self-contained file that is committed
//! and embedded here: it draws the result of whichever tool it was opened
//! for. Every tool still returns its whole answer as text, so a client
//! without Apps loses nothing.
//!
//! A view may call the server's tools. The tools that write are marked as
//! the model's alone, so a click in a view never changes a file or the
//! store.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

use rmcp::model::{
    ClientCapabilities, MetaObject, ReadResourceResult, Resource, ResourceContents, Tool,
    ToolAnnotations,
};
use rmcp::schemars;
use serde_json::json;

/// The extension a client declares when it can show views.
const EXTENSION: &str = "io.modelcontextprotocol/ui";

/// The tool a view polls while a batch job runs. It is listed only for a
/// client that shows views, and is the view's alone: the model never sees it.
pub(crate) const PROGRESS_TOOL: &str = "get_job_progress";

/// The most jobs whose progress is remembered.
const JOBS_KEPT: usize = 64;

/// Whether `capabilities` say the client shows views.
#[must_use]
pub(crate) fn shows_views(capabilities: &ClientCapabilities) -> bool {
    capabilities
        .extensions
        .as_ref()
        .is_some_and(|extensions| extensions.contains_key(EXTENSION))
}

/// Parameters for the `get_job_progress` tool.
#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct JobProgressParams {
    /// The batch tool that was called: `validate_mif_corpus` or
    /// `ingest_mif_corpus`.
    tool: String,
    /// The `dir` that call was given, spelled the same way.
    dir: PathBuf,
    /// The `db_path` it was given, if any, spelled the same way.
    #[serde(default)]
    db_path: Option<PathBuf>,
}

/// How far a batch job has come.
#[derive(Debug, Clone, serde::Serialize)]
pub(crate) struct JobProgress {
    /// `working`, `finished`, `cancelled`, `failed`, or `unknown` when no
    /// such job was started.
    pub(crate) state: &'static str,
    /// Documents finished.
    pub(crate) done: usize,
    /// Documents found.
    pub(crate) total: usize,
    /// The document being worked on.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) working_on: Option<String>,
}

impl JobProgress {
    /// Progress in `state` with nothing counted yet.
    #[must_use]
    pub(crate) const fn in_state(state: &'static str) -> Self {
        Self {
            state,
            done: 0,
            total: 0,
            working_on: None,
        }
    }
}

/// The progress of the latest run of each batch job, by tool, directory and
/// store, with that run's number. Held in memory, as the tasks are.
#[derive(Debug, Clone, Default)]
pub(crate) struct Jobs(Arc<Mutex<Kept>>);

#[derive(Debug, Default)]
struct Kept {
    /// How many runs were started, of any job. A run is numbered by it, so
    /// that no number comes back once a job is forgotten.
    started: u64,
    /// How many of them have ended.
    ended: u64,
    jobs: BTreeMap<String, Run>,
}

/// The latest run of a job.
#[derive(Debug)]
struct Run {
    number: u64,
    /// The how-manieth run to end it was; `None` while it is working.
    ended: Option<u64>,
    progress: JobProgress,
}

impl Kept {
    fn start(&mut self, key: &str) -> u64 {
        self.started += 1;
        if self.jobs.len() >= JOBS_KEPT && !self.jobs.contains_key(key) {
            let ended = self.jobs.iter().filter(|(_, run)| run.ended.is_some());
            let oldest = ended.min_by_key(|(_, run)| run.ended);
            if let Some(oldest) = oldest.map(|(key, _)| key.clone()) {
                self.jobs.remove(&oldest);
            }
        }
        let run = Run {
            number: self.started,
            ended: None,
            progress: JobProgress::in_state("working"),
        };
        self.jobs.insert(key.to_owned(), run);
        self.started
    }

    /// Changes the progress of the run `number` of the job `key`, if it is the
    /// latest.
    fn change(&mut self, key: &str, number: u64, change: impl FnOnce(&mut JobProgress)) {
        let Some(run) = self.jobs.get_mut(key).filter(|run| run.number == number) else {
            return;
        };
        change(&mut run.progress);
        if run.ended.is_none() && run.progress.state != "working" {
            self.ended += 1;
            run.ended = Some(self.ended);
        }
    }
}

impl Jobs {
    /// The key of the job `tool` runs over `dir`, into `store` if one is
    /// named.
    #[must_use]
    pub(crate) fn key(tool: &str, dir: &Path, store: Option<&Path>) -> String {
        let store = store.map(|path| path.display().to_string());
        format!("{tool}\n{}\n{}", dir.display(), store.unwrap_or_default())
    }

    /// Records that a run of the job `key` starts, and returns its number.
    /// An earlier run that has not ended is no longer followed.
    pub(crate) fn start(&self, key: &str) -> u64 {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .start(key)
    }

    /// Records where the run `run` of the job `key` is, if it is the latest.
    pub(crate) fn set(&self, key: &str, run: u64, progress: JobProgress) {
        let mut kept = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        kept.change(key, run, |job| *job = progress);
    }

    /// Changes only the state of the run `run` of the job `key`, keeping its
    /// counts, if it is the latest.
    pub(crate) fn settle(&self, key: &str, run: u64, state: &'static str) {
        let mut kept = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        kept.change(key, run, |job| {
            job.state = state;
            job.working_on = None;
        });
    }

    /// The answer of `get_job_progress` for `arguments`.
    ///
    /// # Errors
    ///
    /// Returns the deserialization error if the arguments are not the
    /// tool's, an argument it does not have included.
    pub(crate) fn answer(
        &self,
        arguments: Option<&serde_json::Map<String, serde_json::Value>>,
    ) -> Result<String, serde_json::Error> {
        let arguments = serde_json::Value::Object(arguments.cloned().unwrap_or_default());
        let params: JobProgressParams = serde_json::from_value(arguments)?;
        let key = Self::key(&params.tool, &params.dir, params.db_path.as_deref());
        let progress = self
            .0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .jobs
            .get(&key)
            .map_or_else(
                || JobProgress::in_state("unknown"),
                |run| run.progress.clone(),
            );
        serde_json::to_string(&progress)
    }
}

/// The definition of `get_job_progress`.
#[must_use]
pub(crate) fn progress_tool() -> Tool {
    let description = "Use it from a view, while `validate_mif_corpus` or `ingest_mif_corpus` \
                       is still running, to show how far the job has come. It answers with the \
                       `state` (`working`, `finished`, `cancelled`, `failed`, or `unknown` when \
                       no such job was started), the documents `done` of the `total`, and the \
                       one being `working_on`. It reads only. The report itself comes from the \
                       batch tool's own answer.";
    let schema = rmcp::handler::server::common::schema_for_type::<JobProgressParams>();
    let mut tool = Tool::new(PROGRESS_TOOL, description, schema).with_annotations(
        ToolAnnotations::new()
            .read_only(true)
            .destructive(false)
            .idempotent(true)
            .open_world(false),
    );
    tool.meta = Some(meta(json!({"ui": {"visibility": ["app"]}})));
    tool
}

/// The view's resource URI.
pub(crate) const VIEW_URI: &str = "ui://mif-mcp/app.html";

/// The media type that marks a resource as an MCP App.
pub(crate) const VIEW_MIME_TYPE: &str = "text/html;profile=mcp-app";

/// The page, as `ui/` built it. CI rebuilds it and fails on any difference.
const PAGE: &str = include_str!("../ui/dist/app.html");

/// The tools whose result the view draws.
const WITH_VIEW: &[&str] = &[
    "check_document_set",
    "find_similar_documents",
    "ingest_mif_corpus",
    "search_documents",
    "validate_mif_corpus",
];

/// The tools that write a file or the store: a view may not call them.
const WRITES: &[&str] = &[
    "emit_jsonld_document",
    "emit_markdown_document",
    "ingest_mif_corpus",
    "ingest_mif_document",
    "remove_document",
];

#[must_use]
fn meta(value: serde_json::Value) -> MetaObject {
    match value {
        serde_json::Value::Object(map) => MetaObject(map),
        _ => MetaObject::default(),
    }
}

/// The view as `resources/list` shows it.
#[must_use]
pub(crate) fn resource() -> Resource {
    Resource::new(VIEW_URI, "mif-mcp views")
        .with_mime_type(VIEW_MIME_TYPE)
        .with_size(PAGE.len() as u64)
}

/// The view's page, when `uri` names it. It asks for no network access and
/// no permissions.
#[must_use]
pub(crate) fn read(uri: &str) -> Option<ReadResourceResult> {
    (uri == VIEW_URI).then(|| {
        let page = ResourceContents::text(PAGE, VIEW_URI)
            .with_mime_type(VIEW_MIME_TYPE)
            .with_meta(meta(json!({"ui": {"prefersBorder": true}})));
        ReadResourceResult::new(vec![page])
    })
}

/// `tool` with what a host needs to know about views: the view to show for
/// its result, if it has one, and that a view may not call it, if it writes.
#[must_use]
pub(crate) fn describe(mut tool: Tool) -> Tool {
    let name: &str = &tool.name;
    let mut ui = serde_json::Map::new();
    if WITH_VIEW.contains(&name) {
        ui.insert("resourceUri".to_owned(), json!(VIEW_URI));
    }
    if WRITES.contains(&name) {
        ui.insert("visibility".to_owned(), json!(["model"]));
    }
    if ui.is_empty() {
        return tool;
    }
    let mut fields = tool.meta.take().map(|meta| meta.0).unwrap_or_default();
    if WITH_VIEW.contains(&name) {
        // The key hosts read before `_meta.ui.resourceUri` existed.
        fields.insert("ui/resourceUri".to_owned(), json!(VIEW_URI));
    }
    fields.insert("ui".to_owned(), serde_json::Value::Object(ui));
    tool.meta = Some(MetaObject(fields));
    tool
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::{
        JobProgress, Jobs, VIEW_MIME_TYPE, VIEW_URI, WITH_VIEW, WRITES, describe, progress_tool,
        read, resource,
    };
    use crate::Mif;

    #[test]
    fn the_page_is_one_file_that_loads_nothing_from_outside() {
        let page = super::PAGE;
        assert!(page.starts_with("<!doctype html>"), "not an HTML page");
        for outside in ["src=\"http", "href=\"http", "src=\"//", "@import url("] {
            assert!(!page.contains(outside), "the page loads {outside}");
        }
        assert_eq!(resource().mime_type.as_deref(), Some(VIEW_MIME_TYPE));
        assert!(read(VIEW_URI).is_some());
        assert!(read("ui://mif-mcp/other.html").is_none());
    }

    #[test]
    fn every_tool_named_here_exists() {
        let router = Mif::tool_router();
        for name in WITH_VIEW.iter().chain(WRITES) {
            assert!(router.get(name).is_some(), "no tool named {name}");
        }
    }

    #[test]
    fn a_view_may_call_only_tools_that_read() {
        for tool in Mif::tool_router().list_all() {
            let name = tool.name.to_string();
            let read_only = tool
                .annotations
                .as_ref()
                .and_then(|annotations| annotations.read_only_hint)
                .unwrap_or(false);
            let described = serde_json::to_value(describe(tool)).unwrap();
            let visibility = &described["_meta"]["ui"]["visibility"];
            if read_only {
                assert!(
                    visibility.is_null(),
                    "{name} reads and is hidden from views"
                );
            } else {
                assert_eq!(visibility, &serde_json::json!(["model"]), "{name} writes");
            }
        }
    }

    #[test]
    fn the_batch_tools_point_at_the_view_under_both_keys() {
        for name in WITH_VIEW {
            let tool = Mif::tool_router().get(name).cloned().unwrap();
            let described = serde_json::to_value(describe(tool)).unwrap();
            assert_eq!(described["_meta"]["ui"]["resourceUri"], VIEW_URI);
            assert_eq!(described["_meta"]["ui/resourceUri"], VIEW_URI);
        }
    }

    fn arguments(value: &serde_json::Value) -> Option<&serde_json::Map<String, serde_json::Value>> {
        value.as_object()
    }

    #[test]
    fn progress_is_kept_by_tool_and_directory_and_is_unknown_for_no_job() {
        let jobs = Jobs::default();
        let key = Jobs::key("validate_mif_corpus", Path::new("docs"), None);
        let run = jobs.start(&key);
        jobs.set(
            &key,
            run,
            JobProgress {
                state: "working",
                done: 2,
                total: 5,
                working_on: Some("docs/c.md".to_owned()),
            },
        );
        let asked = serde_json::json!({"tool": "validate_mif_corpus", "dir": "docs"});
        let answer: serde_json::Value =
            serde_json::from_str(&jobs.answer(arguments(&asked)).unwrap()).unwrap();
        assert_eq!(answer["state"], "working");
        assert_eq!(answer["done"], 2);
        assert_eq!(answer["working_on"], "docs/c.md");

        jobs.settle(&key, run, "cancelled");
        let answer: serde_json::Value =
            serde_json::from_str(&jobs.answer(arguments(&asked)).unwrap()).unwrap();
        assert_eq!(answer["state"], "cancelled");
        assert_eq!(answer["done"], 2, "the counts are kept");
        assert!(answer["working_on"].is_null());

        let other = serde_json::json!({"tool": "ingest_mif_corpus", "dir": "docs"});
        let answer = jobs.answer(arguments(&other)).unwrap();
        assert!(answer.contains("unknown"), "{answer}");
    }

    #[test]
    fn a_run_that_was_followed_by_another_says_nothing_more() {
        let jobs = Jobs::default();
        let key = Jobs::key("validate_mif_corpus", Path::new("docs"), None);
        let first = jobs.start(&key);
        let second = jobs.start(&key);
        jobs.settle(&key, first, "cancelled");
        jobs.set(&key, first, JobProgress::in_state("finished"));
        let asked = serde_json::json!({"tool": "validate_mif_corpus", "dir": "docs"});
        let answer = jobs.answer(arguments(&asked)).unwrap();
        assert!(answer.contains("working"), "{answer}");
        jobs.settle(&key, second, "failed");
        let answer = jobs.answer(arguments(&asked)).unwrap();
        assert!(answer.contains("failed"), "{answer}");
    }

    #[test]
    fn a_forgotten_job_does_not_give_an_old_run_its_number_back() {
        let jobs = Jobs::default();
        let key = Jobs::key("ingest_mif_corpus", Path::new("docs"), None);
        let other = Some(Path::new("other.db"));
        assert_ne!(
            key,
            Jobs::key("ingest_mif_corpus", Path::new("docs"), other)
        );
        let old = jobs.start(&key);
        let latest = jobs.start(&key);
        jobs.settle(&key, latest, "cancelled");
        for n in 0..super::JOBS_KEPT {
            jobs.start(&format!("other {n}"));
        }
        let next = jobs.start(&key);
        assert_ne!(old, next);
        jobs.settle(&key, old, "failed");
        let asked = serde_json::json!({"tool": "ingest_mif_corpus", "dir": "docs"});
        let answer = jobs.answer(arguments(&asked)).unwrap();
        assert!(answer.contains("working"), "{answer}");
    }

    #[test]
    fn only_the_job_that_ended_first_is_forgotten() {
        let jobs = Jobs::default();
        let key = |n: usize| Jobs::key("x", Path::new(&n.to_string()), None);
        let runs: Vec<u64> = (0..super::JOBS_KEPT).map(|n| jobs.start(&key(n))).collect();
        // The first to start is the last to end.
        for (n, run) in runs.iter().enumerate().skip(1) {
            jobs.settle(&key(n), *run, "completed");
        }
        jobs.settle(&key(0), runs[0], "completed");
        jobs.start(&key(super::JOBS_KEPT));
        let state = |dir: &str| {
            let asked = serde_json::json!({"tool": "x", "dir": dir});
            jobs.answer(arguments(&asked)).unwrap()
        };
        assert!(state("1").contains("unknown"));
        assert!(state("0").contains("completed"));
    }

    #[test]
    fn the_progress_tool_refuses_an_argument_it_does_not_have() {
        let asked = serde_json::json!({"tool": "x", "dir": "docs", "verbose": true});
        let error = Jobs::default().answer(arguments(&asked)).unwrap_err();
        assert!(error.to_string().contains("verbose"), "{error}");
    }

    #[test]
    fn the_progress_tool_is_the_views_alone_and_reads_only() {
        let tool = serde_json::to_value(progress_tool()).unwrap();
        assert_eq!(
            tool["_meta"]["ui"]["visibility"],
            serde_json::json!(["app"])
        );
        assert_eq!(tool["annotations"]["readOnlyHint"], true);
        assert!(tool["description"].as_str().unwrap().starts_with("Use it"));
    }
}
