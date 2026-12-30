//! The documents around one: a port of the plugin's `neighbourhood`.

use std::collections::{HashMap, HashSet};

use mif_retrieval_core::DocId;
use petgraph::graph::NodeIndex;
use serde::Serialize;
use serde_json::Value;

use crate::GraphError;
use crate::graph::{Follow, Graph, Link, Page};
use crate::walk::{Key, key, walk};

/// The most hops of a neighborhood.
pub const MAX_NEIGHBORHOOD_DEPTH: usize = 2;
/// The most documents of a page of a neighborhood, besides the start.
pub const MAX_NEIGHBORHOOD_NODES: usize = 60;
/// The most relationships of such a page, unless one document has more.
pub const MAX_NEIGHBORHOOD_EDGES: usize = 240;

/// The documents within some hops of a start, and the relationships among
/// them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Neighborhood {
    /// On the first page the start, then the documents reached, nearest first.
    pub nodes: Vec<Reached>,
    /// The relationships of those documents among themselves and with those of
    /// earlier pages, each once.
    pub edges: Vec<TypedEdge>,
    /// The documents within the depth before any cap, without the start.
    pub total_nodes: usize,
    /// The relationships within the depth before any cap.
    pub total_edges: usize,
    /// What is not on this page.
    pub omitted: Omitted,
    /// How many documents come before the next page, when there is one.
    pub next_offset: Option<usize>,
}

/// What a neighborhood leaves out.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
pub struct Omitted {
    /// Documents on other pages.
    pub nodes: usize,
    /// Relationships on other pages.
    pub edges: usize,
    /// Documents that do not hold at the instant, or that only a relationship
    /// that does not hold leads to.
    pub expired: usize,
    /// Relationships that lead to no document.
    pub unresolved: usize,
}

/// A document of a neighborhood.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Reached {
    /// The document.
    pub id: DocId,
    /// How many hops from the start; 0 for the start.
    pub hop: usize,
}

/// A relationship in the direction it was declared.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TypedEdge {
    /// The document that declares it.
    pub from: DocId,
    /// Its type.
    #[serde(rename = "type")]
    pub edge_type: String,
    /// The document it leads to.
    pub to: DocId,
    /// Its metadata, or `null`.
    #[serde(skip_serializing_if = "Value::is_null")]
    pub metadata: Value,
}

/// What a neighborhood's walk met and did not follow.
#[derive(Default)]
struct Passed<'g> {
    hidden: HashSet<NodeIndex>,
    unresolved: HashSet<(NodeIndex, &'g str, &'g str)>,
}

impl Graph {
    /// The documents within `depth` hops of `start` and the relationships
    /// among them, in pages of documents, nearest first. One between two of the
    /// farthest documents is included. A page ends early where it would have
    /// too many relationships.
    pub fn neighborhood(
        &self,
        start: &DocId,
        depth: usize,
        page: Page,
        follow: &Follow,
    ) -> Result<Neighborhood, GraphError> {
        let start = self.node(start)?;
        let depth = depth.clamp(1, MAX_NEIGHBORHOOD_DEPTH);
        let (hops, edges, passed) = self.around(start, depth, follow);
        let limit = page.limit.clamp(1, MAX_NEIGHBORHOOD_NODES);
        // The start is before the first of the documents that are counted.
        let first = if page.offset == 0 { 0 } else { page.offset + 1 };
        let most = page.offset.saturating_add(limit).saturating_add(1);
        let places = hops
            .iter()
            .enumerate()
            .map(|(place, (node, _))| (*node, place));
        let places: HashMap<NodeIndex, usize> = places.collect();
        // A relationship is on the page of the later of its two documents.
        let place = |((from, _, to), _): &Key<'_>| {
            let place = |end: &Result<NodeIndex, &str>| places.get(&(*end).ok()?).copied();
            Some(place(from)?.max(place(to)?))
        };
        let mut counts = vec![0_usize; hops.len()];
        for place in edges.iter().filter_map(place) {
            if let Some(count) = counts.get_mut(place) {
                *count += 1;
            }
        }
        let mut among = 0;
        let full = (first..hops.len().min(most)).find(|&place| {
            among += counts.get(place).copied().unwrap_or_default();
            among > MAX_NEIGHBORHOOD_EDGES && place > first
        });
        let end = full.unwrap_or_else(|| hops.len().min(most)).max(first);
        let typed = |((from, edge_type, to), metadata): &Key<'_>| {
            let (from, to) = (from.ok()?, to.ok()?);
            Some(TypedEdge {
                from: self.at_node(from)?.id.clone(),
                edge_type: (*edge_type).to_string(),
                to: self.at_node(to)?.id.clone(),
                metadata: (*metadata).clone(),
            })
        };
        let reached = hops
            .iter()
            .take(end)
            .skip(first)
            .filter_map(|&(node, hop)| {
                let id = self.at_node(node)?.id.clone();
                Some(Reached { id, hop })
            });
        let reached: Vec<Reached> = reached.collect();
        let among: Vec<TypedEdge> = edges
            .iter()
            .filter(|edge| place(edge).is_some_and(|place| (first..end).contains(&place)))
            .filter_map(typed)
            .collect();
        Ok(Neighborhood {
            total_nodes: hops.len() - 1,
            total_edges: edges.len(),
            omitted: Omitted {
                nodes: hops.len() - reached.len(),
                edges: edges.len() - among.len(),
                expired: passed.hidden.len(),
                unresolved: passed.unresolved.len(),
            },
            next_offset: (end < hops.len()).then(|| end.saturating_sub(1)),
            nodes: reached,
            edges: among,
        })
    }

    /// Every document within `depth` hops of `start` with its hop, nearest
    /// first, and every relationship among them, in the order found.
    fn around<'g>(
        &'g self,
        start: NodeIndex,
        depth: usize,
        follow: &Follow,
    ) -> (Vec<(NodeIndex, usize)>, Vec<Key<'g>>, Passed<'g>) {
        let mut passed = Passed::default();
        let allows = |_: usize, from: NodeIndex, link: &Link<'g>| {
            if !follow.lets(link) {
                return false;
            }
            let Some(far) = link.far else {
                let relation = link.relation;
                passed
                    .unresolved
                    .insert((from, &relation.edge_type, &relation.target));
                return false;
            };
            let hidden = !follow.include_expired && self.hides(start, link);
            if hidden {
                passed.hidden.insert(far);
            }
            !hidden
        };
        let (rows, _) = walk(start, depth, |node| self.ordered(node), allows, |_| false);
        let mut hops = vec![(start, 0)];
        let mut hop_of = HashMap::from([(start, 0)]);
        let mut edges = Vec::new();
        for row in &rows {
            edges.push(key(row.from, &row.link));
            if let Some(far) = row.link.far.filter(|far| !hop_of.contains_key(far)) {
                hop_of.insert(far, row.hop);
                hops.push((far, row.hop));
            }
        }
        // The walk does not read the relationships of the farthest documents.
        // Those between two documents it reached belong here too.
        let mut listed: HashSet<Key<'_>> = edges.iter().copied().collect();
        let farthest = hops.iter().filter(|(_, hop)| *hop == depth);
        for (from, link) in
            farthest.flat_map(|&(node, _)| self.ordered(node).into_iter().map(move |l| (node, l)))
        {
            let reached = link.far.is_some_and(|far| hop_of.contains_key(&far));
            let holds = follow.include_expired || !self.out_of_window(&link);
            if reached && holds && follow.lets(&link) && listed.insert(key(from, &link)) {
                edges.push(key(from, &link));
            }
        }
        // A document left out on one way may have been reached on another.
        passed.hidden.retain(|node| !hop_of.contains_key(node));
        (hops, edges, passed)
    }
}
