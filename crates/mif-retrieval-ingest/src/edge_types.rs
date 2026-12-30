//! What each edge type is called when it is read the other way round (design,
//! "Edge-type registry").

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::Path;

use mif_ontology::OntologyDefinition;
use mif_retrieval_core::{Edge, EdgeOrigin, kebab};
use serde::Deserialize;

use crate::{IngestError, usual_form};

/// Where a bundle declares relationship types.
const CONFIG: &str = ".mif/config.yaml";

/// The types of the specification's section 8.2 that are not symmetric.
const CORE: [(&str, &str); 7] = [
    ("supersedes", "superseded-by"),
    ("part-of", "contains"),
    ("implements", "implemented-by"),
    ("derived-from", "derives"),
    ("uses", "used-by"),
    ("created", "created-by"),
    ("mentioned-in", "mentions"),
];

/// Those that are.
const CORE_SYMMETRIC: [&str; 2] = ["conflicts-with", "relates-to"];

/// The part of `.mif/config.yaml` that is read here. Others use the rest.
#[derive(Debug, Default, Deserialize)]
struct Config {
    #[serde(default)]
    relationship_types: Vec<Declared>,
}

#[derive(Debug, Deserialize)]
struct Declared {
    name: String,
    namespace: Option<String>,
    inverse: Option<String>,
    symmetric: Option<bool>,
    weight: Option<f64>,
}

impl Declared {
    /// The type that documents write for `name`, which is in the namespace of
    /// the declaration (section 8.1.1 of the specification).
    fn token(&self, name: &str) -> String {
        let name = kebab(name);
        match &self.namespace {
            Some(namespace) if !name.contains(':') => format!("{}:{name}", kebab(namespace)),
            _ => name,
        }
    }
}

/// What is known of the edge types of a bundle.
#[derive(Debug, Clone, PartialEq)]
pub struct EdgeTypes {
    /// The inverse of each type that has one; a symmetric type is its own.
    inverses: BTreeMap<String, String>,
    /// The weight of each type for which the bundle declares one.
    weights: BTreeMap<String, f64>,
}

impl Default for EdgeTypes {
    /// The core types alone.
    fn default() -> Self {
        Self::new(Config::default(), &HashMap::new())
    }
}

impl EdgeTypes {
    /// The types that the bundle at `root` declares, in its configuration and
    /// its `ontologies`, and the core ones.
    ///
    /// # Errors
    ///
    /// Fails when the configuration is there and cannot be used, since edges
    /// would be missing without a word.
    pub fn of_bundle(
        root: &Path,
        ontologies: &HashMap<String, OntologyDefinition>,
    ) -> Result<Self, IngestError> {
        let file = root.join(CONFIG);
        let config = match std::fs::read_to_string(&file) {
            Ok(text) => serde_norway::from_str::<Option<Config>>(&text)
                .map_err(|e| IngestError::BundleConfig {
                    reason: e.to_string(),
                })?
                .unwrap_or_default(),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Config::default(),
            Err(source) => {
                return Err(IngestError::Io {
                    path: usual_form(&file).display().to_string(),
                    source,
                });
            },
        };
        let weights = config.relationship_types.iter().filter_map(|d| d.weight);
        if let Some(weight) = weights.into_iter().find(|w| !(0.0..=1.0).contains(w)) {
            return Err(IngestError::BundleConfig {
                reason: format!("a weight is {weight}, and must be from 0 to 1"),
            });
        }
        Ok(Self::new(config, ontologies))
    }

    /// Puts the three sources together. What is said first about a type, in
    /// the order configuration, ontologies, core, is what holds.
    fn new(config: Config, ontologies: &HashMap<String, OntologyDefinition>) -> Self {
        // The inverse of each type, or `None` for one said to have none.
        let mut said: BTreeMap<String, Option<String>> = BTreeMap::new();
        let mut weights = BTreeMap::new();
        let mut declared_before = BTreeSet::new();
        for declared in config.relationship_types {
            let name = declared.token(&declared.name);
            if !declared_before.insert(name.clone()) {
                continue;
            }
            if let Some(weight) = declared.weight {
                weights.insert(name.clone(), weight);
            }
            let inverse = match (declared.symmetric, &declared.inverse) {
                (Some(true), _) => Some(name.clone()),
                (_, Some(inverse)) => Some(declared.token(inverse)),
                (Some(false), None) => None,
                // It says nothing about the other way round.
                (None, None) => continue,
            };
            said.entry(name).or_insert(inverse);
        }
        // Ontologies can only say that a type is symmetric or not.
        let mut symmetric: BTreeMap<String, bool> = BTreeMap::new();
        let stated = ontologies
            .values()
            .flat_map(|definition| &definition.relationships)
            .filter_map(|(name, said)| Some((kebab(name), said.get("symmetric")?.as_bool()?)));
        for (name, is) in stated {
            // Where two disagree it is not, whatever order they come in.
            let both = symmetric.entry(name).or_insert(is);
            *both = *both && is;
        }
        for (name, is) in symmetric {
            let core = CORE.iter().find(|(core, _)| *core == name);
            let inverse = match (is, core) {
                (true, _) => Some(name.clone()),
                (false, Some((_, inverse))) => Some((*inverse).to_string()),
                (false, None) => None,
            };
            said.entry(name).or_insert(inverse);
        }
        for name in CORE_SYMMETRIC {
            let itself = || Some(name.to_string());
            said.entry(name.to_string()).or_insert_with(itself);
        }
        for (name, inverse) in CORE {
            let inverse = || Some(inverse.to_string());
            said.entry(name.to_string()).or_insert_with(inverse);
        }
        // A type that is only named as an inverse has the other as its own.
        let named: Vec<(String, String)> = said
            .iter()
            .filter_map(|(name, inverse)| Some((inverse.clone()?, name.clone())))
            .collect();
        for (inverse, name) in named {
            said.entry(inverse).or_insert(Some(name));
        }
        let known = said.into_iter();
        Self {
            inverses: known
                .filter_map(|(name, inverse)| Some((name, inverse?)))
                .collect(),
            weights,
        }
    }

    /// The weight of each type for which the bundle declares one.
    #[must_use]
    pub const fn weights(&self) -> &BTreeMap<String, f64> {
        &self.weights
    }

    /// The inverse of each type that has one.
    #[must_use]
    pub const fn inverses(&self) -> &BTreeMap<String, String> {
        &self.inverses
    }

    /// The type of `edge` read from its target, when it has one.
    fn inverse_type(&self, edge: &Edge) -> Option<&str> {
        match edge.origin {
            EdgeOrigin::Relationship => self.inverses.get(&edge.edge_type).map(String::as_str),
            EdgeOrigin::EntityReference => Some("referenced-by"),
            EdgeOrigin::Citation => Some("cited-by"),
            EdgeOrigin::Lineage => Some("source-of"),
            EdgeOrigin::BodyLink => None,
        }
    }

    /// `edges`, as authored, and after them the inverse of each that has one.
    ///
    /// An edge that leads to no document, or from a document to itself, has
    /// none.
    #[must_use]
    pub fn with_inverses(&self, mut edges: Vec<Edge>) -> Vec<Edge> {
        let inverse = |edge: &Edge| {
            let dst = edge.dst.as_ref().filter(|dst| **dst != edge.src)?;
            Some(Edge {
                src: dst.clone(),
                dst: Some(edge.src.clone()),
                dst_raw: edge.src.to_string(),
                edge_type: self.inverse_type(edge)?.to_string(),
                derived: true,
                ..edge.clone()
            })
        };
        let inverses: Vec<Edge> = edges.iter().filter_map(inverse).collect();
        edges.extend(inverses);
        edges
    }
}

#[cfg(test)]
mod tests {
    use mif_ontology::parse_full_definition;

    use super::*;

    fn types(config: &str, ontologies: &[&str]) -> EdgeTypes {
        let ontologies = ontologies.iter().enumerate().map(|(n, relationships)| {
            let text = format!("ontology:\n  id: o-{n}\n  version: 1.0.0\n{relationships}");
            let definition = parse_full_definition(&text, "o.yaml").unwrap();
            (definition.metadata.id.clone(), definition)
        });
        EdgeTypes::new(
            serde_norway::from_str(config).unwrap(),
            &ontologies.collect(),
        )
    }

    fn inverse<'a>(types: &'a EdgeTypes, name: &str) -> Option<&'a str> {
        types.inverses.get(name).map(String::as_str)
    }

    #[test]
    fn core_types_can_be_read_both_ways() {
        let core = EdgeTypes::default();
        assert_eq!(inverse(&core, "supersedes"), Some("superseded-by"));
        assert_eq!(inverse(&core, "superseded-by"), Some("supersedes"));
        assert_eq!(inverse(&core, "relates-to"), Some("relates-to"));
        assert_eq!(inverse(&core, "grown-in"), None);
    }

    #[test]
    fn the_bundle_is_heard_before_its_ontologies_and_both_before_the_core() {
        let config = "relationship_types:\n  - {name: GrownIn, inverse: Grows}\n  \
                      - {name: Uses, inverse: Serves}\n  - {name: PartOf, symmetric: false}\n  \
                      - {name: CrossesWith, symmetric: false}\n  - {name: Implements}";
        let ontology = "relationships:\n  crosses_with: {symmetric: true}\n  \
                        pollinates-with: {symmetric: true}\n  created: {symmetric: false}\n  \
                        mentioned-in: {symmetric: true}\n";
        let types = types(config, &[ontology]);
        for (name, expected) in [
            ("grown-in", Some("grows")),
            ("grows", Some("grown-in")),
            ("uses", Some("serves")),
            ("used-by", None),
            ("part-of", None),
            ("crosses-with", None),
            ("implements", Some("implemented-by")),
            ("pollinates-with", Some("pollinates-with")),
            ("created", Some("created-by")),
            ("mentioned-in", Some("mentioned-in")),
        ] {
            assert_eq!(inverse(&types, name), expected, "{name}");
        }
    }

    #[test]
    fn a_declared_type_and_its_inverse_are_in_its_namespace() {
        let config = "relationship_types:\n  \
                      - {name: GrownIn, namespace: seedlib, inverse: Grows, weight: 0.6}\n";
        let types = types(config, &[]);
        assert_eq!(inverse(&types, "seedlib:grown-in"), Some("seedlib:grows"));
        assert_eq!(inverse(&types, "seedlib:grows"), Some("seedlib:grown-in"));
        assert_eq!(inverse(&types, "grown-in"), None);
        let weights: Vec<_> = types.weights().iter().collect();
        assert_eq!(weights, [(&"seedlib:grown-in".to_string(), &0.6)]);
    }

    #[test]
    fn the_first_declaration_of_a_type_holds_as_a_whole() {
        let config = "relationship_types:\n  - {name: uses}\n  \
                      - {name: Uses, inverse: serves, weight: 0.2}\n";
        let types = types(config, &[]);
        assert_eq!(inverse(&types, "uses"), Some("used-by"));
        assert!(types.weights().is_empty());
    }

    #[test]
    fn ontologies_that_disagree_make_no_type_symmetric() {
        let yes = "relationships:\n  crosses-with: {symmetric: true}\n";
        let no = "relationships:\n  crosses-with: {symmetric: false}\n";
        for order in [[yes, no], [no, yes]] {
            assert_eq!(inverse(&types("{}", &order), "crosses-with"), None);
        }
    }
}
