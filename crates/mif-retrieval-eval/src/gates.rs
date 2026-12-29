//! The gates that hold a run to a fixed threshold (design, "Gates"). The one
//! that holds it to its baseline is [`crate::Baseline::check`].

use serde::Serialize;

use crate::gold::{GoldItem, QuestionType};
use crate::report::{ArmScores, BuildCost, Comparison, Latency};
use crate::stats::{count, mean};

/// Arm 4, which the gates of phase 1 hold.
const ARM: &str = "pipeline";
/// The arm that answers by default: arm 4, or arm 6 where it was adopted.
const DEFAULT: &str = "auto";
/// The graph arms.
const GRAPH: [&str; 3] = ["neighbors", "graph", "graph-only"];
/// The least share of 2-hop questions whose path is among what is returned.
pub const PATHS: f64 = 0.8;
/// The least share of unanswerable questions that are said to be so, and the
/// largest of the others.
pub const ABSTENTION: (f64, f64) = (0.8, 0.02);
/// The least share of the documents that a question names that the facts of
/// its answer are of (D64).
pub const NAMED: f64 = 0.8;
/// How many times as long as arm 4 the default may take.
const SLOWER: f64 = 1.5;
/// The arm of phase 0 that it replaces.
const BEFORE: &str = "hybrid";
/// The most a question type may lose to [`BEFORE`] on the fixture.
const MOST_LOST: f64 = 0.01;
/// The least evidence recall over the assembled context.
pub const EVIDENCE: f64 = 0.8;
/// The most milliseconds of the 95th percentile of warm latency.
pub const LATENCY: f64 = 800.0;
/// The most seconds to index 1,000 documents: 20 minutes for 10,000.
const BUILD: f64 = 120.0;
/// What the new index must add to single-hop recall@10, and how surely.
const UPGRADE: (f64, f64) = (0.02, 0.05);

/// Which gates to hold a run to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum GateSet {
    /// Those of `just check`, on the fixture.
    Fast,
    /// Those of every full run.
    Full,
    /// Those of a full run and the upgrade to the new index.
    Phase1,
}

/// What a run measured.
pub struct Measured<'a> {
    /// The questions.
    pub items: &'a [GoldItem],
    /// The scores.
    pub scores: &'a ArmScores,
    /// The comparisons.
    pub comparisons: &'a [Comparison],
    /// The latencies, when measured.
    pub latency: &'a [Latency],
    /// What building the index took, when measured.
    pub build: Option<&'a BuildCost>,
}

impl GateSet {
    /// The gates that passed and those that failed, each with what was
    /// measured. One whose measurement is missing has failed.
    pub fn check(self, run: &Measured<'_>) -> (Vec<String>, Vec<String>) {
        let mut gates = vec![run.leakage()];
        match self {
            Self::Fast => {
                gates.extend(run.losses(ARM, BEFORE));
                gates.extend(run.losses(DEFAULT, ARM));
                gates.extend(GRAPH.map(|arm| run.paths(arm)));
            },
            Self::Full => gates.extend([
                run.paths("graph"),
                run.evidence(DEFAULT),
                run.abstention(),
                run.warm(DEFAULT),
                run.slower(),
                run.built(),
            ]),
            Self::Phase1 => gates.extend([run.evidence(ARM), run.warm(ARM), run.built()]),
        }
        if self == Self::Phase1 {
            gates.push(run.upgrade());
        }
        let (passed, failed): (Vec<_>, Vec<_>) = gates.into_iter().partition(|(ok, _)| *ok);
        let lines = |gates: Vec<(bool, String)>| gates.into_iter().map(|(_, line)| line).collect();
        (lines(passed), lines(failed))
    }
}

impl Measured<'_> {
    /// The metric of every question that has it, as `arm` answered it.
    fn values(&self, arm: &str, metric: &str) -> Vec<f64> {
        let by_item = self
            .scores
            .get(arm)
            .into_iter()
            .flat_map(|arm| arm.values());
        by_item
            .filter_map(|scores| scores.get(metric).copied())
            .collect()
    }

    fn leakage(&self) -> (bool, String) {
        let arms = [ARM, DEFAULT].into_iter().chain(GRAPH);
        let values = arms.flat_map(|arm| {
            let leaked = self.values(arm, "leakage@50").into_iter();
            leaked.chain(self.values(arm, "pivot-depth"))
        });
        let values: Vec<f64> = values.collect();
        let leaked = values.iter().filter(|value| **value > 0.0).count();
        (
            !values.is_empty() && leaked == 0,
            format!(
                "forbidden documents returned or reached in {leaked} of {} checks (0)",
                values.len()
            ),
        )
    }

    /// Only the questions of several hops, as a question about an earlier day
    /// has documents on its path that did not hold then.
    fn paths(&self, arm: &str) -> (bool, String) {
        let by_item = self.scores.get(arm);
        let items = self.items.iter();
        let items = items.filter(|item| item.question_type == QuestionType::MultiHop);
        let value = |item: &GoldItem| by_item?.get(&item.id)?.get("path-correctness").copied();
        let values: Vec<f64> = items.filter_map(value).collect();
        let share = mean(&values);
        (
            !values.is_empty() && share >= PATHS,
            format!(
                "{arm}: path correctness {share:.3} over {} questions (at least {PATHS})",
                values.len()
            ),
        )
    }

    fn abstention(&self) -> (bool, String) {
        let (least, most) = ABSTENTION;
        let right = self.values(DEFAULT, "abstention-accuracy");
        let wrong = self.values(DEFAULT, "false-abstention");
        let (share, mistaken) = (mean(&right), mean(&wrong));
        (
            !right.is_empty() && !wrong.is_empty() && share >= least && mistaken <= most,
            format!(
                "abstention {share:.3} over {} questions without an answer (at least {least}), \
                 {mistaken:.3} over {} with one (at most {most})",
                right.len(),
                wrong.len()
            ),
        )
    }

    fn slower(&self) -> (bool, String) {
        let of = |arm: &str| self.latency.iter().find(|latency| latency.arm == arm);
        of(DEFAULT).zip(of(ARM)).map_or_else(
            || (false, "warm latency was not compared".to_string()),
            |(now, before)| {
                let times = now.warm_p95 / before.warm_p95;
                let line = format!("warm p95 {times:.2} times that of {ARM} (at most {SLOWER})");
                (times <= SLOWER, line)
            },
        )
    }

    fn evidence(&self, arm: &str) -> (bool, String) {
        let values = self.values(arm, "evidence-recall");
        let recall = mean(&values);
        (
            !values.is_empty() && recall >= EVIDENCE,
            format!(
                "evidence recall {recall:.3} over {} questions (at least {EVIDENCE})",
                values.len()
            ),
        )
    }

    fn warm(&self, arm: &str) -> (bool, String) {
        let latency = self.latency.iter().find(|latency| latency.arm == arm);
        latency.map_or_else(
            || (false, "warm latency was not measured".to_string()),
            |l| {
                let line = format!("warm p95 {:.0} ms (at most {LATENCY:.0} ms)", l.warm_p95);
                (l.warm_p95 <= LATENCY, line)
            },
        )
    }

    fn built(&self) -> (bool, String) {
        self.build.map_or_else(
            || (false, "building the index was not measured".to_string()),
            |build| {
                let seconds = build.seconds_per_1000;
                let line = format!(
                    "index built in {seconds:.0} s per 1,000 documents (at most {BUILD:.0} s)"
                );
                (seconds <= BUILD, line)
            },
        )
    }

    fn compared(&self, arm: &str, before: &str) -> impl Iterator<Item = &Comparison> {
        let comparisons = self.comparisons.iter();
        comparisons.filter(move |c| c.arm == arm && c.against == before && c.split.is_none())
    }

    /// No question type loses more than a point of `before` in `arm`.
    fn losses(&self, arm: &str, before: &str) -> Vec<(bool, String)> {
        let types: std::collections::BTreeSet<QuestionType> =
            self.items.iter().map(|item| item.question_type).collect();
        let change = |question_type: QuestionType| {
            let found = self
                .compared(arm, before)
                .find(|c| c.question_type == question_type);
            found.map_or_else(
                || {
                    (
                        false,
                        format!("{arm}, {question_type:?}: not compared with {before}"),
                    )
                },
                |c| {
                    let line = format!(
                        "{arm}, {question_type:?} {} {:+.3} from {before} (at least -{MOST_LOST})",
                        c.metric, c.difference.mean
                    );
                    (c.difference.mean >= -MOST_LOST, line)
                },
            )
        };
        types.into_iter().map(change).collect()
    }

    fn upgrade(&self) -> (bool, String) {
        let (least, alpha) = UPGRADE;
        let mut found = self.compared(ARM, BEFORE);
        found.find(|c| c.question_type == QuestionType::SingleHop).map_or_else(
            || (false, format!("single-hop: not compared with {BEFORE}")),
            |c| {
                let line = format!(
                    "single-hop {} {:+.3} from {BEFORE}, {} better and {} worse of {}, p = {:.3} \
                     (at least +{least}, p < {alpha})",
                    c.metric,
                    c.difference.mean,
                    c.wins,
                    c.losses,
                    count(self.items.iter().filter(|i| i.question_type == QuestionType::SingleHop).count()),
                    c.p
                );
                (c.difference.mean >= least && c.p < alpha, line)
            },
        )
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;
    use crate::stats::Interval;

    fn comparison(question_type: QuestionType, mean: f64, p: f64) -> Comparison {
        Comparison {
            arm: ARM.to_string(),
            against: BEFORE.to_string(),
            question_type,
            split: None,
            metric: question_type.primary_metric().to_string(),
            difference: Interval {
                mean,
                low: mean,
                high: mean,
            },
            wins: 9,
            losses: 1,
            p,
            p_adjusted: 1.0,
        }
    }

    fn scores(leakage: f64, evidence: f64) -> ArmScores {
        let scores = [("leakage@50", leakage), ("evidence-recall", evidence)];
        let scores = scores.map(|(name, value)| (name.to_string(), value)).into();
        [(ARM.to_string(), BTreeMap::from([("q".to_string(), scores)]))].into()
    }

    fn latency(warm_p95: f64) -> Latency {
        Latency {
            arm: ARM.to_string(),
            questions: 1,
            warm_p50: 1.0,
            warm_p95,
            cold_p50: 1.0,
            cold_p95: 1.0,
            stages: BTreeMap::new(),
        }
    }

    const fn build(seconds_per_1000: f64) -> BuildCost {
        BuildCost {
            documents: 1,
            passages: 1,
            seconds_per_1000,
            mebibytes_per_1000: 1.0,
        }
    }

    #[test]
    fn every_threshold_fails_just_past_it() {
        let failed = |scores: ArmScores, change: (f64, f64), p95: f64, seconds: f64| {
            let run = Measured {
                items: &[],
                scores: &scores,
                comparisons: &[comparison(QuestionType::SingleHop, change.0, change.1)],
                latency: &[latency(p95)],
                build: Some(&build(seconds)),
            };
            GateSet::Phase1.check(&run).1.len()
        };
        let good = (0.02, 0.049);
        assert_eq!(failed(scores(0.0, 0.8), good, 800.0, 120.0), 0);
        assert_eq!(failed(scores(1.0, 0.8), good, 800.0, 120.0), 1);
        assert_eq!(failed(scores(0.0, 0.79), good, 800.0, 120.0), 1);
        assert_eq!(failed(scores(0.0, 0.8), (0.019, 0.01), 800.0, 120.0), 1);
        assert_eq!(failed(scores(0.0, 0.8), (0.03, 0.05), 800.0, 120.0), 1);
        assert_eq!(failed(scores(0.0, 0.8), good, 801.0, 120.0), 1);
        assert_eq!(failed(scores(0.0, 0.8), good, 800.0, 121.0), 1);
    }

    #[test]
    fn a_question_type_may_not_lose_more_than_a_point() {
        let line = std::fs::read_to_string(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../eval/gold/fixture.jsonl"),
        );
        let item: GoldItem = serde_json::from_str(line.unwrap().lines().next().unwrap()).unwrap();
        let lost = |mean: f64, question_type: QuestionType| {
            let run = Measured {
                items: std::slice::from_ref(&item),
                scores: &scores(0.0, 0.0),
                comparisons: &[comparison(question_type, mean, 1.0)],
                latency: &[],
                build: None,
            };
            run.losses(ARM, BEFORE).iter().filter(|(ok, _)| !ok).count()
        };
        assert_eq!(lost(-0.01, item.question_type), 0);
        assert_eq!(lost(-0.011, item.question_type), 1);
        // Its own type was not compared.
        assert_eq!(lost(0.0, QuestionType::Abstain), 1);
    }

    #[test]
    fn the_default_is_held_to_abstention_and_to_the_time_of_arm_4() {
        let gold = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let gold = crate::read_gold(&gold.join("../../eval/gold/fixture.jsonl")).unwrap();
        let mut item = gold[0].clone();
        item.id = "q".to_string();
        item.question_type = QuestionType::MultiHop;
        let arm = |name: &str, scores: &[(&str, f64)]| {
            let scores = scores
                .iter()
                .map(|(name, value)| ((*name).to_string(), *value));
            let scores = BTreeMap::from([("q".to_string(), scores.collect())]);
            (name.to_string(), scores)
        };
        let failed = |right: f64, wrong: f64, times: f64, pivot: f64| {
            let scores: ArmScores = [
                arm("pipeline", &[("leakage@50", 0.0)]),
                arm(
                    "graph",
                    &[("pivot-depth", pivot), ("path-correctness", 1.0)],
                ),
                arm(
                    "auto",
                    &[
                        ("evidence-recall", 0.8),
                        ("abstention-accuracy", right),
                        ("false-abstention", wrong),
                    ],
                ),
            ]
            .into();
            let of = |arm: &str, warm_p95| Latency {
                arm: arm.to_string(),
                ..latency(warm_p95)
            };
            let run = Measured {
                items: std::slice::from_ref(&item),
                scores: &scores,
                comparisons: &[],
                latency: &[of("pipeline", 100.0), of("auto", 100.0 * times)],
                build: Some(&build(120.0)),
            };
            GateSet::Full.check(&run).1.len()
        };
        assert_eq!(failed(0.8, 0.02, 1.5, 0.0), 0);
        assert_eq!(failed(0.79, 0.02, 1.5, 0.0), 1);
        assert_eq!(failed(0.8, 0.03, 1.5, 0.0), 1);
        assert_eq!(failed(0.8, 0.02, 1.6, 0.0), 1);
        assert_eq!(failed(0.8, 0.02, 1.5, 2.0), 1);
    }

    #[test]
    fn what_was_not_measured_has_failed() {
        let run = Measured {
            items: &[],
            scores: &ArmScores::new(),
            comparisons: &[],
            latency: &[],
            build: None,
        };
        let (passed, failed) = GateSet::Phase1.check(&run);
        assert_eq!((passed.len(), failed.len()), (0, 5));
    }
}
