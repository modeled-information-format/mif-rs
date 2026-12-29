//! The retrieval arms that can run before the index exists: BM25, dense, and
//! hybrid (design, "Arms").

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use mif_retrieval_core::{DocId, Principal, StageTimes};
use mif_retrieval_pipeline::CONTEXT_TOKENS;
use mif_store::{
    DocumentVectors, PassageSpan, PassageVector, SearchFilter, SearchMode, SearchQuery, VectorStore,
};

use crate::bm25::Bm25;
use crate::gold::PathEdge;
use crate::vectors::{Embedded, IndexedPassage};
use crate::{Corpus, EvalError};

/// The most documents an arm returns, the largest k a metric uses.
pub const DEPTH: usize = 50;

/// One document an arm found, with its best passage.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    /// The document.
    pub doc: DocId,
    /// The heading the passage is under.
    pub heading: Option<String>,
    /// The passage.
    pub text: String,
    /// Tokens of the passage by the fixed tokenizer.
    pub tokens: usize,
}

/// What an arm returned for one question.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Ranking {
    /// The documents, best first, each once.
    pub found: Vec<Found>,
    /// The documents of the context and the tokens of each, for an arm that
    /// puts its context together itself.
    pub assembled: Option<Vec<(DocId, usize)>>,
    /// Whether the arm says that nothing answers the question.
    pub abstained: bool,
    /// What a graph arm did; `None` for an arm that uses no graph.
    pub graph: Option<GraphTrace>,
    /// How long each stage took, for an arm that says.
    pub stages: StageTimes,
}

/// What an arm is asked.
#[derive(Debug, Clone, Copy)]
pub struct Asked<'a> {
    /// The question.
    pub question: &'a str,
    /// Its vector.
    pub vector: &'a [f32],
    /// Who asks. Arms 1 to 3 know no scopes and pay no attention to it.
    pub principal: &'a Principal,
}

/// How a graph arm reached its documents.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GraphTrace {
    /// The documents the question's names were linked to.
    pub linked: BTreeMap<String, DocId>,
    /// The documents the walk started from.
    pub seeds: BTreeSet<DocId>,
    /// Every document reached, with the fewest hops from a seed.
    pub reached: BTreeMap<DocId, usize>,
    /// The edges the arm returned.
    pub edges: Vec<PathEdge>,
}

impl Ranking {
    /// The documents of the context, and the tokens of each. Of an arm that
    /// does not put it together, these are the passages, the best first, up to
    /// the first that would pass [`CONTEXT_TOKENS`].
    pub fn context(&self) -> Vec<(&DocId, usize)> {
        if let Some(assembled) = &self.assembled {
            return assembled.iter().map(|(doc, n)| (doc, *n)).collect();
        }
        let mut used = 0;
        let fits = self.found.iter().take_while(|found| {
            used += found.tokens;
            used <= CONTEXT_TOKENS
        });
        fits.map(|found| (&found.doc, found.tokens)).collect()
    }
}

/// One way of retrieving.
pub trait Arm {
    /// The arm's name in reports.
    fn name(&self) -> &'static str;

    /// Whether the arm uses the question's vector. Its latency includes
    /// embedding the question only if it does.
    fn uses_vector(&self) -> bool {
        true
    }

    /// Ranks at most [`DEPTH`] documents.
    fn rank(&self, asked: &Asked<'_>) -> Result<Ranking, EvalError>;
}

/// Arm 1: FTS5 BM25 over passage header and body.
#[derive(Debug)]
pub struct Bm25Arm {
    index: Bm25,
    tokens: Tokens,
}

impl Bm25Arm {
    /// Indexes the passages of `embedded`.
    ///
    /// The index is a new database at `path`, which may be `:memory:`.
    pub fn build(path: &Path, embedded: &Embedded) -> Result<Self, EvalError> {
        let passages = embedded.passages.iter();
        Ok(Self {
            index: Bm25::create(path, passages.map(|p| (p.doc.as_str(), p.text.as_str())))?,
            tokens: Tokens::new(&embedded.passages, |p| &p.text),
        })
    }
}

impl Bm25Arm {
    /// Opens the index at `path` for timing: its passages have no token
    /// counts.
    pub fn open(path: &Path) -> Result<Self, EvalError> {
        Ok(Self {
            index: Bm25::open(path)?,
            tokens: Tokens::default(),
        })
    }
}

impl Arm for Bm25Arm {
    fn name(&self) -> &'static str {
        "bm25"
    }

    fn uses_vector(&self) -> bool {
        false
    }

    fn rank(&self, asked: &Asked<'_>) -> Result<Ranking, EvalError> {
        let found = self.index.search(asked.question, DEPTH)?.into_iter();
        Ok(Ranking {
            found: found
                .map(|hit| self.tokens.found(hit.doc, hit.text))
                .collect(),
            ..Ranking::default()
        })
    }
}

/// The `mif-store` database that arms 2 and 3 search.
pub struct StoreIndex {
    store: VectorStore,
    tokens: Tokens,
}

impl StoreIndex {
    /// Writes a new database at `path`, then opens it for searching.
    pub fn build(
        path: &Path,
        corpus: &Corpus,
        passages: &[IndexedPassage],
    ) -> Result<Self, EvalError> {
        let store = VectorStore::open(path)?;
        let mut rest = passages;
        for doc in corpus.docs() {
            let count = rest.iter().take_while(|p| p.doc == doc.id).count();
            let (mine, others) = rest.split_at_checked(count).unwrap_or_default();
            rest = others;
            let Some(summary) = mine.first() else {
                continue;
            };
            let vectors: Vec<PassageVector<'_>> = mine.iter().map(stored).collect();
            store.upsert_document(&DocumentVectors {
                id: doc.id.as_str(),
                vector: &summary.vector,
                passages: &vectors,
                content_hash: "",
                updated_at: "",
                title: Some(&doc.title),
                ..DocumentVectors::default()
            })?;
        }
        drop(store);
        Ok(Self {
            store: VectorStore::open(path)?,
            tokens: Tokens::new(passages, |p| &p.body),
        })
    }

    /// Opens the database at `path` for timing: its passages have no token
    /// counts.
    pub fn open(path: &Path) -> Result<Self, EvalError> {
        Ok(Self {
            store: VectorStore::open(path)?,
            tokens: Tokens::default(),
        })
    }

    /// Arm 2 ([`SearchMode::Semantic`]) or arm 3 ([`SearchMode::Hybrid`]).
    pub const fn arm(&self, mode: SearchMode) -> StoreArm<'_> {
        StoreArm { index: self, mode }
    }
}

/// Arms 2 and 3: the two modes of `mif-store`.
pub struct StoreArm<'a> {
    index: &'a StoreIndex,
    mode: SearchMode,
}

fn stored(passage: &IndexedPassage) -> PassageVector<'_> {
    PassageVector {
        heading: passage.heading.as_deref(),
        vector: &passage.vector,
        text: Some(&passage.body),
        span: passage.span.map(|s| PassageSpan {
            start_char: s.start_char,
            end_char: s.end_char,
            start_line: s.start_line,
            end_line: s.end_line,
        }),
        section: None,
    }
}

impl Arm for StoreArm<'_> {
    fn name(&self) -> &'static str {
        match self.mode {
            SearchMode::Semantic => "dense",
            SearchMode::Hybrid => "hybrid",
        }
    }

    fn rank(&self, asked: &Asked<'_>) -> Result<Ranking, EvalError> {
        let matches = self.index.store.query(&SearchQuery {
            vector: asked.vector,
            text: asked.question,
            mode: self.mode,
            limit: DEPTH,
            filter: &SearchFilter::default(),
        })?;
        let mut found = Vec::with_capacity(matches.len());
        for hit in matches {
            let doc = DocId::parse(&hit.id).map_err(|e| EvalError::InvalidCorpus(e.to_string()))?;
            found.push(Found {
                heading: hit.heading,
                ..self.index.tokens.found(doc, hit.text.unwrap_or_default())
            });
        }
        Ok(Ranking {
            found,
            ..Ranking::default()
        })
    }
}

/// Token counts of the passages an arm can return, by document and text.
#[derive(Debug, Default)]
struct Tokens(BTreeMap<DocId, BTreeMap<String, usize>>);

impl Tokens {
    fn new(passages: &[IndexedPassage], text: impl Fn(&IndexedPassage) -> &String) -> Self {
        let mut counts: BTreeMap<DocId, BTreeMap<String, usize>> = BTreeMap::new();
        for passage in passages {
            counts
                .entry(passage.doc.clone())
                .or_default()
                .insert(text(passage).clone(), passage.tokens);
        }
        Self(counts)
    }

    fn found(&self, doc: DocId, text: String) -> Found {
        let known = self.0.get(&doc).and_then(|texts| texts.get(&text));
        Found {
            tokens: known.copied().unwrap_or(text.len()),
            doc,
            heading: None,
            text,
        }
    }
}
