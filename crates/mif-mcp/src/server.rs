//! The MCP server: the tools of [`crate::Mif`], the mif-docs skills
//! (SEP-2640), and batch jobs run as tasks (SEP-2663).
//!
//! A batch tool answers a client that declares the tasks extension with a
//! task it polls with `tasks/get` and may stop with `tasks/cancel`. Every
//! other client gets the same report from an ordinary, blocking tool call.
//! Tasks are held in memory: they do not outlive the server, and one that has
//! ended is kept for a week.

use std::borrow::Cow;
use std::fmt::Write as _;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::task::Poll;
use std::time::Duration;

use mif_problem::ToProblem;
use rmcp::handler::server::skill_catalog::SkillCatalog;
use rmcp::handler::server::tool::ToolCallContext;
use rmcp::model::{
    CacheScope, CallToolRequestParams, CallToolResponse, CallToolResult, CancelTaskParams,
    ContentBlock, CreateTaskResult, ErrorCode, GetSkillRequestParams, GetSkillResult,
    GetTaskParams, GetTaskResult, Implementation, ListResourcesResult, ListSkillsResult,
    ListToolsResult, PaginatedRequestParams, ProtocolVersion, ReadResourceDirectoryRequestParams,
    ReadResourceDirectoryResult, ReadResourceRequestParams, ReadResourceResponse, ResultType,
    ServerCapabilities, ServerConfig, Tool, UpdateTaskParams,
};
use rmcp::service::{NotificationContext, RequestContext, Service, ServiceRole};
use rmcp::task_manager::{TaskContext, TaskExit, TaskManager, TaskOptions};
use rmcp::{ErrorData, RoleServer, ServerHandler};
use tokio::sync::{OwnedSemaphorePermit, Semaphore};

use crate::Mif;
use crate::apps::{JobProgress, Jobs};
use crate::batch::{Job, Progress};
use crate::skills::PLUGIN_VERSION;

/// The server's state: the skills it serves, and the tasks it is running.
#[derive(Clone)]
pub(crate) struct Server {
    skills: Option<Arc<SkillCatalog>>,
    /// Whether `skills` are the ones of mif-docs built in, and not a folder
    /// the caller named.
    built_in: bool,
    /// Which skills are not served although they were meant to be, and why.
    skills_problem: Option<String>,
    tasks: TaskManager,
    /// Set when the session has ended, so running jobs stop.
    stopping: Arc<AtomicBool>,
    /// Whether the interactive views are served.
    apps: bool,
    /// How far each batch job has come, for a view to show.
    jobs: Jobs,
    /// One permit for each ordinary tool call that may run at once.
    calls: Arc<Semaphore>,
    /// One permit for each corpus ingest that may run at once. They have
    /// their own, since one that takes hours must not keep a search waiting.
    ingests: Arc<Semaphore>,
}

/// How many corpus ingests run at once. Each loads the model and can keep
/// every core busy.
const INGESTS_AT_ONCE: usize = 2;

/// How long a task is kept: this long at most while it runs, since one that
/// runs out is reported as failed, and this long again once it has ended. A
/// week is more than any job needs, and finished tasks do not pile up.
const TASK_LIFETIME_MS: u64 = 7 * 24 * 60 * 60 * 1000;

impl std::fmt::Debug for Server {
    // `TaskManager` does not implement `Debug`, so this is hand-written.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Server")
            .field("built_in", &self.built_in)
            .field("skills_problem", &self.skills_problem)
            .field("stopping", &self.stopping)
            .field("apps", &self.apps)
            .finish_non_exhaustive()
    }
}

impl Server {
    /// A server that serves `skills`, or none; `built_in` says that they are
    /// those of mif-docs. `skills_problem` says, in a
    /// sentence, which skills were meant to be served and are not.
    #[must_use]
    pub(crate) fn new(
        skills: Option<SkillCatalog>,
        built_in: bool,
        skills_problem: Option<String>,
        apps: bool,
    ) -> Self {
        Self {
            apps,
            jobs: Jobs::default(),
            skills: skills.map(Arc::new),
            built_in,
            skills_problem,
            tasks: TaskManager::new(),
            stopping: Arc::new(AtomicBool::new(false)),
            // A call may load the model, so no more than there are cores.
            calls: Arc::new(Semaphore::new(
                std::thread::available_parallelism().map_or(4, usize::from),
            )),
            ingests: Arc::new(Semaphore::new(INGESTS_AT_ONCE)),
        }
    }

    /// The flag to set once the session has ended: every running job stops
    /// before its next document.
    #[must_use]
    pub(crate) fn stopping(&self) -> Arc<AtomicBool> {
        Arc::clone(&self.stopping)
    }

    fn catalog(&self) -> Result<&SkillCatalog, ErrorData> {
        self.skills.as_deref().ok_or_else(|| {
            ErrorData::new(
                ErrorCode::METHOD_NOT_FOUND,
                "this server is serving no skills",
                None,
            )
        })
    }

    /// Every tool, in a fixed order, with what a host needs to know about
    /// views when they are served.
    ///
    /// `for_views` says the client shows views: it is also given the tool a
    /// view polls for a job's progress. No other client is, since the tool
    /// is of no use to a model and would cost it context.
    #[must_use]
    fn tools(&self, for_views: bool) -> Vec<Tool> {
        let tools = Mif::tool_router().list_all();
        if !self.apps {
            return tools;
        }
        let mut tools: Vec<Tool> = tools.into_iter().map(crate::apps::describe).collect();
        if for_views {
            tools.push(crate::apps::progress_tool());
            tools.sort_by(|a, b| a.name.cmp(&b.name));
        }
        tools
    }

    /// The answer to a tool call.
    async fn answer(
        &self,
        request: CallToolRequestParams,
        context: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, ErrorData> {
        if self.apps && request.name == crate::apps::PROGRESS_TOOL {
            let answer = match self.jobs.answer(request.arguments.as_ref()) {
                Ok(text) => text_result(text),
                Err(error) => bad_arguments(error.to_string()),
            };
            return Ok(answer.into());
        }
        let Some(job) = Job::parse(&request.name, request.arguments.as_ref()) else {
            // The tools read files, embed text and query a store, and block
            // while they do: away from the threads that answer the client.
            let runtime = tokio::runtime::Handle::current();
            let mut context = context;
            context.extensions.insert(Stopping(self.stopping()));
            // Never closed, so there is always a permit in the end.
            let permit = tokio::select! {
                permit = Arc::clone(&self.calls).acquire_owned() => permit,
                () = context.ct.cancelled() => return Err(not_run()),
            };
            if context.ct.is_cancelled() || self.stopping.load(Ordering::Relaxed) {
                return Err(not_run());
            }
            return off_the_runtime(move || {
                let _permit = permit;
                let call = ToolCallContext::new(&Mif, request, context);
                runtime.block_on(Mif::tool_router().call(call))
            })
            .await
            .map_or_else(
                || Ok(unfinished_call().into()),
                |answer| answer.map(mark_problem),
            );
        };
        let job = match job {
            Ok(job) => job,
            // An error the model can read and act on, not a protocol failure.
            Err(error) => return Ok(bad_arguments(error.to_string()).into()),
        };
        // From the request itself, or else from the handshake: a client of
        // revision 2026-07-28 makes none.
        let client = context
            .client_info()
            .map_or_else(|| "unknown".to_owned(), |info| info.name);
        let wants_task = context
            .client_capabilities()
            .is_some_and(|capabilities| capabilities.supports_tasks());
        let stopping = self.stopping();
        let turns = Arc::clone(&self.ingests);
        let jobs = self.jobs.clone();
        let key = Jobs::key(job.tool(), job.dir(), job.store());
        let run = jobs.start(&key);
        if !wants_task {
            // Stops when the client cancels the request, or the session ends.
            let cancel = context.ct.clone();
            let watch = Watch {
                task: None,
                stop: Box::new(move || cancel.is_cancelled() || stopping.load(Ordering::Relaxed)),
                turns,
                jobs,
                key,
                run,
                counts: Mutex::default(),
            };
            let (text, _) = run_job(job, client, watch).await;
            return Ok(text_result(text).into());
        }

        // A job ends when it is done, when it is cancelled, or with the
        // session.
        let task = self.tasks.spawn(
            TaskOptions::new()
                .with_status_message("starting")
                .with_ttl_ms(TASK_LIFETIME_MS),
            move |task| {
                let given_up = GivenUp::default();
                let gone = Arc::clone(&given_up.0);
                let stop = move || stopping.load(Ordering::Relaxed) || gone.load(Ordering::Relaxed);
                let watch = Watch {
                    task: Some(task),
                    stop: Box::new(stop),
                    turns,
                    jobs,
                    key,
                    run,
                    counts: Mutex::default(),
                };
                Box::pin(async move {
                    let _given_up = given_up;
                    run_task(job, client, watch).await
                })
            },
        );
        Ok(CallToolResponse::Task(CreateTaskResult::new(task)))
    }

    #[must_use]
    fn instructions(&self) -> String {
        let mut text = String::from(
            "Validate, ingest, and semantically search MIF documents, and resolve MIF ontology \
             references. `validate_mif_corpus` and `ingest_mif_corpus` work through a whole \
             directory, as a task for a client that supports MCP tasks; `check_document_set` \
             says whether a set of documents links only to its own members, and \
             `resolve_identifier` what a `urn:mif:` identifier leads to.",
        );
        let serves = |catalog: &Arc<SkillCatalog>| !catalog.skills().is_empty();
        if self.skills.as_ref().is_some_and(serves) {
            text.push_str(if self.built_in {
                " Serves the mif-docs document-genre skills over the MCP skills extension; \
                 after writing a document with one, call `validate_mif_document` on it, since \
                 nothing else here checks it."
            } else {
                " Serves the skills of a folder it was given over the MCP skills extension."
            });
        }
        if let Some(project) = crate::project::current().filter(|project| project.is_root()) {
            let _ = write!(
                text,
                " The project folder is {}, from {}, which is the root of the file system: \
                 writing a file, and ingesting without `db_path`, are refused until the server \
                 is started with `--project` or `MIF_PROJECT_DIR` naming a folder.",
                project.folder.display(),
                project.source.describe()
            );
        } else if let Some(project) = crate::project::current() {
            let _ = write!(
                text,
                " The project folder is {}, from {}: a relative path resolves against it, \
                 its store is the default, and a tool that writes or ingests refuses a path \
                 outside it, except for a store named with `db_path` and what is ingested \
                 into one. `corpus_stats` reports it.",
                project.folder.display(),
                project.source.describe()
            );
        }
        if let Some(problem) = &self.skills_problem {
            text.push(' ');
            text.push_str(problem);
        }
        text
    }
}

/// The server's `stopping` flag, as a tool finds it in its request.
#[derive(Debug, Clone)]
struct Stopping(Arc<AtomicBool>);

/// Whether the call of `context` was cancelled, or the server is stopping:
/// for a tool that can take long and is no batch job.
pub(crate) fn stopped(context: RequestContext<RoleServer>) -> impl Fn() -> bool {
    move || {
        let stopping = context.extensions.get::<Stopping>();
        context.ct.is_cancelled() || stopping.is_some_and(|flag| flag.0.load(Ordering::Relaxed))
    }
}

/// Who a running job answers to: the task it reports progress on, if it is
/// one, and whatever can ask it to stop.
struct Watch {
    task: Option<TaskContext>,
    /// Whether the call was cancelled or the server is stopping.
    stop: Box<dyn Fn() -> bool + Send + Sync>,
    /// What an ingest waits for before it runs.
    turns: Arc<Semaphore>,
    /// Where a view reads the job's progress from, and under which key.
    jobs: Jobs,
    key: String,
    run: u64,
    /// How many documents the job is done with, and how many it found.
    counts: Mutex<Option<(usize, usize)>>,
}

impl Watch {
    /// The last known progress; `None` before the first document.
    fn so_far(&self) -> Option<(usize, usize)> {
        *self.counts.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn count(&self, done: usize, total: usize) {
        *self.counts.lock().unwrap_or_else(PoisonError::into_inner) = Some((done, total));
    }

    /// Records that the job ended with `problem`, which it returns.
    fn failed(&self, problem: String) -> String {
        self.jobs.settle(&self.key, self.run, "failed");
        if let Some(task) = &self.task {
            task.set_status_message("ended by an error, which the result holds");
        }
        problem
    }
}

impl std::fmt::Debug for Watch {
    // Neither `TaskContext` nor a closure implements `Debug`.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Watch").finish_non_exhaustive()
    }
}

impl Progress for Watch {
    fn step(&self, done: usize, total: usize, next: &Path) {
        self.count(done, total);
        self.jobs.set(
            &self.key,
            self.run,
            JobProgress {
                state: "working",
                done,
                total,
                working_on: Some(next.display().to_string()),
            },
        );
        if let Some(task) = &self.task {
            task.set_status_message(format!(
                "{done} of {total} done; working on {}",
                next.display()
            ));
        }
    }

    fn finished(&self, total: usize) {
        self.count(total, total);
        self.jobs.set(
            &self.key,
            self.run,
            JobProgress {
                state: "finished",
                done: total,
                total,
                working_on: None,
            },
        );
        if let Some(task) = &self.task {
            task.set_status_message(format!("{total} of {total} done"));
        }
    }

    fn cancelled(&self) -> bool {
        (self.stop)()
            || self
                .task
                .as_ref()
                .is_some_and(TaskContext::is_cancel_requested)
    }
}

/// Is set when it is dropped: a task that runs out is dropped, and the job on
/// its own thread has to be told.
#[derive(Debug, Default)]
struct GivenUp(Arc<AtomicBool>);

impl Drop for GivenUp {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Relaxed);
    }
}

/// Does `work` on a thread that may block. `None` when it panicked: the panic
/// hook has written the message to standard error, and it goes nowhere else,
/// because it may quote a document.
async fn off_the_runtime<T: Send + 'static>(
    work: impl FnOnce() -> T + Send + 'static,
) -> Option<T> {
    tokio::task::spawn_blocking(work).await.ok()
}

/// What `work` comes to, or `None` when it panicked, as in
/// [`off_the_runtime`].
async fn caught<T>(work: impl Future<Output = T>) -> Option<T> {
    // On the heap, since a request's handler is large.
    let mut work = Box::pin(work);
    // It is not polled again after a panic, and what the server shares
    // between requests is behind locks.
    std::future::poll_fn(|task| {
        catch_unwind(AssertUnwindSafe(|| work.as_mut().poll(task).map(Some)))
            .unwrap_or(Poll::Ready(None))
    })
    .await
}

/// The answer to a tool call that panicked: a problem, as for every other
/// call that fails.
#[must_use]
fn unfinished_call() -> CallToolResult {
    text_result(unfinished_problem(None))
}

/// The problem of a tool call that panicked, with how many documents of how
/// many a batch job was done with, when it had come to any.
#[must_use]
fn unfinished_problem(so_far: Option<(usize, usize)>) -> String {
    crate::McpError::Unfinished { so_far }
        .to_problem()
        .to_json()
}

/// A service that answers every request, one whose handler panics too. The
/// MCP library drops such a request, and the client would wait for its answer.
#[derive(Debug, Clone)]
struct Answering<S>(S);

/// `service` as it is served: every request gets an answer.
pub(crate) fn answering(service: impl Service<RoleServer>) -> impl Service<RoleServer> {
    Answering(service)
}

impl<S: Service<RoleServer>> Service<RoleServer> for Answering<S> {
    async fn handle_request(
        &self,
        request: <RoleServer as ServiceRole>::PeerReq,
        context: RequestContext<RoleServer>,
    ) -> Result<<RoleServer as ServiceRole>::Resp, ErrorData> {
        caught(self.0.handle_request(request, context))
            .await
            .unwrap_or_else(|| {
                Err(ErrorData::internal_error(
                    "the request did not finish, because of a defect in the server",
                    None,
                ))
            })
    }

    async fn handle_notification(
        &self,
        notification: <RoleServer as ServiceRole>::PeerNot,
        context: NotificationContext<RoleServer>,
    ) -> Result<(), ErrorData> {
        self.0.handle_notification(notification, context).await
    }

    fn get_info(&self) -> <RoleServer as ServiceRole>::Info {
        self.0.get_info()
    }

    fn supported_protocol_versions(&self) -> Cow<'static, [ProtocolVersion]> {
        self.0.supported_protocol_versions()
    }
}

/// The answer to a call that was cancelled before its turn came.
#[must_use]
fn not_run() -> ErrorData {
    ErrorData::internal_error("the call was cancelled before it ran", None)
}

/// Waits until one more corpus ingest may run. `None` when `watch` was asked
/// to stop first: the job then ends by itself, as one that is stopped does.
async fn turn(watch: &Watch) -> Option<OwnedSemaphorePermit> {
    let permit = Arc::clone(&watch.turns).acquire_owned();
    tokio::pin!(permit);
    loop {
        tokio::select! {
            permit = &mut permit => {
                if let Some(task) = &watch.task {
                    task.set_status_message("looking for documents");
                }
                return permit.ok();
            },
            () = tokio::time::sleep(Duration::from_millis(100)) => {
                if watch.cancelled() {
                    return None;
                }
                if let Some(task) = &watch.task {
                    task.set_status_message("waiting for another ingest to end");
                }
            },
        }
    }
}

/// Runs `job` off the async runtime and renders its answer: the report, or
/// the problem that stopped it. The flag says whether it was cancelled; a
/// cancelled task keeps the counts as its status message, since it has no
/// result to carry the report.
async fn run_job(job: Job, client: String, watch: Watch) -> (String, bool) {
    let permit = match job {
        Job::Ingest(_) => turn(&watch).await,
        Job::Validate(_) => None,
    };
    watched(watch, move |watch| {
        let _permit = permit;
        match job.run(&client, watch) {
            Ok(report) => {
                let cancelled = report.cancelled();
                if cancelled {
                    watch.jobs.settle(&watch.key, watch.run, "cancelled");
                }
                if let (true, Some(task)) = (cancelled, &watch.task) {
                    task.set_status_message(report.summary());
                }
                (report.render(), cancelled)
            },
            Err(error) => (watch.failed(error.to_problem().to_json()), false),
        }
    })
    .await
}

/// Does `work` off the async runtime. When it panics, the answer is a problem
/// that says how far it had come, and the job is recorded as failed, so that
/// a view does not ask after it for ever.
async fn watched(
    watch: Watch,
    work: impl FnOnce(&Watch) -> (String, bool) + Send + 'static,
) -> (String, bool) {
    let watch = Arc::new(watch);
    let same = Arc::clone(&watch);
    off_the_runtime(move || work(&same))
        .await
        .unwrap_or_else(|| (watch.failed(unfinished_problem(watch.so_far())), false))
}

/// Runs `job` as a task: its report on completion, or
/// [`TaskExit::Cancelled`] if it stopped because it was asked to.
async fn run_task(job: Job, client: String, watch: Watch) -> Result<CallToolResult, TaskExit> {
    let (text, cancelled) = run_job(job, client, watch).await;
    if cancelled {
        return Err(TaskExit::Cancelled);
    }
    Ok(text_result(text))
}

/// A tool's answer in text: an error when the text is a problem, so a
/// client that looks only at `isError` knows the call failed.
#[must_use]
fn text_result(text: String) -> CallToolResult {
    if is_problem(&text) {
        CallToolResult::error(vec![ContentBlock::text(text)])
    } else {
        CallToolResult::success(vec![ContentBlock::text(text)])
    }
}

/// Whether `text` is a problem as [`mif_problem`] writes one: a JSON object
/// with a `type`, a `title`, a `status` and an `exit_code`. A report that
/// lists problems inside it is not one.
#[must_use]
fn is_problem(text: &str) -> bool {
    serde_json::from_str::<serde_json::Value>(text).is_ok_and(|value| {
        // A document's own JSON-LD, which `emit_jsonld_document` answers
        // with, may have keys of these names; its `type` is no problem type.
        value
            .get("type")
            .and_then(serde_json::Value::as_str)
            .is_some_and(|kind| kind.starts_with(mif_problem::ERROR_TYPE_BASE_URI))
            && value.get("title").is_some_and(serde_json::Value::is_string)
            && value
                .get("status")
                .is_some_and(serde_json::Value::is_number)
            && value.get("exit_code").is_some()
    })
}

/// How the tool router says that arguments are not the tool's.
const ROUTER_ARGUMENTS: &str = "failed to deserialize parameters:";

/// The answer to a call with arguments that are not the tool's.
#[must_use]
fn bad_arguments(reason: String) -> CallToolResult {
    let problem = crate::McpError::Arguments(reason).to_problem();
    CallToolResult::error(vec![ContentBlock::text(problem.to_json())])
}

/// Marks a finished call as an error when what it answered is a problem.
/// The tools of [`Mif`] answer in text either way; this is where the two
/// are told apart for the client. What the router itself says about bad
/// arguments is made a problem, as every other failure is.
#[must_use]
fn mark_problem(response: CallToolResponse) -> CallToolResponse {
    match response {
        CallToolResponse::Complete(mut result) => {
            let refused = result.content.iter().find_map(|block| {
                let text = &block.as_text()?.text;
                text.strip_prefix(ROUTER_ARGUMENTS)
            });
            if let (Some(true), Some(reason)) = (result.is_error, refused) {
                return bad_arguments(reason.trim().to_owned()).into();
            }
            let problem = result
                .content
                .iter()
                .any(|block| block.as_text().is_some_and(|text| is_problem(&text.text)));
            if problem {
                result.is_error = Some(true);
            }
            CallToolResponse::Complete(result)
        },
        other => other,
    }
}

// The trait's methods are `async`, and most of these answer from memory
// with nothing to await.
#[allow(clippy::unused_async_trait_impl)]
impl ServerHandler for Server {
    fn get_info(&self) -> ServerConfig {
        let capabilities = if self.skills.is_some() {
            ServerCapabilities::builder()
                .enable_tools()
                .enable_resources()
                .enable_skills_with_directory_read()
                .enable_tasks()
                .build()
        } else if self.apps {
            // The view is a resource, with or without the skills.
            ServerCapabilities::builder()
                .enable_tools()
                .enable_resources()
                .enable_tasks()
                .build()
        } else {
            ServerCapabilities::builder()
                .enable_tools()
                .enable_tasks()
                .build()
        };
        let mut implementation = Implementation::new("mif-mcp", env!("CARGO_PKG_VERSION"));
        if self.skills.is_some() && self.built_in {
            implementation = implementation
                .with_description(format!("Serves the skills of mif-docs {PLUGIN_VERSION}"));
        }
        ServerConfig::new(capabilities)
            .with_server_info(implementation)
            .with_instructions(self.instructions())
    }

    async fn call_tool(
        &self,
        request: CallToolRequestParams,
        context: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, ErrorData> {
        caught(self.answer(request, context))
            .await
            .unwrap_or_else(|| Ok(unfinished_call().into()))
    }

    async fn list_tools(
        &self,
        request: Option<PaginatedRequestParams>,
        context: RequestContext<RoleServer>,
    ) -> Result<ListToolsResult, ErrorData> {
        rmcp::handler::server::common::reject_cursor(request.as_ref())?;
        let cache_hints = context
            .protocol_version()
            .is_some_and(|version| version >= ProtocolVersion::V_2026_07_28);
        Ok(ListToolsResult {
            result_type: Some(ResultType::COMPLETE),
            tools: self.tools(
                context
                    .client_capabilities()
                    .is_some_and(|capabilities| crate::apps::shows_views(&capabilities)),
            ),
            meta: None,
            next_cursor: None,
            ttl_ms: cache_hints.then_some(0),
            cache_scope: cache_hints.then_some(CacheScope::Private),
        })
    }

    fn get_tool(&self, name: &str) -> Option<Tool> {
        if self.apps && name == crate::apps::PROGRESS_TOOL {
            return Some(crate::apps::progress_tool());
        }
        let tool = Mif::tool_router().get(name).cloned()?;
        Some(if self.apps {
            crate::apps::describe(tool)
        } else {
            tool
        })
    }

    async fn get_task(
        &self,
        request: GetTaskParams,
        _context: RequestContext<RoleServer>,
    ) -> Result<GetTaskResult, ErrorData> {
        Ok(GetTaskResult::new(self.tasks.get_task(&request.task_id)?))
    }

    async fn update_task(
        &self,
        request: UpdateTaskParams,
        _context: RequestContext<RoleServer>,
    ) -> Result<(), ErrorData> {
        self.tasks
            .update_task(&request.task_id, request.input_responses)
    }

    async fn cancel_task(
        &self,
        request: CancelTaskParams,
        _context: RequestContext<RoleServer>,
    ) -> Result<(), ErrorData> {
        self.tasks.cancel_task(&request.task_id)
    }

    async fn list_skills(
        &self,
        request: Option<PaginatedRequestParams>,
        _context: RequestContext<RoleServer>,
    ) -> Result<ListSkillsResult, ErrorData> {
        rmcp::handler::server::common::reject_cursor(request.as_ref())?;
        Ok(self.catalog()?.list_skills())
    }

    async fn get_skill(
        &self,
        request: GetSkillRequestParams,
        _context: RequestContext<RoleServer>,
    ) -> Result<GetSkillResult, ErrorData> {
        self.catalog()?.get_skill(&request.uri)
    }

    async fn read_resource_directory(
        &self,
        request: ReadResourceDirectoryRequestParams,
        _context: RequestContext<RoleServer>,
    ) -> Result<ReadResourceDirectoryResult, ErrorData> {
        self.catalog()?.read_resource_directory(&request.uri)
    }

    async fn list_resources(
        &self,
        request: Option<PaginatedRequestParams>,
        _context: RequestContext<RoleServer>,
    ) -> Result<ListResourcesResult, ErrorData> {
        rmcp::handler::server::common::reject_cursor(request.as_ref())?;
        let mut resources = match (&self.skills, self.apps) {
            (Some(catalog), _) => catalog.resources(),
            (None, true) => Vec::new(),
            (None, false) => return Err(self.catalog().err().unwrap_or_default()),
        };
        if self.apps {
            resources.push(crate::apps::resource());
        }
        Ok(ListResourcesResult::with_all_items(resources))
    }

    async fn read_resource(
        &self,
        request: ReadResourceRequestParams,
        _context: RequestContext<RoleServer>,
    ) -> Result<ReadResourceResponse, ErrorData> {
        if self.apps
            && let Some(view) = crate::apps::read(&request.uri)
        {
            return Ok(view.into());
        }
        self.skills
            .as_deref()
            .and_then(|catalog| catalog.read_resource(&request.uri))
            .map(Into::into)
            .ok_or_else(|| ErrorData::resource_not_found(request.uri, None))
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    use rmcp::model::{ErrorCode, ListToolsResult, PaginatedRequestParams};
    use rmcp::service::RequestContext;
    use rmcp::{ErrorData, RoleServer, ServerHandler, ServiceExt};
    use serde_json::{Value, json};
    use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
    use tokio::sync::Semaphore;

    use super::{Jobs, Progress as _, Watch, answering, caught, turn, unfinished_call, watched};

    /// What a panic may quote, and no client may see.
    const SECRET: &str = "a line of a document";

    fn panics<T>() -> T {
        std::iter::empty().next().expect(SECRET)
    }

    /// A server whose list of tools panics, before or after it has waited.
    #[derive(Debug)]
    struct Panics {
        waits: bool,
    }

    impl ServerHandler for Panics {
        async fn list_tools(
            &self,
            _request: Option<PaginatedRequestParams>,
            _context: RequestContext<RoleServer>,
        ) -> Result<ListToolsResult, ErrorData> {
            if self.waits {
                tokio::task::yield_now().await;
            }
            panics()
        }
    }

    /// What `server` answers to a list of its tools and to a ping after it.
    async fn list_then_ping(server: Panics) -> [Value; 2] {
        let (client, transport) = tokio::io::duplex(1 << 16);
        let session = tokio::spawn(answering(server).serve(transport));
        let (answers, mut requests) = tokio::io::split(client);
        let mut answers = BufReader::new(answers).lines();
        let hello = json!({"protocolVersion": "2025-11-25", "capabilities": {},
            "clientInfo": {"name": "test-client", "version": "0"}});
        let mut replies = [Value::Null, Value::Null, Value::Null];
        let asked = [
            json!({"jsonrpc": "2.0", "id": 0, "method": "initialize", "params": hello}),
            json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list"}),
            json!({"jsonrpc": "2.0", "id": 2, "method": "ping"}),
        ];
        for (reply, request) in replies.iter_mut().zip(asked) {
            let request = format!("{request}\n");
            requests.write_all(request.as_bytes()).await.unwrap();
            let line = tokio::time::timeout(Duration::from_secs(10), answers.next_line());
            let line = line.await.expect("the request is answered");
            *reply = serde_json::from_str(&line.unwrap().unwrap()).unwrap();
        }
        drop((requests, answers));
        session.await.unwrap().unwrap().waiting().await.unwrap();
        let [_, list, ping] = replies;
        [list, ping]
    }

    #[tokio::test]
    async fn a_request_that_panics_is_answered_and_so_is_the_next() {
        for waits in [false, true] {
            let [list, ping] = list_then_ping(Panics { waits }).await;
            assert_eq!(list["error"]["code"], ErrorCode::INTERNAL_ERROR.0, "{list}");
            assert!(!list.to_string().contains(SECRET), "{list}");
            assert!(ping["result"].is_object(), "{ping}");
        }
    }

    /// A job that runs until `stopped`, with `turns` to wait for.
    fn job(turns: &Arc<Semaphore>, stopped: bool) -> Watch {
        let jobs = Jobs::default();
        let run = jobs.start("job");
        Watch {
            task: None,
            stop: Box::new(move || stopped),
            turns: Arc::clone(turns),
            jobs,
            key: "job".to_owned(),
            run,
            counts: Mutex::default(),
        }
    }

    /// What a job answers that panics after it has come to `steps` documents.
    async fn answer_after(steps: usize) -> String {
        let watch = job(&Arc::new(Semaphore::new(0)), false);
        let work = move |watch: &Watch| {
            (0..steps).for_each(|done| watch.step(done, 10, Path::new(SECRET)));
            panics()
        };
        watched(watch, work).await.0
    }

    #[tokio::test]
    async fn a_job_that_panics_is_a_problem_that_says_how_far_it_came() {
        let begun = answer_after(4).await;
        assert!(begun.contains("done with 3 of 10 documents"), "{begun}");
        let not_begun = answer_after(0).await;
        assert!(!not_begun.contains("done with"), "{not_begun}");
        for text in [begun, not_begun] {
            assert!(super::is_problem(&text), "{text}");
            assert!(!text.contains(SECRET), "{text}");
        }
    }

    #[tokio::test]
    async fn a_job_that_panics_is_recorded_as_failed() {
        let watch = job(&Arc::new(Semaphore::new(0)), false);
        let jobs = watch.jobs.clone();
        watched(watch, |_| panics()).await;
        assert!(format!("{jobs:?}").contains("failed"), "{jobs:?}");
    }

    #[tokio::test]
    async fn a_tool_call_that_panics_is_a_problem_marked_as_an_error() {
        assert!(caught(async { panics::<()>() }).await.is_none());
        let result = serde_json::to_value(unfinished_call()).unwrap();
        assert_eq!(result["isError"], true, "{result}");
        let text = result["content"][0]["text"].as_str().unwrap();
        assert!(text.contains("mif-mcp-unfinished"), "{text}");
    }

    #[tokio::test]
    async fn an_ingest_waits_for_its_turn_until_it_is_stopped() {
        let turns = Arc::new(Semaphore::new(0));
        assert!(turn(&job(&turns, true)).await.is_none());
        let next = job(&turns, false);
        let (permit, ()) = tokio::join!(turn(&next), async { turns.add_permits(1) });
        assert!(permit.is_some());
    }
}
