//! Problem types of the evaluation harness.

use mif_problem::{ProblemDetails, ProblemMeta, ToProblem};

/// An error from the evaluation harness.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum EvalError {
    /// A file or folder could not be read or written.
    #[error("cannot access '{path}': {source}")]
    Io {
        /// The path.
        path: String,
        /// The cause.
        source: std::io::Error,
    },
    /// The corpus cannot be used as a whole.
    #[error("invalid corpus: {0}")]
    InvalidCorpus(String),
    /// A configuration or gold file is missing an entry or does not parse.
    #[error("invalid evaluation configuration: {0}")]
    Config(String),
    /// The in-memory full-text table failed.
    #[error("full-text search failed: {0}")]
    Sqlite(#[from] rusqlite::Error),
    /// A search model could not be loaded or run.
    #[error(transparent)]
    Model(#[from] mif_retrieval_models::ModelError),
    /// The `mif-store` database failed.
    #[error(transparent)]
    Store(#[from] mif_store::StoreError),
    /// The corpus could not be indexed.
    #[error(transparent)]
    Ingest(#[from] mif_retrieval_ingest::IngestError),
    /// The index failed.
    #[error(transparent)]
    Index(#[from] mif_retrieval_store::StoreError),
    /// The pipeline could not search the index.
    #[error(transparent)]
    Pipeline(#[from] mif_retrieval_pipeline::PipelineError),
    /// A gate failed.
    #[error("gate failed: {0}")]
    Gate(String),
    /// The served index did not answer as the protocol says it must.
    #[error("the server did not answer: {0}")]
    Served(String),
    /// A Git command on the corpus checkout failed.
    #[error("git failed in '{repo}': {reason}")]
    Git {
        /// The checkout.
        repo: String,
        /// What Git reported.
        reason: String,
    },
}

impl ToProblem for EvalError {
    fn to_problem(&self) -> ProblemDetails {
        let (slug, title, status) = match self {
            Self::Ingest(error) => return error.to_problem(),
            Self::Index(error) => return error.to_problem(),
            Self::Pipeline(error) => return error.to_problem(),
            Self::Io { .. } => ("mif-retrieval-eval-io", "File access failed", 500),
            Self::InvalidCorpus(_) => ("mif-retrieval-eval-invalid-corpus", "Invalid corpus", 400),
            Self::Config(_) => (
                "mif-retrieval-eval-invalid-config",
                "Invalid evaluation configuration",
                400,
            ),
            Self::Sqlite(_) => ("mif-retrieval-eval-sqlite", "Full-text search failed", 500),
            Self::Model(_) => ("mif-retrieval-eval-model", "Search model failed", 500),
            Self::Store(_) => ("mif-retrieval-eval-store", "Vector store failed", 500),
            Self::Gate(_) => ("mif-retrieval-eval-gate", "Evaluation gate failed", 422),
            Self::Served(_) => ("mif-retrieval-eval-served", "Server did not answer", 500),
            Self::Git { .. } => ("mif-retrieval-eval-git", "Git command failed", 500),
        };
        ProblemMeta {
            slug,
            version: "v1",
            title,
            status,
            exit_code: 2,
        }
        .into_details(env!("CARGO_PKG_NAME"), self.to_string())
    }
}
