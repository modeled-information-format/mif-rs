//! Reading a bundle of MIF documents into documents and resolved edges.

use std::collections::BTreeMap;
use std::path::Path;
use std::process::Command;

use mif_retrieval_core::{
    DocId, Edge, ReadDocument, Target, cmp_utf16, read_document, resolve_edges,
};
use serde_json::Value;

use crate::EvalError;

/// One document of a corpus.
#[derive(Debug, Clone, PartialEq)]
pub struct CorpusDoc {
    /// The document's identifier.
    pub id: DocId,
    /// Bundle-relative path.
    pub path: String,
    /// The title, or the path when the document has none.
    pub title: String,
    /// The canonical JSON-LD projection.
    pub projection: Value,
    /// The Markdown body.
    pub body: String,
    /// The edges the document authors, resolved against the corpus.
    pub edges: Vec<Edge>,
}

impl CorpusDoc {
    /// The entity type, when the document declares one.
    pub fn entity_type(&self) -> Option<&str> {
        self.projection.get("entity")?.get("entity_type")?.as_str()
    }

    /// What the document says it is about: the entity's `definition`,
    /// `intent`, or `summary`, else the document's summary.
    pub fn definition(&self) -> Option<&str> {
        let entity = self.projection.get("entity");
        ["definition", "intent", "summary"]
            .iter()
            .find_map(|key| entity?.get(key)?.as_str())
            .or_else(|| self.projection.get("summary")?.as_str())
            .map(str::trim)
            .filter(|text| !text.is_empty())
    }
}

/// A bundle of MIF documents: its documents in path order, and what was skipped.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Corpus {
    docs: Vec<CorpusDoc>,
    by_id: BTreeMap<DocId, usize>,
    /// Every file by bundle path, as it was read.
    pub(crate) files: Vec<(String, String)>,
    /// Markdown files that are not MIF documents, with the reason.
    pub skipped: Vec<(String, String)>,
}

impl Corpus {
    /// Builds a corpus from `(bundle path, Markdown)` pairs.
    ///
    /// A file without readable frontmatter or a valid identifier is recorded
    /// in [`Corpus::skipped`]. Two documents with one identifier are an error.
    pub fn from_files(
        files: impl IntoIterator<Item = (String, String)>,
    ) -> Result<Self, EvalError> {
        let mut files: Vec<_> = files.into_iter().collect();
        files.sort_by(|a, b| cmp_utf16(&a.0, &b.0));
        let mut skipped = Vec::new();
        let mut read: Vec<(DocId, ReadDocument)> = Vec::new();
        let mut by_id = BTreeMap::new();
        let mut by_path = BTreeMap::new();
        for (path, text) in files.clone() {
            let doc = match read_document(&path, &text.replace("\r\n", "\n")) {
                Ok(doc) => doc,
                Err(e) => {
                    skipped.push((path, e.to_string()));
                    continue;
                },
            };
            let Some(id) = doc.id.clone() else {
                skipped.push((path, "no valid document identifier".to_string()));
                continue;
            };
            if by_id.insert(id.clone(), read.len()).is_some() {
                return Err(EvalError::InvalidCorpus(format!(
                    "'{path}' repeats the identifier {id}"
                )));
            }
            by_path.insert(path, id.clone());
            read.push((id, doc));
        }
        let docs = read
            .into_iter()
            .map(|(id, doc)| {
                let edges = resolve_edges(&id, doc.edges, |target| match target {
                    Target::Path(path) => by_path.get(path).cloned(),
                    Target::ConceptUrn(urn) => {
                        DocId::parse(urn).ok().filter(|urn| by_id.contains_key(urn))
                    },
                    _ => None,
                });
                CorpusDoc {
                    title: doc.title.unwrap_or_else(|| doc.path.clone()),
                    id,
                    path: doc.path,
                    projection: doc.projection,
                    body: doc.body,
                    edges,
                }
            })
            .collect();
        Ok(Self {
            docs,
            by_id,
            files,
            skipped,
        })
    }

    /// Reads every `.md` file under `root`, except in folders whose name
    /// starts with a dot.
    pub fn from_dir(root: &Path) -> Result<Self, EvalError> {
        let mut files = Vec::new();
        collect(root, "", &mut files)?;
        Self::from_files(files)
    }

    /// Reads every `.md` file of `commit` in the Git checkout at `repo`,
    /// except in folders whose name starts with a dot.
    ///
    /// The files come from the commit, so uncommitted changes in the checkout
    /// have no effect.
    pub fn from_git(repo: &Path, commit: &str) -> Result<Self, EvalError> {
        let spec = format!("{commit}^{{commit}}");
        let Ok(sha) = git(repo, &["rev-parse", "--verify", "--end-of-options", &spec]) else {
            return Err(not_pinned(repo, commit, &head(repo)?));
        };
        let sha = sha.trim();
        let list = git(repo, &["ls-tree", "-r", "-z", "--name-only", sha])?;
        let mut files = Vec::new();
        for path in list.split('\0').filter(|p| is_document_path(p)) {
            let text = git(repo, &["cat-file", "blob", &format!("{sha}:{path}")])?;
            files.push((path.to_string(), text));
        }
        Self::from_files(files)
    }

    /// The documents, in path order.
    pub fn docs(&self) -> &[CorpusDoc] {
        &self.docs
    }

    /// The document with the identifier `id`.
    pub fn get(&self, id: &DocId) -> Option<&CorpusDoc> {
        self.by_id.get(id).and_then(|&k| self.docs.get(k))
    }

    /// Every edge of every document, in document order.
    pub fn edges(&self) -> impl Iterator<Item = &Edge> {
        self.docs.iter().flat_map(|d| &d.edges)
    }
}

fn is_document_path(path: &str) -> bool {
    path.split('/').all(|seg| !seg.starts_with('.'))
        && Path::new(path).extension().is_some_and(|e| e == "md")
}

fn collect(dir: &Path, prefix: &str, out: &mut Vec<(String, String)>) -> Result<(), EvalError> {
    let io = |path: &Path, source| EvalError::Io {
        path: path.display().to_string(),
        source,
    };
    for entry in std::fs::read_dir(dir).map_err(|e| io(dir, e))? {
        let entry = entry.map_err(|e| io(dir, e))?;
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        let bundle_path = format!("{prefix}{name}");
        let kind = entry.file_type().map_err(|e| io(&path, e))?;
        if kind.is_dir() && !name.starts_with('.') {
            collect(&path, &format!("{bundle_path}/"), out)?;
        } else if kind.is_file() && is_document_path(&bundle_path) {
            let text = std::fs::read_to_string(&path).map_err(|e| io(&path, e))?;
            out.push((bundle_path, text));
        }
    }
    Ok(())
}

/// Variables that point Git at a repository and win over `-C`. Git sets some
/// of them for hooks, and this repository's hooks run the tests.
const GIT_LOCATION_VARS: [&str; 6] = [
    "GIT_DIR",
    "GIT_WORK_TREE",
    "GIT_INDEX_FILE",
    "GIT_COMMON_DIR",
    "GIT_OBJECT_DIRECTORY",
    "GIT_PREFIX",
];

/// Checks that the clone at `repo` has `commit` checked out, and returns the
/// full commit. Used for a clone whose files are run or built, not read through
/// Git.
pub fn require_checkout(repo: &Path, commit: &str) -> Result<String, EvalError> {
    let at = head(repo)?;
    if at == commit {
        return Ok(at);
    }
    Err(not_pinned(repo, commit, &at))
}

fn head(repo: &Path) -> Result<String, EvalError> {
    Ok(git(repo, &["rev-parse", "HEAD"])?.trim().to_string())
}

fn not_pinned(repo: &Path, pinned: &str, at: &str) -> EvalError {
    EvalError::Gate(format!(
        "{} is at {at} and the lock pins {pinned}: fetch or check out the pinned commit",
        repo.display()
    ))
}

fn git(repo: &Path, args: &[&str]) -> Result<String, EvalError> {
    let fail = |reason: String| EvalError::Git {
        repo: repo.display().to_string(),
        reason,
    };
    let mut command = Command::new("git");
    for name in GIT_LOCATION_VARS {
        command.env_remove(name);
    }
    let out = command
        .arg("-C")
        .arg(repo)
        .args(args)
        .output()
        .map_err(|e| fail(e.to_string()))?;
    if !out.status.success() {
        return Err(fail(
            String::from_utf8_lossy(&out.stderr).trim().to_string(),
        ));
    }
    String::from_utf8(out.stdout).map_err(|e| fail(e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn doc(n: u8, rest: &str) -> String {
        format!(
            "---\nid: a1a1a1a1-0000-4000-8000-00000000000{n}\ntype: semantic\n{rest}---\n\nText.\n"
        )
    }

    #[test]
    fn resolves_within_the_corpus_and_reports_skips() {
        let rel = "relationships:\n  - type: uses\n    target: b.md\n  - type: uses\n    target: urn:mif:a1a1a1a1-0000-4000-8000-000000000009\n";
        let corpus = Corpus::from_files([
            ("x/b.md".to_string(), doc(2, "title: B\n")),
            ("x/a.md".to_string(), doc(1, rel)),
            ("README.md".to_string(), "# Plain\n".to_string()),
        ])
        .unwrap();
        assert_eq!(corpus.docs().len(), 2);
        assert_eq!(corpus.docs()[0].title, "x/a.md");
        let dst: Vec<_> = corpus.edges().map(|e| e.dst.clone()).collect();
        assert_eq!(dst, [Some(corpus.docs()[1].id.clone()), None]);
        assert_eq!(corpus.skipped[0].0, "README.md");
    }

    #[test]
    fn a_repeated_identifier_is_an_error() {
        let files = [("a.md", doc(1, "")), ("b.md", doc(1, ""))];
        let err = Corpus::from_files(files.map(|(p, t)| (p.to_string(), t))).unwrap_err();
        assert!(matches!(err, EvalError::InvalidCorpus(_)));
    }
}
