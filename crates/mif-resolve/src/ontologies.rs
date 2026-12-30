//! The ontology definitions that a document's `ontology` is looked up in.

use std::collections::HashMap;
use std::path::Path;

use mif_ontology::{
    OntologyDefinition, OntologyError, ResolvedOntology, load_definitions_from_dir,
};
use serde_json::Value;

/// The folder where a bundle keeps ontology definitions (section 10.4),
/// relative to its root.
const BUNDLE_ONTOLOGIES: &str = ".mif/ontologies";

/// Ontology definitions, by id.
#[derive(Debug, Default)]
pub struct Ontologies(HashMap<String, OntologyDefinition>);

impl Ontologies {
    /// Reads the definitions in `folder`.
    ///
    /// # Errors
    ///
    /// Returns [`OntologyError`] if a definition cannot be used.
    pub fn read(folder: &Path) -> Result<Self, OntologyError> {
        load_definitions_from_dir(folder).map(Self)
    }

    /// Reads the definitions that the bundle at `root` keeps in
    /// `.mif/ontologies`. `None` if it has no such folder, or if the folder is a
    /// link that leads out of the bundle.
    ///
    /// # Errors
    ///
    /// Returns [`OntologyError`] if a definition cannot be used.
    pub fn of_bundle(root: &Path) -> Result<Option<Self>, OntologyError> {
        let folder = root.join(BUNDLE_ONTOLOGIES);
        let within = |real: std::path::PathBuf| {
            real.is_dir() && root.canonicalize().is_ok_and(|root| real.starts_with(root))
        };
        if folder.canonicalize().is_ok_and(within) {
            Self::read(&folder).map(Some)
        } else {
            Ok(None)
        }
    }

    /// The ontology `id` with the chain that it extends.
    ///
    /// # Errors
    ///
    /// Returns [`OntologyError`] if `id`, or an ontology that it extends, is
    /// not here.
    pub fn resolve(&self, id: &str) -> Result<ResolvedOntology, OntologyError> {
        ResolvedOntology::resolve(id, &self.0)
    }

    /// [`Self::resolve`], for a check that goes on without the ontology.
    ///
    /// # Errors
    ///
    /// Returns why no type is checked against it, in words.
    pub fn resolve_or_say(&self, id: &str) -> Result<ResolvedOntology, String> {
        self.resolve(id)
            .map_err(|error| format!("entity types are not checked against '{id}': {error}"))
    }
}

/// The ontology `id` among `definitions`, if both are there.
///
/// # Errors
///
/// Returns why no type is checked against it, in words, when it is not among
/// them.
pub fn ontology_of(
    definitions: Option<&Ontologies>,
    id: Option<&str>,
) -> Result<Option<ResolvedOntology>, String> {
    let both = definitions.zip(id);
    let resolved = both.map(|(definitions, id)| definitions.resolve_or_say(id));
    resolved.transpose()
}

/// The id of the ontology that the document `jsonld` names.
#[must_use]
pub fn named_ontology(jsonld: &Value) -> Option<&str> {
    jsonld.pointer("/ontology/id")?.as_str()
}

/// The entity type that the document `jsonld` states for itself.
#[must_use]
pub fn stated_entity_type(jsonld: &Value) -> Option<&str> {
    jsonld.pointer("/entity/entity_type")?.as_str()
}
