//! Which version of an ontology a document conforms to.

use std::collections::{BTreeMap, HashMap};
use std::path::Path;

use mif_ontology::{
    OntologyDefinition, OntologyError, OntologyMetadata, load_corpus_from_dir,
    load_definitions_from_dir,
};

use crate::{IngestError, NoticeKind, usual_form};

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
    load_definitions_from_dir(&folder).map_err(|error| to_show(error, usual_form).into())
}

/// `error` with each file that it names in the form that `shown` gives: the
/// definitions are read by their long path, which no user writes.
fn to_show(mut error: OntologyError, shown: fn(&Path) -> &Path) -> OntologyError {
    let files = match &mut error {
        OntologyError::Io { path, .. }
        | OntologyError::Yaml { path, .. }
        | OntologyError::Invalid { path, .. }
        | OntologyError::Deserialize { path, .. }
        | OntologyError::DuplicateEntityType { path, .. } => vec![path],
        OntologyError::DuplicateOntologyId {
            first_path,
            second_path,
            ..
        } => vec![first_path, second_path],
        _ => Vec::new(),
    };
    for file in files {
        *file = shown(Path::new(file.as_str())).display().to_string();
    }
    error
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
        load_corpus_from_dir(&folder)
            .map(Self)
            .map_err(|error| to_show(error, usual_form).into())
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

#[cfg(test)]
mod tests {
    use super::*;

    /// Loads definitions that cannot be used, by the whole path of their bundle,
    /// which on Windows is the long one.
    #[test]
    fn an_error_shows_each_file_in_the_form_that_is_asked_for() {
        let root = std::env::temp_dir().join(format!("mif-ontologies-{}", std::process::id()));
        let good = "ontology:\n  id: seeds\n  version: 1.0.0\n";
        let types = "entity_types:\n  - name: seed\n    base: semantic\n";
        let twice = format!("{good}{types}  - name: seed\n    base: semantic\n");
        let cases = [
            ("yaml", vec![("a.yaml", "a: [")]),
            ("invalid", vec![("a.yaml", "a: 1")]),
            ("type-twice", vec![("a.yaml", twice.as_str())]),
            ("id-twice", vec![("a.yaml", good), ("b.yaml", good)]),
        ];
        for (name, files) in cases {
            let bundle = root.join(name);
            let folder = bundle.join(FOLDER);
            std::fs::create_dir_all(&folder).unwrap();
            for (file, text) in &files {
                std::fs::write(folder.join(file), text).unwrap();
            }
            let bundle = bundle.canonicalize().unwrap();
            let refused = definitions(&bundle).unwrap_err().to_string();
            assert!(!refused.contains(r"\\?\"), "{refused}");

            let error = load_definitions_from_dir(&bundle.join(FOLDER)).unwrap_err();
            let shown = to_show(error, |path| Path::new(path.file_name().unwrap())).to_string();
            assert!(!shown.contains(".mif"), "{shown}");
            for (file, _) in files {
                assert!(refused.contains(file) && shown.contains(file), "{shown}");
            }
        }
        // A file that cannot be read.
        let folder = root.join("unread").join(FOLDER);
        std::fs::create_dir_all(folder.join("a.yaml")).unwrap();
        let error = load_definitions_from_dir(&folder).unwrap_err();
        let shown = to_show(error, |_| Path::new("shown")).to_string();
        std::fs::remove_dir_all(&root).unwrap();
        assert!(shown.starts_with("failed to read shown: "), "{shown}");
    }
}
