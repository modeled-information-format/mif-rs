//! MCP server for [`mif_rh`], the compiled ontology resolution/review
//! engine for research-harness-template (rht) corpora.
//!
//! Exposes `search`, `suggest_type`, `find_similar`, and `corpus_stats` as
//! read-only MCP tools over the index `mif-rh-cli review --build-index`
//! builds. This
//! server has **no filesystem write access to `reports/`** — `suggest_type`
//! returns a ranked hypothesis for a human or agent to confirm via rht's
//! own `/ontology-review --enrich` step, never an auto-stamp. Every tool
//! failure renders as a compact RFC 9457 `application/problem+json`
//! envelope, matching `mif-mcp`'s own convention (an MCP client is
//! inherently a machine consumer).

use std::path::{Path, PathBuf};

use mif_ontology::{CalibrationConfig, SimilarityBand, band_by_score};
use mif_problem::{ProblemMeta, ToProblem};
use mif_rh::index::FindingIndex;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::transport::stdio;
use rmcp::{ServerHandler, ServiceExt, schemars, tool, tool_handler, tool_router};
use serde::Serialize;

const DEFAULT_INDEX_PATH: &str = "reports/_meta/search-index.sqlite";
const DEFAULT_REPORTS_DIR: &str = "reports";
const DEFAULT_CATALOG: &str = ".claude/enabled-packs.json";
const DEFAULT_CONFIG: &str = "harness.config.json";
const DEFAULT_CALIBRATION: &str = "reports/_meta/confidence-calibration.json";
const DEFAULT_LIMIT: usize = 10;

/// Errors reported by the `mif-rh-mcp` binary itself.
#[derive(Debug, thiserror::Error)]
enum McpError {
    /// A tool that reads the search index was called before
    /// `mif-rh-cli review` has ever built one.
    #[error("index not built at {path} — run `mif-rh-cli review` first")]
    IndexNotBuilt {
        /// The index path that does not exist.
        path: String,
    },
    /// `corpus_stats` was pointed at a reports directory that does not
    /// exist or cannot be read.
    #[error("cannot read reports directory at {path}: {source}")]
    ReportsDirMissing {
        /// The reports directory that could not be read.
        path: String,
        /// The underlying I/O error — the problem `detail` distinguishes a
        /// genuinely missing directory from a permission or I/O failure,
        /// even though the status stays a coarse 404.
        #[source]
        source: std::io::Error,
    },
    /// Loading the ontology corpus, resolving, or reading the index failed.
    #[error(transparent)]
    MifRh(#[from] mif_rh::MifRhError),
    /// The confidence-calibration artifact exists but is unusable.
    #[error(transparent)]
    Calibration(#[from] mif_ontology::OntologyError),
}

impl McpError {
    const fn meta(&self) -> ProblemMeta {
        match self {
            Self::IndexNotBuilt { .. } => ProblemMeta {
                slug: "index-not-built",
                version: "v1",
                title: "Search index has not been built yet",
                status: 404,
                exit_code: 1,
            },
            Self::ReportsDirMissing { .. } => ProblemMeta {
                slug: "reports-dir-missing",
                version: "v1",
                title: "Cannot read the reports directory",
                status: 404,
                exit_code: 1,
            },
            Self::MifRh(_) | Self::Calibration(_) => ProblemMeta {
                slug: "delegated",
                version: "v1",
                title: "Delegated error",
                status: 500,
                exit_code: 1,
            },
        }
    }
}

impl ToProblem for McpError {
    fn to_problem(&self) -> mif_problem::ProblemDetails {
        match self {
            Self::MifRh(inner) => inner.to_problem(),
            Self::Calibration(inner) => inner.to_problem(),
            Self::IndexNotBuilt { .. } => self
                .meta()
                .into_details(env!("CARGO_PKG_NAME"), self.to_string())
                .with_suggested_fix(mif_problem::SuggestedFix::new(
                    "Run `mif-rh-cli review --build-index` to build the search index, then retry.",
                    mif_problem::Applicability::MachineApplicable,
                ))
                .with_code_action(mif_problem::CodeAction::new(
                    "Build the search index",
                    "quickfix",
                    mif_problem::Applicability::MachineApplicable,
                )),
            // HasPlaceholders, not MachineApplicable: unlike IndexNotBuilt's
            // concrete runnable command, this fix carries a slot (`<topic>`,
            // the corpus root's location) the agent must fill itself.
            Self::ReportsDirMissing { .. } => self
                .meta()
                .into_details(env!("CARGO_PKG_NAME"), self.to_string())
                .with_suggested_fix(mif_problem::SuggestedFix::new(
                    "Pass `reports_dir` pointing at the reports directory itself — the one \
                     directly containing `<topic>/ontology-map.json`, conventionally \
                     `reports/` — then retry.",
                    mif_problem::Applicability::HasPlaceholders,
                ))
                .with_code_action(mif_problem::CodeAction::new(
                    "Point reports_dir at the reports directory",
                    "quickfix",
                    mif_problem::Applicability::HasPlaceholders,
                )),
        }
    }
}

fn resolve_path(given: Option<&Path>, default: &str) -> PathBuf {
    given.map_or_else(|| PathBuf::from(default), Path::to_path_buf)
}

fn open_index(index_path: &Path) -> Result<FindingIndex, McpError> {
    if !index_path.exists() {
        return Err(McpError::IndexNotBuilt {
            path: index_path.display().to_string(),
        });
    }
    let index = FindingIndex::open(index_path)?;
    // File existence alone no longer proves a build: mif-rh-cli paths that
    // record tier-3 misses (`review --suggest`, `suggest-type --record`)
    // create the same database without indexing any findings. An index
    // with zero findings answers every query with an empty success, which
    // reads exactly like "nothing matches" — report it as not built so the
    // caller learns to run `review --build-index` instead.
    if index.stats()?.findings == 0 {
        return Err(McpError::IndexNotBuilt {
            path: index_path.display().to_string(),
        });
    }
    Ok(index)
}

/// Parameters for the `search` tool.
#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
struct SearchParams {
    /// The full-text query.
    query: String,
    /// Maximum number of ranked results to return. Defaults to 10.
    limit: Option<usize>,
    /// Path to the search index. Defaults to
    /// `reports/_meta/search-index.sqlite`.
    index_path: Option<PathBuf>,
}

/// One full-text search result.
#[derive(Debug, Serialize)]
struct SearchHit {
    finding_id: String,
    topic: String,
    snippet: String,
    score: f64,
}

/// Parameters for the `suggest_type` tool.
#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
struct SuggestTypeParams {
    /// The text to classify.
    text: String,
    /// The topic whose bound ontologies supply the candidate entity types.
    topic: String,
    /// Path to the ontology catalog. Defaults to
    /// `.claude/enabled-packs.json`.
    catalog: Option<PathBuf>,
    /// Path to the harness config. Defaults to `harness.config.json`.
    config: Option<PathBuf>,
    /// Base directory ontology catalog `source` paths resolve against.
    /// Defaults to the current directory.
    root: Option<PathBuf>,
    /// Maximum number of ranked candidates to return. Defaults to 10.
    limit: Option<usize>,
    /// Path to the confidence-calibration artifact. Defaults to
    /// `reports/_meta/confidence-calibration.json`; when absent,
    /// conservative built-in thresholds apply and results carry
    /// `calibrated: false`.
    calibration: Option<PathBuf>,
}

/// Parameters for the `find_similar` tool.
#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
struct FindSimilarParams {
    /// The text to find similar findings for.
    text: String,
    /// Maximum number of ranked results to return. Defaults to 10.
    limit: Option<usize>,
    /// A finding id to exclude from the results (e.g. the finding whose own
    /// content is the query).
    exclude_finding_id: Option<String>,
    /// Path to the search index. Defaults to
    /// `reports/_meta/search-index.sqlite`.
    index_path: Option<PathBuf>,
    /// Path to the confidence-calibration artifact. Defaults to
    /// `reports/_meta/confidence-calibration.json`; when absent,
    /// conservative built-in thresholds apply and results carry
    /// `calibrated: false`.
    calibration: Option<PathBuf>,
}

/// One similarity match, ranked by cosine similarity, across every topic
/// in the corpus.
///
/// `band` is a similarity band (`near_duplicate`/`related`/`weak`) under
/// the calibrated floors — deliberately NOT the classification tier
/// vocabulary, since similarity recall is not a classification decision.
#[derive(Debug, Serialize)]
struct SimilarityHit {
    finding_id: String,
    topic: String,
    score: f32,
    band: SimilarityBand,
    calibrated: bool,
}

/// Parameters for the `corpus_stats` tool.
#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
struct CorpusStatsParams {
    /// Root `reports/` directory. Defaults to `reports`.
    reports_dir: Option<PathBuf>,
}

/// The result of a `corpus_stats` query: the same aggregate
/// `ontology-review.sh`'s own summary line reports, read from each topic's
/// already-written `ontology-map.json` rather than a fresh classification
/// pass (this server never resolves or writes).
#[derive(Debug, Serialize)]
struct CorpusStatsResult {
    topics: u64,
    findings: u64,
    stamped: u64,
    discovery: u64,
    untyped: u64,
    invalid: u64,
}

/// Reads every `<reports_dir>/<topic>/ontology-map.json` — `reports_dir`
/// is the reports directory itself (conventionally `reports/`), not a
/// corpus root above it — and aggregates the same coverage buckets
/// `review()` computes, without re-resolving anything.
///
/// Failure semantics are deliberately asymmetric: a missing or unreadable
/// `reports_dir` ROOT is an explicit error (a misconfigured path must not
/// read as an empty corpus), while an individual topic whose
/// `ontology-map.json` is missing, unreadable, or unparsable is silently
/// skipped — an unreviewed or mid-write topic is normal corpus state, and
/// counting it as neither a topic nor an invalid finding matches
/// `ontology-review.sh`'s own tolerance. Do not "fix" either side into the
/// other's behavior.
fn corpus_stats_inner(reports_dir: &Path) -> Result<CorpusStatsResult, McpError> {
    use mif_rh::Basis;

    let mut topics = 0_u64;
    let mut findings = 0_u64;
    let mut stamped = 0_u64;
    let mut discovery = 0_u64;
    let mut untyped = 0_u64;
    let mut invalid = 0_u64;

    let entries = std::fs::read_dir(reports_dir).map_err(|source| McpError::ReportsDirMissing {
        path: reports_dir.display().to_string(),
        source,
    })?;

    for entry in entries.filter_map(Result::ok) {
        let map_path = entry.path().join("ontology-map.json");
        let Ok(contents) = std::fs::read_to_string(&map_path) else {
            continue;
        };
        let Ok(records) = serde_json::from_str::<Vec<mif_rh::MapRecord>>(&contents) else {
            continue;
        };
        topics += 1;
        for record in &records {
            findings += 1;
            match record.basis {
                _ if !record.valid => invalid += 1,
                Basis::Declared | Basis::Resolved => stamped += 1,
                Basis::Discovery => discovery += 1,
                Basis::Untyped => untyped += 1,
                Basis::Unresolved | Basis::Ambiguous => invalid += 1,
            }
        }
    }

    Ok(CorpusStatsResult {
        topics,
        findings,
        stamped,
        discovery,
        untyped,
        invalid,
    })
}

fn search_inner(query: &str, limit: usize, index_path: &Path) -> Result<Vec<SearchHit>, McpError> {
    let index = open_index(index_path)?;
    let matches = index.search(query, limit)?;
    Ok(matches
        .into_iter()
        .map(|m| SearchHit {
            finding_id: m.finding_id,
            topic: m.topic,
            snippet: m.snippet,
            score: m.score,
        })
        .collect())
}

fn find_similar_inner(
    text: &str,
    limit: usize,
    exclude_finding_id: Option<&str>,
    index_path: &Path,
    calibration_path: &Path,
) -> Result<Vec<SimilarityHit>, McpError> {
    let index = open_index(index_path)?;
    let cal = CalibrationConfig::load_or_default(calibration_path)?;
    let calibrated = cal.governs(mif_embed::MODEL_ID);
    let embedder = mif_embed::Embedder::load().map_err(mif_rh::MifRhError::from)?;
    let vector = embedder.embed(text).map_err(mif_rh::MifRhError::from)?;
    let matches = index.find_similar(&vector, limit, exclude_finding_id)?;
    Ok(matches
        .into_iter()
        .map(|m| SimilarityHit {
            finding_id: m.finding_id,
            topic: m.topic,
            band: band_by_score(m.score, &cal),
            score: m.score,
            calibrated,
        })
        .collect())
}

/// Loads the topic's ontology context and delegates to
/// [`mif_rh::suggest_type`]: embeds `text` and every allowed entity type's
/// positive embedding document (description + aliases + exemplars), ranks
/// by cosine similarity, and annotates confidence tiers under the corpus's
/// calibration artifact. Never writes anywhere.
fn suggest_type_inner(
    text: &str,
    topic: &str,
    catalog_path: &Path,
    config_path: &Path,
    root: &Path,
    limit: usize,
    calibration_path: &Path,
) -> Result<Vec<mif_rh::TypeSuggestion>, McpError> {
    let catalog = mif_rh::Catalog::load(catalog_path)?;
    let config = mif_rh::HarnessConfig::load(config_path)?;
    let ontology_packs = mif_rh::ontology_pack::load_packs_via_catalog(&catalog, root)?;

    let ctx = mif_rh::ResolveContext {
        topic,
        catalog: &catalog,
        config: &config,
        ontology_packs: &ontology_packs,
    };
    let cal = CalibrationConfig::load_or_default(calibration_path)?;
    let embedder = mif_embed::Embedder::load().map_err(mif_rh::MifRhError::from)?;
    Ok(mif_rh::suggest_type(text, &ctx, &embedder, &cal, limit)?)
}

#[derive(Clone)]
struct MifRh;

// rmcp's #[tool] macro requires an instance method (&self receiver) for its
// dispatch mechanism, even though these handlers are stateless.
#[allow(clippy::unused_self)]
#[tool_router]
impl MifRh {
    #[tool(description = "Full-text search over the mif-rh finding index")]
    fn search(
        &self,
        Parameters(SearchParams {
            query,
            limit,
            index_path,
        }): Parameters<SearchParams>,
    ) -> String {
        let index_path = resolve_path(index_path.as_deref(), DEFAULT_INDEX_PATH);
        match search_inner(&query, limit.unwrap_or(DEFAULT_LIMIT), &index_path) {
            Ok(hits) => serde_json::to_string(&hits).unwrap_or_else(|_| "[]".to_string()),
            Err(error) => error.to_problem().to_json(),
        }
    }

    #[tool(
        description = "Suggest candidate entity types for a piece of text, ranked by embedding \
                        similarity to a topic's bound ontologies' entity-type embedding documents \
                        (description + aliases + exemplars), each annotated with a confidence \
                        tier (auto_classify_eligible / flag_for_review / trigger_expansion) under \
                        the corpus's calibration artifact. A hypothesis only — never writes to \
                        reports/, at any tier"
    )]
    fn suggest_type(
        &self,
        Parameters(SuggestTypeParams {
            text,
            topic,
            catalog,
            config,
            root,
            limit,
            calibration,
        }): Parameters<SuggestTypeParams>,
    ) -> String {
        let catalog_path = resolve_path(catalog.as_deref(), DEFAULT_CATALOG);
        let config_path = resolve_path(config.as_deref(), DEFAULT_CONFIG);
        let root = resolve_path(root.as_deref(), ".");
        let calibration_path = resolve_path(calibration.as_deref(), DEFAULT_CALIBRATION);
        match suggest_type_inner(
            &text,
            &topic,
            &catalog_path,
            &config_path,
            &root,
            limit.unwrap_or(DEFAULT_LIMIT),
            &calibration_path,
        ) {
            Ok(suggestions) => {
                serde_json::to_string(&suggestions).unwrap_or_else(|_| "[]".to_string())
            },
            Err(error) => error.to_problem().to_json(),
        }
    }

    #[tool(
        description = "Find findings similar to a piece of text, across every topic. Each hit \
                        carries a similarity band (near_duplicate/related/weak) under the \
                        calibrated floors — not a classification decision"
    )]
    fn find_similar(
        &self,
        Parameters(FindSimilarParams {
            text,
            limit,
            exclude_finding_id,
            index_path,
            calibration,
        }): Parameters<FindSimilarParams>,
    ) -> String {
        let index_path = resolve_path(index_path.as_deref(), DEFAULT_INDEX_PATH);
        let calibration_path = resolve_path(calibration.as_deref(), DEFAULT_CALIBRATION);
        match find_similar_inner(
            &text,
            limit.unwrap_or(DEFAULT_LIMIT),
            exclude_finding_id.as_deref(),
            &index_path,
            &calibration_path,
        ) {
            Ok(hits) => serde_json::to_string(&hits).unwrap_or_else(|_| "[]".to_string()),
            Err(error) => error.to_problem().to_json(),
        }
    }

    #[tool(description = "Aggregate ontology classification coverage across every reviewed topic")]
    fn corpus_stats(
        &self,
        Parameters(CorpusStatsParams { reports_dir }): Parameters<CorpusStatsParams>,
    ) -> String {
        let reports_dir = resolve_path(reports_dir.as_deref(), DEFAULT_REPORTS_DIR);
        match corpus_stats_inner(&reports_dir) {
            Ok(stats) => serde_json::to_string(&stats).unwrap_or_else(|_| "{}".to_string()),
            Err(error) => error.to_problem().to_json(),
        }
    }
}

// `rmcp`'s `#[tool_handler]` expands to `async` trait methods with no
// `.await`; the generated code isn't ours to change.
#[allow(clippy::unused_async_trait_impl)]
#[tool_handler(
    name = "mif-rh-mcp",
    instructions = "Search, suggest entity types for, and find similar research-harness-template \
                    findings. Read-only: never writes to reports/"
)]
impl ServerHandler for MifRh {}

/// Serves over standard input and output.
#[derive(Debug, clap::Parser)]
#[command(name = "mif-rh-mcp", version, about)]
struct Arguments {
    /// The folder for downloaded models. Defaults to the `cache_dir` in
    /// `$XDG_CONFIG_HOME/mif/config.toml`, or else `$XDG_CACHE_HOME/mif`.
    #[arg(long, value_name = "DIR")]
    cache_dir: Option<PathBuf>,
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let arguments = <Arguments as clap::Parser>::parse();
    mif_core::set_folder_arguments(mif_core::FolderSettings {
        data_dir: None,
        cache_dir: arguments.cache_dir,
    });
    let service = MifRh.serve(stdio()).await?;
    service.waiting().await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::fs;

    use mif_rh::index::IndexedFinding;

    use super::{corpus_stats_inner, find_similar_inner, search_inner};

    #[test]
    fn search_reports_index_not_built_when_absent() {
        let dir = tempfile::tempdir().unwrap();
        let index_path = dir.path().join("index.sqlite");
        let error = search_inner("anything", 10, &index_path).unwrap_err();
        assert!(matches!(error, super::McpError::IndexNotBuilt { .. }));
    }

    #[test]
    fn search_finds_matching_content_once_built() {
        let dir = tempfile::tempdir().unwrap();
        let index_path = dir.path().join("index.sqlite");
        let mut index = mif_rh::index::FindingIndex::open(&index_path).unwrap();
        index
            .rebuild(&[IndexedFinding {
                finding_id: "f-1".to_string(),
                topic: "edu".to_string(),
                content: "a great textbook about algebra".to_string(),
                vector: vec![1.0, 0.0],
            }])
            .unwrap();

        let hits = search_inner("textbook", 10, &index_path).unwrap();
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].finding_id, "f-1");
    }

    #[test]
    fn an_index_with_zero_findings_reports_not_built() {
        // Miss-recording CLI paths create the same database file without
        // indexing any findings; file existence alone must not read as
        // built, or every query would return an empty success.
        let dir = tempfile::tempdir().unwrap();
        let index_path = dir.path().join("index.sqlite");
        drop(mif_rh::index::FindingIndex::open(&index_path).unwrap());
        assert!(index_path.exists());

        let error = search_inner("anything", 10, &index_path).unwrap_err();
        assert!(matches!(error, super::McpError::IndexNotBuilt { .. }));
    }

    #[test]
    fn find_similar_reports_index_not_built_when_absent() {
        let dir = tempfile::tempdir().unwrap();
        let index_path = dir.path().join("index.sqlite");
        let calibration = dir.path().join("confidence-calibration.json");
        let error =
            find_similar_inner("anything", 10, None, &index_path, &calibration).unwrap_err();
        assert!(matches!(error, super::McpError::IndexNotBuilt { .. }));
    }

    #[test]
    fn find_similar_hits_carry_similarity_bands_and_uncalibrated_flag() {
        let Ok(embedder) = mif_embed::Embedder::load() else {
            eprintln!("skipping: embedding model unavailable in this environment");
            return;
        };
        let dir = tempfile::tempdir().unwrap();
        let index_path = dir.path().join("index.sqlite");
        let calibration = dir.path().join("absent-calibration.json");
        let vector = embedder.embed("a great textbook about algebra").unwrap();
        let mut index = mif_rh::index::FindingIndex::open(&index_path).unwrap();
        index
            .rebuild(&[IndexedFinding {
                finding_id: "f-1".to_string(),
                topic: "edu".to_string(),
                content: "a great textbook about algebra".to_string(),
                vector,
            }])
            .unwrap();

        let hits = find_similar_inner(
            "a great textbook about algebra",
            10,
            None,
            &index_path,
            &calibration,
        )
        .unwrap();
        assert_eq!(hits.len(), 1);
        // An identical text embeds identically: cosine 1.0 lands in the top
        // similarity band.
        assert_eq!(hits[0].band, mif_ontology::SimilarityBand::NearDuplicate);
        // No calibration artifact: built-in defaults, explicitly uncalibrated.
        assert!(!hits[0].calibrated);
    }

    #[test]
    fn a_malformed_calibration_artifact_is_an_explicit_error_not_a_fallback() {
        let dir = tempfile::tempdir().unwrap();
        let index_path = dir.path().join("index.sqlite");
        let mut index = mif_rh::index::FindingIndex::open(&index_path).unwrap();
        index
            .rebuild(&[IndexedFinding {
                finding_id: "f-1".to_string(),
                topic: "edu".to_string(),
                content: "anything".to_string(),
                vector: vec![1.0, 0.0],
            }])
            .unwrap();
        let calibration = dir.path().join("confidence-calibration.json");
        fs::write(&calibration, "{ not json").unwrap();

        let error = find_similar_inner("anything", 10, None, &index_path, &calibration);
        assert!(matches!(error, Err(super::McpError::Calibration(_))));
    }

    #[test]
    fn corpus_stats_aggregates_across_topics_from_ontology_map_files() {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir_all(dir.path().join("edu")).unwrap();
        fs::write(
            dir.path().join("edu/ontology-map.json"),
            r#"[
                {"finding_id":"f-1","entity_type":"title","resolved_ontology":"edu-fixture@0.1.0","basis":"resolved","valid":true},
                {"finding_id":"f-2","entity_type":null,"resolved_ontology":null,"basis":"untyped","valid":true},
                {"finding_id":"f-3","entity_type":"title","resolved_ontology":null,"basis":"unresolved","valid":false}
            ]"#,
        )
        .unwrap();

        let stats = corpus_stats_inner(dir.path()).unwrap();
        assert_eq!(stats.topics, 1);
        assert_eq!(stats.findings, 3);
        assert_eq!(stats.stamped, 1);
        assert_eq!(stats.untyped, 1);
        assert_eq!(stats.invalid, 1);
    }

    #[test]
    fn corpus_stats_on_a_missing_reports_dir_is_an_explicit_error() {
        use mif_problem::ToProblem;

        let dir = tempfile::tempdir().unwrap();
        let error = corpus_stats_inner(&dir.path().join("nonexistent")).unwrap_err();
        assert!(matches!(error, super::McpError::ReportsDirMissing { .. }));

        let problem = error.to_problem();
        assert_eq!(problem.status, 404);
        assert!(
            problem.problem_type.contains("reports-dir-missing/v1"),
            "type URI must carry the versioned slug: {}",
            problem.problem_type
        );
        assert!(problem.suggested_fix.is_some());
        assert!(!problem.code_actions.is_empty());
        // The detail carries the underlying I/O cause (F1: source retained).
        assert!(problem.detail.contains("nonexistent"));
    }

    #[test]
    fn corpus_stats_on_an_empty_reports_dir_returns_zeroes() {
        let dir = tempfile::tempdir().unwrap();
        let stats = corpus_stats_inner(dir.path()).unwrap();
        assert_eq!(stats.topics, 0);
        assert_eq!(stats.findings, 0);
        assert_eq!(stats.stamped, 0);
        assert_eq!(stats.discovery, 0);
        assert_eq!(stats.untyped, 0);
        assert_eq!(stats.invalid, 0);
    }
}
