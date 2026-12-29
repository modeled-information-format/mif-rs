//! How much a relationship of each type counts (design, "Edge-type registry").

use std::collections::BTreeMap;

use mif_retrieval_core::{Edge, EdgeOrigin};

/// The core types, with how much each counts.
const CORE: [(&str, f64); 9] = [
    ("supersedes", 1.0),
    ("part-of", 0.9),
    ("implements", 0.9),
    ("derived-from", 0.8),
    ("conflicts-with", 0.7),
    ("uses", 0.7),
    ("created", 0.5),
    ("mentioned-in", 0.4),
    ("relates-to", 0.3),
];
/// How much any other type counts.
const OTHER: f64 = 0.8;
/// How much it counts that a document names an entity.
const ENTITY_REFERENCE: f64 = 0.6;
/// How much a citation of a document counts, and a document that another was
/// made from.
const SOURCE: f64 = 0.5;
/// How much a link in the text counts.
const BODY_LINK: f64 = 0.3;

/// How much an edge of each type counts in a ranking.
#[derive(Debug, Clone, PartialEq)]
pub struct TypeWeights {
    /// None when every edge counts the same.
    declared: Option<BTreeMap<String, f64>>,
}

impl TypeWeights {
    /// The default weights, with those that a bundle declares in their place.
    #[must_use]
    pub const fn new(declared: BTreeMap<String, f64>) -> Self {
        Self {
            declared: Some(declared),
        }
    }

    /// The weights by which every edge counts the same.
    #[must_use]
    pub const fn uniform() -> Self {
        Self { declared: None }
    }

    /// How much `edge` counts for its type.
    #[must_use]
    pub fn of(&self, edge: &Edge) -> f64 {
        let Some(declared) = &self.declared else {
            return 1.0;
        };
        match edge.origin {
            EdgeOrigin::Relationship => {
                let name = edge.edge_type.as_str();
                let core = CORE.iter().find(|(core, _)| *core == name);
                let known = core.map_or(OTHER, |(_, weight)| *weight);
                declared.get(name).copied().unwrap_or(known)
            },
            EdgeOrigin::EntityReference => ENTITY_REFERENCE,
            EdgeOrigin::Citation | EdgeOrigin::Lineage => SOURCE,
            EdgeOrigin::BodyLink => BODY_LINK,
        }
    }

    /// How much it counts that a document names an entity.
    pub(crate) const fn of_mention(&self) -> f64 {
        if self.declared.is_some() {
            ENTITY_REFERENCE
        } else {
            1.0
        }
    }

    /// The core types.
    pub fn core_types() -> impl Iterator<Item = &'static str> {
        CORE.iter().map(|(name, _)| *name)
    }
}
