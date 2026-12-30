//! The arguments of the tools. The comments on the fields are what a client
//! reads, and an argument that is not a field is refused (Requirement 12.4).

use mif_retrieval_core::{DocId, Instant};
use mif_retrieval_graph::{ChangeKind, Combine, Direction, Follow, GapKind, Page};
use schemars::JsonSchema;
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::{Map, Value};

use crate::ToolError;

/// Reads the arguments of a tool.
pub fn read<T: DeserializeOwned>(arguments: Map<String, Value>) -> Result<T, ToolError> {
    serde_json::from_value(Value::Object(arguments)).map_err(|e| ToolError::Argument(e.to_string()))
}

/// Fails unless `value` is from `least` to `most`.
pub fn within(name: &str, value: usize, least: usize, most: usize) -> Result<usize, ToolError> {
    if (least..=most).contains(&value) {
        return Ok(value);
    }
    let reason = format!("`{name}` must be from {least} to {most}");
    Err(ToolError::Argument(reason))
}

/// One value or several.
#[derive(Debug, Clone, Default, Deserialize, JsonSchema)]
#[serde(untagged)]
pub enum OneOrMore {
    /// One.
    One(String),
    /// Several.
    More(Vec<String>),
    /// None.
    #[default]
    #[serde(skip)]
    None,
}

impl OneOrMore {
    /// The values.
    pub fn list(self) -> Vec<String> {
        match self {
            Self::One(value) => vec![value],
            Self::More(values) => values,
            Self::None => Vec::new(),
        }
    }
}

/// How to search.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum Mode {
    /// The server chooses.
    #[default]
    Auto,
    /// By words and by meaning together.
    Hybrid,
    /// By meaning alone.
    Semantic,
    /// By words, by meaning, and by how documents are related, together.
    Graph,
}

/// Which relationships of a document to follow.
#[derive(Debug, Clone, Copy, Default, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum Ways {
    /// Those it declares, and those declared to it.
    #[default]
    Both,
    /// Those it declares.
    Outgoing,
    /// Those that others declare to it.
    Incoming,
}

impl Ways {
    /// The one direction, if it is one.
    pub const fn one(self) -> Option<Direction> {
        match self {
            Self::Both => None,
            Self::Outgoing => Some(Direction::Outgoing),
            Self::Incoming => Some(Direction::Incoming),
        }
    }
}

/// What to follow, in the graph's terms.
pub const fn follow(types: Vec<String>, direction: Ways, include_expired: bool) -> Follow {
    Follow {
        types,
        direction: direction.one(),
        include_expired,
    }
}

/// The page that starts at `offset`; a `limit` of none is `usual`.
pub fn page(limit: Option<usize>, usual: usize, offset: usize) -> Page {
    Page {
        limit: limit.unwrap_or(usual),
        offset,
    }
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Search {
    /// What to look for, as a question or as exact terms; at most 1,000
    /// characters. Give this or `similar_to`.
    pub query: Option<String>,
    /// A document, by identifier, path, or title: find those nearest to it in
    /// meaning.
    pub similar_to: Option<String>,
    /// Leave out results whose cosine similarity is below this, from -1 to 1.
    /// Needs `similar_to` or the mode "semantic".
    pub min_cosine: Option<f64>,
    /// Only these namespaces and those below them.
    #[serde(default)]
    pub namespace: OneOrMore,
    /// Only documents of these entity types.
    #[serde(default)]
    pub entity_type: OneOrMore,
    /// Only documents of these concept types: semantic, episodic, or
    /// procedural.
    #[serde(default)]
    pub concept_type: OneOrMore,
    /// How to search.
    #[serde(default)]
    pub mode: Mode,
    /// List documents that do not hold at that time too, each as a result of
    /// its own.
    #[serde(default)]
    pub include_expired: bool,
    /// The most results, up to 50 [default: 10].
    pub limit: Option<usize>,
    /// How many results to skip, for the next page.
    #[serde(default)]
    pub offset: usize,
    /// Answer for this ISO 8601 date or time [default: the first date in the
    /// query, or else now].
    #[schemars(with = "Option<String>")]
    pub as_of: Option<Instant>,
}

/// What else to return of a document.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum Part {
    /// What it cites.
    Citations,
    /// Where it comes from and how far to trust it.
    Provenance,
    /// The entities it names.
    Entities,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GetConcept {
    /// The document, by identifier, path, or title.
    pub concept: String,
    /// Return only the section with this heading, and those below it.
    pub section: Option<String>,
    /// What else to return of a document. Not for the record of an entity.
    #[serde(default)]
    pub include: Vec<Part>,
    /// The most characters of a page, from 200 to 50,000 [default: 20,000].
    pub max_chars: Option<usize>,
    /// Where the page starts: the `next_offset` of the page before it.
    #[serde(default)]
    pub offset: usize,
    /// The revision of the page before it, so that a document that changed in
    /// between is not read as one.
    pub revision: Option<String>,
    /// Judge how fresh it is at this ISO 8601 date or time [default: now].
    #[schemars(with = "Option<String>")]
    pub as_of: Option<Instant>,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ReadConcepts {
    /// The documents, up to 20, by identifier, path, or title, in the order to
    /// read them.
    pub concepts: Vec<String>,
    /// A document, by identifier, path, or title: say how each is related to
    /// it.
    pub about: Option<String>,
    /// The most characters of a page, from 200 to 50,000 [default: 20,000].
    pub max_chars: Option<usize>,
    /// Where the page starts: the `next_offset` of the page before it.
    #[serde(default)]
    pub offset: usize,
    /// The revision of the page before it, so that documents that changed in
    /// between are not read as one.
    pub revision: Option<String>,
    /// Judge how fresh they are, and how they are related, at this ISO 8601
    /// date or time [default: now].
    #[schemars(with = "Option<String>")]
    pub as_of: Option<Instant>,
}

/// What to do with the relationships of several documents.
#[derive(Debug, Clone, Copy, Default, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum Combined {
    /// List those of each.
    #[default]
    Each,
    /// The documents related to all of them.
    Intersect,
    /// The documents related to any of them.
    Union,
    /// The documents related to the first and to none of the others.
    Subtract,
}

impl From<Combined> for Combine {
    fn from(combined: Combined) -> Self {
        match combined {
            Combined::Each => Self::Each,
            Combined::Intersect => Self::Intersect,
            Combined::Union => Self::Union,
            Combined::Subtract => Self::Subtract,
        }
    }
}

/// One hop: the relationship type to follow, and its direction.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Hop {
    /// The relationship type.
    #[serde(rename = "type")]
    pub edge_type: String,
    /// The direction: "outgoing" or "incoming" [default: "outgoing"].
    #[serde(default)]
    pub direction: OneWay,
}

/// One direction.
#[derive(Debug, Clone, Copy, Default, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum OneWay {
    /// To what the document declares a relationship to.
    #[default]
    Outgoing,
    /// To what declares a relationship to the document.
    Incoming,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListRelationships {
    /// One document or up to 10, by identifier, path, or title.
    pub concept: OneOrMore,
    /// What to do with the relationships of several documents. All but "each"
    /// give each document once, with one of its relationships.
    #[serde(default)]
    pub combine: Combined,
    /// How many hops to follow, from 1 to 3 [default: 1].
    pub depth: Option<usize>,
    /// Which relationships to follow.
    #[serde(default)]
    pub direction: Ways,
    /// Only these relationship types.
    #[serde(default)]
    pub types: Vec<String>,
    /// One relationship type and direction per hop, up to 4, in place of
    /// depth, types, and direction.
    #[serde(default)]
    pub path: Vec<Hop>,
    /// A second document, by identifier, path, or title: return the shortest
    /// chain to it, of up to 6 hops.
    pub path_to: Option<String>,
    /// Add the number of relationships that each related document has of each
    /// type.
    #[serde(default)]
    pub neighbor_counts: bool,
    /// Return only numbers of relationships, by type and direction.
    #[serde(default)]
    pub counts_only: bool,
    /// Follow relationships to documents that do not hold at that time too.
    #[serde(default)]
    pub include_expired: bool,
    /// The most relationships, up to 100 [default: 50].
    pub limit: Option<usize>,
    /// How many relationships to skip, for the next page.
    #[serde(default)]
    pub offset: usize,
    /// Answer for this ISO 8601 date or time [default: now].
    #[schemars(with = "Option<String>")]
    pub as_of: Option<Instant>,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ExpandNeighborhood {
    /// The document's identifier.
    #[schemars(with = "String")]
    pub id: DocId,
    /// How many hops out, 1 or 2 [default: 1].
    pub depth: Option<usize>,
    /// Only these relationship types.
    #[serde(default)]
    pub types: Vec<String>,
    /// Which relationships to follow.
    #[serde(default)]
    pub direction: Ways,
    /// Include documents that do not hold at that time.
    #[serde(default)]
    pub include_expired: bool,
    /// Add each document's summary, or else its first passage.
    #[serde(default)]
    pub include_text: bool,
    /// The most documents besides the first, up to 60 [default: 25].
    pub limit: Option<usize>,
    /// How many documents to skip, for the next page.
    #[serde(default)]
    pub offset: usize,
    /// Answer for this ISO 8601 date or time [default: now].
    #[schemars(with = "Option<String>")]
    pub as_of: Option<Instant>,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FindPath {
    /// The document to start from, by identifier, path, or title.
    pub from: String,
    /// The document to reach, by identifier, path, or title.
    pub to: String,
    /// With each document, the line that links it to the next, where one
    /// does.
    #[serde(default)]
    pub include_text: bool,
    /// With `include_text`, the most lines that are about both documents, up
    /// to 100 [default: 10].
    pub lines_limit: Option<usize>,
    /// How many of those lines to skip, for their next page.
    #[serde(default)]
    pub lines_offset: usize,
    /// The most hops, from 1 to 6 [default: 4].
    pub max_hops: Option<usize>,
    /// Only these relationship types.
    #[serde(default)]
    pub types: Vec<String>,
    /// Which relationships to follow, from each document to the next.
    #[serde(default)]
    pub direction: Ways,
    /// Pass through documents that do not hold at that time too.
    #[serde(default)]
    pub include_expired: bool,
    /// The most paths, up to 5 [default: 3].
    pub limit: Option<usize>,
    /// Answer for this ISO 8601 date or time [default: now].
    #[schemars(with = "Option<String>")]
    pub as_of: Option<Instant>,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListDependents {
    /// The document that changed, by identifier, path, or title.
    pub concept: String,
    /// Its lines before the change, up to 50.
    pub old_lines: Vec<String>,
    /// Include lines in documents that are expired or superseded.
    #[serde(default)]
    pub include_expired: bool,
    /// The most lines, up to 100 [default: 25].
    pub limit: Option<usize>,
    /// How many lines to skip, for the next page.
    #[serde(default)]
    pub offset: usize,
    /// Answer for this ISO 8601 date or time [default: now].
    #[schemars(with = "Option<String>")]
    pub as_of: Option<Instant>,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TraceImpact {
    /// The document, by identifier, path, or title.
    pub concept: String,
    /// Include lines in documents that are expired or superseded, and
    /// relationships that do not hold at that time or lead to such documents.
    #[serde(default)]
    pub include_expired: bool,
    /// How many hops of relationships to follow, from 1 to 3 [default: 1].
    pub relationships_depth: Option<usize>,
    /// The most relationships, up to 100 [default: 50].
    pub relationships_limit: Option<usize>,
    /// How many relationships to skip, for their next page.
    #[serde(default)]
    pub relationships_offset: usize,
    /// The most lines, up to 100 [default: 25].
    pub limit: Option<usize>,
    /// How many lines to skip, for the next page.
    #[serde(default)]
    pub offset: usize,
    /// Answer for this ISO 8601 date or time [default: now].
    #[schemars(with = "Option<String>")]
    pub as_of: Option<Instant>,
}

/// A kind of change.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum Happened {
    /// A document was replaced by another.
    Superseded,
    /// A document stopped holding.
    Ended,
    /// A document was created.
    Created,
    /// A document that was there before was changed.
    Modified,
}

impl From<Happened> for ChangeKind {
    fn from(happened: Happened) -> Self {
        match happened {
            Happened::Superseded => Self::Superseded,
            Happened::Ended => Self::Ended,
            Happened::Created => Self::Created,
            Happened::Modified => Self::Modified,
        }
    }
}

/// A kind of gap.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum Lack {
    /// A relationship that only one of two documents declares.
    OneSided,
    /// A relationship to a document that is not there.
    BrokenTarget,
    /// A relationship that is usual for the document's entity type.
    MissingUsual,
}

impl From<Lack> for GapKind {
    fn from(lack: Lack) -> Self {
        match lack {
            Lack::OneSided => Self::OneSided,
            Lack::BrokenTarget => Self::BrokenTarget,
            Lack::MissingUsual => Self::MissingUsual,
        }
    }
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FindGaps {
    /// The kinds of gap to find [default: all].
    #[serde(default)]
    pub kinds: Vec<Lack>,
    /// Only gaps at documents of this entity type, or of one of several.
    #[serde(default)]
    pub entity_type: OneOrMore,
    /// Only gaps of these relationship types.
    #[serde(default)]
    pub types: Vec<String>,
    /// Read documents that are expired or superseded too.
    #[serde(default)]
    pub include_expired: bool,
    /// The most gaps, up to 100 [default: 25].
    pub limit: Option<usize>,
    /// How many gaps to skip, for the next page.
    #[serde(default)]
    pub offset: usize,
    /// Answer for this ISO 8601 date or time [default: now].
    #[schemars(with = "Option<String>")]
    pub as_of: Option<Instant>,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CheckClaims {
    /// The draft answer, at most 20,000 characters.
    pub answer: String,
    /// The identifiers of the documents it cites, up to 50.
    pub cited: Vec<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListChanges {
    /// The start of the period, an ISO 8601 date or time.
    #[schemars(with = "String")]
    pub since: Instant,
    /// The end of the period, an ISO 8601 date or time [default: now].
    #[schemars(with = "Option<String>")]
    pub until: Option<Instant>,
    /// Only these kinds of change [default: all].
    #[serde(default)]
    pub kinds: Vec<Happened>,
    /// Only changes of documents in these namespaces and those below them.
    #[serde(default)]
    pub namespace: OneOrMore,
    /// Only changes of documents of these entity types.
    #[serde(default)]
    pub entity_type: OneOrMore,
    /// Only changes of documents of these concept types: semantic, episodic,
    /// or procedural.
    #[serde(default)]
    pub concept_type: OneOrMore,
    /// The most changes, up to 200 [default: 50].
    pub limit: Option<usize>,
    /// How many changes to skip, for the next page.
    #[serde(default)]
    pub offset: usize,
}
