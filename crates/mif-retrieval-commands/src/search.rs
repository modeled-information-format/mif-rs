//! `mif-retrieval search`.

use std::fmt::Write;

use clap::{Args, ValueEnum};
use mif_retrieval_core::{IndexAge, Instant, Principal};
use mif_retrieval_pipeline::{DEPTH, Found, Mode, Query, Reranked, Searcher};
use mif_retrieval_store::Index;
use serde::Serialize;

use crate::open::{OpenArgs, Opened};
use crate::options::Options;
use crate::settings::{CommandError, as_json, built};

#[derive(Debug, Args)]
#[command(allow_missing_positional = true)]
pub struct SearchArgs {
    #[command(flatten)]
    open: OpenArgs,
    /// The question.
    question: String,
    /// Search what held at this date or time [default: the first date in the
    /// question, or else now].
    #[arg(long, value_name = "DATE")]
    as_of: Option<Instant>,
    /// Find documents that do not hold at that time too.
    #[arg(long)]
    include_expired: bool,
    /// Search this namespace and those below it. May be repeated.
    #[arg(long, value_name = "NAMESPACE")]
    namespace: Vec<String>,
    /// Search this entity type. May be repeated.
    #[arg(long, value_name = "TYPE")]
    entity_type: Vec<String>,
    /// Search this concept type. May be repeated.
    #[arg(long, value_name = "TYPE")]
    concept_type: Vec<String>,
    /// How to search: hybrid is by words and by meaning, semantic by meaning
    /// alone, and graph by words, by meaning, and by how documents are related.
    /// Auto is what was measured to be best for the kind of question.
    #[arg(long, value_enum, default_value_t)]
    mode: SearchMode,
    /// The most documents to show, up to 50.
    #[arg(long, default_value_t = 10)]
    limit: usize,
    /// Write the result as JSON.
    #[arg(long)]
    json: bool,
}

/// How to search.
#[derive(Debug, Clone, Copy, Default, ValueEnum)]
enum SearchMode {
    #[default]
    Auto,
    Hybrid,
    Semantic,
    Graph,
}

impl From<SearchMode> for Mode {
    fn from(mode: SearchMode) -> Self {
        match mode {
            SearchMode::Auto => Self::Auto,
            SearchMode::Hybrid => Self::Hybrid,
            SearchMode::Semantic => Self::Semantic,
            SearchMode::Graph => Self::Graph,
        }
    }
}

/// What the search found.
#[derive(Debug, Serialize)]
struct Answer {
    /// The instant it is for.
    as_of: Instant,
    /// Whether relationships between documents took part.
    graph: bool,
    /// Whether the best are in the order of a reranker.
    reranked: bool,
    /// Why they are not, when they should be.
    #[serde(skip_serializing_if = "Option::is_none")]
    rerank_problem: Option<String>,
    /// How old the index is.
    #[serde(skip_serializing_if = "Option::is_none")]
    index: Option<IndexAge>,
    documents: Vec<Document>,
}

/// A document, with its best passage.
#[derive(Debug, Serialize)]
struct Document {
    id: String,
    path: String,
    title: Option<String>,
    score: f64,
    heading: Option<String>,
    text: String,
}

impl SearchArgs {
    pub fn run(self, options: &Options) -> Result<String, CommandError> {
        if !(1..=DEPTH).contains(&self.limit) {
            return Err(CommandError::Settings(format!(
                "--limit must be from 1 to {DEPTH}"
            )));
        }
        let (folders, config) = self.open.configuration(options)?;
        let opened = self.open.open(&folders, &config)?;
        let query = Query {
            text: self.question,
            mode: self.mode.into(),
            as_of: self.as_of,
            include_expired: self.include_expired,
            namespaces: self.namespace,
            entity_types: self.entity_type,
            concept_types: self.concept_type,
        };
        let answer = searched(opened, &query, self.limit)?;
        if options.json(self.json) {
            return as_json(&answer);
        }
        let age = answer.index;
        let age = age.map(|age| built(&age.built_at.to_string(), age.age_seconds));
        Ok(describe(&answer) + &age.unwrap_or_default())
    }
}

/// The answer to `query`, with the first `limit` documents.
fn searched(opened: Opened, query: &Query, limit: usize) -> Result<Answer, CommandError> {
    let index = Index::open_read_only(&opened.file)?;
    // A server may update the index during the search.
    index.hold_build()?;
    let (reranking, problem) = match opened.reranking {
        Ok(reranking) => (reranking, None),
        // The answer is worth more than its order.
        Err(problem) => (None, Some(problem)),
    };
    let searcher = Searcher::new(&index, opened.embedder.as_ref())?
        .with_reranking(reranking.as_ref())
        .with_routing(opened.routing)
        .with_calibration(opened.calibration);
    let mut found = searcher.search(query, &opened.who, Instant::now())?;
    if let Some(problem) = problem {
        found.reranked = Reranked::Failed(problem);
    }
    answer(&index, found, &opened.who, limit)
}

fn answer(
    index: &Index,
    found: Found,
    who: &Principal,
    limit: usize,
) -> Result<Answer, CommandError> {
    let mut documents = Vec::new();
    for candidate in found.documents.into_iter().take(limit) {
        let meta = index.doc(&candidate.doc, who)?;
        let passage = index.passage(candidate.passage, who)?;
        let (Some(meta), Some(passage)) = (meta, passage) else {
            continue;
        };
        documents.push(Document {
            id: meta.id.to_string(),
            path: meta.source,
            title: meta.title,
            score: candidate.score,
            heading: passage.heading,
            text: passage.body,
        });
    }
    Ok(Answer {
        as_of: found.as_of,
        graph: found.graph.is_some(),
        reranked: found.reranked == Reranked::Yes,
        rerank_problem: match found.reranked {
            Reranked::Failed(problem) => Some(problem),
            Reranked::Yes | Reranked::Off => None,
        },
        index: index
            .index_meta()?
            .built_at
            .map(|built_at| IndexAge::at(built_at, Instant::now())),
        documents,
    })
}

/// The answer, for a person.
fn describe(answer: &Answer) -> String {
    let mut out = format!(
        "{} documents as of {}\n",
        answer.documents.len(),
        answer.as_of
    );
    if let Some(problem) = &answer.rerank_problem {
        let _ = writeln!(out, "Not reranked: {problem}");
    }
    for (place, document) in (1..).zip(&answer.documents) {
        let title = document.title.as_deref().unwrap_or(&document.id);
        let _ = write!(out, "{place:>3}. {title}\n     {}", document.path);
        if let Some(heading) = &document.heading {
            let _ = write!(out, ", {heading}");
        }
        out.push('\n');
    }
    out
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use mif_ontology::CalibrationConfig;
    use mif_retrieval_models::{ModelError, ModelId, Reranker};
    use mif_retrieval_pipeline::{Reranking, Routing};

    use super::*;
    use crate::index::tests::{fake, indexed};

    /// Writes two documents that say `word`.
    fn write(root: &Path, word: &str) {
        for (number, title) in [(1, "Pump"), (2, "Valve")] {
            let text = format!(
                "---\nid: 00000000-0000-4000-8000-{number:012}\ntype: semantic\n\
                 created: 2026-01-01T00:00:00Z\ntitle: {title}\n---\n\n# {title}\n\n\
                 The {title} is {word}.\n"
            );
            std::fs::write(root.join(format!("{title}.md")), text).unwrap();
        }
    }

    /// One during whose work a server updates the index `file` of `root`.
    struct Slow {
        id: ModelId,
        root: PathBuf,
        file: PathBuf,
    }

    impl Reranker for Slow {
        fn id(&self) -> &ModelId {
            &self.id
        }
        fn score(&self, _: &str, passages: &[&str]) -> Result<Vec<f32>, ModelError> {
            write(&self.root, "new");
            indexed(&self.root, &self.file, false).unwrap();
            Ok(vec![0.5; passages.len()])
        }
    }

    /// Else a document could have the text of another.
    #[test]
    fn an_answer_is_from_one_build_of_the_index() {
        let dir = tempfile::tempdir().unwrap();
        let (root, file) = (dir.path().join("kb"), dir.path().join("index.db"));
        std::fs::create_dir(&root).unwrap();
        write(&root, "old");
        indexed(&root, &file, false).unwrap();
        let reranker = Slow {
            id: ModelId {
                repository: "a/slow".to_string(),
                revision: "c".to_string(),
            },
            root,
            file: file.clone(),
        };
        let opened = Opened {
            file: file.clone(),
            who: Principal::implicit_local(),
            embedder: Box::new(fake(false)),
            reranking: Ok(Some(Reranking::new(Box::new(reranker), 10))),
            routing: Routing::built_in().unwrap(),
            calibration: CalibrationConfig::default(),
        };
        let query = Query {
            text: "pump valve".to_string(),
            mode: Mode::Hybrid,
            as_of: None,
            include_expired: false,
            namespaces: Vec::new(),
            entity_types: Vec::new(),
            concept_types: Vec::new(),
        };
        let answer = searched(opened, &query, 10).unwrap();
        assert!(answer.reranked, "{:?}", answer.rerank_problem);
        assert_eq!(answer.documents.len(), 2);
        for document in answer.documents {
            let title = document.title.unwrap();
            let expected = format!("The {title} is old.");
            assert!(document.text.contains(&expected), "{}", document.text);
        }
        // The build did come during the search.
        let index = Index::open_read_only(&file).unwrap();
        assert!(index.index_meta().unwrap().built_at > answer.index.map(|age| age.built_at));
    }
}
