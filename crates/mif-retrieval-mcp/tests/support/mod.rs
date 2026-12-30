//! An index of the fixture corpus, and engines for it.

use std::error::Error;
use std::path::{Path, PathBuf};

use globset::GlobSet;
use mif_ontology::CalibrationConfig;
use mif_retrieval_core::{Event, Instant, Principal};
use mif_retrieval_ingest::{
    Build, Extractor, Indexer, Ontologies, PersonalDataCheck, Reader, ScopeRules,
};
use mif_retrieval_mcp::{Engine, Settings};
use mif_retrieval_models::{Embedder, ModelError, ModelId};
use mif_retrieval_pipeline::Routing;
use mif_retrieval_store::Index;
use serde_json::{Value, json};

/// Every scope of the corpus.
pub const SCOPES: [&str; 3] = ["local/_shared", "local/board", "local/_local"];

/// Adds up the words of a text, each as one of 64 directions.
pub struct Words(ModelId);

impl Words {
    pub fn new() -> Self {
        Self(ModelId {
            repository: "test/words".to_string(),
            revision: "1".to_string(),
        })
    }
}

impl Embedder for Words {
    fn id(&self) -> &ModelId {
        &self.0
    }
    fn dims(&self) -> usize {
        64
    }
    fn count_tokens(&self, text: &str) -> usize {
        text.split_whitespace().count()
    }
    fn embed_passages(&self, texts: &[&str]) -> Result<Vec<Vec<f32>>, ModelError> {
        texts.iter().map(|text| self.embed_query(text)).collect()
    }
    fn embed_query(&self, text: &str) -> Result<Vec<f32>, ModelError> {
        let mut vector = vec![0.01; 64];
        for word in text.to_lowercase().split(|c: char| !c.is_alphanumeric()) {
            let sum = word
                .bytes()
                .fold(7_usize, |sum, b| (sum * 31 + usize::from(b)) % 8191);
            vector[sum % 64] += 1.0;
        }
        Ok(vector)
    }
}

/// A new index of the fixture corpus, for the test `name`.
pub fn index(name: &str) -> Result<PathBuf, Box<dyn Error>> {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("mcp-{name}"));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder)?;
    let file = folder.join("index.db");
    build(&file, &fixtures().join("corpus"))?;
    Ok(file)
}

/// The folder of all fixtures.
pub fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures")
}

/// Brings the index `file` up to date with the bundle at `root`, by the scope
/// rules of the fixture corpus.
pub fn build(file: &Path, root: &Path) -> Result<(), Box<dyn Error>> {
    let scopes = std::fs::read_to_string(fixtures().join("scopes.toml"))?;
    build_with(file, root, &scopes)
}

/// The same, by the scope rules `scopes`.
pub fn build_with(file: &Path, root: &Path, scopes: &str) -> Result<(), Box<dyn Error>> {
    build_at(file, root, scopes, Ontologies::default(), Instant::now())?;
    Ok(())
}

/// The same, with `ontologies` and at the instant `at`. Returns what the build
/// reports.
pub fn build_at(
    file: &Path,
    root: &Path,
    scopes: &str,
    ontologies: Ontologies,
    at: Instant,
) -> Result<Build, Box<dyn Error>> {
    let embedder = Words::new();
    let indexer = Indexer {
        reader: Reader {
            personal_data: PersonalDataCheck::Off,
        },
        extractor: Extractor {
            scopes: ScopeRules::parse(scopes, "test")?,
            ontologies,
            release: None,
            indexed_at: at,
        },
        embedder: &embedder,
        ignore: GlobSet::empty(),
        calibration: CalibrationConfig::default(),
        made_by: None,
    };
    Ok(indexer.run(root, &mut Index::open(file)?)?)
}

/// One who may read `scopes`.
pub fn principal(scopes: &[&str]) -> Result<Principal, Box<dyn Error>> {
    Ok(Principal {
        subject: "test".to_string(),
        scopes: scopes
            .iter()
            .map(|scope| scope.parse())
            .collect::<Result<_, _>>()?,
    })
}

/// An engine for `file`, asked by one who may read `scopes`.
pub fn engine(
    file: &Path,
    scopes: &[&str],
    log: impl Fn(&Event) + Send + Sync + 'static,
) -> Result<Engine, Box<dyn Error>> {
    engine_at(file, scopes, None, log)
}

/// The same, whose clock stands still at `now` when it is given.
pub fn engine_at(
    file: &Path,
    scopes: &[&str],
    now: Option<Instant>,
    log: impl Fn(&Event) + Send + Sync + 'static,
) -> Result<Engine, Box<dyn Error>> {
    Ok(Engine::new(Settings {
        file: file.to_path_buf(),
        who: principal(scopes)?,
        embedder: Box::new(Words::new()),
        reranking: Ok(None),
        routing: Routing::built_in()?,
        calibration: CalibrationConfig::default(),
        now,
        updates: mif_retrieval_mcp::Updates::default(),
        log: Box::new(log),
    })?)
}

/// Calls of every tool about the document `id`.
pub fn calls(id: &str, other: &str) -> Vec<(&'static str, Value)> {
    vec![
        (
            "search",
            json!({"query": "seed water soil policy", "limit": 50, "include_expired": true}),
        ),
        ("search", json!({"similar_to": id, "limit": 50})),
        (
            "get_concept",
            json!({"concept": id, "include": ["citations", "provenance", "entities"]}),
        ),
        (
            "read_concepts",
            json!({"concepts": [id, other], "about": other}),
        ),
        (
            "list_relationships",
            json!({"concept": id, "depth": 3, "limit": 100, "neighbor_counts": true, "include_expired": true}),
        ),
        (
            "list_relationships",
            json!({"concept": [id, other], "combine": "union"}),
        ),
        (
            "list_relationships",
            json!({"concept": id, "path_to": other}),
        ),
        (
            "expand_neighborhood",
            json!({"id": id, "depth": 2, "limit": 60, "include_text": true, "include_expired": true}),
        ),
        (
            "find_path",
            json!({"from": id, "to": other, "max_hops": 6, "include_expired": true}),
        ),
        (
            "list_dependents",
            json!({"concept": id, "old_lines": ["Water 12 litres a day."], "include_expired": true}),
        ),
        (
            "check_claims",
            json!({"answer": "It was 12 litres on 2025-02-01.", "cited": [id, other]}),
        ),
        // No sentence is checked: there is no verdict, and the answer must still
        // have the shape its schema gives.
        (
            "check_claims",
            json!({"answer": "It was a mild day. Nobody counted.", "cited": [id]}),
        ),
        ("list_changes", json!({"since": "2000-01-01", "limit": 200})),
        (
            "trace_impact",
            json!({"concept": id, "limit": 100, "include_expired": true}),
        ),
        ("find_gaps", json!({"limit": 100, "include_expired": true})),
    ]
}
