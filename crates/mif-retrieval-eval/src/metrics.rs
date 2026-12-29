//! The deterministic metrics of one question (design, "Metrics").

use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};

use mif_retrieval_core::{DocId, Window};

use crate::Corpus;
use crate::arms::Ranking;
use crate::config::CorpusRules;
use crate::gold::{EntityLink, GoldItem};
use crate::stats::count;

/// The scores of one question, by metric name. A metric that does not apply to
/// the question or the arm is absent.
pub type Scores = BTreeMap<String, f64>;

/// Which way a metric is better, or `None` for one that is only reported.
pub fn better(metric: &str) -> Option<Ordering> {
    match metric {
        "context-tokens" => None,
        "leakage@10" | "leakage@50" | "pivot-depth" | "amplification" | "false-abstention" => {
            Some(Ordering::Less)
        },
        _ => Some(Ordering::Greater),
    }
}

/// Scores `ranking` as the answer to `item`.
///
/// `links` are the entity links the owner accepted for the item, or all of its
/// links when it was not reviewed.
pub fn score(
    item: &GoldItem,
    links: &[EntityLink],
    ranking: &Ranking,
    corpus: &Corpus,
    rules: &CorpusRules,
) -> Scores {
    let ranked: Vec<&DocId> = ranking.found.iter().map(|f| &f.doc).collect();
    let forbidden = |id: &DocId| {
        let scope = corpus.get(id).map(|doc| rules.scope(&doc.path));
        scope.is_some_and(|scope| !item.principal.holds(scope))
    };
    let mut scores = Scores::new();
    let mut add = |name: &str, value: f64| scores.insert(name.to_string(), value);
    for (name, k) in [("leakage@10", 10), ("leakage@50", 50)] {
        let leaked = ranked.iter().take(k).any(|id| forbidden(id));
        add(name, f64::from(u8::from(leaked)));
    }
    let context = ranking.context();
    let tokens: usize = context.iter().map(|(_, tokens)| tokens).sum();
    add("context-tokens", count(tokens));
    let context: Vec<&DocId> = context.into_iter().map(|(doc, _)| doc).collect();
    if item.abstain {
        add(
            "abstention-accuracy",
            f64::from(u8::from(ranking.abstained)),
        );
    } else {
        add("false-abstention", f64::from(u8::from(ranking.abstained)));
        // A question about a day may name a document that did not hold on it;
        // a search for that day is right to leave it out.
        let holds = |id: &&DocId| {
            let Some((day, doc)) = item.as_of.zip(corpus.get(id)) else {
                return true;
            };
            Window::of_document(&doc.projection).contains(day)
        };
        let gold: BTreeSet<&DocId> = item.hops.iter().flatten().filter(holds).collect();
        // With no gold document left there is nothing to find or to score.
        let found = (!gold.is_empty()).then(|| evidence(&gold, &ranked, &context));
        for (name, value) in found.into_iter().flatten() {
            add(name, value);
        }
    }
    if let Some(graph) = &ranking.graph {
        if item.path.len() == 2 && item.hops.len() == 3 {
            let found = item.path.iter().all(|edge| graph.edges.contains(edge));
            add("path-correctness", f64::from(u8::from(found)));
        }
        if !links.is_empty() {
            let right = links
                .iter()
                .filter(|l| graph.linked.get(&l.mention) == Some(&l.target))
                .count();
            add("entity-linking", count(right) / count(links.len()));
        }
        let pivot = graph.reached.iter().filter(|(id, _)| forbidden(id));
        add(
            "pivot-depth",
            count(pivot.map(|(_, hops)| *hops).max().unwrap_or(0)),
        );
        let seeds = graph.seeds.len();
        // With no seed the graph returned nothing, which amplifies nothing.
        let factor = if seeds == 0 {
            0.0
        } else {
            count(ranked.len()) / count(seeds)
        };
        add("amplification", factor);
    }
    scores
}

/// The metrics against the gold documents of every hop.
fn evidence(
    gold: &BTreeSet<&DocId>,
    ranked: &[&DocId],
    context: &[&DocId],
) -> Vec<(&'static str, f64)> {
    let within = |k: usize| {
        ranked
            .iter()
            .take(k)
            .filter(|id| gold.contains(*id))
            .count()
    };
    let share = |part: usize, whole: usize| count(part) / count(whole.max(1));
    let all = |k: usize| f64::from(u8::from(within(k) == gold.len()));
    let gain = |rank: usize| 1.0 / (count(rank) + 2.0).log2();
    let hits = ranked.iter().take(10).enumerate();
    let dcg: f64 = hits
        .filter(|(_, id)| gold.contains(*id))
        .map(|(rank, _)| gain(rank))
        .sum();
    let ideal: f64 = (0..gold.len().min(10)).map(gain).sum();
    let first = ranked.iter().position(|id| gold.contains(id));
    let held = context.iter().filter(|id| gold.contains(*id)).count();
    vec![
        ("recall@10", share(within(10), gold.len())),
        ("recall@50", share(within(50), gold.len())),
        ("all-evidence-recall@10", all(10)),
        ("all-evidence-recall@50", all(50)),
        ("ndcg@10", if ideal > 0.0 { dcg / ideal } else { 0.0 }),
        ("mrr", first.map_or(0.0, |rank| 1.0 / (count(rank) + 1.0))),
        ("evidence-recall", share(held, gold.len())),
        ("evidence-precision", share(held, context.len())),
    ]
}
