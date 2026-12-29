//! The generator's configuration: `eval/allow-list.toml` and `eval/gold.lock`.

use std::collections::BTreeMap;
use std::path::Path;

use mif_retrieval_core::{Instant, Scope};
use serde::Deserialize;

use crate::EvalError;
use crate::corpus::CorpusDoc;

/// `eval/allow-list.toml`: how to ask questions of each corpus.
#[derive(Debug, Clone, Deserialize)]
#[serde(transparent)]
pub struct AllowList(BTreeMap<String, CorpusRules>);

/// The rules for one corpus.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CorpusRules {
    /// The most items kept for one template.
    pub max_per_template: usize,
    /// The scope of documents whose top folder is not in `scopes`.
    pub default_scope: Scope,
    /// The scope of each top folder.
    #[serde(default)]
    pub scopes: BTreeMap<String, Scope>,
    /// Entity types no question names or is answered by.
    #[serde(default)]
    pub exclude_types: Vec<String>,
    /// Folders whose documents no question names or is answered by.
    #[serde(default)]
    pub exclude_folders: Vec<String>,
    /// Documents, by path, that no bridge question is answered by: pages the
    /// whole corpus leads to, such as its home page.
    #[serde(default)]
    pub no_bridge_to: Vec<String>,
    /// What a question calls an entity type, when not the type name with
    /// spaces for hyphens.
    #[serde(default)]
    pub nouns: BTreeMap<String, String>,
    /// The edge types the generator walks.
    pub edges: Vec<EdgeRule>,
}

/// One allowed edge type and its wording.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EdgeRule {
    /// The normalized edge type.
    #[serde(rename = "type")]
    pub edge_type: String,
    /// The verb phrase from source to target: "{source} {active} {target}".
    pub active: String,
    /// The verb phrase from target to source: "{target} {passive} {source}".
    pub passive: String,
    /// Whether the edge reads the same both ways.
    #[serde(default)]
    pub symmetric: bool,
}

impl AllowList {
    /// Reads the file at `path`.
    pub fn load(path: &Path) -> Result<Self, EvalError> {
        load_toml(path)
    }

    /// The rules for the corpus `name`.
    pub fn rules(&self, name: &str) -> Result<&CorpusRules, EvalError> {
        entry(&self.0, name, "the allow-list")
    }
}

impl CorpusRules {
    /// The scope of the document at `path`.
    pub fn scope(&self, path: &str) -> &Scope {
        path.split_once('/')
            .and_then(|(top, _)| self.scopes.get(top))
            .unwrap_or(&self.default_scope)
    }

    /// The same scopes as the text of a `scopes.toml`.
    pub(crate) fn scopes_toml(&self) -> String {
        use std::fmt::Write;
        let mut text = format!("default = \"{}\"\n", self.default_scope);
        for (folder, scope) in &self.scopes {
            let _ = writeln!(
                text,
                "[[rules]]\npath = \"{folder}/**\"\nscope = \"{scope}\""
            );
        }
        text
    }

    /// Whether questions must leave `doc` out.
    pub fn excludes(&self, doc: &CorpusDoc) -> bool {
        let in_folder = |folder: &String| {
            doc.path
                .strip_prefix(folder.as_str())
                .is_some_and(|rest| rest.starts_with('/'))
        };
        self.exclude_folders.iter().any(in_folder)
            || doc
                .entity_type()
                .is_some_and(|t| self.exclude_types.iter().any(|x| x == t))
    }

    /// What a question calls `doc`'s entity type: "document" without one.
    pub fn noun(&self, doc: &CorpusDoc) -> String {
        doc.entity_type().map_or_else(
            || "document".to_string(),
            |t| {
                self.nouns
                    .get(t)
                    .cloned()
                    .unwrap_or_else(|| t.replace('-', " "))
            },
        )
    }
}

/// `eval/gold.lock`: what each gold set was generated from.
#[derive(Debug, Clone, Deserialize)]
#[serde(transparent)]
pub struct GoldLock(BTreeMap<String, LockedCorpus>);

/// One locked corpus.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LockedCorpus {
    /// The pinned commit; none for the corpus committed in this repository.
    pub commit: Option<String>,
    /// The instant questions without an `as_of` are asked at, so that answers
    /// do not change with the date of a run.
    pub now: Instant,
}

/// `eval/plugin.lock`: the commit of the Obsidian plugin that parity is
/// measured against.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PluginLock {
    /// The full commit.
    pub commit: String,
}

impl PluginLock {
    /// Reads the file at `path`.
    pub fn load(path: &Path) -> Result<Self, EvalError> {
        load_toml(path)
    }
}

impl GoldLock {
    /// Reads the file at `path`.
    pub fn load(path: &Path) -> Result<Self, EvalError> {
        load_toml(path)
    }

    /// The entry for the corpus `name`.
    pub fn corpus(&self, name: &str) -> Result<&LockedCorpus, EvalError> {
        entry(&self.0, name, "the gold lock")
    }
}

fn entry<'a, T>(map: &'a BTreeMap<String, T>, name: &str, file: &str) -> Result<&'a T, EvalError> {
    map.get(name)
        .ok_or_else(|| EvalError::Config(format!("{file} has no corpus '{name}'")))
}

fn load_toml<T: serde::de::DeserializeOwned>(path: &Path) -> Result<T, EvalError> {
    let text = std::fs::read_to_string(path).map_err(|source| EvalError::Io {
        path: path.display().to_string(),
        source,
    })?;
    toml::from_str(&text).map_err(|e| EvalError::Config(format!("{}: {e}", path.display())))
}
