//! How much a relationship of each type counts (design, "Edge-type registry").

use std::collections::BTreeMap;

use mif_retrieval_core::{Edge, EdgeOrigin};

/// How much a relationship of a type counts for which nothing is declared (MIF
/// specification, section 8.2).
const DEFAULT: f64 = 1.0;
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
    /// The default weights, with those that a bundle and its ontologies declare in
    /// their place.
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
                declared.get(name).copied().unwrap_or(DEFAULT)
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
}
