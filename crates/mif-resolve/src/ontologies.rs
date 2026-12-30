//! The ontology definitions that a document's `ontology` is looked up in.

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

use mif_ontology::{
    OntologyDefinition, OntologyError, ResolvedOntology, load_definitions_from_dir,
    load_definitions_from_files,
};
use serde_json::Value;

/// The folder where a bundle keeps ontology definitions (section 10.4),
/// relative to its root.
const BUNDLE_ONTOLOGIES: &str = ".mif/ontologies";

/// Ontology definitions, by id.
#[derive(Debug, Default)]
pub struct Ontologies(HashMap<String, OntologyDefinition>);

impl Ontologies {
    /// Reads the definitions directly in `folder`.
    ///
    /// # Errors
    ///
    /// Returns [`OntologyError`] if a definition cannot be used.
    pub fn read(folder: &Path) -> Result<Self, OntologyError> {
        load_definitions_from_dir(folder).map(Self)
    }

    /// Reads the definitions that the bundle at `root` keeps in
    /// `.mif/ontologies`, and those named `*.ontology.yaml` in the folders in it
    /// (section 10.8.1), where other YAML files are left alone. `None` if it has
    /// no such folder, or if the folder is a link that leads out of the bundle.
    /// No link out of the bundle is followed further down either.
    ///
    /// # Errors
    ///
    /// Returns [`OntologyError`] if a definition cannot be used.
    pub fn of_bundle(root: &Path) -> Result<Option<Self>, OntologyError> {
        let folder = root.join(BUNDLE_ONTOLOGIES);
        let Ok(root) = root.canonicalize() else {
            return Ok(None);
        };
        let within = |path: &Path| {
            path.canonicalize()
                .is_ok_and(|real| real.starts_with(&root))
        };
        if !folder.is_dir() || !within(&folder) {
            return Ok(None);
        }
        let mut files = Vec::new();
        definition_files(&folder, true, &within, &mut files)?;
        load_definitions_from_files(files).map(|found| Some(Self(found)))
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

    /// Every ontology here with the chain that it extends, by id. One whose chain
    /// is not whole is there with what is known of it
    /// ([`ResolvedOntology::missing`]), and one that extends itself is left out.
    #[must_use]
    pub fn all(&self) -> BTreeMap<String, ResolvedOntology> {
        let known = self.0.keys().filter_map(|id| {
            let resolved = ResolvedOntology::resolve_known(id, &self.0).ok()?;
            Some((id.clone(), resolved))
        });
        known.collect()
    }

    /// The ontology `id`, for a check that goes on without it or with a part of
    /// its chain, and what to say of that.
    #[must_use]
    pub fn resolve_or_say(&self, id: &str) -> (Option<ResolvedOntology>, Option<String>) {
        match ResolvedOntology::resolve_known(id, &self.0) {
            Ok(known) => {
                let missing = known.missing();
                let said = (!missing.is_empty()).then(|| {
                    format!(
                        "'{id}' extends an ontology that is not there: '{}'. What this one may \
                         define is not reported",
                        missing.join("', '")
                    )
                });
                (Some(known), said)
            },
            Err(error) => {
                let said = format!("entity types are not checked against '{id}': {error}");
                (None, Some(said))
            },
        }
    }
}

/// Adds the YAML files in `folder` to `files`, and from the folders beneath it that
/// are not hidden, where `top` is false, those that are named as ontologies. A link
/// to a folder is not followed, and one to a file only if `within` says that it leads
/// to a place in the bundle.
fn definition_files(
    folder: &Path,
    top: bool,
    within: &dyn Fn(&Path) -> bool,
    files: &mut Vec<PathBuf>,
) -> Result<(), OntologyError> {
    let refused = |source| OntologyError::Io {
        path: folder.display().to_string(),
        source,
    };
    for entry in std::fs::read_dir(folder).map_err(refused)? {
        let entry = entry.map_err(refused)?;
        let (path, kind) = (entry.path(), entry.file_type().map_err(refused)?);
        if kind.is_dir() {
            if !entry.file_name().to_string_lossy().starts_with('.') {
                definition_files(&path, false, within, files)?;
            }
            continue;
        }
        let is_yaml = path.extension().is_some_and(|e| e == "yaml" || e == "yml");
        let is_named = path
            .file_stem()
            .is_some_and(|stem| stem.to_string_lossy().ends_with(".ontology"));
        if is_yaml && (top || is_named) && (kind.is_file() || (path.is_file() && within(&path))) {
            files.push(path);
        }
    }
    Ok(())
}

/// The ontology `id` among `definitions`, if both are there, and what to say if
/// it is not among them, or not with its whole chain.
#[must_use]
pub fn ontology_of(
    definitions: Option<&Ontologies>,
    id: Option<&str>,
) -> (Option<ResolvedOntology>, Option<String>) {
    let both = definitions.zip(id);
    both.map_or((None, None), |(definitions, id)| {
        definitions.resolve_or_say(id)
    })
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
