//! Problem types of the index.

use mif_problem::{ProblemDetails, ProblemMeta, ToProblem};

/// An error from the index.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum StoreError {
    /// The index file could not be opened, created, or migrated.
    #[error("cannot open the index '{path}': {source}")]
    Open {
        /// The file.
        path: String,
        /// The cause.
        source: rusqlite::Error,
    },
    /// The file, or a folder above it, could not be made.
    #[error("cannot create the index '{path}': {source}")]
    Create {
        /// The file.
        path: String,
        /// The cause.
        source: std::io::Error,
    },
    /// The file was written by a newer release (Requirement 3.3).
    #[error(
        "the index '{path}' has schema version {found} and this release reads up to version \
         {supported}; upgrade mif-retrieval or build the index again"
    )]
    SchemaTooNew {
        /// The file.
        path: String,
        /// The file's schema version.
        found: i64,
        /// The newest version this release reads.
        supported: i64,
    },
    /// The file is a database, but not one of ours.
    #[error("'{path}' is not a mif-retrieval index")]
    NotAnIndex {
        /// The file.
        path: String,
    },
    /// Two documents have the same identifier.
    #[error("'{path}' has the identifier {id} of '{other}'; give one of them a new identifier")]
    DuplicateId {
        /// The identifier.
        id: String,
        /// The document that was to be written.
        path: String,
        /// The document that has the identifier.
        other: String,
    },
    /// The index was built with another embedding model (Requirement 3.4).
    #[error(
        "the index was built with the embedding model {index} and this process runs {running}; \
         run the index's model or build the index again"
    )]
    ModelMismatch {
        /// The index's model, revision, and dimensions.
        index: String,
        /// Those of the model that is running.
        running: String,
    },
    /// The vectors do not fit the passages they are for.
    #[error("{0}")]
    Vectors(String),
    /// The full-text tables do not match the rows they index.
    #[error("the index is damaged, build it again: {0}")]
    Damaged(String),
    /// A statement failed.
    #[error("the index query failed: {0}")]
    Sqlite(#[from] rusqlite::Error),
}

impl ToProblem for StoreError {
    fn to_problem(&self) -> ProblemDetails {
        let (slug, title, status) = match self {
            Self::Create { .. } => ("index-create", "Index cannot be created", 500),
            Self::Open { .. } => ("index-open", "Index cannot be opened", 500),
            Self::SchemaTooNew { .. } => (
                "mif-retrieval-store-schema-too-new",
                "Index schema is too new",
                409,
            ),
            Self::NotAnIndex { .. } => ("not-an-index", "Not a mif-retrieval index", 400),
            Self::DuplicateId { .. } => (
                "mif-retrieval-store-duplicate-id",
                "Identifier used twice",
                409,
            ),
            Self::ModelMismatch { .. } => (
                "mif-retrieval-store-model-mismatch",
                "Embedding model differs",
                409,
            ),
            Self::Vectors(_) => (
                "mif-retrieval-store-vectors",
                "Vectors do not fit the passages",
                500,
            ),
            Self::Damaged(_) => ("index-damaged", "Index is damaged", 500),
            Self::Sqlite(_) => ("mif-retrieval-store-sqlite", "Index query failed", 500),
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
