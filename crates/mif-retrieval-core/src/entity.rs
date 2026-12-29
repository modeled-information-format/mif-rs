//! Entities: what documents name, what it is called, and which two may be one.

use serde::{Deserialize, Serialize};

use crate::Instant;

/// What one document says of an entity.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Entity {
    /// The entity's identifier.
    pub urn: String,
    /// Its type.
    pub entity_type: Option<String>,
    /// Its name.
    pub name: String,
    /// Whether the document defines it, rather than only naming it.
    pub defined: bool,
    /// What its vector is made from.
    pub text: String,
}

/// What kind of name an [`Alias`] is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum AliasKind {
    /// The name of an entity.
    Name,
    /// The title of a document.
    Title,
    /// Another name of a document or an entity.
    Alias,
    /// An example of an entity.
    Exemplar,
    /// The name of an entity type.
    TypeName,
    /// Another name of an entity type.
    TypeAlias,
    /// An example of an entity type.
    TypeExemplar,
}

impl AliasKind {
    /// Every kind.
    pub const ALL: [Self; 7] = [
        Self::Name,
        Self::Title,
        Self::Alias,
        Self::Exemplar,
        Self::TypeName,
        Self::TypeAlias,
        Self::TypeExemplar,
    ];

    /// The kind as its stored kebab-case token.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Name => "name",
            Self::Title => "title",
            Self::Alias => "alias",
            Self::Exemplar => "exemplar",
            Self::TypeName => "type-name",
            Self::TypeAlias => "type-alias",
            Self::TypeExemplar => "type-exemplar",
        }
    }
}

/// A name that an entity, a document, or an entity type goes by.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Alias {
    /// The name.
    pub alias: String,
    /// An entity's URN, a document's identifier, or a type's name.
    pub target: String,
    /// What kind of name it is.
    pub kind: AliasKind,
}

/// That a document names an entity in its `entities[]`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Mention {
    /// The entity's URN.
    pub entity: String,
    /// The part it plays.
    pub role: Option<String>,
}

/// A source that a document cites.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Citation {
    /// Where it is.
    pub url: String,
    /// Its title.
    pub title: Option<String>,
    /// What the document cites it for.
    pub role: Option<String>,
    /// What kind of source it is.
    pub citation_type: Option<String>,
    /// How relevant it is, from 0 to 1.
    pub relevance: Option<f64>,
}

/// All that one document names.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Names {
    /// Entities, by URN.
    pub entities: Vec<Entity>,
    /// Names, in order.
    pub aliases: Vec<Alias>,
    /// Mentions, by URN.
    pub mentions: Vec<Mention>,
    /// Citations, as authored.
    pub citations: Vec<Citation>,
}

/// An entity type of an ontology.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct TypeText {
    /// The ontology that declares it.
    pub ontology_id: String,
    /// The type's name.
    pub name: String,
    /// What its vector is made from.
    pub text: String,
}

/// Why two entities may be one.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Evidence {
    /// They go by the same name.
    Alias(String),
    /// Their texts are alike.
    Similarity {
        /// The cosine of their vectors.
        cosine: f32,
        /// How far the next most similar entity is behind, if there is one.
        margin: Option<f32>,
    },
}

/// What has become of a [`Merge`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum MergeStatus {
    /// Nobody has decided.
    Proposed,
    /// A maintainer accepted it, so the two are one.
    Accepted,
    /// A maintainer took that back, so they are two.
    Reversed,
}

impl MergeStatus {
    /// Every status.
    pub const ALL: [Self; 3] = [Self::Proposed, Self::Accepted, Self::Reversed];

    /// The status as it is stored.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Proposed => "proposed",
            Self::Accepted => "accepted",
            Self::Reversed => "reversed",
        }
    }
}

/// That two entities may be one, and whether a maintainer agrees.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Merge {
    /// Made from the two URNs.
    pub merge_id: String,
    /// The entity that stands for both when the merge is accepted.
    pub kept: String,
    /// The other.
    pub merged: String,
    /// Why.
    pub evidence: Evidence,
    /// The confidence tier of the match.
    pub tier: String,
    /// What has become of it.
    pub status: MergeStatus,
    /// When it was first proposed.
    pub proposed_at: Instant,
    /// When it was accepted.
    pub accepted_at: Option<Instant>,
    /// When that was taken back.
    pub reversed_at: Option<Instant>,
}
