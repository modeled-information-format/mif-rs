//! Core types of `mif-retrieval`.
//!
//! This crate holds the data types every other crate of the workspace shares:
//! document identifiers ([`DocId`]), scopes and principals ([`Scope`],
//! [`Principal`]), instants ([`Instant`], naive inputs read as UTC), edges
//! ([`Edge`], [`EdgeOrigin`]), the UTF-16 code-unit string comparator
//! ([`cmp_utf16`]), problem types ([`CoreError`]), relationship-type
//! normalization ([`relationship_token`] of `mif-core`), validity windows ([`Window`]), target resolution ([`resolve_target`], a port of
//! the Obsidian plugin's `resolveTarget`), and a minimal edge reader over MIF
//! frontmatter ([`read_edges`]), and the events of the log ([`Event`]).
//!
//! Parsing and projection of MIF documents come from `mif-frontmatter`; this
//! crate reimplements none of it (Requirement 20.2).

mod entity;
mod error;
mod event;
mod ids;
mod instant;
mod meta;
mod reader;
mod space;
mod target;
mod utf16;
mod validity;

pub use entity::{
    Alias, AliasKind, Citation, Entity, Evidence, Mention, Merge, MergeStatus, Names, TypeText,
};
pub use error::CoreError;
pub use event::{
    Event, EventId, Level, Lifecycle, Outcome, ProblemType, Stage, StageResult, StageTimes,
    milliseconds,
};
pub use ids::{DocId, Principal, Scope};
pub use instant::{IndexAge, Instant};
pub use meta::{DocMeta, Freshness, IndexMeta, Passage, Section, trust_factor};
pub use mif_core::relationship_token;
pub use reader::{
    AuthoredEdge, Edge, EdgeOrigin, ReadDocument, read_document, read_edges, resolve_edges,
    without_repeats,
};
pub use target::{Target, decode_uri, normalize_bundle_path, resolve_target};
pub use utf16::cmp_utf16;
pub use validity::{Window, lapse, parse_duration};
