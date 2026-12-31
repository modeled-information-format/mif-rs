//! Problem types of ingest.

use mif_ontology::OntologyError;
use mif_problem::{ProblemDetails, ProblemMeta, ToProblem};
use mif_retrieval_core::CoreError;
use mif_retrieval_models::ModelError;
use mif_retrieval_store::StoreError;

/// Why a document, or a whole corpus, is not indexed.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum IngestError {
    /// The document could not be parsed.
    #[error(transparent)]
    Unreadable(#[from] CoreError),
    /// The document is not a valid MIF document.
    #[error("'{path}' is not a valid MIF document: {reason}")]
    Invalid {
        /// Bundle-relative path of the document.
        path: String,
        /// What the validator reported.
        reason: String,
    },
    /// The document holds personal data and `pii.block` is on.
    #[error("'{path}' is left out because it holds personal data ({count} findings)")]
    PersonalData {
        /// Bundle-relative path of the document.
        path: String,
        /// The number of findings.
        count: usize,
    },
    /// No scope rule covers the document and there is no default.
    #[error("'{path}' is left out because no scope rule matches it and there is no default scope")]
    NoScope {
        /// Bundle-relative path of the document.
        path: String,
    },
    /// The scope rules give the document another scope for each spelling of its namespace.
    #[error(
        "'{path}' is left out because the scope rules contradict each other for its namespace \
         '{namespace}', which means the same with and without the underscore in front; put the \
         rule that is to win first, with the namespace as the document has it"
    )]
    ScopesDiffer {
        /// Bundle-relative path of the document.
        path: String,
        /// Its namespace.
        namespace: String,
    },
    /// The scope rules cannot be used.
    #[error("cannot use the scope rules in '{name}': {reason}")]
    Scopes {
        /// The file.
        name: String,
        /// What is wrong with it.
        reason: String,
    },
    /// The bundle's `.mif/config.yaml` cannot be used.
    #[error("cannot use the relationship types in '.mif/config.yaml': {reason}")]
    BundleConfig {
        /// What is wrong with it.
        reason: String,
    },
    /// Another document has the same identifier.
    #[error("'{path}' has the identifier {id} of '{other}'; give one of them a new identifier")]
    DuplicateId {
        /// Bundle-relative path of the document.
        path: String,
        /// The identifier.
        id: String,
        /// The document that keeps it.
        other: String,
    },
    /// A file or folder could not be read.
    #[error("cannot read '{path}': {source}")]
    Io {
        /// The file or folder.
        path: String,
        /// The cause.
        source: std::io::Error,
    },
    /// A link is not followed: it may lead out of the bundle.
    #[error("'{path}' is a symbolic link, which is not followed")]
    Link {
        /// Bundle-relative path of the link.
        path: String,
    },
    /// There is nothing to index. An index that has documents keeps them: the
    /// folder is more likely the wrong one than emptied.
    #[error("'{root}' has no Markdown documents, so the index is left as it is")]
    NoDocuments {
        /// The folder.
        root: String,
    },
    /// A document that was handed over is at the path of another that the index
    /// keeps.
    #[error("'{path}' is the path of {other} in the index, and {id} cannot have it too")]
    PathTaken {
        /// The path.
        path: String,
        /// The document that is handed over.
        id: String,
        /// The document that has the path.
        other: String,
    },
    /// Documents that were handed over cannot be indexed, so none was.
    #[error("{count} documents cannot be indexed, so nothing was; the first: {reason}")]
    NotLoaded {
        /// How many.
        count: usize,
        /// Why the first cannot.
        reason: String,
    },
    /// No merge has this identifier.
    #[error("there is no merge '{id}'; the command `entities merges` lists them")]
    NoMerge {
        /// The identifier.
        id: String,
    },
    /// The index cannot be read or written.
    #[error(transparent)]
    Store(#[from] StoreError),
    /// The embedding model failed.
    #[error(transparent)]
    Model(#[from] ModelError),
    /// The ontology definitions cannot be used.
    #[error(transparent)]
    Ontology(#[from] OntologyError),
}

impl ToProblem for IngestError {
    fn to_problem(&self) -> ProblemDetails {
        let (slug, title) = match self {
            Self::Unreadable(error) => return error.to_problem(),
            Self::Ontology(error) => return error.to_problem(),
            Self::Store(error) => return error.to_problem(),
            Self::Model(error) => return error.to_problem(),
            Self::BundleConfig { .. } => (
                "mif-retrieval-ingest-invalid-bundle-config",
                "Invalid bundle configuration",
            ),
            Self::DuplicateId { .. } => {
                ("mif-retrieval-ingest-duplicate-id", "Identifier used twice")
            },
            Self::Io { .. } => (
                "mif-retrieval-ingest-unreadable",
                "File or folder cannot be read",
            ),
            Self::NoMerge { .. } => ("mif-retrieval-ingest-no-merge", "No such merge"),
            Self::Link { .. } => (
                "mif-retrieval-ingest-symbolic-link",
                "Symbolic link not followed",
            ),
            Self::NoDocuments { .. } => ("mif-retrieval-ingest-no-documents", "Nothing to index"),
            Self::NotLoaded { .. } => (
                "mif-retrieval-ingest-not-loaded",
                "Documents cannot be indexed",
            ),
            Self::PathTaken { .. } => (
                "mif-retrieval-ingest-path-taken",
                "Path of another document",
            ),
            Self::NoScope { .. } => ("no-scope", "No scope rule matches"),
            Self::Scopes { .. } | Self::ScopesDiffer { .. } => {
                ("invalid-scopes", "Invalid scope rules")
            },
            Self::Invalid { .. } => ("mif-retrieval-ingest-invalid-mif", "Invalid MIF document"),
            Self::PersonalData { .. } => ("personal-data", "Document holds personal data"),
        };
        ProblemMeta {
            slug,
            version: "v1",
            title,
            status: 422,
            exit_code: 2,
        }
        .into_details(env!("CARGO_PKG_NAME"), self.to_string())
    }
}
