//! The six question templates (design, "Gold set").

use std::collections::{BTreeMap, BTreeSet};

use chrono::{Days, NaiveTime};
use mif_retrieval_core::{DocId, Instant, Window};

use crate::config::{CorpusRules, EdgeRule};
use crate::corpus::CorpusDoc;
use crate::generate::Draft;
use crate::gold::{Template, digest};
use crate::graph::{Graph, Link, group};

const SUPERSEDES: &str = "supersedes";
/// The longest typed path a question follows (Requirement 13.1).
const MAX_HOPS: usize = 3;

pub(crate) fn single_facts<'a>(graph: &Graph<'a>, now: Instant) -> Vec<Draft<'a>> {
    let mut out = Vec::new();
    for links in graph.forward(now).values() {
        let Some(link) = graph.only(links) else {
            continue;
        };
        out.push(Draft {
            template: Template::SingleFact,
            question: format!("Which {}?", clause(graph.rules, &[link])),
            hops: vec![vec![link.src], vec![link.dst]],
            answers: vec![link.dst],
            answer: None,
            path: vec![link.path_edge()],
            split_key: link.rule.edge_type.clone(),
            named: vec![link.src],
            as_of: None,
        });
    }
    for &(doc, window) in &graph.docs {
        let Some(definition) = doc.definition().filter(|_| window.contains(now)) else {
            continue;
        };
        out.push(Draft {
            template: Template::SingleFact,
            question: format!("What is {}?", doc.title),
            hops: vec![vec![doc]],
            answers: vec![doc],
            answer: Some(definition.to_string()),
            path: Vec::new(),
            // A definition has no edges; its entity type stands in.
            split_key: format!("definition:{}", doc.entity_type().unwrap_or("none")),
            named: vec![doc],
            as_of: None,
        });
    }
    out
}

/// "{noun} {passive} the {noun} that {passive} {source}", last hop first.
fn clause(rules: &CorpusRules, path: &[&Link<'_>]) -> String {
    let mut text = String::new();
    for (n, link) in path.iter().enumerate().rev() {
        let noun = rules.noun(link.dst);
        let last = n + 1 == path.len();
        let (the, that) = if last { ("", "") } else { (" the ", " that") };
        text.extend([the, &noun, that, " ", &link.rule.passive]);
    }
    if let Some(first) = path.first() {
        text.push(' ');
        text.push_str(&first.src.title);
    }
    text
}

pub(crate) fn bridges<'a>(graph: &Graph<'a>, now: Instant) -> Vec<Draft<'a>> {
    let forward = graph.forward(now);
    let fixed = fixed_steps(graph, now);
    let from = |id: &'a DocId| {
        graph
            .rules
            .edges
            .iter()
            .filter_map(|r| forward.get(&(id, r.edge_type.as_str())))
            // Each hop must have one answer, or the question has several.
            .filter_map(|links| graph.only(links))
            .collect::<Vec<_>>()
    };
    let mut paths: Vec<Vec<&Link<'a>>> = Vec::new();
    for &(doc, _) in &graph.docs {
        for one in from(&doc.id) {
            for two in from(&one.dst.id) {
                paths.push(vec![one, two]);
                let longer = from(&two.dst.id);
                paths.extend(longer.into_iter().map(|three| vec![one, two, three]));
            }
        }
    }
    paths
        .into_iter()
        .filter_map(|path| {
            let (first, last) = (path.first()?, path.last()?);
            let mut stops = vec![first.src];
            stops.extend(path.iter().map(|l| l.dst));
            let distinct: BTreeSet<_> = stops.iter().map(|d| &d.id).collect();
            // A question whose ends share an edge collapses to one hop.
            if distinct.len() < stops.len() || graph.adjacent(first.src, last.dst) {
                return None;
            }
            // From such a step on, the answer does not depend on the path so far.
            let fixed = path.iter().any(|l| fixed.contains(&l.step()));
            if fixed || graph.rules.no_bridge_to.contains(&last.dst.path) {
                return None;
            }
            Some(Draft {
                template: Template::Bridge,
                question: format!("Which {}?", clause(graph.rules, &path)),
                hops: stops.iter().map(|d| vec![*d]).collect(),
                answers: vec![last.dst],
                answer: None,
                path: path.iter().map(|l| l.path_edge()).collect(),
                split_key: join_types(path.iter().map(|l| l.rule)),
                named: vec![first.src],
                as_of: None,
            })
        })
        .collect()
}

/// The `(entity type, edge type)` pairs that lead every document of the type to
/// the same target, so that naming the type gives the answer away.
fn fixed_steps<'a>(graph: &Graph<'a>, now: Instant) -> BTreeSet<(Option<&'a str>, &'a str)> {
    let mut steps: BTreeMap<_, (BTreeSet<&DocId>, BTreeSet<&DocId>)> = BTreeMap::new();
    for link in graph.at(now) {
        let key = link.step();
        let (sources, targets) = steps.entry(key).or_default();
        sources.insert(&link.src.id);
        targets.insert(&link.dst.id);
    }
    steps
        .into_iter()
        .filter(|(_, (sources, targets))| sources.len() > 1 && targets.len() == 1)
        .map(|(key, _)| key)
        .collect()
}

pub(crate) fn comparisons<'a>(graph: &Graph<'a>, now: Instant) -> Vec<Draft<'a>> {
    let forward = graph.forward(now);
    let mut out = Vec::new();
    for ((target, _), links) in graph.backward(now) {
        // At most two pairs per target, so one hub does not fill the set.
        let mut links = links;
        links.sort_by_cached_key(|l| digest(&format!("{target}{}", l.src.id), 64));
        for [a, b] in links.as_chunks::<2>().0.iter().take(2) {
            let kind = a.rule.edge_type.as_str();
            let targets = |l: &Link<'a>| -> BTreeSet<&DocId> {
                forward
                    .get(&(&l.src.id, kind))
                    .into_iter()
                    .flatten()
                    .map(|l| &l.dst.id)
                    .collect()
            };
            let shared = targets(a).intersection(&targets(b)).count();
            if shared != 1 || (graph.hides_target(a) && graph.hides_target(b)) {
                continue;
            }
            let noun = graph.rules.noun(a.dst);
            out.push(Draft {
                template: Template::Comparison,
                question: format!(
                    "Which {noun} {} both {} and {}?",
                    a.rule.passive, a.src.title, b.src.title
                ),
                hops: vec![vec![a.src, b.src], vec![a.dst]],
                answers: vec![a.dst],
                answer: None,
                path: vec![a.path_edge(), b.path_edge()],
                split_key: join_types([a.rule, b.rule]),
                named: vec![a.src, b.src],
                as_of: None,
            });
        }
    }
    out
}

pub(crate) fn aggregations<'a>(graph: &Graph<'a>, now: Instant) -> Vec<Draft<'a>> {
    graph
        .backward(now)
        .into_values()
        .filter(|links| links.len() >= 2)
        .filter_map(|links| {
            let first = links.first().filter(|l| !graph.hides_source(l))?;
            let question = format!(
                "List every document that {} {}.",
                first.rule.active, first.dst.title
            );
            Some(listing(Template::Aggregation, question, &links, None))
        })
        .collect()
}

/// Questions whose answer at an earlier instant differs from the answer
/// at `now`.
pub(crate) fn temporal<'a>(graph: &Graph<'a>, now: Instant) -> Vec<Draft<'a>> {
    let mut out = Vec::new();
    let all = group(graph.links.iter(), |l| l.src);
    for links in all.values() {
        for (day, then) in changes(links, now) {
            let Some(link) = graph.only(&then) else {
                continue;
            };
            out.push(Draft {
                template: Template::Temporal,
                question: format!(
                    "As of {}, which {}?",
                    date(day),
                    clause(graph.rules, &[link])
                ),
                hops: vec![vec![link.src], vec![link.dst]],
                answers: vec![link.dst],
                answer: None,
                path: vec![link.path_edge()],
                split_key: link.rule.edge_type.clone(),
                named: vec![link.src],
                as_of: Some(day),
            });
        }
    }
    let all = group(graph.links.iter(), |l| l.dst);
    for links in all.values() {
        for (day, then) in changes(links, now) {
            let Some(first) = then.first().filter(|l| !graph.hides_source(l)) else {
                continue;
            };
            let question = format!(
                "As of {}, list every document that {} {}.",
                date(day),
                first.rule.active,
                first.dst.title
            );
            out.push(listing(Template::Temporal, question, &then, Some(day)));
        }
    }
    out.extend(earlier_versions(graph, now));
    out
}

/// "Which version applied on a past day?", over `supersedes` chains.
///
/// A superseded document is usually out of force while its successor is in
/// force, so the chain is walked whatever the validity of its edges.
fn earlier_versions<'a>(graph: &Graph<'a>, now: Instant) -> Vec<Draft<'a>> {
    let next = group(
        graph
            .links
            .iter()
            .filter(|l| l.rule.edge_type == SUPERSEDES),
        |l| l.src,
    );
    let windows: BTreeMap<&DocId, Window> = graph.docs.iter().map(|(d, w)| (&d.id, *w)).collect();
    let in_force = |doc: &CorpusDoc, at| windows.get(&doc.id).is_some_and(|w| w.contains(at));
    let mut out = Vec::new();
    for &(current, _) in &graph.docs {
        if !in_force(current, now) {
            continue;
        }
        let mut path: Vec<&Link<'a>> = Vec::new();
        let mut tip = current;
        while let Some(link) = next
            .get(&(&tip.id, SUPERSEDES))
            .and_then(|links| graph.only(links))
        {
            if path.len() == MAX_HOPS {
                break;
            }
            path.push(link);
            tip = link.dst;
            let start = windows.get(&tip.id).and_then(|w| w.from);
            let Some(day) = start.and_then(first_midnight) else {
                continue;
            };
            if day >= now || in_force(current, day) || !in_force(tip, day) {
                continue;
            }
            let mut hops = vec![vec![current]];
            hops.extend(path.iter().map(|l| vec![l.dst]));
            out.push(Draft {
                template: Template::Temporal,
                question: format!(
                    "As of {}, which {} applied where {} applies today?",
                    date(day),
                    graph.rules.noun(tip),
                    current.title
                ),
                hops,
                answers: vec![tip],
                answer: None,
                path: path.iter().map(|l| l.path_edge()).collect(),
                split_key: join_types(path.iter().map(|l| l.rule)),
                named: vec![current],
                as_of: Some(day),
            });
        }
    }
    out
}

/// Questions about edges and two-edge paths that do not exist.
pub(crate) fn negatives<'a>(graph: &Graph<'a>, now: Instant) -> Vec<Draft<'a>> {
    let mut out = Vec::new();
    let ever = group(graph.links.iter(), |l| l.src);
    // What each entity type's documents usually link to, by edge type.
    let mut usual: BTreeMap<(&str, &str), BTreeMap<String, usize>> = BTreeMap::new();
    for link in &graph.links {
        let Some(kind) = link.src.entity_type() else {
            continue;
        };
        let nouns = usual.entry((kind, &link.rule.edge_type)).or_default();
        *nouns.entry(graph.rules.noun(link.dst)).or_default() += 1;
    }
    for &(doc, window) in &graph.docs {
        let Some(kind) = doc.entity_type().filter(|_| window.contains(now)) else {
            continue;
        };
        for rule in &graph.rules.edges {
            let key = (&doc.id, rule.edge_type.as_str());
            if ever.contains_key(&key) || graph.unlinked.contains(&key) {
                continue;
            }
            let noun = usual
                .get(&(kind, rule.edge_type.as_str()))
                .and_then(|nouns| nouns.iter().max_by_key(|(noun, n)| (**n, *noun)));
            let Some((noun, _)) = noun else {
                continue;
            };
            out.push(Draft {
                template: Template::Negative,
                question: format!("Which {noun} {} {}?", rule.passive, doc.title),
                hops: Vec::new(),
                answers: Vec::new(),
                answer: None,
                path: Vec::new(),
                split_key: rule.edge_type.clone(),
                named: vec![doc],
                as_of: None,
            });
        }
    }
    out.extend(missing_bridges(graph, now));
    out
}

/// "Which M does A use that implements B?", where no such M exists.
fn missing_bridges<'a>(graph: &Graph<'a>, now: Instant) -> Vec<Draft<'a>> {
    let forward = graph.forward(now);
    let mut out = Vec::new();
    for ((start, _), firsts) in &forward {
        let middles: BTreeSet<&DocId> = firsts.iter().map(|l| &l.dst.id).collect();
        for rule in &graph.rules.edges {
            let key = rule.edge_type.as_str();
            // The second edge must exist for some middle, or the question
            // is odd rather than unanswerable.
            let Some(second) = middles
                .iter()
                .find_map(|m| forward.get(&(*m, key)).and_then(|links| links.first()))
            else {
                continue;
            };
            let open = firsts.iter().any(|l| graph.hides_target(l))
                || middles.iter().any(|m| graph.unlinked.contains(&(*m, key)));
            let typed = || graph.links.iter().filter(|l| l.rule.edge_type == key);
            let reached: BTreeSet<&DocId> = typed()
                .filter(|l| middles.contains(&l.src.id))
                .map(|l| &l.dst.id)
                .collect();
            // Name a document such an edge does reach from elsewhere.
            let other = typed()
                .filter(|l| l.valid_at(now))
                .map(|l| l.dst)
                .filter(|d| {
                    d.entity_type() == second.dst.entity_type()
                        && d.id != **start
                        && !reached.contains(&d.id)
                        && !middles.contains(&d.id)
                })
                .min_by_key(|d| digest(&format!("{start}{key}{}", d.id), 64));
            let (Some(first), Some(other), false) = (firsts.first(), other, open) else {
                continue;
            };
            out.push(Draft {
                template: Template::Negative,
                question: format!(
                    "Which {} {} {} and {} {}?",
                    graph.rules.noun(second.src),
                    first.rule.passive,
                    first.src.title,
                    rule.active,
                    other.title
                ),
                hops: Vec::new(),
                answers: Vec::new(),
                answer: None,
                path: Vec::new(),
                split_key: join_types([first.rule, rule]),
                named: vec![first.src, other],
                as_of: None,
            });
        }
    }
    out
}

fn join_types<'r>(rules: impl IntoIterator<Item = &'r EdgeRule>) -> String {
    let types: Vec<&str> = rules.into_iter().map(|r| r.edge_type.as_str()).collect();
    types.join(">")
}

/// A question answered by the sources of `links`, which share a target.
fn listing<'a>(
    template: Template,
    question: String,
    links: &[&Link<'a>],
    as_of: Option<Instant>,
) -> Draft<'a> {
    let target: Vec<_> = links.first().map(|l| l.dst).into_iter().collect();
    let sources: Vec<_> = links.iter().map(|l| l.src).collect();
    Draft {
        template,
        question,
        hops: vec![target.clone(), sources.clone()],
        answers: sources,
        answer: None,
        path: links.iter().map(|l| l.path_edge()).collect(),
        split_key: join_types(links.first().map(|l| l.rule)),
        named: target,
        as_of,
    }
}

/// The days before `now` on which the set of valid links changed to one that
/// is neither empty nor the set at `now`, with that set.
fn changes<'g, 'a>(links: &[&'g Link<'a>], now: Instant) -> Vec<(Instant, Vec<&'g Link<'a>>)> {
    let valid = |at: Instant| -> Vec<usize> {
        links
            .iter()
            .enumerate()
            .filter(|(_, l)| l.valid_at(at))
            .map(|(n, _)| n)
            .collect()
    };
    let current = valid(now);
    let bounds: BTreeSet<Instant> = links
        .iter()
        .flat_map(|l| &l.windows)
        .flat_map(|w| [w.from, w.until])
        .flatten()
        .filter_map(first_midnight)
        .filter(|day| *day < now)
        .collect();
    let mut seen = BTreeSet::new();
    let mut out = Vec::new();
    for day in bounds {
        let set = valid(day);
        if !set.is_empty() && set != current && seen.insert(set.clone()) {
            let then = set.iter().filter_map(|&n| links.get(n).copied()).collect();
            out.push((day, then));
        }
    }
    out
}

/// The first start of a UTC day at or after `at`, so that a question can name
/// the instant as a date.
fn first_midnight(at: Instant) -> Option<Instant> {
    let day = at.0.date_naive();
    let start = day.and_time(NaiveTime::MIN).and_utc();
    if start == at.0 {
        return Some(at);
    }
    let next = day.checked_add_days(Days::new(1))?;
    Some(Instant(next.and_time(NaiveTime::MIN).and_utc()))
}

fn date(at: Instant) -> String {
    at.0.format("%Y-%m-%d").to_string()
}
