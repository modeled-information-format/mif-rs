//! Why a call has no answer.

use mif_problem::{Applicability, ProblemDetails, ProblemMeta, SuggestedFix, ToProblem};
use mif_retrieval_core::{DocId, Instant, Stage};
use mif_retrieval_graph::GraphError;
use mif_retrieval_pipeline::PipelineError;
use mif_retrieval_store::StoreError;
use serde_json::Value;

use crate::updates::UpdateState;

/// An error from a tool.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum ToolError {
    /// The arguments are not those of the tool.
    #[error("{0}")]
    Argument(String),
    /// No document has the path or title.
    #[error("no document has the identifier, path, or title '{0}'")]
    NoConcept(String),
    /// Several documents have the title.
    #[error("{} documents have the title '{title}'; use the identifier: {}", ids.len(), list(ids))]
    Ambiguous {
        /// The title.
        title: String,
        /// The documents.
        ids: Vec<DocId>,
    },
    /// Several places describe the entity.
    #[error("several files describe the entity '{urn}'; `untrusted` lists them")]
    SeveralRecords {
        /// The entity's identifier, as asked.
        urn: String,
        /// The files.
        paths: Vec<String>,
    },
    /// No document defines the entity, and the tool is about documents.
    #[error(
        "'{0}' is an entity that has a record and that no document defines; read the record with \
         mif_retrieval_get_concept, and name it alone, one hop deep, in \
         mif_retrieval_list_relationships to list the documents that lead to it"
    )]
    OnlyRecord(String),
    /// No document uses the relationship type.
    #[error("no document uses the relationship type '{edge_type}'; `untrusted` lists those in use")]
    UnknownType {
        /// The type.
        edge_type: String,
        /// The types in use.
        known: Vec<String>,
    },
    /// No section has the heading.
    #[error("the document has no section '{section}'; `untrusted` lists its headings")]
    NoSection {
        /// The heading.
        section: String,
        /// The headings it has.
        headings: Vec<String>,
    },
    /// A document is no longer what an earlier page was of.
    #[error("a document has changed since that page; read it again from the start")]
    Changed,
    /// The graph or a query of it failed.
    #[error(transparent)]
    Graph(#[from] GraphError),
    /// The search failed.
    #[error(transparent)]
    Pipeline(#[from] PipelineError),
    /// The index failed.
    #[error(transparent)]
    Store(#[from] StoreError),
    /// The answer could not be written.
    #[error("the answer cannot be written: {0}")]
    Json(#[from] serde_json::Error),
    /// The resource's address leads nowhere, for this principal.
    #[error("no resource has the address '{0}'")]
    NoResource(String),
    /// Too many requests came at once.
    #[error("too many completions in a second")]
    TooMany,
    /// The client withdrew the request.
    #[error("the request was cancelled")]
    Cancelled,
    /// The server has a defect.
    #[error("the server has a defect; its log says where")]
    Internal,
}

fn list(ids: &[DocId]) -> String {
    let ids: Vec<&str> = ids.iter().map(DocId::as_str).collect();
    ids.join(", ")
}

impl ToProblem for ToolError {
    fn to_problem(&self) -> ProblemDetails {
        let (slug, title, status) = match self {
            Self::Graph(error) => return error.to_problem(),
            Self::Pipeline(error) => return error.to_problem(),
            Self::Store(error) => return error.to_problem(),
            Self::Argument(_)
            | Self::Ambiguous { .. }
            | Self::SeveralRecords { .. }
            | Self::OnlyRecord(_)
            | Self::UnknownType { .. }
            | Self::NoSection { .. } => (
                "mif-retrieval-mcp-invalid-argument",
                "Invalid argument",
                400,
            ),
            Self::NoConcept(_) | Self::NoResource(_) => {
                ("mif-retrieval-mcp-no-document", "No such document", 404)
            },
            Self::Changed => ("mif-retrieval-mcp-changed", "The document has changed", 409),
            Self::TooMany => (
                "mif-retrieval-mcp-too-many-requests",
                "Too many requests",
                429,
            ),
            Self::Cancelled => (
                "mif-retrieval-mcp-cancelled",
                "Cancelled by the client",
                499,
            ),
            Self::Json(_) | Self::Internal => (
                "mif-retrieval-mcp-internal-error",
                "Defect in the server",
                500,
            ),
        };
        problem(slug, title, status, self.to_string())
    }
}

/// What to do about a document that is not in an index that was built at `built_at`
/// and is kept up to date as `update` says.
pub fn rebuild(built_at: Instant, update: Option<UpdateState>) -> SuggestedFix {
    let then = match update {
        Some(UpdateState::Running) => "an update is running: ask again when it has ended",
        Some(UpdateState::Watching) => {
            "the server takes it in by itself: ask again when `built_at` of the index is later \
             than the change"
        },
        // Without the arguments, it could let in what the user kept out.
        Some(UpdateState::Failed | UpdateState::NotPossible) | None => {
            "run `mif-retrieval index` with the same arguments as the last time, and ask again"
        },
    };
    let description = format!(
        "The index was built at {built_at}. If the document was added or renamed since, {then}."
    );
    SuggestedFix::new(description, Applicability::MaybeIncorrect)
}

/// The problem of a reranker that did not answer, for the log.
pub fn not_reranked() -> ProblemDetails {
    let title = "Answered without the reranker";
    problem("reranker-unavailable", title, 503, title.to_string())
}

fn problem(slug: &'static str, title: &'static str, status: u16, detail: String) -> ProblemDetails {
    ProblemMeta {
        slug,
        version: "v1",
        title,
        status,
        exit_code: 2,
    }
    .into_details(env!("CARGO_PKG_NAME"), detail)
}

/// Why a call was refused or failed, for the client.
#[derive(Debug)]
pub struct Refusal {
    /// The problem.
    pub problem: Box<ProblemDetails>,
    /// What it quotes from documents.
    pub untrusted: Option<Value>,
    /// How the index is kept up to date.
    pub update: Option<UpdateState>,
    /// The stage that failed, when one did.
    pub(crate) stage: Option<Stage>,
    /// Whether a name fits several documents.
    pub(crate) ambiguous: bool,
}

/// Why the server stopped or could not start.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum ServeError {
    /// The runtime could not be started.
    #[error("the server cannot start: {0}")]
    Runtime(#[from] std::io::Error),
    /// The client did not speak the protocol.
    #[error("no session with the client: {0}")]
    Session(String),
}

impl ToProblem for ServeError {
    fn to_problem(&self) -> ProblemDetails {
        problem(
            "mif-retrieval-mcp-serve",
            "The server stopped",
            500,
            self.to_string(),
        )
    }
}
