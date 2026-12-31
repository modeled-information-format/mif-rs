//! Reading, sanitizing, personal-data scan, scope assignment, extraction, contextual headers, and entity linking for mif-retrieval.
//!
//! [`Reader::read`] turns one Markdown file into a validated, sanitized
//! document, and [`Extractor::extract`] takes from it the metadata the index
//! keeps. [`sections`] and [`split`] divide its text. [`Indexer`] does this for
//! a whole bundle, or for the documents of a release, and brings an index up to
//! date with them.

mod edge_types;
mod error;
mod extract;
mod indexer;
mod merges;
mod names;
mod ontologies;
mod passages;
mod paths;
mod personal;
mod read;
mod records;
mod report;
mod sanitize;
mod scopes;

pub use edge_types::{EdgeTypes, IndexedTypes, UsedTypes};
pub use error::IngestError;
pub use extract::{Extractor, content_hash, source_commit};
pub use indexer::{Batch, Build, Change, Dangling, Document, Indexer};
pub use merges::{Decision, Similar, called, decide};
pub use ontologies::Ontologies;
pub use passages::{Context, HEADER_MAX_TOKENS, related, sections, split};
pub use paths::usual_form;
pub use personal::{Finding, FindingKind, scan_personal_data};
pub use read::{PersonalDataCheck, Reader, Reading};
pub use report::{BuildReport, Cleaned, Flagged, Notice, NoticeKind, Skipped};
pub use sanitize::{sanitize, strip_invisible};
pub use scopes::{DEFAULT_SCOPES, ScopeRules};
