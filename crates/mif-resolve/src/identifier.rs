//! One parser for every identifier form of the MIF specification (§6.1).

use std::fmt;

use crate::type_token;
use mif_core::{CONCEPT_URN_PREFIX, is_concept_urn};

/// A sub-namespace of `urn:mif:` that the specification reserves and gives no
/// rule to look up.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Reserved {
    /// `urn:mif:agent:`
    Agent,
    /// `urn:mif:activity:`
    Activity,
    /// `urn:mif:conversation:`
    Conversation,
    /// `urn:mif:vector:`
    Vector,
    /// `urn:mif:bundle:`
    Bundle,
}

impl Reserved {
    /// The name of the sub-namespace, as it is written in an identifier.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Agent => "agent",
            Self::Activity => "activity",
            Self::Conversation => "conversation",
            Self::Vector => "vector",
            Self::Bundle => "bundle",
        }
    }

    fn named(name: &str) -> Option<Self> {
        match name {
            "agent" => Some(Self::Agent),
            "activity" => Some(Self::Activity),
            "conversation" => Some(Self::Conversation),
            "vector" => Some(Self::Vector),
            "bundle" => Some(Self::Bundle),
            _ => None,
        }
    }
}

/// What a text identifies.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Identifier {
    /// `urn:mif:<uuid>`; the UUID in lower case.
    Concept(String),
    /// `urn:mif:entity:<type>:<slug>`; both parts as written.
    Entity {
        /// The type part.
        kind: String,
        /// All that follows the type part.
        slug: String,
    },
    /// An identifier of a reserved sub-namespace.
    Reserved(Reserved),
    /// A URN of another namespace, such as `urn:isbn:0451450523`.
    OtherUrn,
    /// No URN: a path, a URI, a bare UUID, or free text.
    NotAUrn,
}

/// Why a text that begins `urn:mif:` is no identifier.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reason {
    /// Neither a UUID nor in a reserved sub-namespace.
    NeitherUuidNorReserved,
    /// An entity identifier without a type or without a slug.
    IncompleteEntity,
    /// A `?` that begins neither `?+` nor `?=` (RFC 8141, section 2).
    StrayQuestionMark,
}

impl fmt::Display for Reason {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::NeitherUuidNorReserved => {
                "it is not a concept identifier (urn:mif:<uuid>), and its sub-namespace is not \
                 one that MIF reserves"
            },
            Self::IncompleteEntity => {
                "an entity identifier has a type and a name: urn:mif:entity:<type>:<name>"
            },
            Self::StrayQuestionMark => "a '?' has no place in a name (RFC 8141, section 2)",
        })
    }
}

/// Something about how an identifier is written that does not change what it
/// identifies.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Note {
    /// `urn:mif:` is not in lower case. RFC 8141 (section 3.1) compares it
    /// without regard to letter case; the MIF schemas accept lower case only.
    PrefixCase,
    /// An r-, q-, or f-component (`?+`, `?=`, `#`) was left out: it is no
    /// part of the name (RFC 8141, section 3.1).
    ComponentIgnored,
}

impl fmt::Display for Note {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::PrefixCase => "'urn:mif:' is not in lower case, which the MIF schemas refuse",
            Self::ComponentIgnored => {
                "what follows the name, from '#', '?+' or '?=', is no part of it and was left out"
            },
        })
    }
}

/// The result of [`Identifier::parse`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Parsed {
    /// The identifier, or why there is none.
    pub identifier: Result<Identifier, Reason>,
    /// What to say about its spelling.
    pub notes: Vec<Note>,
}

impl Identifier {
    /// Reads `text`, a relationship target or another reference. Nothing is
    /// trimmed, and percent-escapes are not decoded (RFC 8141, section 3.1).
    ///
    /// ```
    /// use mif_resolve::{Identifier, Note};
    ///
    /// let parsed = Identifier::parse("URN:MIF:entity:person:ada");
    /// assert!(matches!(parsed.identifier, Ok(Identifier::Entity { .. })));
    /// assert_eq!(parsed.notes, [Note::PrefixCase]);
    /// ```
    #[must_use]
    pub fn parse(text: &str) -> Parsed {
        let plain = |identifier| Parsed {
            identifier: Ok(identifier),
            notes: Vec::new(),
        };
        if !has_prefix(text, "urn:") {
            return plain(Self::NotAUrn);
        }
        if !has_prefix(text, CONCEPT_URN_PREFIX) {
            return plain(Self::OtherUrn);
        }
        let mut notes = Vec::new();
        if !text.starts_with(CONCEPT_URN_PREFIX) {
            notes.push(Note::PrefixCase);
        }
        let name = &text[CONCEPT_URN_PREFIX.len()..];
        let end = ["#", "?+", "?="]
            .iter()
            .filter_map(|mark| name.find(mark))
            .min();
        if end.is_some() {
            notes.push(Note::ComponentIgnored);
        }
        Parsed {
            identifier: Self::of_name(&name[..end.unwrap_or(name.len())]),
            notes,
        }
    }

    /// The identifier that the frontmatter `id` of a concept gives: a bare
    /// UUID, or the whole URN.
    #[must_use]
    pub fn of_frontmatter_id(id: &str) -> Option<Self> {
        let bare = if has_prefix(id, CONCEPT_URN_PREFIX) {
            &id[CONCEPT_URN_PREFIX.len()..]
        } else {
            id
        };
        concept(bare)
    }

    /// The identifier that the `entity.entity_id` of a concept gives, if it is
    /// one of an entity (section 7.6).
    #[must_use]
    pub fn of_entity_id(id: &str) -> Option<Self> {
        let id = Self::parse(id).identifier.ok();
        id.filter(|id| matches!(id, Self::Entity { .. }))
    }

    /// The entity that a concept describes: its `entity.entity_id` is the whole
    /// identifier, or a short form that has a meaning only with its
    /// `entity.entity_type` (section 7.4). Any value is short but one that starts
    /// with `urn:` or has `://` in it, so a name can have a colon.
    ///
    /// ```
    /// use mif_resolve::Identifier;
    ///
    /// let tag = Identifier::parse("urn:mif:entity:ferry:tag:001").identifier.ok();
    /// assert_eq!(Identifier::of_described("tag:001", Some("ferry")), tag);
    /// let whole = "urn:mif:entity:ferry:tag:001";
    /// assert_eq!(Identifier::of_described(whole, None), tag);
    /// assert_eq!(Identifier::of_described("tag:001", None), None);
    /// ```
    #[must_use]
    pub fn of_described(entity_id: &str, entity_type: Option<&str>) -> Option<Self> {
        if has_prefix(entity_id, "urn:") {
            return Self::of_entity_id(entity_id);
        }
        if entity_id.is_empty() || entity_id.contains("://") {
            return None;
        }
        let kind = type_token(entity_type?);
        (!kind.is_empty()).then(|| Self::entity(&kind, entity_id))
    }

    /// The entity identifier of a type and a slug.
    #[must_use]
    pub fn entity(kind: &str, slug: &str) -> Self {
        Self::Entity {
            kind: kind.to_owned(),
            slug: slug.to_owned(),
        }
    }

    /// The canonical text of a concept's or an entity's identifier. `None` for
    /// the others, whose name is not kept.
    #[must_use]
    pub fn urn(&self) -> Option<String> {
        match self {
            Self::Concept(uuid) => Some(format!("{CONCEPT_URN_PREFIX}{uuid}")),
            Self::Entity { kind, slug } => {
                Some(format!("{CONCEPT_URN_PREFIX}entity:{kind}:{slug}"))
            },
            Self::Reserved(_) | Self::OtherUrn | Self::NotAUrn => None,
        }
    }

    fn of_name(name: &str) -> Result<Self, Reason> {
        if name.contains('?') {
            return Err(Reason::StrayQuestionMark);
        }
        if let Some(concept) = concept(name) {
            return Ok(concept);
        }
        // The sub-namespace is part of the name, so its letter case counts.
        let Some((space, rest)) = name.split_once(':') else {
            return Err(Reason::NeitherUuidNorReserved);
        };
        if space == "entity" {
            return match rest.split_once(':') {
                Some((kind, slug)) if !kind.is_empty() && !slug.is_empty() => {
                    Ok(Self::entity(kind, slug))
                },
                _ => Err(Reason::IncompleteEntity),
            };
        }
        Reserved::named(space)
            .map(Self::Reserved)
            .ok_or(Reason::NeitherUuidNorReserved)
    }
}

fn concept(uuid: &str) -> Option<Identifier> {
    is_concept_urn(&format!("{CONCEPT_URN_PREFIX}{uuid}"))
        .then(|| Identifier::Concept(uuid.to_ascii_lowercase()))
}

fn has_prefix(text: &str, prefix: &str) -> bool {
    text.get(..prefix.len())
        .is_some_and(|start| start.eq_ignore_ascii_case(prefix))
}
