//! Batch jobs over a directory of MIF documents: validate every document,
//! or ingest every document.
//!
//! A job runs to completion and answers with one bounded report. A client
//! that declares the MCP tasks extension gets the job as a task it polls
//! and can cancel (see [`crate::server`]); every other client gets the same
//! report from an ordinary tool call.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use mif_problem::ToProblem;
use rmcp::schemars;

use crate::McpError;
use crate::audit::AuditLog;
use crate::ontology::{Fit, refuse_strict_alone};

/// The most characters a report may hold.
pub(crate) const REPORT_LIMIT: usize = 25_000;

/// How many failures a report lists when the call does not say.
const DEFAULT_MAX_FAILURES: usize = 25;

/// The most failures a report lists, whatever the call asks for: about what
/// fits in [`REPORT_LIMIT`] characters.
const MAX_FAILURES: usize = 100;

/// The most characters of one failure's detail a report keeps.
const DETAIL_LIMIT: usize = 300;

/// Parameters for the `validate_mif_corpus` tool.
#[derive(Debug, Clone, serde::Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct ValidateCorpusParams {
    /// The directory to walk. Every `.md` file beneath it that opens with
    /// frontmatter is a document; hidden directories and `node_modules` are
    /// not entered. A `.md` file that cannot be read counts as a failure.
    pub(crate) dir: PathBuf,
    /// MIF level floor to require of every document (1, 2, or 3). Defaults
    /// to 1.
    pub(crate) level: Option<u8>,
    /// Directory containing ontology definition YAML files. If given, each document is
    /// also checked against the ontology that it names: its types, attributes,
    /// namespace, and relationships with their targets. An error is a
    /// failure of that document; warnings are listed apart.
    pub(crate) ontologies_dir: Option<PathBuf>,
    /// With `ontologies_dir`: an undeclared attribute, namespace, or
    /// `metadata` key of a relationship is an error, and not a warning. Off by default.
    pub(crate) strict: Option<bool>,
    /// The most failures to list (default 25, at most 100). The counts
    /// always cover every document.
    pub(crate) max_failures: Option<usize>,
}

/// Parameters for the `ingest_mif_corpus` tool.
#[derive(Debug, Clone, serde::Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct IngestCorpusParams {
    /// The directory to walk. Every `.md` file beneath it that opens with
    /// frontmatter is a document; hidden directories and `node_modules` are
    /// not entered. A `.md` file that cannot be read counts as a failure.
    pub(crate) dir: PathBuf,
    /// Path to the `SQLite` vector store database. Defaults to the store
    /// kept for the project in the current directory, as
    /// `ingest_mif_document` does.
    pub(crate) db_path: Option<PathBuf>,
    /// Leave alone a document the store already holds with the same content,
    /// the same recorded path and current passages. Off by default: every document is embedded and
    /// stored again.
    #[serde(default)]
    pub(crate) changed_only: bool,
    /// Directory containing ontology definition YAML files. If given, each document is
    /// also checked against the ontology that it names: its types, attributes,
    /// namespace, and relationships with their targets. A document
    /// with an error is not stored; warnings are listed apart.
    pub(crate) ontologies_dir: Option<PathBuf>,
    /// With `ontologies_dir`: an undeclared attribute, namespace, or
    /// `metadata` key of a relationship is an error, and not a warning. Off by default.
    pub(crate) strict: Option<bool>,
    /// The most failures to list (default 25, at most 100). The counts
    /// always cover every document.
    pub(crate) max_failures: Option<usize>,
}

/// What a running job tells whoever started it, and asks of them.
pub(crate) trait Progress {
    /// `done` of `total` documents are finished; `next` is being worked on.
    fn step(&self, done: usize, total: usize, next: &Path);
    /// Every one of `total` documents was reached.
    fn finished(&self, total: usize);
    /// Whether the job was asked to stop.
    fn cancelled(&self) -> bool;
}

/// For a job nobody is watching: an ordinary tool call.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Unwatched;

impl Progress for Unwatched {
    fn step(&self, _done: usize, _total: usize, _next: &Path) {}

    fn finished(&self, _total: usize) {}

    fn cancelled(&self) -> bool {
        false
    }
}

/// One document a job could not finish.
#[derive(Debug, serde::Serialize)]
pub(crate) struct Failure {
    /// The document's path.
    file: String,
    /// The problem type URI, as the single-document tool reports it.
    problem: String,
    /// What went wrong, cut to a bounded length.
    detail: String,
}

/// The warnings that the check against the ontology gave for one document.
#[derive(Debug, serde::Serialize)]
pub(crate) struct Warned {
    /// The document's path.
    file: String,
    /// Each warning, cut to a bounded length together.
    detail: String,
}

/// The answer of a batch job.
#[derive(Debug, serde::Serialize)]
pub(crate) struct BatchReport {
    /// `validate` or `ingest`.
    action: &'static str,
    /// The directory walked.
    dir: String,
    /// The vector store written to; ingest only.
    #[serde(skip_serializing_if = "Option::is_none")]
    db: Option<String>,
    /// Documents found.
    total: usize,
    /// The `.md` files that are not among them, because they do not open with
    /// frontmatter.
    #[serde(skip_serializing_if = "is_zero")]
    skipped: usize,
    /// Documents that passed.
    succeeded: usize,
    /// How many of those were left alone, since the store held them
    /// already. Only with `changed_only`.
    #[serde(skip_serializing_if = "Option::is_none")]
    unchanged: Option<usize>,
    /// Documents that did not.
    failed: usize,
    /// Documents not reached because the job was cancelled.
    #[serde(skip_serializing_if = "is_zero")]
    not_reached: usize,
    /// Up to `max_failures` of the failures, in path order.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    failures: Vec<Failure>,
    /// Failures counted in `failed` and not listed in `failures`.
    #[serde(skip_serializing_if = "is_zero")]
    failures_omitted: usize,
    /// Up to `max_failures` of the documents with warnings, in path order.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    warned: Vec<Warned>,
    /// Documents with warnings that are not listed in `warned`.
    #[serde(skip_serializing_if = "is_zero")]
    warned_omitted: usize,
    /// What to do about what was left out, about the audit log, or about the
    /// store of an earlier release.
    #[serde(skip_serializing_if = "Option::is_none")]
    note: Option<String>,
    #[serde(skip)]
    cancelled: bool,
    /// Whether the job was stopped while it looked for documents, so that
    /// `total` is only what it had found.
    #[serde(skip)]
    cut_short: bool,
    /// Whether `note` says that failures are left out.
    #[serde(skip)]
    said_omitted: bool,
}

#[allow(clippy::trivially_copy_pass_by_ref)] // serde's `skip_serializing_if` passes a reference
#[must_use]
pub(crate) const fn is_zero(count: &usize) -> bool {
    *count == 0
}

impl BatchReport {
    /// Adds `text` to the note.
    fn remark(&mut self, text: &str) {
        let note = self.note.get_or_insert_default();
        if !note.is_empty() {
            note.push(' ');
        }
        note.push_str(text);
    }

    /// Whether the job stopped because it was asked to.
    #[must_use]
    pub(crate) const fn cancelled(&self) -> bool {
        self.cancelled
    }

    /// The counts in one line, for a job that was stopped: a cancelled task
    /// has no result to carry the report.
    #[must_use]
    pub(crate) fn summary(&self) -> String {
        if self.cut_short {
            return format!(
                "cancelled: still looking for documents; at least {} found, none reached",
                self.total
            );
        }
        let unchanged = self
            .unchanged
            .map(|count| format!(" with {count} unchanged"))
            .unwrap_or_default();
        let note = self.note.as_ref().map(|note| format!(". {note}"));
        format!(
            "cancelled: {} of {} reached ({} succeeded{unchanged}, {} failed), {} not reached{}",
            self.succeeded + self.failed,
            self.total,
            self.succeeded,
            self.failed,
            self.not_reached,
            note.unwrap_or_default()
        )
    }

    /// What had become of the documents, for a job that an error ended: the
    /// counts, the failures as far as half of [`REPORT_LIMIT`] holds them, and
    /// the note.
    #[must_use]
    fn so_far(&self) -> String {
        use std::fmt::Write as _;

        let unchanged = self.unchanged.unwrap_or_default();
        let mut text = format!(
            "Before that, {} of {} documents were stored, {unchanged} were unchanged and {} failed.",
            self.succeeded - unchanged,
            self.total,
            self.failed
        );
        let mut listed = 0;
        for failure in &self.failures {
            if text.len() > REPORT_LIMIT / 2 {
                break;
            }
            // Writing to a `String` does not fail.
            let _ = write!(text, " {}: {}.", failure.file, failure.detail);
            listed += 1;
        }
        if self.failed > listed {
            let _ = write!(text, " {} more failed.", self.failed - listed);
        }
        if let Some(note) = &self.note {
            let _ = write!(text, " {note}");
        }
        text
    }

    /// The report as JSON text of at most [`REPORT_LIMIT`] characters:
    /// warnings and then failures are dropped from the end of their list, and
    /// counted in `warned_omitted` or `failures_omitted`, until it fits.
    #[must_use]
    pub(crate) fn render(mut self) -> String {
        loop {
            if self.failures_omitted > 0 && !self.said_omitted {
                self.said_omitted = true;
                self.remark(
                    "Some failures are not listed. Run the single-document tool on a file, \
                     or call again with a narrower `dir`, to see the rest.",
                );
            }
            let text = serde_json::to_string(&self).unwrap_or_else(|_| "{}".to_owned());
            if text.chars().count() <= REPORT_LIMIT {
                return text;
            }
            if self.warned.pop().is_some() {
                self.warned_omitted += 1;
                continue;
            }
            if self.failures.pop().is_none() {
                return text;
            }
            self.failures_omitted += 1;
        }
    }
}

/// A batch job, parsed from a tool call.
#[derive(Debug, Clone)]
pub(crate) enum Job {
    /// `validate_mif_corpus`.
    Validate(ValidateCorpusParams),
    /// `ingest_mif_corpus`.
    Ingest(IngestCorpusParams),
}

impl Job {
    /// The job a call to the tool `name` asks for: `None` when `name` is
    /// not a batch tool.
    ///
    /// # Errors
    ///
    /// Returns the deserialization error if the arguments are not the
    /// tool's, an argument the tool does not have included.
    #[must_use]
    pub(crate) fn parse(
        name: &str,
        arguments: Option<&serde_json::Map<String, serde_json::Value>>,
    ) -> Option<Result<Self, serde_json::Error>> {
        let arguments = serde_json::Value::Object(arguments.cloned().unwrap_or_default());
        match name {
            "validate_mif_corpus" => Some(serde_json::from_value(arguments).map(Self::Validate)),
            "ingest_mif_corpus" => Some(serde_json::from_value(arguments).map(Self::Ingest)),
            _ => None,
        }
    }

    /// The name of the tool that asks for this job.
    #[must_use]
    pub(crate) const fn tool(&self) -> &'static str {
        match self {
            Self::Validate(_) => "validate_mif_corpus",
            Self::Ingest(_) => "ingest_mif_corpus",
        }
    }

    /// The directory the job walks, as the call gave it.
    #[must_use]
    pub(crate) fn dir(&self) -> &Path {
        match self {
            Self::Validate(params) => &params.dir,
            Self::Ingest(params) => &params.dir,
        }
    }

    /// The store the call named, if any.
    #[must_use]
    pub(crate) fn store(&self) -> Option<&Path> {
        match self {
            Self::Validate(_) => None,
            Self::Ingest(params) => params.db_path.as_deref(),
        }
    }

    /// Runs the job for `client`, reporting to `progress`.
    ///
    /// # Errors
    ///
    /// Returns [`McpError`] if the level does not exist, the directory cannot
    /// be walked, or, for an ingest, the directory is outside the project,
    /// the vector store cannot be found or used, or the model cannot be
    /// loaded. One document failing is not an error: it is counted and listed
    /// in the report.
    pub(crate) fn run(
        &self,
        client: &str,
        progress: &dyn Progress,
    ) -> Result<BatchReport, McpError> {
        match self {
            Self::Validate(params) => validate(params, progress),
            Self::Ingest(params) => ingest(params, client, progress),
        }
    }
}

/// The shape of markdown is read from it, so what is said here is not used.
const SHAPE: mif_frontmatter::FrontmatterShape = mif_frontmatter::FrontmatterShape::V1Canonical;

fn validate(
    params: &ValidateCorpusParams,
    progress: &dyn Progress,
) -> Result<BatchReport, McpError> {
    // A level that does not exist is the call's mistake, and not a fault of
    // every document.
    mif_schema::Level::try_from(params.level.unwrap_or(1))?;
    refuse_strict_alone(params.ontologies_dir.as_deref(), params.strict)?;
    let mut found = documents(&params.dir, progress)?;
    let mut fit = fit_for(
        params.ontologies_dir.as_deref(),
        params.strict,
        &params.dir,
        &found,
    )?;
    let mut report = start("validate", &params.dir, &found);
    let limit = failure_limit(params.max_failures);
    for (done, file) in found.documents.iter().enumerate() {
        if stop(&mut report, progress, done, file) {
            break;
        }
        let outcome = found.unread.remove(file).map_or_else(
            || {
                let record = crate::validate_mif_document_inner(file, params.level, SHAPE)?;
                fit.check(file, &record)
            },
            Err,
        );
        let outcome = outcome.map(|warnings| warn(&mut report, file, &warnings, limit));
        tally(&mut report, file, outcome, limit);
    }
    remark_check(&mut report, fit);
    finish(&report, progress);
    Ok(report)
}

fn ingest(
    params: &IngestCorpusParams,
    client: &str,
    progress: &dyn Progress,
) -> Result<BatchReport, McpError> {
    if params.db_path.is_none() {
        crate::in_project(&params.dir)?;
    }
    refuse_strict_alone(params.ontologies_dir.as_deref(), params.strict)?;
    let mut found = documents(&params.dir, progress)?;
    let mut fit = fit_for(
        params.ontologies_dir.as_deref(),
        params.strict,
        &params.dir,
        &found,
    )?;
    let mut report = start("ingest", &params.dir, &found);
    let (db, earlier_store) = crate::resolve_ingest_path(params.db_path.as_deref())?;
    report.db = Some(db.display().to_string());
    if let Some(note) = earlier_store {
        report.remark(&note);
    }
    let limit = failure_limit(params.max_failures);
    report.unchanged = params.changed_only.then_some(0);
    let mut run = crate::IngestRun::default();
    let mut audit = match AuditLog::open(client) {
        Ok(log) => Some(log),
        Err(error) => {
            report.remark(&format!("The audit log could not be opened: {error}."));
            None
        },
    };
    for (done, file) in found.documents.iter().enumerate() {
        if stop(&mut report, progress, done, file) {
            break;
        }
        if let Some(error) = found.unread.remove(file) {
            tally(&mut report, file, Err(error), limit);
            continue;
        }
        let mut warnings = Vec::new();
        let prepared = crate::prepare(file, params.db_path.as_deref(), SHAPE, &run);
        let prepared = prepared.and_then(|document| {
            warnings = fit.check(file, &document.jsonld)?;
            Ok(document)
        });
        let outcome = match prepared {
            Ok(document) => ingest_one(document, params, &mut run),
            Err(error) => Ok(Err(error)),
        };
        let outcome = match outcome {
            Ok(outcome) => outcome,
            Err(error) => {
                // What ends the job is why this one is not stored.
                drop(audit.map(|mut log| log.record("ingest", file, &db, "failed")));
                remark_replaced(&mut report, &run.replaced);
                remark_check(&mut report, fit);
                return Err(if done == 0 {
                    error
                } else {
                    McpError::Ended {
                        source: Box::new(error),
                        so_far: report.so_far(),
                    }
                });
            },
        };
        // One that was not stored is a failure, and in that list alone.
        if outcome.is_ok() {
            warn(&mut report, file, &warnings, limit);
        }
        if let (Ok(Outcome::Unchanged), Some(count)) = (&outcome, &mut report.unchanged) {
            *count += 1;
            report.succeeded += 1;
            continue;
        }
        let logged = audit.as_mut().map(|log| {
            let result = if outcome.is_ok() { "stored" } else { "failed" };
            log.record("ingest", file, &db, result)
        });
        if let Some(Err(error)) = logged {
            report.remark(&format!("The audit log could not be written: {error}."));
            audit = None;
        }
        tally(&mut report, file, outcome.map(drop), limit);
    }
    remark_replaced(&mut report, &run.replaced);
    remark_check(&mut report, fit);
    finish(&report, progress);
    Ok(report)
}

/// The check that a job asks for of the documents `found` in `dir`. A walk that was
/// stopped has no document to check.
fn fit_for(
    ontologies_dir: Option<&Path>,
    strict: Option<bool>,
    dir: &Path,
    found: &Found,
) -> Result<Fit, McpError> {
    if found.cut_short {
        return Ok(Fit::default());
    }
    Fit::new(ontologies_dir, strict, &found.places, Some(dir))
}

/// Adds the `warnings` of the document in `file`, if there are any.
fn warn(report: &mut BatchReport, file: &Path, warnings: &[String], limit: usize) {
    if warnings.is_empty() {
        return;
    }
    if report.warned.len() >= limit {
        report.warned_omitted += 1;
        return;
    }
    report.warned.push(Warned {
        file: file.display().to_string(),
        detail: warnings.join("; ").chars().take(DETAIL_LIMIT).collect(),
    });
}

/// Adds to the note how many documents have warnings, and what limited the
/// check against the ontologies.
fn remark_check(report: &mut BatchReport, fit: Fit) {
    let warned = report.warned.len() + report.warned_omitted;
    if warned > 0 {
        report.remark(&format!(
            "{warned} document(s) have warnings of the check against their ontology."
        ));
    }
    for note in fit.notes() {
        report.remark(&format!("Ontology check: {note}."));
    }
}

/// Adds to the note which documents replaced those of other files.
fn remark_replaced(report: &mut BatchReport, replaced: &[String]) {
    let Some(first) = replaced.first() else {
        return;
    };
    report.remark(first);
    if replaced.len() > 1 {
        let more = match replaced.len() - 1 {
            1 => "1 more document".to_owned(),
            count => format!("{count} more documents"),
        };
        report.remark(&format!("So did {more}: give each file an id of its own."));
    }
}

/// What became of a document that was not refused.
#[derive(Debug, Clone, Copy)]
enum Outcome {
    Stored,
    /// The store held it already, and `changed_only` was asked for.
    Unchanged,
}

/// Stores `document`, unless it is to be left alone.
///
/// # Errors
///
/// The outer error ends the job: the store cannot be used, or the model
/// cannot be loaded, so every document would fail in the same way, one after
/// another. The inner one is of this document alone.
fn ingest_one(
    document: crate::Prepared,
    params: &IngestCorpusParams,
    run: &mut crate::IngestRun,
) -> Result<Result<Outcome, McpError>, McpError> {
    let db_path = params.db_path.as_deref();
    if params.changed_only && run.open_existing(db_path)? {
        match run.is_current(&document) {
            Ok(true) => return Ok(Ok(Outcome::Unchanged)),
            Ok(false) => {},
            Err(error) => return alone(error).map(Err),
        }
    }
    run.ready(db_path)?;
    let embedded = match run.embed(&document) {
        Ok(embedded) => embedded,
        Err(error) => return Ok(Err(error)),
    };
    run.create(db_path)?;
    match run.write(document, &embedded, db_path) {
        Ok(_) => Ok(Ok(Outcome::Stored)),
        Err(error) => alone(error).map(Err),
    }
}

/// `error`, if it is of one document alone.
///
/// # Errors
///
/// Returns it as the outer error if it is of the store, as the next document
/// would meet it too.
const fn alone(error: McpError) -> Result<McpError, McpError> {
    if matches!(error, McpError::Store(_) | McpError::Write { .. }) {
        Err(error)
    } else {
        Ok(error)
    }
}

#[must_use]
fn failure_limit(asked: Option<usize>) -> usize {
    asked.unwrap_or(DEFAULT_MAX_FAILURES).min(MAX_FAILURES)
}

#[must_use]
fn start(action: &'static str, dir: &Path, found: &Found) -> BatchReport {
    let total = found.documents.len();
    let cut_short = found.cut_short;
    let mut report = BatchReport {
        action,
        dir: dir.display().to_string(),
        db: None,
        total,
        skipped: found.skipped.len(),
        succeeded: 0,
        unchanged: None,
        failed: 0,
        not_reached: 0,
        failures: Vec::new(),
        failures_omitted: 0,
        warned: Vec::new(),
        warned_omitted: 0,
        note: None,
        cancelled: cut_short,
        cut_short,
        said_omitted: false,
    };
    if cut_short {
        report.not_reached = total;
        report.remark("The job was stopped while it looked for documents, so there may be more.");
    }
    report
}

/// Reports the step, and says whether the job is to stop before `file`.
#[must_use]
fn stop(report: &mut BatchReport, progress: &dyn Progress, done: usize, file: &Path) -> bool {
    if progress.cancelled() {
        report.cancelled = true;
        report.not_reached = report.total - done;
        return true;
    }
    progress.step(done, report.total, file);
    false
}

fn finish(report: &BatchReport, progress: &dyn Progress) {
    if !report.cancelled {
        progress.finished(report.total);
    }
}

fn tally(report: &mut BatchReport, file: &Path, outcome: Result<(), McpError>, limit: usize) {
    let Err(error) = outcome else {
        report.succeeded += 1;
        return;
    };
    report.failed += 1;
    if report.failures.len() >= limit {
        report.failures_omitted += 1;
        return;
    }
    let problem = error.to_problem();
    report.failures.push(Failure {
        file: file.display().to_string(),
        problem: problem.problem_type,
        detail: problem.detail.chars().take(DETAIL_LIMIT).collect(),
    });
}

/// Every MIF markdown document beneath `dir`, in path order. A file and a link
/// to it are one.
fn documents(dir: &Path, progress: &dyn Progress) -> Result<Found, McpError> {
    let mut found = Found::default();
    walk_documents(dir, &mut found, &|| progress.cancelled())?;
    found.places.clone_from(&found.documents);
    found.documents = mif_core::distinct_files(found.documents);
    found.skipped = mif_core::distinct_files(found.skipped);
    Ok(found)
}

/// Every path at which there is a MIF markdown document beneath `dir`.
///
/// # Errors
///
/// Returns [`McpError::Io`] if `dir` itself cannot be read.
pub(crate) fn places(dir: &Path) -> Result<Vec<PathBuf>, McpError> {
    let mut found = Found::default();
    walk_documents(dir, &mut found, &|| false)?;
    Ok(found.documents)
}

/// What a walk found.
#[derive(Debug, Default)]
pub(crate) struct Found {
    pub(crate) documents: Vec<PathBuf>,
    /// The documents before a file and a link to it became one.
    places: Vec<PathBuf>,
    /// The `.md` files that are no documents: they do not open with
    /// frontmatter.
    pub(crate) skipped: Vec<PathBuf>,
    /// Why each folder among the documents, which stands for what it holds,
    /// could not be read.
    pub(crate) unread: HashMap<PathBuf, McpError>,
    /// Whether the walk was stopped before its end.
    pub(crate) cut_short: bool,
}

/// Collects every `.md` file beneath `dir` that opens with frontmatter, or
/// cannot be read, and every folder that cannot be read, in path order.
/// `node_modules` and any directory whose name starts with a dot are not
/// entered, and symbolic links to directories are not followed, as
/// `mif-cli ingest` does. The walk ends where it is once `stop` says so.
///
/// # Errors
///
/// Returns [`McpError::Io`] if `dir` itself cannot be read.
pub(crate) fn walk_documents(
    dir: &Path,
    out: &mut Found,
    stop: &dyn Fn() -> bool,
) -> Result<(), McpError> {
    let io_error = |source| McpError::Io {
        path: dir.display().to_string(),
        source,
    };
    let mut entries = std::fs::read_dir(dir)
        .map_err(io_error)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(io_error)?;
    entries.sort_by_key(std::fs::DirEntry::file_name);
    for entry in entries {
        if stop() {
            out.cut_short = true;
            return Ok(());
        }
        let path = entry.path();
        let name = entry.file_name();
        let name = name.to_string_lossy();
        // A `.md` entry that cannot be examined fails by itself, when it is
        // read.
        let Ok(file_type) = entry.file_type() else {
            if path.extension().is_some_and(|ext| ext == "md") {
                out.documents.push(path);
            }
            continue;
        };
        // A `.md` link that leads nowhere is a document that cannot be read.
        // Emacs marks a file with unsaved changes with one named `.#`.
        let broken = !name.starts_with(".#")
            && path.extension().is_some_and(|ext| ext == "md")
            && file_type.is_symlink()
            && std::fs::metadata(&path).is_err();
        if broken || file_type.is_file() || (file_type.is_symlink() && path.is_file()) {
            if is_markdown_document(&path) {
                out.documents.push(path);
            } else if path.extension().is_some_and(|ext| ext == "md") {
                out.skipped.push(path);
            }
        } else if file_type.is_dir() && name != "node_modules" && !name.starts_with('.') {
            // One folder that cannot be read does not end the walk. It
            // stands in the list for what it holds, and fails with its error.
            if let Err(error) = walk_documents(&path, out, stop) {
                out.unread.insert(path.clone(), error);
                out.documents.push(path);
            }
        }
    }
    Ok(())
}

/// Whether `file` is a `.md` file that opens with frontmatter. One that
/// cannot be read counts as well: it may be a document, and leaving it out
/// would hide that it was never looked at.
#[must_use]
pub(crate) fn is_markdown_document(file: &Path) -> bool {
    file.extension().is_some_and(|ext| ext == "md")
        && first_bytes(file).map_or(true, |start| {
            mif_frontmatter::opens_with_frontmatter(&start)
        })
}

/// As much of `file` as tells whether it opens with frontmatter.
fn first_bytes(file: &Path) -> std::io::Result<Vec<u8>> {
    mif_frontmatter::opening_of(std::fs::File::open(file)?)
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::path::Path;

    use super::{Job, Progress, REPORT_LIMIT, Unwatched, ValidateCorpusParams};

    pub(crate) const VALID: &str = "---\nid: 4b6f1c9e-2d3a-4e5f-8a7b-9c0d1e2f3a4b\ntype: semantic\n\
         created: 2026-01-01T00:00:00Z\n---\n\n# A Title\n\nBody text.\n";

    fn corpus(valid: usize, invalid: usize) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        for n in 0..valid {
            std::fs::write(dir.path().join(format!("ok-{n:03}.md")), VALID).unwrap();
        }
        for n in 0..invalid {
            let text = "---\ntitle: no id here\n---\n\n# Broken\n";
            std::fs::write(dir.path().join(format!("bad-{n:03}.md")), text).unwrap();
        }
        dir
    }

    fn validate(dir: &Path, max_failures: Option<usize>) -> serde_json::Value {
        let job = Job::Validate(ValidateCorpusParams {
            ontologies_dir: None,
            strict: None,
            dir: dir.to_path_buf(),
            level: None,
            max_failures,
        });
        serde_json::from_str(&job.run("test", &Unwatched).unwrap().render()).unwrap()
    }

    #[test]
    fn validating_a_corpus_counts_every_document_and_lists_the_failures() {
        let dir = corpus(2, 1);
        std::fs::write(dir.path().join("README.md"), "# Not a MIF document\n").unwrap();
        std::fs::create_dir(dir.path().join(".hidden")).unwrap();
        std::fs::write(dir.path().join(".hidden").join("skipped.md"), VALID).unwrap();

        let report = validate(dir.path(), None);
        assert_eq!(report["total"], 3, "{report}");
        assert_eq!(report["succeeded"], 2, "{report}");
        assert_eq!(report["failed"], 1, "{report}");
        let failure = &report["failures"][0];
        assert!(failure["file"].as_str().unwrap().ends_with("bad-000.md"));
        assert!(failure["problem"].as_str().unwrap().starts_with("https://"));
    }

    #[test]
    fn a_markdown_file_that_cannot_be_read_is_a_failure_and_not_left_out() {
        let dir = corpus(1, 0);
        let mut latin1 = VALID.as_bytes().to_vec();
        latin1.extend(b"caf\xe9\n");
        std::fs::write(dir.path().join("latin1.md"), latin1).unwrap();
        // Not UTF-8 either, but no document: it has no frontmatter.
        std::fs::write(dir.path().join("notes.md"), b"caf\xe9\n").unwrap();

        let report = validate(dir.path(), None);
        assert_eq!(report["total"], 2, "{report}");
        assert_eq!(report["failed"], 1, "{report}");
        let failure = &report["failures"][0];
        assert!(failure["file"].as_str().unwrap().ends_with("latin1.md"));
    }

    #[cfg(unix)]
    #[test]
    fn a_document_behind_a_broken_link_is_a_failure() {
        let dir = corpus(1, 0);
        std::os::unix::fs::symlink("nowhere.md", dir.path().join("link.md")).unwrap();
        std::os::unix::fs::symlink("nowhere.txt", dir.path().join("link.txt")).unwrap();
        let report = validate(dir.path(), None);
        assert_eq!(report["total"], 2, "{report}");
        assert_eq!(report["failed"], 1, "{report}");
    }

    #[cfg(unix)]
    #[test]
    fn a_folder_that_cannot_be_read_is_a_failure_and_the_rest_is_reached() {
        use std::os::unix::fs::PermissionsExt;

        let dir = corpus(2, 0);
        let closed = dir.path().join("closed");
        std::fs::create_dir(&closed).unwrap();
        std::fs::set_permissions(&closed, std::fs::Permissions::from_mode(0o000)).unwrap();
        // The administrator may read it all the same.
        let refused = std::fs::read_dir(&closed).is_err();
        let report = validate(dir.path(), None);
        std::fs::set_permissions(&closed, std::fs::Permissions::from_mode(0o700)).unwrap();
        if refused {
            assert_eq!(report["succeeded"], 2, "{report}");
            assert_eq!(report["failed"], 1, "{report}");
            // Its own error, and not that it is a folder.
            let detail = report["failures"][0]["detail"].as_str().unwrap();
            assert!(detail.contains("denied"), "{report}");
        }
    }

    #[test]
    fn a_file_that_opens_with_a_longer_rule_is_no_document() {
        let dir = corpus(1, 0);
        std::fs::write(dir.path().join("README.md"), "----------\nText.\n").unwrap();
        let windows = VALID.replace('\n', "\r\n");
        std::fs::write(dir.path().join("windows.md"), windows).unwrap();
        // A document with a mistake, which is to be told.
        let spaced = VALID.replacen("---", "--- ", 1);
        std::fs::write(dir.path().join("spaced.md"), spaced).unwrap();
        let report = validate(dir.path(), None);
        assert_eq!(report["succeeded"], 2, "{report}");
        assert_eq!(report["failed"], 1, "{report}");
    }

    #[test]
    fn a_job_stopped_while_it_looks_for_documents_is_cancelled() {
        struct Stopped;
        impl Progress for Stopped {
            fn step(&self, _done: usize, _total: usize, _next: &Path) {}
            fn finished(&self, _total: usize) {}
            fn cancelled(&self) -> bool {
                true
            }
        }
        let dir = corpus(2, 0);
        let job = Job::Validate(ValidateCorpusParams {
            ontologies_dir: None,
            strict: None,
            dir: dir.path().to_path_buf(),
            level: None,
            max_failures: None,
        });
        let report = job.run("test", &Stopped).unwrap();
        assert!(report.cancelled());
        assert_eq!(
            report.summary(),
            "cancelled: still looking for documents; at least 0 found, none reached"
        );
    }

    #[cfg(unix)]
    #[test]
    fn the_mark_of_an_unsaved_file_is_no_document() {
        let dir = corpus(1, 0);
        for (mark, failed) in [(".#ok-000.md", 0), ("gone.md", 1)] {
            std::os::unix::fs::symlink("user@host.123", dir.path().join(mark)).unwrap();
            let report = validate(dir.path(), None);
            assert_eq!(report["failed"], failed, "{report}");
        }
    }

    #[cfg(unix)]
    #[test]
    fn a_store_that_may_only_be_read_ends_the_job_with_that_one_problem() {
        use std::os::unix::fs::PermissionsExt as _;

        let dir = corpus(3, 0);
        let store = tempfile::tempdir().unwrap();
        let db = store.path().join("vectors.db");
        drop(mif_store::VectorStore::open(&db).unwrap());
        std::fs::set_permissions(&db, std::fs::Permissions::from_mode(0o444)).unwrap();
        // Whoever may write to it all the same, as root, cannot see this.
        if std::fs::OpenOptions::new().append(true).open(&db).is_ok() {
            return;
        }
        let job = Job::Ingest(super::IngestCorpusParams {
            ontologies_dir: None,
            strict: None,
            dir: dir.path().to_path_buf(),
            db_path: Some(db),
            changed_only: false,
            max_failures: None,
        });
        assert!(job.run("test", &Unwatched).is_err());
    }

    #[test]
    fn a_refresh_stores_only_what_changed() {
        crate::tests::warm_embedding_model_cache();
        let dir = corpus(1, 0);
        let store = tempfile::tempdir().unwrap();
        let ingest = |changed_only| {
            let job = Job::Ingest(super::IngestCorpusParams {
                ontologies_dir: None,
                strict: None,
                dir: dir.path().to_path_buf(),
                db_path: Some(store.path().join("vectors.db")),
                changed_only,
                max_failures: None,
            });
            serde_json::to_value(job.run("test", &Unwatched).unwrap()).unwrap()
        };
        assert!(ingest(false).get("unchanged").is_none());
        let same = ingest(true);
        assert_eq!(
            (&same["succeeded"], &same["unchanged"]),
            (&1.into(), &1.into())
        );
        std::fs::write(dir.path().join("ok-000.md"), format!("{VALID}More.\n")).unwrap();
        let changed = ingest(true);
        assert_eq!(
            (&changed["succeeded"], &changed["unchanged"]),
            (&1.into(), &0.into())
        );

        // Another file with the id takes its place, which is said.
        let other = corpus(1, 0);
        let job = Job::Ingest(super::IngestCorpusParams {
            ontologies_dir: None,
            strict: None,
            dir: other.path().to_path_buf(),
            db_path: Some(store.path().join("vectors.db")),
            changed_only: false,
            max_failures: None,
        });
        let report = serde_json::to_value(job.run("test", &Unwatched).unwrap()).unwrap();
        assert!(report["note"].as_str().unwrap().contains("the same id"));

        // Nothing is written when nothing changed, so a store that may only
        // be read will do.
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt as _;

            let db = store.path().join("vectors.db");
            std::fs::set_permissions(&db, std::fs::Permissions::from_mode(0o444)).unwrap();
            let Job::Ingest(params) = job else { return };
            let again = Job::Ingest(super::IngestCorpusParams {
                ontologies_dir: None,
                strict: None,
                changed_only: true,
                ..params
            });
            let report = serde_json::to_value(again.run("test", &Unwatched).unwrap()).unwrap();
            assert_eq!(report["unchanged"], 1, "{report}");
        }
    }

    #[test]
    fn a_store_that_cannot_be_opened_ends_the_job_with_that_one_problem() {
        let dir = corpus(3, 1);
        let job = Job::Ingest(super::IngestCorpusParams {
            ontologies_dir: None,
            strict: None,
            dir: dir.path().to_path_buf(),
            // A folder is no store.
            db_path: Some(dir.path().to_path_buf()),
            changed_only: false,
            max_failures: None,
        });
        let error = job.run("test", &Unwatched).unwrap_err();
        let crate::McpError::Ended { source, so_far } = &error else {
            unreachable!("{error}");
        };
        let counts = "Before that, 0 of 4 documents were stored, 0 were unchanged and 1 failed.";
        assert!(so_far.starts_with(counts), "{so_far}");
        assert!(so_far.contains("bad-000.md: "), "{so_far}");
        assert!(matches!(**source, crate::McpError::Store(_)), "{error}");
    }

    #[test]
    fn a_problem_that_ends_a_job_says_how_far_it_came() {
        use mif_problem::ToProblem as _;

        let store = mif_store::StoreError::StoreNotFound {
            path: "vectors.db".to_owned(),
        };
        let alone = crate::McpError::Store(store);
        let kind = alone.to_problem().problem_type;
        let found = super::Found {
            documents: vec!["a.md".into(); 9],
            ..Default::default()
        };
        let mut report = super::start("ingest", Path::new("docs"), &found);
        (report.succeeded, report.unchanged, report.failed) = (3, Some(2), 1);
        super::remark_replaced(&mut report, &["b.md replaced a.md.".to_owned()]);
        let ended = crate::McpError::Ended {
            source: Box::new(alone),
            so_far: report.so_far(),
        };
        let problem = ended.to_problem();
        assert_eq!(problem.problem_type, kind);
        let so_far = "1 of 9 documents were stored, 2 were unchanged and 1 failed. 1 more failed. \
                      b.md replaced a.md.";
        assert!(problem.detail.ends_with(so_far), "{}", problem.detail);
    }

    #[test]
    fn an_error_of_the_store_is_not_of_one_document() {
        let store = mif_store::StoreError::StoreNotFound {
            path: "vectors.db".to_owned(),
        };
        assert!(super::alone(crate::McpError::Store(store)).is_err());
        let source = std::io::Error::from(std::io::ErrorKind::InvalidData);
        let path = "a.md".to_owned();
        assert!(super::alone(crate::McpError::Io { path, source }).is_ok());
    }

    #[cfg(unix)]
    #[test]
    fn a_file_and_a_link_to_it_are_one_document() {
        let dir = corpus(1, 0);
        let file = super::documents(dir.path(), &Unwatched).unwrap().documents;
        std::os::unix::fs::symlink(&file[0], dir.path().join("z-link.md")).unwrap();
        let page = dir.path().join("page.md");
        std::fs::write(&page, "No document.").unwrap();
        std::os::unix::fs::symlink(&page, dir.path().join("z-page.md")).unwrap();
        let found = super::documents(dir.path(), &Unwatched).unwrap();
        assert_eq!(found.documents, file);
        assert_eq!(found.skipped, [page]);
    }

    #[test]
    fn a_job_that_was_stopped_before_it_began_loads_no_model() {
        struct Stopped;
        impl Progress for Stopped {
            fn step(&self, _done: usize, _total: usize, _next: &Path) {}
            fn finished(&self, _total: usize) {}
            fn cancelled(&self) -> bool {
                true
            }
        }
        let dir = corpus(1, 0);
        let job = Job::Ingest(super::IngestCorpusParams {
            ontologies_dir: None,
            strict: None,
            dir: dir.path().to_path_buf(),
            db_path: Some(dir.path().join("vectors.db")),
            changed_only: false,
            max_failures: None,
        });
        let report = job.run("test", &Stopped).unwrap();
        assert!(report.cancelled());
        assert!(!dir.path().join("vectors.db").exists());
    }

    #[test]
    fn what_a_stopped_job_says_has_the_unchanged_documents_and_the_note() {
        let found = super::Found {
            documents: vec!["a.md".into(); 9],
            ..Default::default()
        };
        let mut report = super::start("ingest", Path::new("docs"), &found);
        (report.succeeded, report.unchanged, report.not_reached) = (5, Some(4), 4);
        report.remark("A note.");
        assert_eq!(
            report.summary(),
            "cancelled: 5 of 9 reached (5 succeeded with 4 unchanged, 0 failed), 4 not reached. \
             A note."
        );
    }

    #[test]
    fn a_job_stopped_after_the_walk_does_not_say_that_it_was_still_looking() {
        let dir = corpus(2, 0);
        let found = super::documents(dir.path(), &Unwatched).unwrap();
        assert!(!super::start("ingest", dir.path(), &found).cut_short);
        let mut found = super::Found::default();
        super::walk_documents(dir.path(), &mut found, &|| true).unwrap();
        assert!(super::start("ingest", dir.path(), &found).cut_short);
    }

    #[test]
    fn a_report_keeps_every_note() {
        let found = super::Found {
            documents: vec!["a.md".into()],
            ..Default::default()
        };
        let mut report = super::start("ingest", Path::new("docs"), &found);
        report.remark("The first.");
        report.remark("The second.");
        report.failures_omitted = 1;
        let text = report.render();
        assert!(
            text.contains("The first. The second. Some failures"),
            "{text}"
        );
    }

    #[test]
    fn a_level_that_does_not_exist_is_a_problem_with_the_call() {
        for dir in [corpus(1, 0), corpus(0, 0)] {
            let job = Job::Validate(ValidateCorpusParams {
                ontologies_dir: None,
                strict: None,
                dir: dir.path().to_path_buf(),
                level: Some(4),
                max_failures: None,
            });
            assert!(job.run("test", &Unwatched).is_err());
        }
    }

    #[test]
    fn a_corpus_checked_out_with_crlf_line_endings_validates() {
        // What a Windows checkout with `core.autocrlf=true` holds. The
        // test writes the `\r\n` bytes itself, so it does not depend on how
        // git checked this repository out.
        let dir = tempfile::tempdir().unwrap();
        let crlf = VALID.replace('\n', "\r\n");
        assert!(crlf.starts_with("---\r\n"));
        std::fs::write(dir.path().join("crlf.md"), &crlf).unwrap();
        std::fs::write(dir.path().join("marked.md"), format!("\u{feff}{crlf}")).unwrap();
        std::fs::write(dir.path().join("lf.md"), VALID).unwrap();

        let report = validate(dir.path(), None);
        assert_eq!(report["total"], 3, "{report}");
        assert_eq!(report["succeeded"], 3, "{report}");
        assert_eq!(report["failed"], 0, "{report}");
    }

    #[test]
    fn an_empty_corpus_is_an_answer_and_not_an_error() {
        let dir = tempfile::tempdir().unwrap();
        let report = validate(dir.path(), None);
        assert_eq!(report["total"], 0);
        assert!(report.get("failures").is_none());
    }

    #[test]
    fn failures_past_the_limit_are_counted_and_said_to_be_left_out() {
        let dir = corpus(0, 4);
        let report = validate(dir.path(), Some(1));
        assert_eq!(report["failed"], 4);
        assert_eq!(report["failures"].as_array().unwrap().len(), 1);
        assert_eq!(report["failures_omitted"], 3);
        assert!(report["note"].as_str().unwrap().contains("not listed"));
    }

    #[test]
    fn a_report_never_exceeds_its_character_limit() {
        let dir = corpus(0, 200);
        let job = Job::Validate(ValidateCorpusParams {
            ontologies_dir: None,
            strict: None,
            dir: dir.path().to_path_buf(),
            level: None,
            max_failures: Some(usize::MAX),
        });
        let text = job.run("test", &Unwatched).unwrap().render();
        assert!(text.chars().count() <= REPORT_LIMIT);
        let report: serde_json::Value = serde_json::from_str(&text).unwrap();
        assert_eq!(report["failed"], 200);
        let listed = report["failures"].as_array().unwrap().len();
        assert!(listed <= super::MAX_FAILURES, "{listed} listed");
        assert_eq!(report["failures_omitted"], 200 - listed);
    }

    #[test]
    fn a_missing_directory_is_reported_as_a_problem() {
        let job = Job::Validate(ValidateCorpusParams {
            ontologies_dir: None,
            strict: None,
            dir: "/nonexistent/mif-corpus".into(),
            level: None,
            max_failures: None,
        });
        assert!(job.run("test", &Unwatched).is_err());
    }

    struct CancelAfter(usize, Cell<usize>);

    impl Progress for CancelAfter {
        fn step(&self, _done: usize, _total: usize, _next: &Path) {
            self.1.set(self.1.get() + 1);
        }

        fn finished(&self, _total: usize) {}

        fn cancelled(&self) -> bool {
            self.1.get() >= self.0
        }
    }

    #[test]
    fn a_cancelled_job_stops_and_says_how_many_documents_it_did_not_reach() {
        let dir = corpus(5, 0);
        let job = Job::Validate(ValidateCorpusParams {
            ontologies_dir: None,
            strict: None,
            dir: dir.path().to_path_buf(),
            level: None,
            max_failures: None,
        });
        let report = job.run("test", &CancelAfter(2, Cell::new(0))).unwrap();
        assert!(report.cancelled());
        assert_eq!(
            report.summary(),
            "cancelled: 2 of 5 reached (2 succeeded, 0 failed), 3 not reached"
        );
        let report: serde_json::Value = serde_json::from_str(&report.render()).unwrap();
        assert_eq!(report["succeeded"], 2);
        assert_eq!(report["not_reached"], 3);
    }

    #[test]
    fn an_argument_a_batch_tool_does_not_have_is_refused_by_name() {
        let arguments = serde_json::json!({"dir": "/x", "recursive": true});
        let error = Job::parse("validate_mif_corpus", arguments.as_object())
            .unwrap()
            .unwrap_err();
        assert!(error.to_string().contains("recursive"), "{error}");
        assert!(Job::parse("corpus_stats", None).is_none());
    }
}
