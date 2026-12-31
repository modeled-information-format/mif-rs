//! Which version of an ontology a document conforms to.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::Path;

use mif_ontology::{
    OntologyCheck, OntologyDefinition, OntologyError, OntologyMetadata, ProblemCode,
    ResolvedOntology, Target, load_corpus_from_dir, load_definitions_from_dir,
};
use mif_retrieval_core::{ReadDocument, relationship_token};
use mif_retrieval_store::LinkPhrases;
use serde_json::Value;

use crate::{IngestError, Notice, NoticeKind, usual_form};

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

/// The ordinary words that `ontologies` give for each relationship type, by its
/// name in kebab case. An ontology that another one extends says nothing by
/// itself: the other one has its words or replaces them. The words of
/// ontologies that do not extend each other are put together.
pub fn link_phrases(ontologies: &HashMap<String, OntologyDefinition>) -> LinkPhrases {
    let extended: BTreeSet<&String> = ontologies
        .values()
        .flat_map(|definition| &definition.metadata.extends)
        .collect();
    let ids: BTreeSet<&String> = ontologies.keys().collect();
    let mut all = LinkPhrases::new();
    for id in ids.difference(&extended) {
        // One that extends itself has a notice of its own.
        let Ok(ontology) = ResolvedOntology::resolve_known(id, ontologies) else {
            continue;
        };
        for name in ontology.relationships().keys() {
            let mut phrases = ontology.phrases(name);
            if ontology.is_symmetric(name) {
                // It is written at one end, and says the same of the other.
                phrases.backward.clone_from(&phrases.forward);
            }
            if phrases.is_empty() {
                continue;
            }
            let (forward, backward) = all.entry(relationship_token(name)).or_default();
            add_new(forward, phrases.forward);
            add_new(backward, phrases.backward);
        }
    }
    all
}

fn add_new(into: &mut Vec<String>, texts: Vec<String>) {
    for text in texts {
        if !into.contains(&text) {
            into.push(text);
        }
    }
}

/// The entity types and the relationship types of `documents` that nothing
/// defines, each once for a document, by the rule of `ontology check`
/// ([`OntologyCheck`]). `ontologies` are those of the bundle at `root`.
///
/// # Errors
///
/// Fails when the configuration of the bundle cannot be used.
pub fn unknown_names<'d>(
    root: &Path,
    ontologies: &HashMap<String, OntologyDefinition>,
    documents: impl Iterator<Item = &'d ReadDocument>,
) -> Result<Vec<Notice>, IngestError> {
    let declared =
        mif_core::declared_relationship_types(root).map_err(|e| IngestError::BundleConfig {
            reason: e.to_string(),
        })?;
    let mut check = match OntologyCheck::new(ontologies.clone()) {
        Ok(check) => check,
        // An ontology that extends itself did not stop a build before.
        Err(error) => {
            let reason = error.to_string();
            return Ok(vec![Notice {
                path: FOLDER.to_string(),
                kind: NoticeKind::OntologiesNotChecked { reason },
            }]);
        },
    };
    let mut notices: Vec<Notice> = Vec::new();
    for document in documents {
        let record = &document.projection;
        // What a target leads to does not matter here: the build lists those
        // that lead nowhere.
        let problems =
            check.record_and_relationships(record, Some(&declared), &mut |_| Target::Other);
        let mut kinds: Vec<NoticeKind> = Vec::new();
        for problem in problems {
            let kind = match problem.code {
                ProblemCode::UnknownType => unknown_type(record),
                ProblemCode::UndeclaredRelationship => undeclared(record, &problem.place),
                _ => None,
            };
            kinds.extend(kind.filter(|kind| !kinds.contains(kind)));
        }
        notices.extend(kinds.into_iter().map(|kind| Notice {
            path: document.path.clone(),
            kind,
        }));
    }
    Ok(notices)
}

/// The notice that the entity type of `record` is unknown.
fn unknown_type(record: &Value) -> Option<NoticeKind> {
    let text = |pointer: &str| Some(record.pointer(pointer)?.as_str()?.to_string());
    Some(NoticeKind::UnknownType {
        ontology: text("/ontology/id")?,
        entity_type: text("/entity/entity_type")?,
    })
}

/// The notice that nothing declares the type of the relationship of `record`
/// at `place`, such as `relationships[2]`.
fn undeclared(record: &Value, place: &str) -> Option<NoticeKind> {
    let index = place.strip_prefix("relationships[")?.strip_suffix(']')?;
    let relationship = record
        .get("relationships")?
        .get(index.parse::<usize>().ok()?)?;
    Some(NoticeKind::UndeclaredRelationship {
        relationship: mif_core::relationship_token(relationship.get("type")?.as_str()?),
    })
}

/// `error` with each file that it names in the form that `shown` gives: the
/// definitions are read by their long path, which no user writes.
fn to_show(mut error: OntologyError, shown: fn(&Path) -> &Path) -> OntologyError {
    let files = match &mut error {
        OntologyError::Io { path, .. }
        | OntologyError::Yaml { path, .. }
        | OntologyError::Invalid { path, .. }
        | OntologyError::InvalidStrategy { path, .. }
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
    use mif_ontology::parse_full_definition;
    use mif_retrieval_core::read_document;

    use super::*;

    fn defined(texts: &[&str]) -> HashMap<String, OntologyDefinition> {
        let each = texts
            .iter()
            .map(|text| parse_full_definition(text, "o.yaml").unwrap());
        each.map(|one| (one.metadata.id.clone(), one)).collect()
    }

    fn notices(texts: &[&str], entity_type: &str, relationships: &[&str]) -> Vec<NoticeKind> {
        let list = relationships
            .iter()
            .map(|name| format!("  - {{type: {name}, target: /gone.md}}\n"));
        let text = format!(
            "---\nid: 00000000-0000-4000-8000-000000000001\ntype: semantic\n\
             created: 2026-01-01T00:00:00Z\nontology: {{id: seeds, version: 1.0.0}}\n\
             entity: {{name: A, entity_type: {entity_type}}}\nrelationships:\n{}---\n\n# A\n",
            list.collect::<String>()
        );
        let document = read_document("a.md", &text).unwrap();
        let root = std::env::temp_dir().join("mif-no-such-bundle");
        let notices = unknown_names(&root, &defined(texts), std::iter::once(&document)).unwrap();
        notices.into_iter().map(|notice| notice.kind).collect()
    }

    const SEEDS: &str = "ontology: {id: seeds, version: 1.0.0}\nentity_types:\n  \
                         - {name: seed, base: semantic}\nrelationships:\n  grows-in: {}\n";

    #[test]
    fn each_unknown_name_is_told_once_for_a_document() {
        let known = ["grows-in", "GrowsIn", "supersedes"];
        assert_eq!(notices(&[SEEDS], "seed", &known), []);
        let undeclared = |name: &str| NoticeKind::UndeclaredRelationship {
            relationship: name.to_string(),
        };
        assert_eq!(
            notices(
                &[SEEDS],
                "sed",
                &["grows-on", "grows-in", "GrowsOn", "eats"]
            ),
            [
                NoticeKind::UnknownType {
                    ontology: "seeds".to_string(),
                    entity_type: "sed".to_string(),
                },
                undeclared("grows-on"),
                undeclared("eats"),
            ]
        );
    }

    #[test]
    fn the_nearest_words_for_a_relationship_hold() {
        let of = |id: &str, extends: &str, words: &str| {
            format!(
                "ontology: {{id: {id}, version: 1.0.0, extends: [{extends}]}}\n\
                 relationships:\n  GrowsIn: {{phrases: {words}}}\n"
            )
        };
        let seeds = of("seeds", "", "{forward: [is grown in], backward: [grows]}");
        let child = of("child", "seeds", "{forward: [thrives in]}");
        let other = of("other", "", "{backward: [feeds], forward: [thrives in]}");
        let near = "ontology: {id: near, version: 1.0.0}\nrelationships:\n  \
                    beside: {symmetric: true, phrases: {forward: [is next to]}}\n";
        let words = |texts: &[&str]| {
            let all = link_phrases(&defined(texts));
            let mut all = all.into_iter();
            let one = all.next().unwrap();
            assert_eq!(all.next(), None);
            one
        };
        let expected = |name: &str, forward: &[&str], backward: &[&str]| {
            let texts = |all: &[&str]| all.iter().map(ToString::to_string).collect::<Vec<_>>();
            (name.to_string(), (texts(forward), texts(backward)))
        };
        let own = expected("grows-in", &["is grown in"], &["grows"]);
        assert_eq!(words(&[&seeds]), own);
        // The child has its own, and nothing of the other direction.
        let own = expected("grows-in", &["thrives in"], &[]);
        assert_eq!(words(&[&seeds, &child]), own);
        // Two that do not extend each other both count.
        let both = expected("grows-in", &["thrives in"], &["feeds"]);
        assert_eq!(words(&[&seeds, &child, &other]), both);
        let same = expected("beside", &["is next to"], &["is next to"]);
        assert_eq!(words(&[near]), same);
        assert!(link_phrases(&defined(&[SEEDS])).is_empty());
    }

    #[test]
    fn nothing_is_unknown_while_an_ontology_that_may_define_it_is_not_there() {
        let part = SEEDS.replace("version: 1.0.0}", "version: 1.0.0, extends: [plants]}");
        assert_eq!(notices(&[&part], "sed", &["eats"]), []);
        let other = "ontology: {id: other, version: 1.0.0}\n";
        assert_eq!(notices(&[other], "sed", &["eats"]), []);
    }

    #[test]
    fn ontologies_that_extend_one_another_in_a_circle_give_one_notice() {
        let one = SEEDS.replace("version: 1.0.0}", "version: 1.0.0, extends: [plants]}");
        let other = "ontology: {id: plants, version: 1.0.0, extends: [seeds]}\n";
        let found = notices(&[&one, other], "sed", &["eats"]);
        assert!(
            matches!(&found[..], [NoticeKind::OntologiesNotChecked { reason }] if reason.contains("cycle")),
            "{found:?}"
        );
    }

    /// Loads definitions that cannot be used, by the whole path of their bundle,
    /// which on Windows is the long one.
    #[test]
    fn an_error_shows_each_file_in_the_form_that_is_asked_for() {
        let root = std::env::temp_dir().join(format!("mif-ontologies-{}", std::process::id()));
        let good = "ontology:\n  id: seeds\n  version: 1.0.0\n";
        let types = "entity_types:\n  - name: seed\n    base: semantic\n";
        let twice = format!("{good}{types}  - name: seed\n    base: semantic\n");
        let strategy = format!("{good}discovery:\n  strategies: [{{name: ships}}]\n");
        let cases = [
            ("strategy", vec![("a.yaml", strategy.as_str())]),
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
