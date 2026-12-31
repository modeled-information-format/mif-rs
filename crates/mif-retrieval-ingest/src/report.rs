//! What a build tells its operator about the documents it read.

use mif_problem::{ProblemDetails, ToProblem};
use serde::Serialize;

use crate::{Finding, IngestError};

/// The report of one build. It never holds the personal data
/// found, though a problem may quote another value that is not valid.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct BuildReport {
    /// Documents that were not indexed as they are, and why.
    pub skipped: Vec<Skipped>,
    /// Documents that hidden text was removed from.
    pub cleaned: Vec<Cleaned>,
    /// Documents that hold personal data, indexed or not.
    pub personal_data: Vec<Flagged>,
    /// What else there is to know about documents that were read.
    pub notices: Vec<Notice>,
}

impl BuildReport {
    /// Adds that the document at `path` is not indexed as it is, and why.
    pub fn skip(&mut self, path: &str, error: &IngestError) {
        self.skipped.push(Skipped {
            path: path.to_string(),
            problem: error.to_problem(),
        });
    }
}

/// A document that was not indexed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Skipped {
    /// Bundle-relative path.
    pub path: String,
    /// The problem.
    pub problem: ProblemDetails,
}

/// A document that hidden text was removed from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Cleaned {
    /// Bundle-relative path.
    pub path: String,
    /// The number of bytes removed.
    pub removed_bytes: usize,
}

/// A document that holds personal data.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Flagged {
    /// Bundle-relative path.
    pub path: String,
    /// Where, and of what kind.
    pub findings: Vec<Finding>,
}

/// Something to know about a document that did not keep it out of the index.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Notice {
    /// Bundle-relative path.
    pub path: String,
    /// What it is.
    #[serde(flatten)]
    pub kind: NoticeKind,
}

/// The kinds of [`Notice`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "notice", rename_all = "kebab-case")]
pub enum NoticeKind {
    /// A date or duration could not be read, so the index goes without it.
    UnusableValue {
        /// The field, such as `temporal.validUntil`.
        field: String,
    },
    /// The document declares another version of its ontology than the one
    /// that was loaded.
    OntologyVersion {
        /// The ontology.
        id: String,
        /// The version the document declares.
        declared: String,
        /// The version that was loaded.
        loaded: String,
    },
    /// No scope rule is for the namespace as the document has it. One for the other
    /// spelling of its base type gives the scope, and not the default.
    ScopeOfOtherSpelling {
        /// The namespace, as the document has it.
        namespace: String,
        /// The scope that the document gets.
        scope: String,
    },
    /// The definition of the document's ontology was not found.
    OntologyNotLoaded {
        /// The ontology.
        id: String,
    },
    /// The document's ontology, with all that it extends, does not define the
    /// entity type.
    UnknownType {
        /// The ontology.
        ontology: String,
        /// The entity type.
        entity_type: String,
    },
    /// Nothing declares the type of a relationship of the document: not its
    /// ontology with all that it extends, not the bundle, and not MIF itself.
    UndeclaredRelationship {
        /// The type of the relationship.
        relationship: String,
    },
    /// The ontologies of the bundle cannot be checked against, so that no
    /// unknown type is reported.
    OntologiesNotChecked {
        /// Why.
        reason: String,
    },
}
