//! What each edge type is called when it is read the other way round (design,
//! "Edge-type registry").

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::Path;

use mif_core::DeclaredTypes;
use mif_ontology::{OntologyDefinition, ResolvedOntology, TypeFields};
use mif_retrieval_core::{Edge, EdgeOrigin};

use crate::IngestError;

/// What holds for each relationship type, by name.
type Types = BTreeMap<String, TypeFields>;

/// What is known of the edge types of a bundle. The rules are those of
/// [`TypeFields`].
#[derive(Debug, Clone, PartialEq)]
pub struct EdgeTypes {
    /// For a document that names no ontology, or one that is not there.
    plain: Types,
    /// For a document that names an ontology, by its identifier.
    by_ontology: BTreeMap<String, Types>,
}

/// What an index holds of its edge types, whichever document has them. A type is left
/// out where the ontologies of the documents do not agree on it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct IndexedTypes {
    /// The inverse of each type that has one; a symmetric type is its own.
    pub inverses: BTreeMap<String, String>,
    /// The weight of each type that has another than 1.
    pub weights: BTreeMap<String, f64>,
}

impl Default for EdgeTypes {
    /// The core types alone.
    fn default() -> Self {
        Self::new(&DeclaredTypes::default(), &HashMap::new())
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
        let declared = mif_core::declared_relationship_types(root);
        let declared = declared.map_err(|e| IngestError::BundleConfig {
            reason: e.to_string(),
        })?;
        Ok(Self::new(&declared, ontologies))
    }

    fn new(declared: &DeclaredTypes, ontologies: &HashMap<String, OntologyDefinition>) -> Self {
        let types =
            |ontology: Option<&ResolvedOntology>| TypeFields::of_all(Some(declared), ontology);
        // One that extends itself has a notice of its own.
        let of_each = ontologies.keys().filter_map(|id| {
            let ontology = ResolvedOntology::resolve_known(id, ontologies).ok()?;
            Some((id.clone(), types(Some(&ontology))))
        });
        Self {
            plain: types(None),
            by_ontology: of_each.collect(),
        }
    }

    /// The types for a document that names `ontology`, if it names one.
    fn of(&self, ontology: Option<&str>) -> &Types {
        let named = ontology.and_then(|id| self.by_ontology.get(id));
        named.unwrap_or(&self.plain)
    }

    /// What an index holds whose documents name the ontologies `named`; `None` stands
    /// for a document that names none.
    #[must_use]
    pub fn indexed(&self, named: &BTreeSet<Option<String>>) -> IndexedTypes {
        let mut agreed: BTreeMap<&String, Option<&TypeFields>> = BTreeMap::new();
        let types = named.iter().flat_map(|id| self.of(id.as_deref()));
        for (name, fields) in types {
            let held = agreed.entry(name).or_insert(Some(fields));
            *held = held.filter(|held| *held == fields);
        }
        let agreed = agreed
            .into_iter()
            .filter_map(|(name, one)| Some((name, one?)));
        let mut indexed = IndexedTypes::default();
        for (name, fields) in agreed {
            let inverse = fields.inverse.clone().map(|one| (name.clone(), one));
            indexed.inverses.extend(inverse);
            let weight = (fields.weight < 1.0).then(|| (name.clone(), fields.weight));
            indexed.weights.extend(weight);
        }
        indexed
    }

    /// The inverse of `edge_type` in a document that names `ontology`, if it has one.
    #[must_use]
    pub fn inverse(&self, edge_type: &str, ontology: Option<&str>) -> Option<&str> {
        self.of(ontology).get(edge_type)?.inverse.as_deref()
    }

    /// The type of `edge` read from its target, when it has one.
    fn inverse_type(&self, edge: &Edge, ontology: Option<&str>) -> Option<&str> {
        match edge.origin {
            EdgeOrigin::Relationship => self.inverse(&edge.edge_type, ontology),
            EdgeOrigin::EntityReference => Some("referenced-by"),
            EdgeOrigin::Citation => Some("cited-by"),
            EdgeOrigin::Lineage => Some("source-of"),
            EdgeOrigin::BodyLink => None,
        }
    }

    /// `edges`, as a document that names `ontology` authored them, and after them the
    /// inverse of each that has one.
    ///
    /// An edge that leads to no document, or from a document to itself, has
    /// none.
    #[must_use]
    pub fn with_inverses(&self, mut edges: Vec<Edge>, ontology: Option<&str>) -> Vec<Edge> {
        let inverse = |edge: &Edge| {
            let dst = edge.dst.as_ref().filter(|dst| **dst != edge.src)?;
            Some(Edge {
                src: dst.clone(),
                dst: Some(edge.src.clone()),
                dst_raw: edge.src.to_string(),
                edge_type: self.inverse_type(edge, ontology)?.to_string(),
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
    use mif_core::DeclaredType;
    use mif_ontology::parse_full_definition;

    use super::*;

    fn declared(name: &str, symmetric: Option<bool>, inverse: Option<&str>) -> DeclaredType {
        DeclaredType {
            name: name.to_string(),
            symmetric,
            inverse: inverse.map(str::to_string),
            weight: None,
        }
    }

    /// The types of a bundle that declares `declared`, with ontologies `o-0`, `o-1`,
    /// and so on, that define these relationships.
    fn types(declared: Vec<DeclaredType>, ontologies: &[&str]) -> EdgeTypes {
        let ontologies = ontologies.iter().enumerate().map(|(n, relationships)| {
            let text = format!("ontology:\n  id: o-{n}\n  version: 1.0.0\n{relationships}");
            let definition = parse_full_definition(&text, "o.yaml").unwrap();
            (definition.metadata.id.clone(), definition)
        });
        EdgeTypes::new(&declared.into_iter().collect(), &ontologies.collect())
    }

    fn named(ids: &[&str]) -> BTreeSet<Option<String>> {
        ids.iter().map(|id| Some((*id).to_string())).collect()
    }

    #[test]
    fn core_types_can_be_read_both_ways_and_stay_as_they_are() {
        let config = vec![
            declared("uses", None, Some("serves")),
            declared("part-of", Some(true), None),
        ];
        let ontology = "relationships:\n  mentioned-in: {symmetric: true}\n";
        for types in [EdgeTypes::default(), types(config, &[ontology])] {
            for (name, expected) in [
                ("supersedes", Some("superseded-by")),
                ("superseded-by", Some("supersedes")),
                ("relates-to", Some("relates-to")),
                ("uses", Some("used-by")),
                ("part-of", Some("contains")),
                ("mentioned-in", Some("mentions")),
                ("grown-in", None),
            ] {
                assert_eq!(types.inverse(name, Some("o-0")), expected, "{name}");
            }
        }
    }

    #[test]
    fn the_bundle_is_heard_before_the_ontology_of_the_document() {
        let grown_in = DeclaredType {
            weight: Some(0.6),
            ..declared("seedlib:grown-in", None, Some("seedlib:grows"))
        };
        let config = vec![grown_in, declared("crosses-with", Some(false), None)];
        let ontology = "relationships:\n  crosses-with: {symmetric: true}\n  \
                        pollinates-with: {symmetric: true}\n  waters: {inverse: watered-by, \
                        weight: 0.4}\n";
        let types = types(config, &[ontology]);
        for (name, expected) in [
            ("seedlib:grown-in", Some("seedlib:grows")),
            ("seedlib:grows", Some("seedlib:grown-in")),
            ("grown-in", None),
            ("crosses-with", None),
            ("pollinates-with", Some("pollinates-with")),
            ("waters", Some("watered-by")),
            ("watered-by", Some("waters")),
        ] {
            assert_eq!(types.inverse(name, Some("o-0")), expected, "{name}");
        }
        assert_eq!(types.inverse("waters", None), None);
        let weights: Vec<_> = types
            .indexed(&named(&["o-0"]))
            .weights
            .into_iter()
            .collect();
        let expected = [("seedlib:grown-in", 0.6), ("waters", 0.4)];
        assert_eq!(
            weights,
            expected.map(|(name, weight)| (name.to_string(), weight))
        );
    }

    #[test]
    fn each_document_has_the_inverse_of_its_own_ontology() {
        let yes =
            "relationships:\n  crosses-with: {symmetric: true}\n  waters: {inverse: wet-by}\n";
        let no = "relationships:\n  crosses-with: {symmetric: false}\n";
        let types = types(Vec::new(), &[yes, no]);
        assert_eq!(
            types.inverse("crosses-with", Some("o-0")),
            Some("crosses-with")
        );
        assert_eq!(types.inverse("crosses-with", Some("o-1")), None);
        // What the index says of all documents holds for each of them.
        let both = types.indexed(&named(&["o-0", "o-1"])).inverses;
        assert_eq!(both.get("crosses-with"), None);
        assert_eq!(both.get("waters").map(String::as_str), Some("wet-by"));
        let one = types.indexed(&named(&["o-0"])).inverses;
        assert_eq!(
            one.get("crosses-with").map(String::as_str),
            Some("crosses-with")
        );
    }
}
