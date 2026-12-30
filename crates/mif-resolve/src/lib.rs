//! Resolves the identifiers of the MIF (Modeled Information Format) ecosystem.
//!
//! [`Identifier::parse`] reads an identifier, a [`Source`] says what it holds
//! under one, and a [`Resolver`] asks its sources in order and answers with a
//! [`Resolution`]: the outcome, what replaced the record, and the trail of
//! where it looked. A [`Vocabulary`] checks the answer against an ontology.
//!
//! [`BundleRecords`] are the sources of a bundle: its own files, and those of
//! the bundles that it links to (MIF 1.6.0, section 5.3.1).
//!
//! A [`Resolver`] reads identifiers only, and [`Kind::NotAUrn`] says that a text
//! is none. [`follow_path`] follows a path in a relationship, and
//! [`BundleRecords::resolve_link`] either of the two. [`RecordSetCheck`] checks a
//! set of documents, with their relationships, against the ontologies that they
//! name.

mod entity;
mod files;
mod identifier;
mod ontologies;
mod paths;
mod places;
mod record_set;
mod report;
mod resolver;
mod vocabulary;

pub use entity::EntityRecord;
pub use files::{BundleRecords, FolderSource, OWN_BUNDLE};
pub use identifier::{Identifier, Note, Parsed, Reason, Reserved};
pub use mif_ontology::type_token;
pub use ontologies::{Ontologies, named_ontology, ontology_of, stated_entity_type};
pub use paths::{Allowed, PathTarget, folder_of, follow_path, is_path, roots_around};
pub use record_set::{CheckFinding, CheckReport, ReadRecord, RecordSetCheck, refuse_errors};
pub use resolver::{
    Kind, Located, Outcome, Record, Resolution, Resolver, Role, Source, SourceError, Step, Told,
};
pub use vocabulary::{Finding, Vocabulary};
