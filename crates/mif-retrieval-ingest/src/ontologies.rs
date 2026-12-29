//! Which version of an ontology a document conforms to.

use std::collections::{BTreeMap, HashMap};
use std::path::Path;

use mif_ontology::{
    OntologyDefinition, OntologyMetadata, load_corpus_from_dir, load_definitions_from_dir,
};

use crate::{IngestError, NoticeKind};

/// Where a bundle keeps its ontology definitions.
const FOLDER: &str = ".mif/ontologies";

/// The whole definitions of the bundle at `root`, if it has any.
///
/// # Errors
///
/// Fails when one cannot be used.
pub fn definitions(root: &Path) -> Result<HashMap<String, OntologyDefinition>, IngestError> {
    let folder = root.join(FOLDER);
    if !folder.is_dir() {
        return Ok(HashMap::new());
    }
    Ok(load_definitions_from_dir(&folder)?)
}

/// The ontology definitions that were loaded.
#[derive(Debug, Clone, Default)]
pub struct Ontologies(HashMap<String, OntologyMetadata>);

impl Ontologies {
    /// Loads the definitions of the bundle at `root`, if it has any.
    pub fn of_bundle(root: &Path) -> Result<Self, IngestError> {
        let folder = root.join(FOLDER);
        if !folder.is_dir() {
            return Ok(Self::default());
        }
        Ok(Self(load_corpus_from_dir(&folder)?))
    }

    /// The version of each, by identifier.
    pub fn versions(&self) -> BTreeMap<String, String> {
        let version = |o: &OntologyMetadata| (o.id.clone(), o.version.clone());
        self.0.values().map(version).collect()
    }

    /// The version of `id` for a document that declares `declared`, and what
    /// there is to say about it.
    ///
    /// It is the loaded definition's version. `latest`, like no version at
    /// all, means exactly that and is no mismatch (Requirement 1.9).
    pub fn resolve(
        &self,
        id: &str,
        declared: Option<&str>,
    ) -> (Option<String>, Option<NoticeKind>) {
        let declared = declared.filter(|version| *version != "latest");
        let Some(loaded) = self.0.get(id) else {
            let notice = NoticeKind::OntologyNotLoaded { id: id.to_string() };
            return (declared.map(str::to_string), Some(notice));
        };
        let notice = declared
            .filter(|version| *version != loaded.version)
            .map(|version| NoticeKind::OntologyVersion {
                id: id.to_string(),
                declared: version.to_string(),
                loaded: loaded.version.clone(),
            });
        (Some(loaded.version.clone()), notice)
    }
}
