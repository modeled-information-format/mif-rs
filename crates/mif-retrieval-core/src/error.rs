//! Problem types of the core crate, mapped to RFC 9457 documents through
//! `mif-problem`.

use mif_problem::{ProblemDetails, ProblemMeta, ToProblem};

/// An error from the core types: a malformed identifier, scope, instant, or
/// document.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum CoreError {
    /// A document identifier is not `urn:mif:<uuid>` or a bare UUID.
    #[error("invalid document identifier '{0}': expected urn:mif:<uuid>")]
    InvalidDocId(String),
    /// A scope is not written `tenant/acl` with two non-empty parts.
    #[error("invalid scope '{0}': expected tenant/acl")]
    InvalidScope(String),
    /// An instant is not an ISO 8601 date or date-time.
    #[error("invalid instant '{0}': expected an ISO 8601 date or date-time")]
    InvalidInstant(String),
    /// A document could not be parsed or projected.
    #[error("cannot read document '{path}': {reason}")]
    InvalidDocument {
        /// Bundle-relative path of the document.
        path: String,
        /// What went wrong.
        reason: String,
    },
}

impl CoreError {
    const fn meta(&self) -> ProblemMeta {
        let (slug, title) = match self {
            Self::InvalidDocId(_) => (
                "mif-retrieval-core-invalid-doc-id",
                "Invalid document identifier",
            ),
            Self::InvalidScope(_) => ("invalid-scope", "Invalid scope"),
            Self::InvalidInstant(_) => ("mif-retrieval-core-invalid-instant", "Invalid instant"),
            Self::InvalidDocument { .. } => {
                ("mif-retrieval-core-invalid-document", "Invalid document")
            },
        };
        ProblemMeta {
            slug,
            version: "v1",
            title,
            status: 400,
            exit_code: 2,
        }
    }
}

impl ToProblem for CoreError {
    fn to_problem(&self) -> ProblemDetails {
        self.meta()
            .into_details(env!("CARGO_PKG_NAME"), self.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_to_a_problem_document() {
        let p = CoreError::InvalidScope("x".into()).to_problem();
        assert_eq!(p.status, 400);
        assert!(p.problem_type.ends_with("/invalid-scope/v1"));
        assert_eq!(p.instance, "urn:mif-retrieval-core:invalid-scope");
        assert_eq!(p.exit_code, Some(2));
    }
}
