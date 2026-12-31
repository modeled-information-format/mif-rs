//! What each edge type is called when it is read the other way round (design,
//! "Edge-type registry").

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::Path;

use mif_core::{BundleError, DeclaredTypes};
use mif_ontology::{OntologyDefinition, ResolvedOntology, TypeFields};
use mif_retrieval_core::{Edge, EdgeOrigin};

use crate::IngestError;

/// What holds for each relationship type, by name.
type Types = BTreeMap<String, TypeFields>;

/// The types that the configuration of the bundle at `root` declares.
///
/// # Errors
///
/// Fails when the configuration is there and cannot be used.
pub fn declared_types(root: &Path) -> Result<DeclaredTypes, IngestError> {
    let declared = mif_core::declared_relationship_types(root);
    declared.map_err(|error| {
        let reason = match error {
            BundleError::Config { reason, .. } => reason,
            // The other kinds of this error are yet to come.
            other => other.to_string(),
        };
        IngestError::BundleConfig { reason }
    })
}

/// What is known of the edge types of a bundle. The rules are those of
/// [`TypeFields`].
#[derive(Debug, Clone, PartialEq)]
pub struct EdgeTypes {
    /// For a document that names no ontology, or one that is not there.
    plain: Types,
    /// For a document that names an ontology, by its identifier.
    by_ontology: BTreeMap<String, Types>,
}

/// The relationship types that documents use, each with the ontologies that those
/// documents name. `None` stands for a document that names none.
#[derive(Debug, Clone, Default)]
pub struct UsedTypes(BTreeMap<String, BTreeSet<Option<String>>>);

impl UsedTypes {
    /// Notes that a document that names `ontology` uses the types `names`.
    ///
    /// # Examples
    ///
    /// ```
    /// use mif_retrieval_ingest::{EdgeTypes, UsedTypes};
    ///
    /// let mut used = UsedTypes::default();
    /// used.add([&"uses".to_string()], None);
    /// let indexed = EdgeTypes::default().indexed(&used);
    /// assert_eq!(indexed.inverses["uses"], "used-by");
    /// ```
    pub fn add<'n>(&mut self, names: impl IntoIterator<Item = &'n String>, ontology: Option<&str>) {
        for name in names {
            let ontologies = self.0.entry(name.clone()).or_default();
            ontologies.insert(ontology.map(str::to_string));
        }
    }
}

/// What all of `values` are, if they are alike.
fn agreed<T: PartialEq>(mut values: impl Iterator<Item = T>) -> Option<T> {
    let first = values.next()?;
    values.all(|value| value == first).then_some(first)
}

/// What an index holds of its edge types, whichever document has them. An inverse or a
/// weight is left out where the documents that use the type do not agree on it.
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
        Ok(Self::new(&declared_types(root)?, ontologies))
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

    /// What an index holds whose documents use the types `used`. [`UsedTypes::add`]
    /// has an example.
    #[must_use]
    pub fn indexed(&self, used: &UsedTypes) -> IndexedTypes {
        let mut indexed = IndexedTypes::default();
        for (name, ontologies) in &used.0 {
            let fields = || ontologies.iter().map(|id| self.of(id.as_deref()).get(name));
            let inverse = agreed(fields().map(|one| one?.inverse.as_ref())).flatten();
            let inverse = inverse.map(|one| (name.clone(), one.clone()));
            indexed.inverses.extend(inverse);
            let weight = agreed(fields().map(|one| one.map_or(1.0, |one| one.weight)));
            let weight = weight.filter(|weight| *weight < 1.0);
            indexed
                .weights
                .extend(weight.map(|weight| (name.clone(), weight)));
        }
        indexed
    }

    /// The inverse of `edge_type` in a document that names `ontology`, if it has one.
    ///
    /// # Examples
    ///
    /// ```
    /// let types = mif_retrieval_ingest::EdgeTypes::default();
    /// assert_eq!(types.inverse("part-of", None), Some("contains"));
    /// assert_eq!(types.inverse("moors-at", None), None);
    /// ```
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

    /// The types `names`, as used by a document of each of `ontologies`.
    fn used(names: &[&str], ontologies: &[Option<&str>]) -> UsedTypes {
        let names: Vec<String> = names.iter().map(|name| (*name).to_string()).collect();
        let mut used = UsedTypes::default();
        for ontology in ontologies {
            used.add(&names, *ontology);
        }
        used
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
            .indexed(&used(&["seedlib:grown-in", "waters"], &[Some("o-0")]))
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
    }

    #[test]
    fn the_index_holds_what_the_documents_that_use_a_type_agree_on() {
        let one = "relationships:\n  waters: {inverse: wet-by, weight: 0.4}\n  \
                   tends: {inverse: kept-by, weight: 0.4}\n";
        let other = "relationships:\n  waters: {inverse: wet-by, weight: 0.5}\n  \
                     tends: {inverse: run-by, weight: 0.4}\n";
        let types = types(Vec::new(), &[one, other]);
        let indexed = |ontologies: &[Option<&str>]| {
            let indexed = types.indexed(&used(&["waters", "tends"], ontologies));
            let inverses: Vec<String> = indexed.inverses.into_keys().collect();
            let weights: Vec<String> = indexed.weights.into_keys().collect();
            (inverses.join(" "), weights.join(" "))
        };
        let both = |text: &str| (text.to_string(), text.to_string());
        assert_eq!(indexed(&[Some("o-0")]), both("tends waters"));
        // Each field by itself.
        let differing = ("waters".to_string(), "tends".to_string());
        assert_eq!(indexed(&[Some("o-0"), Some("o-1")]), differing);
        // A document that names no ontology has none of this.
        assert_eq!(indexed(&[Some("o-0"), None]), both(""));
    }
}
