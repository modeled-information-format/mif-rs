//! `mif-retrieval eval run`.

use std::collections::BTreeMap;
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::time::Instant;

use clap::{Args, ValueEnum};
use mif_retrieval_eval::{
    AllowList, Arm, ArmScores, Asked, Baseline, Bm25Arm, BuildCost, Corpus, Embedded, EvalError,
    GateSet, GoldItem, Latency, Measured, PipelineIndex, PluginLock, Recorded, RunReport,
    RunSource, SearchMode, Setup, StoreIndex, count, embed_corpus, percentile, read_gold,
    read_reviews, require_checkout, run_arm, summarize, write_file,
};

use mif_retrieval_core::{Instant as At, Principal, Scope, Stage, StageTimes};
use mif_retrieval_models::{Embedder, ModelError, ModelId, Models};
use mif_retrieval_pipeline::{Factors, Reranking, Routing};

use crate::eval::{gold_file, gold_lock, review_file};

#[derive(Debug, Args)]
pub struct RunArgs {
    /// The corpus: a folder, or a Git checkout when a commit is pinned.
    #[arg(long, env = "MIF_RETRIEVAL_GOLD_CORPUS")]
    corpus: PathBuf,
    /// The corpus's name in the allow-list and the lock.
    #[arg(long)]
    name: String,
    /// Index the documents of arms 4 to 7 with the ontologies in this folder.
    /// Those of the corpus itself are never read.
    #[arg(long, value_name = "FOLDER")]
    ontologies: Option<PathBuf>,
    /// A clone of the Obsidian plugin, which must be at the commit in
    /// `plugin.lock`.
    #[arg(long)]
    plugin_repo: Option<PathBuf>,
    /// Read the vectors from this cache file, and what the models say about the
    /// pipeline's passages from the one beside it that ends in `.recorded`,
    /// instead of running the models.
    #[arg(long, conflicts_with = "write_vectors")]
    vectors: Option<PathBuf>,
    /// Write those two cache files.
    #[arg(long)]
    write_vectors: Option<PathBuf>,
    /// Read the vectors of arms 1 to 3 from this cache file if it is current;
    /// otherwise say why, compute them, and write it.
    #[arg(long, conflicts_with_all = ["vectors", "write_vectors", "time"])]
    reuse_vectors: Option<PathBuf>,
    /// Record this run as the baseline, citing the owner decision behind it.
    #[arg(long, value_name = "DECISION")]
    record_baseline: Option<String>,
    /// Report the scores without a baseline to hold them to.
    #[arg(long, conflicts_with = "record_baseline")]
    no_baseline: bool,
    /// Time this many questions on each arm; needs the model.
    #[arg(long, default_value_t = 0, conflicts_with = "vectors")]
    time: usize,
    /// The embedding model, by its name in `models.toml`.
    #[arg(long, default_value = BASELINE_EMBEDDER)]
    embedder: String,
    /// The reranking model, by its name in `models.toml`.
    #[arg(long, requires = "rerank", default_value = "ms-marco-MiniLM-L-6-v2")]
    reranker: String,
    /// Add an arm that reranks this many documents of the pipeline arm.
    #[arg(long, value_name = "CANDIDATES", conflicts_with = "time")]
    rerank: Option<usize>,
    /// The gates to hold the run to besides its baseline.
    #[arg(long, value_enum)]
    gates: Option<Gates>,
    /// Write what each arm scored on each question here, for `eval adopt`.
    #[arg(long, value_name = "FILE")]
    scores: Option<PathBuf>,
    /// Write the report here, as JSON and, beside it, as Markdown.
    #[arg(long)]
    report: Option<PathBuf>,
    /// What each kind of question is searched for with [default: the built-in
    /// routing].
    #[arg(long, value_name = "FILE", conflicts_with = "time")]
    routing: Option<PathBuf>,
    /// Run the pipeline's arms, except `auto`, with this in the ranking. May be
    /// repeated.
    #[arg(long, value_enum, conflicts_with = "time")]
    switch: Vec<Switch>,
    /// The folder holding the gold sets and `baselines/`.
    #[arg(long, default_value = "eval")]
    eval_dir: PathBuf,
}

/// What phase 3 measures with and without.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
enum Switch {
    /// A document that has decayed ranks lower.
    Freshness,
    /// A less trusted document ranks lower.
    Trust,
    /// A document that was replaced is under the one that replaced it. `auto`
    /// has this too.
    Folding,
}

/// See [`GateSet`].
#[derive(Debug, Clone, Copy, ValueEnum)]
enum Gates {
    /// Those of `just check`.
    Fast,
    /// Those of every full run.
    Full,
    /// Those of a full run and the upgrade to the new index.
    #[value(name = "phase-1")]
    Phase1,
}

impl From<Gates> for GateSet {
    fn from(gates: Gates) -> Self {
        match gates {
            Gates::Fast => Self::Fast,
            Gates::Full => Self::Full,
            Gates::Phase1 => Self::Phase1,
        }
    }
}

/// The model the phase 0 baselines were made with.
const BASELINE_EMBEDDER: &str = "all-MiniLM-L6-v2";

/// The arms and what each is compared with.
const PAIRS: [(&str, &str); 8] = [
    ("hybrid", "bm25"),
    ("hybrid", "dense"),
    ("pipeline", "hybrid"),
    ("reranked", "pipeline"),
    ("neighbors", "pipeline"),
    ("graph", "pipeline"),
    ("graph-only", "pipeline"),
    ("auto", "pipeline"),
];

/// Copies the definitions in the folder `from` to the folder `to`.
fn copy_ontologies(from: &Path, to: &Path) -> Result<(), EvalError> {
    let failed = |source| EvalError::Io {
        path: from.display().to_string(),
        source,
    };
    let mut copied = 0;
    for entry in std::fs::read_dir(from).map_err(failed)? {
        let path = entry.map_err(failed)?.path();
        let is_yaml = |ending| ending == "yaml" || ending == "yml";
        let Some(name) = path
            .file_name()
            .filter(|_| path.extension().is_some_and(is_yaml))
        else {
            continue;
        };
        write_file(&to.join(name), &std::fs::read(&path).map_err(failed)?)?;
        copied += 1;
    }
    if copied == 0 {
        let reason = "there is no .yaml or .yml file in it";
        return Err(failed(std::io::Error::new(ErrorKind::NotFound, reason)));
    }
    Ok(())
}

/// The built-in models with `name` as the embedder.
pub fn models(name: &str) -> Result<Models, ModelError> {
    Models::built_in()?.with_embedder(name)
}

impl RunArgs {
    pub fn run(self) -> Result<String, EvalError> {
        let lock = gold_lock(&self.eval_dir)?;
        let locked = lock.corpus(&self.name)?;
        let allow_list = AllowList::load(&self.eval_dir.join("allow-list.toml"))?;
        let rules = allow_list.rules(&self.name)?;
        let corpus = match &locked.commit {
            Some(commit) => Corpus::from_git(&self.corpus, commit)?,
            None => Corpus::from_dir(&self.corpus)?,
        };
        let items = read_gold(&gold_file(&self.eval_dir, &self.name, locked))?;
        let reviews = read_reviews(&review_file(&self.eval_dir, &self.name))?;
        let plugin = self.plugin()?;

        let model = self.load()?;
        let embedded = self.embed(&corpus, &items, model.as_deref())?;
        let scratch = Scratch::new()?;
        let store = StoreIndex::build(&scratch.0.join(STORE), &corpus, &embedded.passages)?;
        let mut recorded = self.recorded(model.clone())?;
        let start = Instant::now();
        let file = scratch.0.join(PIPELINE);
        let folder = scratch.0.join("corpus");
        if let Some(ontologies) = &self.ontologies {
            copy_ontologies(ontologies, &folder.join(".mif/ontologies"))?;
        }
        let index = PipelineIndex::build(&file, &folder, &corpus, rules, &recorded, locked.now)?;
        let building = millis(start);
        let (reranker, reranking) = self.reranking(&mut recorded)?.unzip();
        let mut arms: Vec<Box<dyn Arm + '_>> = vec![
            Box::new(Bm25Arm::build(&scratch.0.join(BM25), &embedded)?),
            Box::new(store.arm(SearchMode::Semantic)),
            Box::new(store.arm(SearchMode::Hybrid)),
        ];
        arms.extend(index.arms(&recorded, reranking.as_ref(), &self.setup()?)?);
        let thousands = count(index.documents().max(1)) / 1_000.0;
        let build = self.vectors.is_none().then(|| BuildCost {
            documents: index.documents(),
            passages: index.passages(),
            seconds_per_1000: building / 1_000.0 / thousands,
            mebibytes_per_1000: mebibytes(index.bytes()) / thousands,
        });

        let mut scores = ArmScores::new();
        for arm in &arms {
            let by_item = run_arm(arm.as_ref(), &corpus, rules, &items, &reviews, &embedded)?;
            scores.insert(arm.name().to_string(), by_item);
        }
        recorded.check()?;
        let mut source = RunSource::new(
            &self.name,
            locked.commit.clone(),
            &corpus,
            &items,
            &reviews,
            &embedded,
        )?;
        source.reranking =
            reranker
                .zip(self.rerank)
                .map(|(model, candidates)| mif_retrieval_eval::Reranking {
                    model: model.to_string(),
                    candidates,
                });
        if let Some(path) = &self.write_vectors {
            recorded.write(&path.with_extension(RECORDED))?;
        }
        let (mut passed, mut failed) = self.baseline(&source, &items, &scores)?;
        let (groups, comparisons) = summarize(&items, &scores, &PAIRS);
        let mut latency = Vec::new();
        if let Some(model) = model.as_ref().filter(|_| self.time > 0) {
            for arm in &arms {
                latency.push(self.time(
                    arm.as_ref(),
                    model.as_ref(),
                    &items,
                    &scratch.0,
                    locked.now,
                )?);
            }
        }
        if let Some(gates) = self.gates {
            let (held, missed) = GateSet::from(gates).check(&Measured {
                items: &items,
                scores: &scores,
                comparisons: &comparisons,
                latency: &latency,
                build: build.as_ref(),
            });
            passed.extend(held);
            failed.extend(missed);
        }
        let report = RunReport {
            source,
            plugin,
            machine: (!latency.is_empty())
                .then(|| format!("{} {}", std::env::consts::OS, std::env::consts::ARCH)),
            groups,
            comparisons,
            latency,
            build,
            passed,
            failed,
        };
        self.finish(&report)
    }

    /// What the pipeline's arms run with.
    fn setup(&self) -> Result<Setup, EvalError> {
        let routing = match &self.routing {
            None => Routing::built_in()?,
            Some(path) => {
                let text = std::fs::read_to_string(path).map_err(|source| EvalError::Io {
                    path: path.display().to_string(),
                    source,
                })?;
                Routing::parse(&text)?
            },
        };
        let switched = |switch| self.switch.contains(&switch);
        Ok(Setup {
            routing,
            factors: Factors {
                freshness: switched(Switch::Freshness),
                trust: switched(Switch::Trust),
            },
            fold: switched(Switch::Folding),
        })
    }

    /// The commit of the plugin's clone, when one is given.
    fn plugin(&self) -> Result<Option<String>, EvalError> {
        let Some(repo) = &self.plugin_repo else {
            return Ok(None);
        };
        let pinned = PluginLock::load(&self.eval_dir.join("plugin.lock"))?;
        require_checkout(repo, &pinned.commit).map(Some)
    }

    /// Records the run as the baseline, or else holds it to the one there is:
    /// what passed and what failed.
    fn baseline(
        &self,
        source: &RunSource,
        items: &[GoldItem],
        scores: &ArmScores,
    ) -> Result<(Vec<String>, Vec<String>), EvalError> {
        if let Some(file) = &self.scores {
            Baseline::new(source.clone(), "none: one run", items, scores)?.write(file)?;
        }
        let file = format!("{}.json", self.name);
        let file = self.eval_dir.join("baselines").join(file);
        if let Some(decision) = &self.record_baseline {
            Baseline::new(source.clone(), decision, items, scores)?.write(&file)?;
        } else if !self.no_baseline {
            return Baseline::read(&file)?.check(source, items, scores);
        }
        Ok((Vec::new(), Vec::new()))
    }

    /// Writes the report, and fails when a gate did.
    fn finish(&self, report: &RunReport) -> Result<String, EvalError> {
        let text = report.to_markdown();
        if let Some(path) = &self.report {
            let json =
                serde_json::to_vec_pretty(report).map_err(|e| EvalError::Config(e.to_string()))?;
            write_file(path, &json)?;
            write_file(&path.with_extension("md"), text.as_bytes())?;
        }
        if report.failed.is_empty() {
            return Ok(text);
        }
        Err(EvalError::Gate(report.failed.join("; ")))
    }

    /// What the embedder says about the passages of the pipeline: read when the
    /// vectors are, and otherwise `model` itself.
    fn recorded(&self, model: Option<Arc<dyn Embedder>>) -> Result<Recorded, EvalError> {
        match (&self.vectors, model) {
            (None, Some(model)) => Ok(Recorded::recording(model)),
            (Some(path), _) => {
                let models = models(&self.embedder)?;
                let id = models.selected_embedder()?.id();
                Recorded::read(&path.with_extension(RECORDED), id)
            },
            (None, None) => Err(EvalError::Config("no embedder is loaded".to_string())),
        }
    }

    /// The reranking and its model, when an arm reranks.
    fn reranking(
        &self,
        recorded: &mut Recorded,
    ) -> Result<Option<(ModelId, Reranking)>, EvalError> {
        let Some(candidates) = self.rerank else {
            return Ok(None);
        };
        let models = Models::built_in()?.with_reranker(&self.reranker)?;
        let id = models.selected_reranker()?.id().clone();
        let reranker = if self.vectors.is_some() {
            recorded.reranker(&id)?
        } else {
            recorded.record_reranker(models.load_reranker()?)
        };
        Ok(Some((id, Reranking::new(reranker, candidates))))
    }

    /// The embedder, unless what it says is read from files.
    fn load(&self) -> Result<Option<Arc<dyn Embedder>>, EvalError> {
        if self.vectors.is_some() {
            return Ok(None);
        }
        Ok(Some(Arc::from(models(&self.embedder)?.load_embedder()?)))
    }

    /// The vectors, computed with `model` or read from a cache.
    fn embed(
        &self,
        corpus: &Corpus,
        items: &[GoldItem],
        model: Option<&dyn Embedder>,
    ) -> Result<Embedded, EvalError> {
        if let Some(path) = &self.vectors {
            let models = models(&self.embedder)?;
            return Embedded::read(path, corpus, items, models.selected_embedder()?.id());
        }
        let model = model.ok_or_else(|| EvalError::Config("no embedder is loaded".to_string()))?;
        if let Some(path) = &self.reuse_vectors {
            match Embedded::reuse(path, corpus, items, model) {
                Ok(kept) => return Ok(kept),
                // The first run makes the file.
                Err(EvalError::Io { source, .. }) if source.kind() == ErrorKind::NotFound => {},
                Err(why) => {
                    let _ = writeln!(
                        std::io::stderr(),
                        "The vectors in {} are not reused, and are computed again now: {why}",
                        path.display()
                    );
                },
            }
        }
        let passages = embed_corpus(corpus, model)?;
        let embedded = Embedded::compute(corpus, items, passages, model)?;
        if let Some(path) = self.write_vectors.as_ref().or(self.reuse_vectors.as_ref()) {
            embedded.write(path)?;
        }
        Ok(embedded)
    }

    /// Times `arm` on `self.time` questions spread over the gold set. A question's
    /// time includes embedding it when the arm needs that, as a caller would wait
    /// for that too.
    fn time(
        &self,
        arm: &dyn Arm,
        embedder: &dyn Embedder,
        items: &[GoldItem],
        indexes: &Path,
        now: At,
    ) -> Result<Latency, EvalError> {
        let step = (items.len() / self.time).max(1);
        let mut stages: BTreeMap<String, Vec<f64>> = BTreeMap::new();
        let mut once = |item: &GoldItem, counts: bool| -> Result<f64, EvalError> {
            let mut times = StageTimes::default();
            let start = Instant::now();
            let vector = if arm.uses_vector() {
                times.time(Stage::Embed, || embedder.embed_query(&item.question))?
            } else {
                Vec::new()
            };
            let ranking = arm.rank(&asked(&item.question, &vector, &item.principal))?;
            let took = millis(start);
            // Only an arm that times its stages is reported by stage.
            if !counts || ranking.stages.0.is_empty() {
                return Ok(took);
            }
            for (stage, ms) in times.0.into_iter().chain(ranking.stages.0) {
                stages.entry(stage.to_string()).or_default().push(ms);
            }
            Ok(took)
        };
        let (mut warm, mut cold) = (Vec::new(), Vec::new());
        for item in items.iter().step_by(step).take(self.time) {
            cold.push(cold_start(arm.name(), &self.embedder, item, indexes, now)?);
            once(item, false)?;
            let mut runs = (0..5)
                .map(|_| once(item, true))
                .collect::<Result<Vec<_>, _>>()?;
            warm.push(percentile(&mut runs, 50));
        }
        Ok(Latency {
            arm: arm.name().to_string(),
            questions: warm.len(),
            warm_p50: percentile(&mut warm, 50),
            warm_p95: percentile(&mut warm, 95),
            cold_p50: percentile(&mut cold, 50),
            cold_p95: percentile(&mut cold, 95),
            stages: stages
                .into_iter()
                .map(|(stage, mut times)| (stage, percentile(&mut times, 50)))
                .collect(),
        })
    }
}

const fn asked<'a>(question: &'a str, vector: &'a [f32], principal: &'a Principal) -> Asked<'a> {
    Asked {
        question,
        vector,
        principal,
    }
}

/// Times a new process that answers the question of `item` with `arm` from the files in
/// `indexes`. The system's file cache is warm, so this is the cost of starting
/// the program, not of reading a cold disk.
fn cold_start(
    arm: &str,
    embedder: &str,
    item: &GoldItem,
    indexes: &Path,
    now: At,
) -> Result<f64, EvalError> {
    let failed = |source| EvalError::Io {
        path: "the process that times a cold start".to_string(),
        source,
    };
    let program = std::env::current_exe().map_err(failed)?;
    let start = Instant::now();
    let output = Command::new(program)
        .args(["eval", "cold", "--arm", arm, "--embedder", embedder])
        .args(["--question", &item.question, "--now", &now.to_string()])
        .arg("--scopes")
        .args(item.principal.scopes.iter().map(Scope::to_string))
        .arg("--indexes")
        .arg(indexes)
        .output()
        .map_err(failed)?;
    let elapsed = millis(start);
    if output.status.success() {
        return Ok(elapsed);
    }
    let text = String::from_utf8_lossy(&output.stderr);
    Err(EvalError::Config(format!("timing a cold start: {text}")))
}

/// The index files in the scratch folder.
const STORE: &str = "index.db";
const BM25: &str = "bm25.db";
const PIPELINE: &str = "pipeline.db";
/// The extension of the file with what the models said.
const RECORDED: &str = "recorded";

#[derive(Debug, Args)]
pub struct ColdArgs {
    /// The arm.
    #[arg(long)]
    arm: String,
    /// The embedding model.
    #[arg(long)]
    embedder: String,
    /// The question.
    #[arg(long)]
    question: String,
    /// The scopes of who asks.
    #[arg(long, num_args = 1..)]
    scopes: Vec<Scope>,
    /// When it is asked.
    #[arg(long, value_parser = At::parse)]
    now: At,
    /// The folder of index files a run wrote.
    #[arg(long)]
    indexes: PathBuf,
}

impl ColdArgs {
    pub fn run(self) -> Result<String, EvalError> {
        let who = Principal {
            subject: "local".to_string(),
            scopes: self.scopes.into_iter().collect(),
        };
        let at = |file: &str| self.indexes.join(file);
        if self.arm == "bm25" {
            Bm25Arm::open(&at(BM25))?.rank(&asked(&self.question, &[], &who))?;
            return Ok(String::new());
        }
        let embedder = models(&self.embedder)?.load_embedder()?;
        let vector = embedder.embed_query(&self.question)?;
        let asked = asked(&self.question, &vector, &who);
        match self.arm.as_str() {
            "dense" => StoreIndex::open(&at(STORE))?
                .arm(SearchMode::Semantic)
                .rank(&asked)?,
            "hybrid" => StoreIndex::open(&at(STORE))?
                .arm(SearchMode::Hybrid)
                .rank(&asked)?,
            name => {
                let index = PipelineIndex::open(&at(PIPELINE), self.now)?;
                let setup = Setup::new(Routing::built_in()?);
                index
                    .arm(name, embedder.as_ref(), None, &setup)?
                    .rank(&asked)?
            },
        };
        Ok(String::new())
    }
}

fn mebibytes(bytes: u64) -> f64 {
    count(usize::try_from(bytes / 1_024).unwrap_or(usize::MAX)) / 1_024.0
}

/// A folder of this process's own, removed when dropped.
pub struct Scratch(pub PathBuf);

impl Scratch {
    pub fn new() -> Result<Self, EvalError> {
        let path = std::env::temp_dir().join(format!("mif-retrieval-eval-{}", std::process::id()));
        std::fs::create_dir(&path).map_err(|source| EvalError::Io {
            path: path.display().to_string(),
            source,
        })?;
        Ok(Self(path))
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        // A leftover temporary folder is harmless, and drop cannot report it.
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn millis(start: Instant) -> f64 {
    start.elapsed().as_secs_f64() * 1_000.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ontologies_of_a_folder_are_copied_and_nothing_else() {
        let scratch = Scratch::new().unwrap();
        let (from, to) = (scratch.0.join("from"), scratch.0.join("to"));
        write_file(&from.join("README.md"), b"no").unwrap();
        let error = copy_ontologies(&from, &to).unwrap_err().to_string();
        assert!(error.contains(&from.display().to_string()), "{error}");
        write_file(&from.join("a.ontology.yaml"), b"yes").unwrap();
        copy_ontologies(&from, &to).unwrap();
        assert_eq!(std::fs::read(to.join("a.ontology.yaml")).unwrap(), b"yes");
        assert!(!to.join("README.md").exists());
    }
}
