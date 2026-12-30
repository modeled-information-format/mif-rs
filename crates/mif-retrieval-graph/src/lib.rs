//! The graph of typed relationships of mif-retrieval, and the questions it
//! answers exactly: a neighborhood, the shortest paths between two documents,
//! the relationships of a document, the lines that rest on one that changed,
//! what changed over a period, and whether documents state what an answer does.
//!
//! A [`Graph`] is loaded per query, for one principal and one instant. Its
//! primitives are ports of the Obsidian plugin's, at the commit in
//! `eval/plugin.lock`; `docs/retrieval/reference/plugin-parity.md` lists what differs.
//!
//! A [`RankGraph`] ranks documents by how near they are to where a question
//! starts, by personalized PageRank.

mod changes;
mod checks;
mod citations;
mod claims;
mod dependents;
mod entities;
mod error;
mod facts;
mod fold;
mod gaps;
mod graph;
mod impact;
mod neighborhood;
mod paths;
mod pattern;
mod phrase;
mod rank;
mod relationships;
mod standing;
mod stated;
mod walk;
mod weights;
mod worded;

pub use changes::{Change, ChangeKind, Changes, EndReason};
pub use checks::{
    ClaimProblem, ClaimProblemKind, ClaimReport, Frontmatter, Outside, UnverifiableLine,
};
pub use citations::citation_mismatches;
pub use claims::{Figures, ProseLine, content_stems, figures, prose_lines, removed_lines};
pub use dependents::{Dependent, Dependents, Stated, Texts, Via};
pub use entities::{DeclaredTo, Declares, EntityRecorded};
pub use error::GraphError;
pub use facts::{Between, Declared};
pub use fold::{FoldOptions, FoldRow, Folded, MAX_SUPERSEDED_NOTES};
pub use gaps::{Gap, GapKind, GapQuery, Gaps, Inverse, MAX_GAPS, Usual};
pub use graph::{Direction, Follow, Graph, Page};
pub use impact::{Impact, ImpactKind, MAX_IMPACT, Said, Together};
pub use neighborhood::{
    MAX_NEIGHBORHOOD_DEPTH, MAX_NEIGHBORHOOD_EDGES, MAX_NEIGHBORHOOD_NODES, Neighborhood, Omitted,
    Reached, TypedEdge,
};
pub use paths::{MAX_HOPS, MAX_PATHS, Paths, Step, Way};
pub use phrase::StatedRelationship;
pub use rank::{RankGraph, RankOptions, Seeds, Tie, Walked, versions};
pub use relationships::{
    Combine, Counts, MAX_DEPTH, MAX_PATH_STEPS, MAX_RELATIONSHIPS, PathStep, Related,
    RelationshipQuery, Relationships, Summary,
};
pub use standing::Standing;
pub use stated::{CheckedSentence, Evidence, check_answer};
pub use weights::TypeWeights;
