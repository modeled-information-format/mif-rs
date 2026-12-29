//! Running the arms over a gold set, the report, and the stored baseline.

use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::arms::{Arm, Asked};
use crate::config::CorpusRules;
use crate::gold::{EntityLink, GoldItem, QuestionType, Review, Split, digest, to_jsonl};
use crate::metrics::{Scores, better, score};
use crate::review::ReviewRecord;
use crate::stats::{Interval, bootstrap, holm, mcnemar};
use crate::vectors::Embedded;
use crate::{Corpus, EvalError};

/// The scores of each item, by arm and item identifier.
pub type ArmScores = BTreeMap<String, BTreeMap<String, Scores>>;

/// What a run was made from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RunSource {
    /// The corpus's name.
    pub corpus: String,
    /// The pinned commit, for a corpus kept in another repository.
    pub commit: Option<String>,
    /// A digest of the gold set with the entity links it is scored on, and
    /// without the verdicts and splits, which no score depends on.
    pub gold: String,
    /// A digest of the corpus's documents.
    pub documents: String,
    /// The embedding model.
    pub model: String,
    /// The model files' commit.
    pub revision: Option<String>,
    /// How the `reranked` arm reranks, when there is one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reranking: Option<Reranking>,
}

/// What an arm that reranks was run with.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Reranking {
    /// The reranking model and its commit.
    pub model: String,
    /// How many documents it reranks.
    pub candidates: usize,
}

impl RunSource {
    /// The source of a run over `items` with the vectors of `embedded`.
    pub fn new(
        corpus: &str,
        commit: Option<String>,
        documents: &Corpus,
        items: &[GoldItem],
        reviews: &[ReviewRecord],
        embedded: &Embedded,
    ) -> Result<Self, EvalError> {
        let scored: Vec<GoldItem> = items
            .iter()
            .map(|item| GoldItem {
                review: None,
                split: Split::Tuning,
                entities: accepted_links(item, reviews).to_vec(),
                ..item.clone()
            })
            .collect();
        Ok(Self {
            corpus: corpus.to_string(),
            commit,
            gold: digest(&to_jsonl(&scored)?, 64),
            documents: Embedded::source_digest(documents, &[]),
            model: embedded.model.clone(),
            revision: embedded.revision.clone(),
            reranking: None,
        })
    }
}

/// The metrics of one arm on one group of questions.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Group {
    /// The arm.
    pub arm: String,
    /// The question type.
    pub question_type: QuestionType,
    /// The split; `None` for both together.
    pub split: Option<Split>,
    /// How many questions.
    pub questions: usize,
    /// Each metric's mean over the questions it applies to.
    pub metrics: BTreeMap<String, Interval>,
}

impl Group {
    /// The group as a row of the Markdown table, when its primary metric
    /// applies to the arm.
    fn row(&self) -> Option<String> {
        let metric = self.question_type.primary_metric();
        let value = self.metrics.get(metric)?;
        let mean = |name: &str| {
            let value = self.metrics.get(name);
            value.map_or_else(|| "-".to_string(), |v| format!("{:.3}", v.mean))
        };
        Some(format!(
            "| {} | {} | {} | {metric} | {:.3} | {:.3} to {:.3} | {} | {} | {} | {} |",
            type_name(self.question_type),
            self.questions,
            self.arm,
            value.mean,
            value.low,
            value.high,
            mean("evidence-recall"),
            mean("leakage@10"),
            mean("leakage@50"),
            self.metrics
                .get("context-tokens")
                .map_or_else(|| "-".to_string(), |v| format!("{:.0}", v.mean)),
        ))
    }
}

/// One arm against another on the primary metric of a question type.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Comparison {
    /// The arm.
    pub arm: String,
    /// The arm it is compared with.
    pub against: String,
    /// The question type.
    pub question_type: QuestionType,
    /// The split; `None` for both together.
    pub split: Option<Split>,
    /// The metric.
    pub metric: String,
    /// The mean paired difference.
    pub difference: Interval,
    /// Questions the arm scores higher on.
    pub wins: usize,
    /// Questions the arm scores lower on.
    pub losses: usize,
    /// The one-sided `McNemar` p-value.
    pub p: f64,
    /// The p-value after the Holm-Bonferroni correction over the report's
    /// comparisons of the same split.
    pub p_adjusted: f64,
}

/// How long one arm takes to answer, in milliseconds.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Latency {
    /// The arm.
    pub arm: String,
    /// Questions timed.
    pub questions: usize,
    /// The median over the questions of each one's median of five runs.
    pub warm_p50: f64,
    /// The 95th percentile of the same.
    pub warm_p95: f64,
    /// The median time of a new process that opens the index, loads the model
    /// when the arm uses it, and answers one question.
    pub cold_p50: f64,
    /// The 95th percentile of the same.
    pub cold_p95: f64,
    /// The median warm time of each stage, for an arm that says.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub stages: BTreeMap<String, f64>,
}

/// What building took.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BuildCost {
    /// Documents indexed.
    pub documents: usize,
    /// Passages indexed.
    pub passages: usize,
    /// Splitting, embedding, and storing, in seconds per 1,000 documents.
    pub seconds_per_1000: f64,
    /// The index file's size, in mebibytes per 1,000 documents.
    pub mebibytes_per_1000: f64,
}

/// One evaluation run.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RunReport {
    /// What it was made from.
    pub source: RunSource,
    /// The plugin's commit, when a clone was given.
    pub plugin: Option<String>,
    /// The machine, when latency was measured.
    pub machine: Option<String>,
    /// The metrics.
    pub groups: Vec<Group>,
    /// The comparisons.
    pub comparisons: Vec<Comparison>,
    /// The latencies, when measured.
    pub latency: Vec<Latency>,
    /// The build cost, when measured.
    pub build: Option<BuildCost>,
    /// Gates that passed.
    pub passed: Vec<String>,
    /// Gates that failed.
    pub failed: Vec<String>,
}

/// Runs `arm` on every item and scores it.
pub fn run_arm(
    arm: &dyn Arm,
    corpus: &Corpus,
    rules: &CorpusRules,
    items: &[GoldItem],
    reviews: &[ReviewRecord],
    embedded: &Embedded,
) -> Result<BTreeMap<String, Scores>, EvalError> {
    let mut scores = BTreeMap::new();
    for item in items {
        let vector = embedded.questions.get(&item.question).ok_or_else(|| {
            EvalError::Config(format!("no vector for the question '{}'", item.question))
        })?;
        let ranking = arm.rank(&Asked {
            question: &item.question,
            vector,
            principal: &item.principal,
        })?;
        let links = accepted_links(item, reviews);
        scores.insert(item.id.clone(), score(item, links, &ranking, corpus, rules));
    }
    Ok(scores)
}

fn accepted_links<'a>(item: &'a GoldItem, reviews: &'a [ReviewRecord]) -> &'a [EntityLink] {
    reviews
        .iter()
        .find(|r| !r.stale && r.verdict == Review::Accept && r.item.id == item.id)
        .map_or(&item.entities, |r| &r.accepted_links)
}

/// The groups a report covers: each question type, in both splits together
/// and in each.
fn grouped(items: &[GoldItem]) -> BTreeMap<(QuestionType, Option<Split>), Vec<&GoldItem>> {
    let mut groups: BTreeMap<_, Vec<&GoldItem>> = BTreeMap::new();
    for item in items {
        for split in [None, Some(item.split)] {
            groups
                .entry((item.question_type, split))
                .or_default()
                .push(item);
        }
    }
    groups
}

/// The report's metrics and its comparisons of each `(arm, against)` pair.
pub fn summarize(
    items: &[GoldItem],
    scores: &ArmScores,
    pairs: &[(&str, &str)],
) -> (Vec<Group>, Vec<Comparison>) {
    let grouped = grouped(items);
    let mut groups = Vec::new();
    for (arm, by_item) in scores {
        for ((question_type, split), members) in &grouped {
            let mut values: BTreeMap<String, Vec<f64>> = BTreeMap::new();
            let of_members = members.iter().filter_map(|i| by_item.get(&i.id)).flatten();
            for (metric, value) in of_members {
                values.entry(metric.clone()).or_default().push(*value);
            }
            groups.push(Group {
                arm: arm.clone(),
                question_type: *question_type,
                split: *split,
                questions: members.len(),
                metrics: values
                    .into_iter()
                    .map(|(metric, values)| (metric, bootstrap(&values)))
                    .collect(),
            });
        }
    }
    let mut comparisons = Vec::new();
    for ((question_type, split), members) in &grouped {
        let metric = question_type.primary_metric();
        for (arm, against) in pairs {
            let Some((a, b)) = scores.get(*arm).zip(scores.get(*against)) else {
                continue;
            };
            let of = |scores: &BTreeMap<String, Scores>, id: &str| -> Option<f64> {
                scores.get(id)?.get(metric).copied()
            };
            let differences: Vec<f64> = members
                .iter()
                .filter_map(|i| Some(of(a, &i.id)? - of(b, &i.id)?))
                .collect();
            let wins = differences.iter().filter(|d| **d > 0.0).count();
            let losses = differences.iter().filter(|d| **d < 0.0).count();
            comparisons.push(Comparison {
                arm: (*arm).to_string(),
                against: (*against).to_string(),
                question_type: *question_type,
                split: *split,
                metric: metric.to_string(),
                difference: bootstrap(&differences),
                wins,
                losses,
                p: mcnemar(wins, losses),
                p_adjusted: 1.0,
            });
        }
    }
    for split in [None, Some(Split::Tuning), Some(Split::HeldOut)] {
        let mut family: Vec<&mut Comparison> = comparisons
            .iter_mut()
            .filter(|c| c.split == split)
            .collect();
        let raw: Vec<f64> = family.iter().map(|c| c.p).collect();
        for (comparison, adjusted) in family.iter_mut().zip(holm(&raw)) {
            comparison.p_adjusted = adjusted;
        }
    }
    (groups, comparisons)
}

/// The stored scores a later run must not fall below (Requirement 14.3).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Baseline {
    /// What the scores were made from.
    pub source: RunSource,
    /// The owner decision that set or last changed this baseline
    /// (Requirement 14.4).
    pub decision: String,
    /// The items, in the order of the scores.
    pub items: Vec<String>,
    /// By arm and metric, each item's score, or `None` where the metric does
    /// not apply.
    pub scores: BTreeMap<String, BTreeMap<String, Vec<Option<f64>>>>,
}

impl Baseline {
    /// The baseline of a run.
    pub fn new(
        source: RunSource,
        decision: &str,
        items: &[GoldItem],
        scores: &ArmScores,
    ) -> Result<Self, EvalError> {
        if decision.trim().is_empty() {
            return Err(EvalError::Config(
                "a baseline changes only by a recorded owner decision".to_string(),
            ));
        }
        Ok(Self {
            source,
            decision: decision.to_string(),
            items: items.iter().map(|item| item.id.clone()).collect(),
            scores: scores
                .iter()
                .map(|(arm, by_item)| (arm.clone(), by_metric(items, by_item)))
                .collect(),
        })
    }

    /// Reads the baseline file at `path`.
    pub fn read(path: &Path) -> Result<Self, EvalError> {
        let text = std::fs::read_to_string(path).map_err(|source| EvalError::Io {
            path: path.display().to_string(),
            source,
        })?;
        serde_json::from_str(&text)
            .map_err(|e| EvalError::Config(format!("{}: {e}", path.display())))
    }

    /// Writes the baseline file at `path`.
    pub fn write(&self, path: &Path) -> Result<(), EvalError> {
        let mut text = serde_json::to_string(self).map_err(|e| EvalError::Config(e.to_string()))?;
        text.push('\n');
        crate::write_file(path, text.as_bytes())
    }

    /// The regression gate: `(passed, failed)`. A metric of an arm and question
    /// type fails when the 95% interval of the paired difference from the
    /// baseline lies wholly on the worse side of zero (Requirement 14.3).
    ///
    /// Fails outright when the run and the baseline cover different documents
    /// or questions, since a difference would then mean nothing.
    pub fn check(
        &self,
        source: &RunSource,
        items: &[GoldItem],
        scores: &ArmScores,
    ) -> Result<(Vec<String>, Vec<String>), EvalError> {
        // An arm the baseline does not have is reported and not held to it, so
        // neither is how it reranks.
        let mut source = source.clone();
        if self.source.reranking.is_none() {
            source.reranking = None;
        }
        if self.source != source {
            return Err(EvalError::Gate(format!(
                "the baseline of '{}' was recorded for other documents, questions, model files, \
                 or reranking; a new one needs an owner decision",
                source.corpus
            )));
        }
        let at: BTreeMap<&str, usize> = self
            .items
            .iter()
            .enumerate()
            .map(|(i, id)| (id.as_str(), i))
            .collect();
        let grouped = grouped(items);
        let (mut passed, mut failed) = (Vec::new(), Vec::new());
        for (arm, before) in &self.scores {
            let now = scores
                .get(arm)
                .ok_or_else(|| EvalError::Gate(format!("arm '{arm}' did not run")))?;
            for ((question_type, _), members) in grouped.iter().filter(|((_, s), _)| s.is_none()) {
                let name = format!("{arm}, {}", type_name(*question_type));
                let worse = fallen(before, now, members, &at);
                let held = format!("{name}: no metric is worse than the baseline");
                passed.extend(worse.is_empty().then_some(held));
                failed.extend(worse.into_iter().map(|line| format!("{name}: {line}")));
            }
        }
        Ok((passed, failed))
    }
}

/// The metrics of one arm that are worse than `before` on `members`, or that
/// the baseline has for an item and the run does not.
fn fallen(
    before: &BTreeMap<String, Vec<Option<f64>>>,
    now: &BTreeMap<String, Scores>,
    members: &[&GoldItem],
    at: &BTreeMap<&str, usize>,
) -> Vec<String> {
    let mut lines = Vec::new();
    for (metric, old) in before {
        let Some(direction) = better(metric) else {
            continue;
        };
        let (mut differences, mut missing) = (Vec::new(), 0_usize);
        for item in members {
            let index = at.get(item.id.as_str());
            let Some(old) = index.and_then(|i| old.get(*i).copied().flatten()) else {
                continue;
            };
            match now.get(&item.id).and_then(|scores| scores.get(metric)) {
                Some(new) => differences.push(new - old),
                None => missing += 1,
            }
        }
        if missing > 0 {
            lines.push(format!("{metric} is missing for {missing} questions"));
        }
        let change = bootstrap(&differences);
        let worse = match direction {
            Ordering::Less => change.low > 0.0,
            _ => change.high < 0.0,
        };
        if worse {
            lines.push(format!(
                "{metric} changed by {:+.3} [{:+.3}, {:+.3}] from the baseline",
                change.mean, change.low, change.high
            ));
        }
    }
    lines
}

/// Each metric's scores in the order of `items`.
fn by_metric(
    items: &[GoldItem],
    by_item: &BTreeMap<String, Scores>,
) -> BTreeMap<String, Vec<Option<f64>>> {
    let names: BTreeSet<&String> = by_item.values().flat_map(BTreeMap::keys).collect();
    let score = |item: &GoldItem, metric: &String| by_item.get(&item.id)?.get(metric).copied();
    names
        .into_iter()
        .map(|metric| {
            let scores = items.iter().map(|item| score(item, metric)).collect();
            (metric.clone(), scores)
        })
        .collect()
}

pub(crate) fn type_name(question_type: QuestionType) -> String {
    serde_json::to_value(question_type)
        .ok()
        .and_then(|v| v.as_str().map(str::to_string))
        .unwrap_or_default()
}

impl RunReport {
    /// The report as Markdown, for a reader.
    pub fn to_markdown(&self) -> String {
        let mut out = String::new();
        let source = &self.source;
        let _ = writeln!(out, "# Evaluation of `{}`\n", source.corpus);
        if let Some(commit) = &source.commit {
            let _ = writeln!(out, "- Commit: `{commit}`");
        }
        let gold = source.gold.get(..12).unwrap_or(&source.gold);
        let _ = writeln!(out, "- Gold set: `{gold}`\n- Model: {}", source.model);
        if let Some(build) = &self.build {
            let _ = writeln!(
                out,
                "- Index: {} documents, {} passages, {:.0} seconds and {:.1} MiB per \
                 1,000 documents",
                build.documents, build.passages, build.seconds_per_1000, build.mebibytes_per_1000
            );
        }
        for (title, split) in [
            ("All questions", None),
            ("Held-out questions", Some(Split::HeldOut)),
        ] {
            let _ = writeln!(
                out,
                "\n## {title}\n\n| Type | Questions | Arm | Primary metric | Mean | 95% interval | \
                 Evidence recall | Leakage@10 | Leakage@50 | Context tokens |\n\
                 | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |"
            );
            let mut rows: Vec<&Group> = self.groups.iter().filter(|g| g.split == split).collect();
            rows.sort_by_key(|g| g.question_type);
            for row in rows.into_iter().filter_map(Group::row) {
                let _ = writeln!(out, "{row}");
            }
        }
        if !self.latency.is_empty() {
            let machine = self.machine.as_deref().unwrap_or("unknown machine");
            let _ = writeln!(
                out,
                "\n## Latency on {machine}\n\n| Arm | Warm median | Warm p95 | Cold median | Cold p95 |\n\
                 | --- | --- | --- | --- | --- |"
            );
        }
        for l in &self.latency {
            let _ = writeln!(
                out,
                "| {} | {:.0} ms | {:.0} ms | {:.0} ms | {:.0} ms |",
                l.arm, l.warm_p50, l.warm_p95, l.cold_p50, l.cold_p95
            );
        }
        for l in self.latency.iter().filter(|l| !l.stages.is_empty()) {
            let stages = l
                .stages
                .iter()
                .map(|(stage, ms)| format!("{stage} {ms:.1} ms"));
            let stages: Vec<String> = stages.collect();
            let _ = writeln!(
                out,
                "\nWarm median by stage, {}: {}.",
                l.arm,
                stages.join(", ")
            );
        }
        for (title, lines) in [
            ("Gates failed", &self.failed),
            ("Gates passed", &self.passed),
        ] {
            if !lines.is_empty() {
                let _ = writeln!(out, "\n## {title}\n\n- {}", lines.join("\n- "));
            }
        }
        out
    }
}
