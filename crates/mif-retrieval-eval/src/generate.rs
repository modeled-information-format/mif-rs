//! Filling the six question templates from a corpus's typed edges.

use std::collections::{BTreeMap, BTreeSet};

use mif_retrieval_core::{Instant, Principal};

use crate::bm25::Bm25;
use crate::config::CorpusRules;
use crate::corpus::{Corpus, CorpusDoc};
use crate::gold::{EntityLink, GoldItem, PathEdge, Split, Template, digest, sort_items};
use crate::graph::Graph;
use crate::{EvalError, assign_splits, templates};

/// A generated gold set and how it came about.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Generated {
    /// The items, by template, then split key, then identifier.
    pub items: Vec<GoldItem>,
    /// What happened to each template's candidates.
    pub counts: BTreeMap<Template, TemplateCount>,
}

/// What happened to one template's candidates.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct TemplateCount {
    /// Questions the templates gave.
    pub candidates: usize,
    /// Dropped because BM25's top passage answers them (Requirement 13.3).
    pub answered_by_bm25: usize,
    /// Dropped to stay within `max_per_template`.
    pub over_cap: usize,
    /// Items in the set.
    pub kept: usize,
}

/// Generates the gold set of `corpus`, named `name`, asking every question
/// without an `as_of` at `now`.
///
/// The result depends only on the arguments: the same corpus, rules, and
/// instant give the same items in the same order.
pub fn generate(
    name: &str,
    corpus: &Corpus,
    rules: &CorpusRules,
    now: Instant,
) -> Result<Generated, EvalError> {
    let graph = Graph::new(corpus, rules);
    let candidates = [
        templates::single_facts(&graph, now),
        templates::bridges(&graph, now),
        templates::comparisons(&graph, now),
        templates::aggregations(&graph, now),
        templates::temporal(&graph, now),
        templates::negatives(&graph, now),
    ];
    let bm25 = Bm25::build(corpus)?;
    let mut counts = BTreeMap::new();
    let mut items = Vec::new();
    for draft in candidates.into_iter().flatten() {
        let count: &mut TemplateCount = counts.entry(draft.template).or_default();
        count.candidates += 1;
        let filtered = matches!(
            draft.template,
            Template::Bridge | Template::Comparison | Template::Aggregation
        );
        if filtered && draft.answered_by(&bm25)? {
            count.answered_by_bm25 += 1;
            continue;
        }
        items.push(draft.into_item(name, rules));
    }
    let mut kept = Vec::new();
    for template in Template::ALL {
        let (mine, rest): (Vec<_>, Vec<_>) = items
            .into_iter()
            .partition(|i: &GoldItem| i.template == template);
        items = rest;
        let before = mine.len();
        let mine = cap(mine, rules.max_per_template);
        let count = counts.entry(template).or_default();
        count.kept = mine.len();
        count.over_cap = before - mine.len();
        kept.extend(mine);
    }
    assign_splits(&mut kept);
    sort_items(&mut kept);
    Ok(Generated {
        items: kept,
        counts,
    })
}

/// Keeps at most `max` items, taking one from each split key in turn so that
/// a common edge type does not crowd out the rest.
fn cap(items: Vec<GoldItem>, max: usize) -> Vec<GoldItem> {
    let mut by_key: BTreeMap<String, Vec<GoldItem>> = BTreeMap::new();
    for item in items {
        by_key.entry(item.split_key.clone()).or_default().push(item);
    }
    let mut ranked: Vec<(usize, String, GoldItem)> = Vec::new();
    for (key, mut group) in by_key {
        group.sort_by(|a, b| a.id.cmp(&b.id));
        let key = digest(&key, 64);
        ranked.extend(
            group
                .into_iter()
                .enumerate()
                .map(|(n, item)| (n, key.clone(), item)),
        );
    }
    ranked.sort_by(|a, b| (a.0, &a.1).cmp(&(b.0, &b.1)));
    ranked
        .into_iter()
        .take(max)
        .map(|(_, _, item)| item)
        .collect()
}

/// A question before the filters.
pub(crate) struct Draft<'a> {
    pub(crate) template: Template,
    pub(crate) question: String,
    pub(crate) hops: Vec<Vec<&'a CorpusDoc>>,
    /// The documents that answer the question.
    pub(crate) answers: Vec<&'a CorpusDoc>,
    /// The answer text, when it is not the answers' titles.
    pub(crate) answer: Option<String>,
    pub(crate) path: Vec<PathEdge>,
    pub(crate) split_key: String,
    pub(crate) named: Vec<&'a CorpusDoc>,
    pub(crate) as_of: Option<Instant>,
}

impl Draft<'_> {
    /// Whether BM25's top passage is the answer document or names every answer.
    pub(crate) fn answered_by(&self, bm25: &Bm25) -> Result<bool, EvalError> {
        let Some(hit) = bm25.top(&self.question)? else {
            return Ok(false);
        };
        if let [only] = self.answers.as_slice()
            && only.id == hit.doc
        {
            return Ok(true);
        }
        // A title can wrap across lines in a passage.
        let plain = |text: &str| {
            let words: Vec<&str> = text.split_whitespace().collect();
            words.join(" ").to_lowercase()
        };
        let text = plain(&hit.text);
        Ok(self
            .answers
            .iter()
            .all(|doc| text.contains(&plain(&doc.title))))
    }

    pub(crate) fn into_item(self, corpus: &str, rules: &CorpusRules) -> GoldItem {
        let answer = self.answer.unwrap_or_else(|| {
            let titles: Vec<&str> = self.answers.iter().map(|d| d.title.as_str()).collect();
            titles.join("; ")
        });
        let involved = self.hops.iter().flatten().chain(&self.named);
        let principal = narrowest(involved.map(|d| d.path.as_str()), rules);
        let template = self.template;
        GoldItem {
            id: digest(
                &format!("{corpus}\n{}\n{}", template.as_str(), self.question),
                16,
            ),
            template,
            question_type: template.question_type(),
            question: self.question,
            answer,
            hops: self
                .hops
                .iter()
                .map(|hop| hop.iter().map(|d| d.id.clone()).collect())
                .collect(),
            path: self.path,
            split_key: self.split_key,
            entities: self
                .named
                .iter()
                .map(|d| EntityLink {
                    mention: d.title.clone(),
                    target: d.id.clone(),
                })
                .collect(),
            abstain: template == Template::Negative,
            as_of: self.as_of,
            principal,
            split: Split::Tuning,
            review: None,
        }
    }
}

/// The implicit local principal when it can read every path, else one that
/// holds every scope of the corpus.
fn narrowest<'p>(paths: impl Iterator<Item = &'p str>, rules: &CorpusRules) -> Principal {
    let local = Principal::implicit_local();
    let mut paths = paths;
    if paths.all(|p| local.holds(rules.scope(p))) {
        return local;
    }
    let mut scopes: BTreeSet<_> = rules.scopes.values().cloned().collect();
    scopes.insert(rules.default_scope.clone());
    Principal {
        subject: "all-scopes".to_string(),
        scopes,
    }
}
