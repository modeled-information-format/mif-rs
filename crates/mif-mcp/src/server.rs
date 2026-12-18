//! The MCP server: the tools of [`crate::Mif`], the mif-docs skills
//! (SEP-2640), and batch jobs run as tasks (SEP-2663).
//!
//! A batch tool answers a client that declares the tasks extension with a
//! task it polls with `tasks/get` and may stop with `tasks/cancel`. Every
//! other client gets the same report from an ordinary, blocking tool call.
//! Tasks are held in memory: they do not outlive the server.

use std::path::Path;
use std::sync::Arc;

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
use rmcp::service::RequestContext;
use rmcp::task_manager::{TaskContext, TaskExit, TaskManager, TaskOptions};
use rmcp::{ErrorData, RoleServer, ServerHandler};

use crate::Mif;
use crate::batch::{Job, Progress, Unwatched};
use crate::skills::PLUGIN_VERSION;

/// The server's state: the skills it serves, and the tasks it is running.
#[derive(Clone)]
pub(crate) struct Server {
    skills: Option<Arc<SkillCatalog>>,
    tasks: TaskManager,
}

impl Server {
    /// A server that serves `skills`, or none.
    pub(crate) fn new(skills: Option<SkillCatalog>) -> Self {
        Self {
            skills: skills.map(Arc::new),
            tasks: TaskManager::new(),
        }
    }

    fn catalog(&self) -> Result<&SkillCatalog, ErrorData> {
        self.skills.as_deref().ok_or_else(|| {
            ErrorData::new(
                ErrorCode::METHOD_NOT_FOUND,
                "this server was started with --no-skills and serves no skills",
                None,
            )
        })
    }

    fn instructions(&self) -> String {
        let mut text = String::from(
            "Validate, ingest, and semantically search MIF documents, and resolve MIF ontology \
             references. `validate_mif_corpus` and `ingest_mif_corpus` work through a whole \
             directory, as a task for a client that supports MCP tasks; `check_document_set` \
             says whether a set of documents links only to its own members.",
        );
        if self.skills.is_some() {
            text.push_str(
                " Serves the mif-docs document-genre skills over the MCP skills extension; \
                 after writing a document with one, call `validate_mif_document` on it, since \
                 nothing else here checks it.",
            );
        }
        text
    }
}

/// Reports a task's progress as its status message, and reads its
/// cancellation flag.
struct Watched(TaskContext);

impl Progress for Watched {
    fn step(&self, done: usize, total: usize, next: &Path) {
        self.0.set_status_message(format!(
            "{done} of {total} done; working on {}",
            next.display()
        ));
    }

    fn finished(&self, total: usize) {
        self.0
            .set_status_message(format!("{total} of {total} done"));
    }

    fn cancelled(&self) -> bool {
        self.0.is_cancel_requested()
    }
}

/// Runs `job` off the async runtime and renders its answer: the report, or
/// the problem that stopped it. The flag says whether it was cancelled.
async fn run_job(
    job: Job,
    client: String,
    progress: Option<TaskContext>,
) -> Result<(String, bool), ErrorData> {
    tokio::task::spawn_blocking(move || {
        let outcome = progress.map_or_else(
            || job.run(&client, &Unwatched),
            |context| job.run(&client, &Watched(context)),
        );
        match outcome {
            Ok(report) => {
                let cancelled = report.cancelled();
                (report.render(), cancelled)
            },
            Err(error) => (error.to_problem().to_json(), false),
        }
    })
    .await
    .map_err(|error| ErrorData::internal_error(format!("the job did not finish: {error}"), None))
}

/// Runs `job` as the task `task`: its report on completion, or
/// [`TaskExit::Cancelled`] if it stopped because it was asked to.
async fn run_task(job: Job, client: String, task: TaskContext) -> Result<CallToolResult, TaskExit> {
    let (text, cancelled) = run_job(job, client, Some(task)).await?;
    if cancelled {
        return Err(TaskExit::Cancelled);
    }
    Ok(text_result(text))
}

fn text_result(text: String) -> CallToolResult {
    CallToolResult::success(vec![ContentBlock::text(text)])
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
        } else {
            ServerCapabilities::builder()
                .enable_tools()
                .enable_tasks()
                .build()
        };
        let mut implementation = Implementation::new("mif-mcp", env!("CARGO_PKG_VERSION"));
        if self.skills.is_some() {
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
        let Some(job) = Job::parse(&request.name, request.arguments.as_ref()) else {
            let call = ToolCallContext::new(&Mif, request, context);
            return Mif::tool_router().call(call).await;
        };
        let job = match job {
            Ok(job) => job,
            // As the tool router answers for every other tool: an error the
            // model can read and act on, not a protocol failure.
            Err(error) => {
                let text = format!("failed to deserialize parameters: {error}");
                return Ok(CallToolResult::error(vec![ContentBlock::text(text)]).into());
            },
        };
        let client = context.peer.peer_info().map_or_else(
            || "unknown".to_owned(),
            |info| info.client_info.name.clone(),
        );
        let wants_task = context
            .client_capabilities()
            .is_some_and(|capabilities| capabilities.supports_tasks());
        if !wants_task {
            let (text, _) = run_job(job, client, None).await?;
            return Ok(text_result(text).into());
        }

        let task = self.tasks.spawn(
            TaskOptions::new().with_status_message("starting"),
            move |task| Box::pin(run_task(job, client, task)),
        );
        Ok(CallToolResponse::Task(CreateTaskResult::new(task)))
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
            tools: Mif::tool_router().list_all(),
            meta: None,
            next_cursor: None,
            ttl_ms: cache_hints.then_some(0),
            cache_scope: cache_hints.then_some(CacheScope::Public),
        })
    }

    fn get_tool(&self, name: &str) -> Option<Tool> {
        Mif::tool_router().get(name).cloned()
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
        _request: Option<PaginatedRequestParams>,
        _context: RequestContext<RoleServer>,
    ) -> Result<ListSkillsResult, ErrorData> {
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
        _request: Option<PaginatedRequestParams>,
        _context: RequestContext<RoleServer>,
    ) -> Result<ListResourcesResult, ErrorData> {
        Ok(ListResourcesResult::with_all_items(
            self.catalog()?.resources(),
        ))
    }

    async fn read_resource(
        &self,
        request: ReadResourceRequestParams,
        _context: RequestContext<RoleServer>,
    ) -> Result<ReadResourceResponse, ErrorData> {
        self.catalog()?
            .read_resource(&request.uri)
            .map(Into::into)
            .ok_or_else(|| ErrorData::resource_not_found(request.uri, None))
    }
}
