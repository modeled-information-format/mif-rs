//! What the search models say about a corpus, kept in a committed file so that
//! `just check` runs the pipeline without a model (decision D24).
//!
//! Every entry is under the digest of the text it is about. A text that is not
//! in the file, because the corpus or the indexer changed, is an error.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use mif_retrieval_models::{Embedder, ModelError, ModelId, Reranker};
use serde::{Deserialize, Serialize};

use crate::gold::digest;
use crate::probe::Probe;
use crate::vectors::{from_bytes, to_bytes};
use crate::{EvalError, write_file};

/// The first line of the file. The vectors follow it as little-endian `f32`.
#[derive(Debug, Serialize, Deserialize)]
struct Header {
    model: ModelName,
    probe: Probe,
    dim: usize,
    reranker: Option<ModelName>,
    tokens: BTreeMap<String, usize>,
    scores: BTreeMap<String, f32>,
    vectors: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct ModelName {
    repository: String,
    revision: String,
}

impl From<&ModelId> for ModelName {
    fn from(id: &ModelId) -> Self {
        Self {
            repository: id.repository.clone(),
            revision: id.revision.clone(),
        }
    }
}

#[derive(Debug, Default)]
struct Entries {
    tokens: BTreeMap<String, usize>,
    vectors: BTreeMap<String, Vec<f32>>,
    scores: BTreeMap<String, f32>,
}

/// The answers of an embedder and, when one is used, a reranker.
pub struct Recorded {
    embedder: ModelId,
    dims: usize,
    reranker: Option<ModelId>,
    model: Option<Arc<dyn Embedder>>,
    /// What the model said about a few fixed texts when the file was made.
    probe: Option<Probe>,
    entries: Arc<Mutex<Entries>>,
    /// Whether a token count was asked for that is not recorded.
    missed: AtomicBool,
}

impl Recorded {
    /// Passes everything on to `model` and records what it says.
    pub fn recording(model: Arc<dyn Embedder>) -> Self {
        Self {
            embedder: model.id().clone(),
            dims: model.dims(),
            reranker: None,
            model: Some(model),
            probe: None,
            entries: Arc::default(),
            missed: AtomicBool::new(false),
        }
    }

    /// Reads the file at `path`, which must be of the model `embedder`.
    pub fn read(path: &Path, embedder: &ModelId) -> Result<Self, EvalError> {
        let bad = |why: &str| {
            EvalError::Config(format!(
                "{}: {why}; make it again (`just eval-cache` for the fixture's)",
                path.display()
            ))
        };
        let bytes = std::fs::read(path).map_err(|source| EvalError::Io {
            path: path.display().to_string(),
            source,
        })?;
        let (header, numbers): (Header, _) = from_bytes(&bytes).map_err(|e| bad(&e))?;
        if header.model != embedder.into() {
            return Err(bad("made with another model"));
        }
        if header.dim == 0 || numbers.len() != header.dim * header.vectors.len() {
            return Err(bad("the vectors do not match the header"));
        }
        let vectors = numbers.chunks(header.dim).map(<[f32]>::to_vec);
        Ok(Self {
            embedder: embedder.clone(),
            dims: header.dim,
            reranker: header.reranker.map(|name| ModelId {
                repository: name.repository,
                revision: name.revision,
            }),
            model: None,
            probe: Some(header.probe),
            entries: Arc::new(Mutex::new(Entries {
                tokens: header.tokens,
                vectors: header.vectors.into_iter().zip(vectors).collect(),
                scores: header.scores,
            })),
            missed: AtomicBool::new(false),
        })
    }

    /// Fails when `model` says something else now than when the file was made.
    ///
    /// Reading the file loads no model, so nothing else finds that.
    pub fn check_model(&self, model: &dyn Embedder) -> Result<(), EvalError> {
        self.probe.as_ref().map_or(Ok(()), |p| p.check(model))
    }

    /// Fails when a token count was asked for that is not recorded: counting
    /// cannot fail, so what was made of it since is wrong.
    pub fn check(&self) -> Result<(), EvalError> {
        if self.missed.load(Ordering::Relaxed) {
            return Err(unknown("token count").into());
        }
        Ok(())
    }

    /// Writes the file at `path`.
    pub fn write(&self, path: &Path) -> Result<(), EvalError> {
        let probe = match (&self.model, &self.probe) {
            (Some(model), _) => Probe::of(model.as_ref())?,
            (None, probe) => probe.clone().unwrap_or_default(),
        };
        let entries = self.entries.lock().unwrap_or_else(PoisonError::into_inner);
        let header = Header {
            model: (&self.embedder).into(),
            probe,
            dim: self.dims,
            reranker: self.reranker.as_ref().map(ModelName::from),
            tokens: entries.tokens.clone(),
            scores: entries.scores.clone(),
            vectors: entries.vectors.keys().cloned().collect(),
        };
        let bytes = to_bytes(&header, entries.vectors.values())?;
        drop(entries);
        write_file(path, &bytes)
    }

    /// A reranker that passes everything on to `model` and records what it
    /// says.
    pub fn record_reranker(&mut self, model: Box<dyn Reranker>) -> Box<dyn Reranker> {
        self.reranker = Some(model.id().clone());
        Box::new(RecordedReranker {
            id: model.id().clone(),
            model: Some(model),
            entries: Arc::clone(&self.entries),
        })
    }

    /// The reranker the file was made with, which must be `id`.
    pub fn reranker(&self, id: &ModelId) -> Result<Box<dyn Reranker>, EvalError> {
        if self.reranker.as_ref() != Some(id) {
            return Err(EvalError::Config(format!(
                "the recorded answers have no scores of {id}"
            )));
        }
        Ok(Box::new(RecordedReranker {
            id: id.clone(),
            model: None,
            entries: Arc::clone(&self.entries),
        }))
    }
}

fn unknown(what: &str) -> ModelError {
    ModelError::Config(format!(
        "the recorded answers have no {what} for a text, so the corpus or the indexer changed \
         since; make them again (`just eval-cache` for the fixture's)"
    ))
}

/// The recorded values of `keys`, or else those that `ask` gives, recorded.
fn recall<T: Clone>(
    entries: &Mutex<Entries>,
    of: impl Fn(&mut Entries) -> &mut BTreeMap<String, T>,
    keys: Vec<String>,
    ask: impl FnOnce() -> Result<Vec<T>, ModelError>,
) -> Result<Vec<T>, ModelError> {
    let lock = || entries.lock().unwrap_or_else(PoisonError::into_inner);
    let find = |map: &mut BTreeMap<String, T>| -> Option<Vec<T>> {
        keys.iter().map(|key| map.get(key).cloned()).collect()
    };
    let known = find(of(&mut lock()));
    if let Some(known) = known {
        return Ok(known);
    }
    let values = ask()?;
    of(&mut lock()).extend(keys.into_iter().zip(values.iter().cloned()));
    Ok(values)
}

impl Embedder for Recorded {
    fn id(&self) -> &ModelId {
        &self.embedder
    }

    fn dims(&self) -> usize {
        self.dims
    }

    fn count_tokens(&self, text: &str) -> usize {
        let count = recall(
            &self.entries,
            |entries| &mut entries.tokens,
            vec![digest(text, 64)],
            || {
                let model = self.model.as_ref().ok_or_else(|| unknown("token count"))?;
                Ok(vec![model.count_tokens(text)])
            },
        );
        count.map_or_else(
            |_| {
                self.missed.store(true, Ordering::Relaxed);
                text.len()
            },
            |count| count.into_iter().sum(),
        )
    }

    fn embed_passages(&self, texts: &[&str]) -> Result<Vec<Vec<f32>>, ModelError> {
        recall(
            &self.entries,
            |entries| &mut entries.vectors,
            texts.iter().map(|text| digest(text, 64)).collect(),
            || {
                let model = self.model.as_ref().ok_or_else(|| unknown("vector"))?;
                // An arm counts the tokens of any passage that it returns.
                for text in texts {
                    self.count_tokens(text);
                }
                model.embed_passages(texts)
            },
        )
    }

    /// The vectors of the gold questions are in the other cache. These are of
    /// what the pipeline makes of them, under keys of their own, since a model
    /// may embed a question in another way than a passage.
    fn embed_query(&self, text: &str) -> Result<Vec<f32>, ModelError> {
        let vectors = recall(
            &self.entries,
            |entries| &mut entries.vectors,
            vec![digest(&format!("query\0{text}"), 64)],
            || {
                let model = self.model.as_ref().ok_or_else(|| unknown("vector"))?;
                Ok(vec![model.embed_query(text)?])
            },
        )?;
        vectors.into_iter().next().ok_or_else(|| unknown("vector"))
    }
}

struct RecordedReranker {
    id: ModelId,
    model: Option<Box<dyn Reranker>>,
    entries: Arc<Mutex<Entries>>,
}

impl Reranker for RecordedReranker {
    fn id(&self) -> &ModelId {
        &self.id
    }

    fn score(&self, query: &str, passages: &[&str]) -> Result<Vec<f32>, ModelError> {
        let key = |passage: &&str| digest(&format!("{query}\n\n{passage}"), 64);
        recall(
            &self.entries,
            |entries| &mut entries.scores,
            passages.iter().map(key).collect(),
            || {
                let model = self.model.as_ref().ok_or_else(|| unknown("score"))?;
                model.score(query, passages)
            },
        )
    }
}
