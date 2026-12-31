//! The graph and how it is loaded.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use mif_retrieval_core::{
    DocId, Edge, EdgeOrigin, Instant, Principal, Window, cmp_utf16, relationship_token,
};
use mif_retrieval_store::{GraphDoc, GraphRows, Identifiers, Index};
use petgraph::graph::{DiGraph, NodeIndex};
use petgraph::visit::EdgeRef;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::GraphError;

/// The type of a relationship that replaces its target.
pub const SUPERSEDES: &str = "supersedes";
/// The same, said by the document that was replaced.
pub const SUPERSEDED_BY: &str = "superseded-by";

/// Which end of a relationship a document is: one it declares goes out of it,
/// one that another document declares to it comes in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Direction {
    /// The document declares the relationship.
    Outgoing,
    /// Another document declares the relationship to it.
    Incoming,
}

/// Which relationships a query follows.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Follow {
    /// Relationship types; every type when empty.
    pub types: Vec<String>,
    /// One direction, or both when none.
    pub direction: Option<Direction>,
    /// Whether to follow, too, what does not hold at the graph's instant.
    pub include_expired: bool,
}

/// A part of a list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Page {
    /// The most items.
    pub limit: usize,
    /// How many items to leave out before the first.
    pub offset: usize,
}

impl Page {
    /// The items of the page, of which there are at most `max`, and the
    /// offset of the next page when there is one.
    pub(crate) fn of<T>(self, items: Vec<T>, max: usize) -> (Vec<T>, Option<usize>) {
        let total = items.len();
        let limit = self.limit.clamp(1, max);
        let items: Vec<T> = items.into_iter().skip(self.offset).take(limit).collect();
        let next = self.offset.saturating_add(items.len());
        (items, (next < total).then_some(next))
    }
}

/// A node: a document, or the end of an edge that leads to none.
#[derive(Debug)]
enum Node {
    Doc(Box<GraphDoc>),
    Missing,
}

/// An edge as the graph holds it.
#[derive(Debug)]
pub struct Relation {
    /// The relationship type.
    pub edge_type: String,
    /// The target as written.
    pub target: String,
    /// The strength, when it is not 1.
    pub strength: f32,
    /// Its metadata, or `null`.
    pub metadata: Value,
    /// When the relationship holds.
    window: Window,
    /// Whether it is a typed relationship as authored. The others, derived
    /// inverses, are only for supersession.
    authored: bool,
}

/// A relationship, as read from one of its ends.
#[derive(Debug, Clone, Copy)]
pub struct Link<'g> {
    /// The relationship.
    pub relation: &'g Relation,
    /// Which end it is read from.
    pub direction: Direction,
    /// The document at the other end, when there is one.
    pub far: Option<NodeIndex>,
}

/// The typed relationships between the documents that a principal may see,
/// at an instant.
#[derive(Debug)]
pub struct Graph {
    nodes: DiGraph<Node, Relation>,
    ids: HashMap<DocId, NodeIndex>,
    at: Instant,
    /// What the identifiers of documents and entities lead to.
    pub(crate) identifiers: Identifiers,
}

impl Graph {
    /// Loads the graph that `who` may see, to be asked about `at`.
    pub fn load(index: &Index, who: &Principal, at: Instant) -> Result<Self, GraphError> {
        Ok(Self::of(index.graph(who)?, at))
    }

    /// The graph of what the index holds for a principal.
    pub fn of(rows: GraphRows, at: Instant) -> Self {
        Self {
            identifiers: rows.identifiers,
            ..Self::new(rows.docs, rows.edges, at)
        }
    }

    /// The graph of `docs` and the typed relationships among `edges`, which
    /// knows of no entity.
    ///
    /// Edges are added by the path of the document that authors them, then in
    /// the order it has them, and every walk reads them in the order they were
    /// added.
    pub fn new(mut docs: Vec<GraphDoc>, mut edges: Vec<Edge>, at: Instant) -> Self {
        docs.sort_by(|a, b| cmp_utf16(&a.source, &b.source));
        let mut nodes = DiGraph::new();
        let mut ids = HashMap::new();
        for doc in docs {
            let id = doc.id.clone();
            ids.insert(id, nodes.add_node(Node::Doc(Box::new(doc))));
        }
        edges.sort_by_cached_key(|e| (ids.get(&e.origin_doc).copied(), e.origin, e.ord, e.derived));
        for edge in edges {
            let typed = matches!(edge.origin, EdgeOrigin::Relationship | EdgeOrigin::BodyLink);
            let Some(&src) = ids.get(&edge.src).filter(|_| typed) else {
                continue;
            };
            if edge.derived && edge.edge_type != SUPERSEDES {
                continue;
            }
            let far = edge.dst.as_ref().and_then(|dst| ids.get(dst)).copied();
            let far = far.unwrap_or_else(|| nodes.add_node(Node::Missing));
            let relation = Relation {
                edge_type: edge.edge_type,
                target: edge.dst_raw,
                strength: edge.strength,
                metadata: edge.metadata,
                window: Window {
                    from: edge.valid_from,
                    until: edge.valid_until,
                },
                authored: !edge.derived,
            };
            nodes.add_edge(src, far, relation);
        }
        Self {
            nodes,
            ids,
            at,
            identifiers: Identifiers::default(),
        }
    }

    /// The instant the graph is asked about.
    pub const fn at(&self) -> Instant {
        self.at
    }

    /// The document `id`, when the principal may see it.
    pub fn doc(&self, id: &DocId) -> Option<&GraphDoc> {
        self.ids.get(id).and_then(|&node| self.at_node(node))
    }

    /// Every document, by path.
    pub fn docs(&self) -> impl Iterator<Item = &GraphDoc> {
        self.nodes.node_weights().filter_map(|node| match node {
            Node::Doc(doc) => Some(&**doc),
            Node::Missing => None,
        })
    }

    /// Every relationship type that a document declares.
    pub fn types(&self) -> BTreeSet<&str> {
        let relations = self.nodes.edge_weights().filter(|r| r.authored);
        relations.map(|r| r.edge_type.as_str()).collect()
    }

    /// How many relationships of each type documents declare.
    pub fn type_counts(&self) -> BTreeMap<&str, usize> {
        let mut counts = BTreeMap::new();
        for relation in self.nodes.edge_weights().filter(|r| r.authored) {
            *counts.entry(relation.edge_type.as_str()).or_default() += 1;
        }
        counts
    }

    /// The node of the document `id`.
    pub(crate) fn node(&self, id: &DocId) -> Result<NodeIndex, GraphError> {
        let node = self.ids.get(id).copied();
        node.ok_or_else(|| GraphError::NoDocument(id.clone()))
    }

    /// The document at `node`.
    pub(crate) fn at_node(&self, node: NodeIndex) -> Option<&GraphDoc> {
        match self.nodes.node_weight(node)? {
            Node::Doc(doc) => Some(doc),
            Node::Missing => None,
        }
    }

    /// The identifiers of `nodes`, in their order.
    pub(crate) fn ids(&self, nodes: impl IntoIterator<Item = NodeIndex>) -> Vec<DocId> {
        let docs = nodes.into_iter().filter_map(|node| self.at_node(node));
        docs.map(|doc| doc.id.clone()).collect()
    }

    /// The path of the document at `node`; empty when there is none.
    pub(crate) fn source(&self, node: NodeIndex) -> &str {
        self.at_node(node).map_or("", |doc| &doc.source)
    }

    /// The relationships of the document at `node`: those it declares, then
    /// those declared to it, each in the order they were added.
    pub(crate) fn links(&self, node: NodeIndex) -> Vec<Link<'_>> {
        let out = self.nodes.edges_directed(node, petgraph::Outgoing);
        let out = out.map(|e| (Direction::Outgoing, e.id(), e.target(), e.weight()));
        let into = self.nodes.edges_directed(node, petgraph::Incoming);
        let into = into.map(|e| (Direction::Incoming, e.id(), e.source(), e.weight()));
        let mut edges: Vec<_> = out.chain(into).filter(|(.., r)| r.authored).collect();
        edges.sort_by_key(|&(direction, index, ..)| (direction, index));
        let link = |(direction, _, far, relation)| Link {
            relation,
            direction,
            far: self.at_node(far).map(|_| far),
        };
        edges.into_iter().map(link).collect()
    }

    /// The documents that `node` supersedes, or that supersede it, by path.
    /// With `now`, only where the relationship itself holds at the instant.
    pub(crate) fn superseding(
        &self,
        node: NodeIndex,
        direction: Direction,
        now: bool,
    ) -> Vec<NodeIndex> {
        let toward = match direction {
            Direction::Outgoing => petgraph::Outgoing,
            Direction::Incoming => petgraph::Incoming,
        };
        let edges = self.nodes.edges_directed(node, toward);
        let far: HashSet<NodeIndex> = edges
            .filter(|e| e.weight().edge_type == SUPERSEDES)
            .filter(|e| !now || e.weight().window.contains(self.at))
            .map(|e| match direction {
                Direction::Outgoing => e.target(),
                Direction::Incoming => e.source(),
            })
            .filter(|&far| far != node && self.at_node(far).is_some())
            .collect();
        // Documents were added by path, so nodes are in that order.
        let mut far: Vec<NodeIndex> = far.into_iter().collect();
        far.sort_unstable();
        far
    }

    /// Whether the document at `node` does not hold at the instant.
    pub(crate) fn lapsed(&self, node: NodeIndex) -> bool {
        let doc = self.at_node(node);
        doc.is_some_and(|doc| !doc.window().contains(self.at))
    }

    /// Whether a relationship does not hold at the instant, whatever it leads
    /// to.
    pub(crate) fn out_of_window(&self, link: &Link<'_>) -> bool {
        !link.relation.window.contains(self.at)
    }
}

impl Follow {
    /// Whether the types and the direction let `link` through.
    pub(crate) fn lets(&self, link: &Link<'_>) -> bool {
        self.direction.is_none_or(|wanted| wanted == link.direction) && self.typed(link)
    }

    /// Whether the types let `link` through.
    pub(crate) fn typed(&self, link: &Link<'_>) -> bool {
        self.types.is_empty()
            || self
                .types
                .iter()
                .any(|t| relationship_token(t) == link.relation.edge_type)
    }
}
