//! For which questions the graph takes part: the adoption gate of phase 3
//! (design, "Gates", decisions D33 and D34).

use std::collections::BTreeMap;
use std::fmt::Write;

use serde::Serialize;

use crate::gold::{GoldItem, QuestionType, Split};
use crate::report::{Baseline, type_name};
use crate::stats::{Interval, bootstrap, holm, mcnemar, mean};

/// The arm that a graph arm must beat.
const AGAINST: &str = "pipeline";
/// The graph arms.
const GRAPH: [&str; 3] = ["neighbors", "graph", "graph-only"];
/// The question types that may go to the graph. A factual lookup never does
/// (Requirement 8.4).
const TYPES: [QuestionType; 3] = [
    QuestionType::MultiHop,
    QuestionType::Temporal,
    QuestionType::Aggregate,
];
/// How much better an arm must be, and how surely.
const GAIN: f64 = 0.05;
const ALPHA: f64 = 0.05;

/// The scores of one corpus.
pub struct Scored {
    /// Its questions.
    pub items: Vec<GoldItem>,
    /// What each arm scored on them.
    pub scores: Baseline,
}

/// Whether an arm passed for a question type.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Adoption {
    /// The arm.
    pub arm: String,
    /// The question type.
    pub question_type: QuestionType,
    /// The metric.
    pub metric: String,
    /// The difference from arm 4 on the held-out questions of every corpus.
    pub difference: Interval,
    /// Questions that the arm scores higher on, and lower on.
    pub wins: usize,
    /// Questions that the arm scores lower on.
    pub losses: usize,
    /// The one-sided p-value, corrected over all the tests here.
    pub p_adjusted: f64,
    /// The mean difference on each corpus that has such questions.
    pub by_corpus: BTreeMap<String, f64>,
    /// Whether it passed.
    pub adopted: bool,
}

/// Tests every graph arm on every question type that may go to the graph, over
/// the held-out questions of `corpora` together. On `pinned`, whose documents
/// were not made for this, an arm must not be worse.
#[must_use]
pub fn adoptions(corpora: &[Scored], pinned: &str) -> Vec<Adoption> {
    let mut tests = Vec::new();
    for question_type in TYPES {
        for arm in GRAPH {
            let differences: Vec<(String, Vec<f64>)> = corpora
                .iter()
                .map(|corpus| {
                    let name = corpus.scores.source.corpus.clone();
                    (name, held_out(corpus, arm, question_type))
                })
                .filter(|(_, differences)| !differences.is_empty())
                .collect();
            let all: Vec<f64> = differences.iter().flat_map(|(_, d)| d).copied().collect();
            if all.is_empty() {
                continue;
            }
            let wins = all.iter().filter(|d| **d > 0.0).count();
            let losses = all.iter().filter(|d| **d < 0.0).count();
            let by_corpus = differences.iter().map(|(name, d)| (name.clone(), mean(d)));
            tests.push(Adoption {
                arm: arm.to_string(),
                question_type,
                metric: question_type.primary_metric().to_string(),
                difference: bootstrap(&all),
                wins,
                losses,
                p_adjusted: mcnemar(wins, losses),
                by_corpus: by_corpus.collect(),
                adopted: false,
            });
        }
    }
    let raw: Vec<f64> = tests.iter().map(|test| test.p_adjusted).collect();
    for (test, adjusted) in tests.iter_mut().zip(holm(&raw)) {
        test.p_adjusted = adjusted;
        let worse = test.by_corpus.get(pinned).is_some_and(|mean| *mean < 0.0);
        test.adopted = test.difference.mean >= GAIN && adjusted < ALPHA && !worse;
    }
    tests
}

/// How much better `arm` is than arm 4 on each held-out question of a type.
fn held_out(corpus: &Scored, arm: &str, question_type: QuestionType) -> Vec<f64> {
    let metric = question_type.primary_metric();
    let of = |arm: &str| corpus.scores.scores.get(arm)?.get(metric);
    let Some((new, old)) = of(arm).zip(of(AGAINST)) else {
        return Vec::new();
    };
    let items: BTreeMap<&str, &GoldItem> =
        corpus.items.iter().map(|i| (i.id.as_str(), i)).collect();
    let wanted = |id: &String| {
        let item = items.get(id.as_str());
        item.is_some_and(|i| i.question_type == question_type && i.split == Split::HeldOut)
    };
    let both = corpus.scores.items.iter().zip(new.iter().zip(old));
    both.filter(|(id, _)| wanted(id))
        .filter_map(|(_, (new, old))| Some((*new)? - (*old)?))
        .collect()
}

/// `tests` as Markdown, for a reader.
#[must_use]
pub fn adoptions_to_markdown(tests: &[Adoption]) -> String {
    let mut out = String::from(
        "| Questions | Arm | Metric | Difference | 95% interval | Better, worse | p (Holm) | \
         By corpus | Passed |\n| --- | --- | --- | --- | --- | --- | --- | --- | --- |\n",
    );
    for test in tests {
        let by_corpus = test.by_corpus.iter();
        let by_corpus: Vec<String> = by_corpus.map(|(c, d)| format!("{c} {d:+.3}")).collect();
        let _ = writeln!(
            out,
            "| {} | {} | {} | {:+.3} | {:+.3} to {:+.3} | {}, {} | {:.4} | {} | {} |",
            type_name(test.question_type),
            test.arm,
            test.metric,
            test.difference.mean,
            test.difference.low,
            test.difference.high,
            test.wins,
            test.losses,
            test.p_adjusted,
            by_corpus.join(", "),
            if test.adopted { "yes" } else { "no" },
        );
    }
    out
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;
    use crate::{read_gold, report::RunSource};

    /// Forty held-out questions of `corpus`, of which the graph answers
    /// `better` that arm 4 does not, and the other way round for `worse`.
    fn scored(corpus: &str, better: usize, worse: usize) -> Scored {
        let gold = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../eval/gold/fixture.jsonl");
        let mut item = read_gold(&gold).unwrap().remove(0);
        item.question_type = QuestionType::MultiHop;
        let items = (0..80).map(|n| {
            let mut item = item.clone();
            item.id = format!("{n}");
            // The tuning questions say the opposite, and do not count.
            item.split = if n < 40 {
                Split::HeldOut
            } else {
                Split::Tuning
            };
            item
        });
        let items: Vec<GoldItem> = items.collect();
        let of = |right: &dyn Fn(usize) -> bool| {
            let right = (0..80).map(|n| Some(f64::from(u8::from(right(n)))));
            let metric = QuestionType::MultiHop.primary_metric().to_string();
            BTreeMap::from([(metric, right.collect())])
        };
        let source = serde_json::json!({
            "corpus": corpus, "commit": null, "gold": "", "documents": "",
            "model": "", "revision": "",
        });
        let source: RunSource = serde_json::from_value(source).unwrap();
        let scores = Baseline {
            source,
            decision: String::new(),
            items: items.iter().map(|item| item.id.clone()).collect(),
            scores: BTreeMap::from([
                ("graph".to_string(), of(&|n| n < better)),
                ("pipeline".to_string(), of(&|n| n >= 40 - worse)),
            ]),
        };
        Scored { items, scores }
    }

    fn adopted(corpora: &[Scored]) -> bool {
        let tests = adoptions(corpora, "pinned");
        assert_eq!(tests.len(), 1);
        tests[0].adopted
    }

    #[test]
    fn an_arm_must_be_surely_better_on_all_and_not_worse_on_the_pinned_corpus() {
        assert!(adopted(&[scored("made", 10, 0), scored("pinned", 2, 2)]));
        // Better by too little, and not surely better.
        assert!(!adopted(&[scored("made", 3, 0), scored("pinned", 0, 0)]));
        assert!(!adopted(&[scored("made", 12, 8), scored("pinned", 0, 0)]));
        // Worse where it counts.
        assert!(!adopted(&[scored("made", 20, 0), scored("pinned", 0, 1)]));
        assert!(adopted(&[scored("made", 20, 0), scored("other", 0, 1)]));
    }
}
