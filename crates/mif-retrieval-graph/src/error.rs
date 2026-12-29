//! Problem types of the graph.

use mif_problem::{ProblemDetails, ProblemMeta, ToProblem};
use mif_retrieval_core::DocId;
use mif_retrieval_store::StoreError;

/// An error from a graph query.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum GraphError {
    /// The index failed.
    #[error(transparent)]
    Store(#[from] StoreError),
    /// No document that the principal may see has the identifier.
    #[error("no document has the identifier {0}")]
    NoDocument(DocId),
    /// The parts of a query do not go together.
    #[error("{0}")]
    Query(&'static str),
}

impl ToProblem for GraphError {
    fn to_problem(&self) -> ProblemDetails {
        let (slug, title, status) = match self {
            Self::Store(error) => return error.to_problem(),
            Self::NoDocument(_) => ("mif-retrieval-graph-no-document", "No such document", 404),
            Self::Query(_) => ("graph-query", "Query is contradictory", 400),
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
