//! Arms 4 to 7: the search of this repository, on the index of this repository.

use std::path::Path;

use globset::GlobSet;
use mif_ontology::CalibrationConfig;
use mif_retrieval_core::{DocId, Instant};
use mif_retrieval_graph::{FoldOptions, Graph};
use mif_retrieval_ingest::{Extractor, Indexer, Ontologies, PersonalDataCheck, Reader, ScopeRules};
use mif_retrieval_models::{Embedder, Models};
use mif_retrieval_pipeline::{
    CONTEXT_TOKENS, Candidate, Factors, Mode, Query, Reranked, Reranking, Routing, Searcher, Walk,
    assemble,
};
use mif_retrieval_store::{Index, PassageKey};

use crate::arms::{Arm, Asked, Found, GraphTrace, Ranking};
use crate::config::CorpusRules;
use crate::gold::PathEdge;
use crate::{Corpus, EvalError, write_file};

/// The arms that search it: arm 4, arms 5 to 7, and arm 4 as the router has
/// it.
pub const ARMS: [(&str, Mode, Walk); 5] = [
    ("pipeline", Mode::Hybrid, Walk::Rank),
    ("neighbors", Mode::Graph, Walk::Neighbors),
    ("graph", Mode::Graph, Walk::Rank),
    ("graph-only", Mode::Graph, Walk::Names),
    ("auto", Mode::Auto, Walk::Rank),
];

/// What phase 3 measures with and without.
#[derive(Debug, Clone)]
pub struct Setup {
    /// The damping, the weights, and what `auto` does.
    pub routing: Routing,
    /// What counts in the score of the other arms.
    pub factors: Factors,
    /// Whether a document that was replaced is put under the one that replaced
    /// it, as the server does.
    pub fold: bool,
}

impl Setup {
    /// The setup with `routing` and nothing else.
    #[must_use]
    pub fn new(routing: Routing) -> Self {
        Self {
            routing,
            factors: Factors::default(),
            fold: false,
        }
    }
}

/// The index that arms 4 to 7 search.
pub struct PipelineIndex {
    index: Index,
    now: Instant,
    bytes: u64,
    passages: usize,
    documents: usize,
}

impl PipelineIndex {
    /// Writes the files of `corpus` to `folder` and indexes them into a new
    /// index at `path`. The documents get the scopes that `rules` gives them,
    /// and questions are asked at `now`.
    pub fn build(
        path: &Path,
        folder: &Path,
        corpus: &Corpus,
        rules: &CorpusRules,
        embedder: &dyn Embedder,
        now: Instant,
    ) -> Result<Self, EvalError> {
        for (name, text) in &corpus.files {
            write_file(&folder.join(name), text.as_bytes())?;
        }
        let indexer = Indexer {
            reader: Reader {
                personal_data: PersonalDataCheck::Off,
            },
            extractor: Extractor {
                scopes: ScopeRules::parse(&rules.scopes_toml(), "the allow-list's scopes")?,
                ontologies: Ontologies::default(),
                release: None,
                indexed_at: now,
            },
            embedder,
            ignore: GlobSet::empty(),
            calibration: CalibrationConfig::default(),
        };
        let mut index = Index::open(path)?;
        let build = indexer.run(folder, &mut index)?;
        // Closing folds the write-ahead log into the file, so its size is whole.
        drop(index);
        let opened = Self::open(path, now)?;
        // All of them, since the index was new.
        Ok(Self {
            passages: build.embedded,
            documents: build.documents,
            ..opened
        })
    }

    /// Opens the index at `path`.
    pub fn open(path: &Path, now: Instant) -> Result<Self, EvalError> {
        let file = std::fs::metadata(path).map_err(|source| EvalError::Io {
            path: path.display().to_string(),
            source,
        })?;
        Ok(Self {
            index: Index::open_read_only(path)?,
            now,
            bytes: file.len(),
            passages: 0,
            documents: 0,
        })
    }

    /// How many documents were indexed, which leaves out those that are not
    /// valid; 0 for an index that was only opened.
    pub const fn documents(&self) -> usize {
        self.documents
    }

    /// How many passages were indexed; 0 for an index that was only opened.
    pub const fn passages(&self) -> usize {
        self.passages
    }

    /// The index file's size.
    pub const fn bytes(&self) -> u64 {
        self.bytes
    }

    /// Every arm that searches the index, with `reranked` when there is a
    /// `reranking`.
    pub fn arms<'a>(
        &'a self,
        embedder: &'a dyn Embedder,
        reranking: Option<&'a Reranking>,
        setup: &Setup,
    ) -> Result<Vec<Box<dyn Arm + 'a>>, EvalError> {
        let mut arms: Vec<Box<dyn Arm + 'a>> = Vec::new();
        for (name, ..) in ARMS {
            arms.push(Box::new(self.arm(name, embedder, None, setup)?));
        }
        if reranking.is_some() {
            arms.push(Box::new(self.arm("reranked", embedder, reranking, setup)?));
        }
        Ok(arms)
    }

    /// The arm `name` of [`ARMS`], or `reranked`, which is arm 4 with
    /// `reranking`.
    pub fn arm<'a>(
        &'a self,
        name: &str,
        embedder: &'a dyn Embedder,
        reranking: Option<&'a Reranking>,
        setup: &Setup,
    ) -> Result<PipelineArm<'a>, EvalError> {
        let known = ARMS
            .into_iter()
            .chain([("reranked", Mode::Hybrid, Walk::Rank)]);
        let (name, mode, walk) = known
            .into_iter()
            .find(|(known, ..)| *known == name)
            .ok_or_else(|| EvalError::Config(format!("no arm '{name}'")))?;
        let calibration: CalibrationConfig = serde_json::from_str(Models::BUILT_IN_CALIBRATION)
            .map_err(|e| EvalError::Config(e.to_string()))?;
        let calibration = if calibration.governs(&embedder.id().repository) {
            calibration
        } else {
            CalibrationConfig::default()
        };
        let searcher = Searcher::new(&self.index, embedder)?
            .with_reranking(reranking)
            .with_routing(setup.routing.clone())
            .with_factors(setup.factors)
            .with_calibration(calibration)
            .with_walk(walk);
        Ok(PipelineArm {
            index: self,
            embedder,
            searcher,
            mode,
            fold: setup.fold,
            name,
        })
    }
}

/// One of the [`ARMS`].
pub struct PipelineArm<'a> {
    index: &'a PipelineIndex,
    embedder: &'a dyn Embedder,
    searcher: Searcher<'a>,
    mode: Mode,
    fold: bool,
    name: &'static str,
}

impl PipelineArm<'_> {
    /// `documents` with each one that was replaced under the one that replaced
    /// it, where that is done.
    fn folded(&self, documents: Vec<Candidate>, graph: &Graph) -> Vec<(DocId, Option<PassageKey>)> {
        if !self.fold {
            let found = documents.into_iter().map(|c| (c.doc, Some(c.passage)));
            return found.collect();
        }
        let hits = documents.into_iter().map(|c| (c.doc, c.passage));
        let folded = graph.fold(hits.collect(), &FoldOptions::default());
        folded
            .rows
            .into_iter()
            .map(|row| (row.id, row.hit))
            .collect()
    }
}

impl Arm for PipelineArm<'_> {
    fn name(&self) -> &'static str {
        self.name
    }

    fn rank(&self, asked: &Asked<'_>) -> Result<Ranking, EvalError> {
        let query = Query {
            text: asked.question.to_string(),
            mode: self.mode,
            ..Query::default()
        };
        let who = asked.principal;
        let result = self
            .searcher
            .search_with(&query, asked.vector, who, self.index.now)?;
        // Falling back would score the search without a reranker in its name.
        if let Reranked::Failed(reason) = result.reranked {
            return Err(EvalError::Config(format!("reranking failed: {reason}")));
        }
        let (docs, edges) = self.index.index.graph(who)?;
        let graph = Graph::new(docs, edges, result.as_of);
        let documents = self.folded(result.documents, &graph);
        let count = |text: &str| self.embedder.count_tokens(text);
        let pieces = assemble(
            &self.index.index,
            &graph,
            who,
            &documents,
            CONTEXT_TOKENS,
            &count,
        )?;
        let pieces = pieces.into_iter().map(|piece| (piece.doc, piece.tokens));
        let mut found = Vec::with_capacity(documents.len());
        for (doc, key) in documents {
            let index = &self.index.index;
            let passage = match key {
                Some(key) => index.passage(key, who)?,
                // Only a version that it replaced was found: how it begins.
                None => index
                    .rows(&doc, who)?
                    .and_then(|rows| rows.passages.into_iter().next()),
            };
            let passage =
                passage.ok_or_else(|| EvalError::InvalidCorpus(format!("{doc} has no passage")))?;
            let text = passage.text();
            found.push(Found {
                doc,
                tokens: self.embedder.count_tokens(&text),
                heading: passage.heading,
                text,
            });
        }
        let graph = result.graph.map(|trace| GraphTrace {
            linked: trace
                .links
                .into_iter()
                .filter_map(|link| Some((link.mention?, link.document?)))
                .collect(),
            seeds: trace.seeds,
            reached: trace.reached,
            edges: trace
                .ties
                .into_iter()
                .map(|tie| PathEdge {
                    src: tie.source,
                    edge_type: tie.edge_type,
                    dst: tie.target,
                })
                .collect(),
        });
        Ok(Ranking {
            found,
            graph,
            assembled: Some(pieces.collect()),
            abstained: result.unsupported,
            stages: result.stages,
        })
    }
}
