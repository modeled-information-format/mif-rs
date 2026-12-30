//! The shortest paths between two documents: a port of the plugin's
//! `searchChains`, `firstChain`, and `shortestChains`.

use std::collections::{HashMap, HashSet, VecDeque};

use mif_retrieval_core::{DocId, cmp_utf16};
use petgraph::graph::NodeIndex;
use serde::Serialize;
use serde_json::Value;

use crate::GraphError;
use crate::graph::{Direction, Follow, Graph, Link};
use crate::walk::Row;

/// The most hops of a path.
pub const MAX_HOPS: usize = 6;
/// The most paths in an answer.
pub const MAX_PATHS: usize = 5;

/// The shortest paths between two documents.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Paths {
    /// The relationships in each path; none when there is no path.
    pub hops: Option<usize>,
    /// How many shortest paths there are, counted by the documents they pass
    /// through.
    pub total: u64,
    /// The first of them.
    pub paths: Vec<Vec<Step>>,
}

/// A document on a path.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Step {
    /// The document.
    pub id: DocId,
    /// The relationships that join it to the next; empty for the last.
    pub to_next: Vec<Way>,
}

/// A relationship that joins a document of a path to the next.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Way {
    /// Its type.
    #[serde(rename = "type")]
    pub edge_type: String,
    /// Whether this document declares it, or the next.
    pub direction: Direction,
    /// Its metadata, or `null`.
    #[serde(skip_serializing_if = "Value::is_null")]
    pub metadata: Value,
}

/// What a search from one document for another found.
pub struct Search<'g> {
    start: NodeIndex,
    goal: NodeIndex,
    /// The hops to the goal, when it was reached.
    pub hops: Option<usize>,
    /// For each document reached, every relationship from one that is a hop
    /// nearer the start, in the order found.
    reached_by: HashMap<NodeIndex, Vec<Row<'g>>>,
}

impl<'g> Search<'g> {
    /// The path that was found first.
    pub fn first(&self) -> Option<Vec<Row<'g>>> {
        let mut rows = VecDeque::with_capacity(self.hops?);
        let mut node = self.goal;
        while node != self.start {
            let row = *self.reached_by.get(&node)?.first()?;
            rows.push_front(row);
            node = row.from;
        }
        Some(rows.into())
    }
}

/// The documents on the shortest paths, each with those that follow it and
/// the relationships that lead there.
type Onward<'g> = HashMap<NodeIndex, HashMap<NodeIndex, Vec<Link<'g>>>>;

impl Graph {
    /// The shortest paths from one document to another of at most `max_hops`,
    /// and the first `limit` of them: compared document by document from the
    /// start, one whose concept type is not `episodic` first, then one with
    /// fewer relationships, then by title in lower case and then by path.
    ///
    /// Neither end is hidden, since they are what is asked about.
    pub fn paths(
        &self,
        from: &DocId,
        to: &DocId,
        max_hops: usize,
        limit: usize,
        follow: &Follow,
    ) -> Result<Paths, GraphError> {
        let (from, to) = (self.node(from)?, self.node(to)?);
        let hides = |node| node != to && !follow.include_expired && self.lapsed(node);
        let search = self.search(from, to, max_hops, follow, hides);
        let Some(hops) = search.hops else {
            return Ok(Paths {
                hops: None,
                total: 0,
                paths: Vec::new(),
            });
        };
        let onward = onward(&search);
        let mut paths = Vec::new();
        let limit = limit.clamp(1, MAX_PATHS);
        self.extend(&onward, to, &mut vec![from], limit, &mut paths);
        let steps = |path: &Vec<NodeIndex>| self.steps(&onward, path);
        Ok(Paths {
            hops: Some(hops),
            total: count(&onward, to, from, &mut HashMap::new()),
            paths: paths.iter().map(steps).collect(),
        })
    }

    /// Searches breadth first from `start` for `goal`, at most `max_hops`
    /// away. It stops at the first hop that reaches the goal, so it holds
    /// shortest paths only.
    pub(crate) fn search<'g>(
        &'g self,
        start: NodeIndex,
        goal: NodeIndex,
        max_hops: usize,
        follow: &Follow,
        hides: impl Fn(NodeIndex) -> bool,
    ) -> Search<'g> {
        let mut reached_by: HashMap<NodeIndex, Vec<Row<'g>>> = HashMap::new();
        let mut distance = HashMap::from([(start, 0)]);
        // Takes in a relationship, and returns the document that it is the
        // first to reach.
        let mut take = |hop, from, link: Link<'g>| {
            let far = link.far?;
            let known = distance.get(&far).copied();
            if known.is_some_and(|known| known < hop) || (known.is_none() && hides(far)) {
                return None;
            }
            let row = Row { hop, from, link };
            reached_by.entry(far).or_default().push(row);
            distance.insert(far, hop);
            known.is_none().then_some(far)
        };
        let holds = |link: &Link<'_>| follow.include_expired || !self.out_of_window(link);
        let mut frontier = vec![start];
        let mut reached = start == goal;
        for hop in 1..=max_hops.clamp(1, MAX_HOPS) {
            if reached {
                break;
            }
            let mut next = Vec::new();
            for &from in &frontier {
                let links = self.links(from).into_iter();
                let links = links.filter(|link| follow.lets(link) && holds(link));
                next.extend(links.filter_map(|link| take(hop, from, link)));
            }
            reached = next.contains(&goal);
            frontier = next;
        }
        Search {
            start,
            goal,
            hops: distance.get(&goal).copied(),
            reached_by,
        }
    }

    /// Adds to `found`, until there are `limit`, the paths that start with
    /// `path` and end at `goal`.
    fn extend(
        &self,
        onward: &Onward<'_>,
        goal: NodeIndex,
        path: &mut Vec<NodeIndex>,
        limit: usize,
        found: &mut Vec<Vec<NodeIndex>>,
    ) {
        let Some(&last) = path.last().filter(|_| found.len() < limit) else {
            return;
        };
        if last == goal {
            found.push(path.clone());
            return;
        }
        let rank = |node: &NodeIndex| {
            let doc = self.at_node(*node);
            // What happened once joins two documents less than what holds.
            let episodic = doc.is_some_and(|doc| doc.concept_type.as_deref() == Some("episodic"));
            // One that is related to few documents joins two of them more
            // than one that is related to very many.
            let related = self.links(*node).len();
            doc.map(|doc| {
                (
                    episodic,
                    related,
                    doc.name().to_lowercase(),
                    doc.source.clone(),
                )
            })
            .unwrap_or_default()
        };
        let next = onward.get(&last).into_iter().flat_map(HashMap::keys);
        let mut next: Vec<(_, NodeIndex)> = next.map(|node| (rank(node), *node)).collect();
        next.sort_by(|((e, m, a, x), _), ((f, n, b, y), _)| {
            (e, m)
                .cmp(&(f, n))
                .then_with(|| cmp_utf16(a, b))
                .then_with(|| cmp_utf16(x, y))
        });
        for (_, node) in next {
            path.push(node);
            self.extend(onward, goal, path, limit, found);
            path.pop();
        }
    }

    /// The documents of `path`, each with the ways to the next.
    fn steps(&self, onward: &Onward<'_>, path: &[NodeIndex]) -> Vec<Step> {
        let next = path.iter().skip(1).map(Some).chain([None]);
        let step = |(node, next): (&NodeIndex, Option<&NodeIndex>)| {
            let links = next.and_then(|next| onward.get(node)?.get(next));
            // The same type in the same direction with the same metadata is one
            // way, however often it is declared.
            let mut seen = HashSet::new();
            let links = links
                .into_iter()
                .flatten()
                .map(|link| (link.direction, link.relation));
            let links = links.filter(|(direction, relation)| {
                seen.insert((*direction, &relation.edge_type, &relation.metadata))
            });
            let ways = links.map(|(direction, relation)| Way {
                edge_type: relation.edge_type.clone(),
                direction,
                metadata: relation.metadata.clone(),
            });
            let mut ways: Vec<Way> = ways.collect();
            // Those that differ only in their metadata stay as they were declared.
            ways.sort_by(|a, b| {
                cmp_utf16(&a.edge_type, &b.edge_type).then(a.direction.cmp(&b.direction))
            });
            Some(Step {
                id: self.at_node(*node)?.id.clone(),
                to_next: ways,
            })
        };
        path.iter().zip(next).filter_map(step).collect()
    }
}

/// The documents on the shortest paths, found by walking back from the goal.
fn onward<'g>(search: &Search<'g>) -> Onward<'g> {
    let mut onward = Onward::new();
    let mut walked = HashSet::new();
    let mut queue = VecDeque::from([search.goal]);
    while let Some(node) = queue.pop_front() {
        if !walked.insert(node) {
            continue;
        }
        for row in search.reached_by.get(&node).into_iter().flatten() {
            let next = onward.entry(row.from).or_default();
            next.entry(node).or_default().push(row.link);
            queue.push_back(row.from);
        }
    }
    onward
}

/// How many paths lead from `node` to `goal`.
fn count(
    onward: &Onward<'_>,
    goal: NodeIndex,
    node: NodeIndex,
    known: &mut HashMap<NodeIndex, u64>,
) -> u64 {
    if node == goal {
        return 1;
    }
    if let Some(&known) = known.get(&node) {
        return known;
    }
    let next = onward.get(&node).into_iter().flat_map(HashMap::keys);
    let total = next.fold(0_u64, |total, &next| {
        total.saturating_add(count(onward, goal, next, known))
    });
    known.insert(node, total);
    total
}
