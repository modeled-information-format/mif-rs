//! Walking relationships breadth first: a port of the plugin's `walkEdges`.

use std::collections::HashSet;

use mif_retrieval_core::cmp_utf16;
use petgraph::graph::NodeIndex;
use serde_json::{Map, Value};

use crate::graph::{Direction, Graph, Link};

/// A relationship that a walk found.
#[derive(Debug, Clone, Copy)]
pub struct Row<'g> {
    /// How many hops from the start, from 1.
    pub hop: usize,
    /// The document it was read from.
    pub from: NodeIndex,
    /// The relationship.
    pub link: Link<'g>,
}

/// One end of a relationship: a document, or what the target says.
type End<'g> = Result<NodeIndex, &'g str>;

/// The ends of a relationship in the direction declared, and its type.
pub type Ends<'g> = (End<'g>, &'g str, End<'g>);

/// What makes two relationships one: the ends, the type, and the metadata. Two
/// that differ only in their metadata, such as in the condition under which
/// they hold, are two.
pub type Key<'g> = (Ends<'g>, &'g Value);

/// The key of `link`, read from `from`.
pub fn key<'g>(from: NodeIndex, link: &Link<'g>) -> Key<'g> {
    (ends(from, link), &link.relation.metadata)
}

/// The ends and the type of `link`, read from `from`.
fn ends<'g>(from: NodeIndex, link: &Link<'g>) -> Ends<'g> {
    let far = link.far.ok_or(link.relation.target.as_str());
    let edge_type = link.relation.edge_type.as_str();
    match link.direction {
        Direction::Outgoing => (Ok(from), edge_type, far),
        Direction::Incoming => (far, edge_type, Ok(from)),
    }
}

/// Every relationship within `hops` of `start`, breadth first, and how
/// many were hidden.
///
/// `links` gives the relationships of a document in the order to follow
/// them, `allows` says whether one found at a hop is followed, and
/// `hides` whether an allowed one is left out and counted. One between two
/// documents that are both reached is seen from both ends and listed once,
/// at the hop it was first found.
pub fn walk<'g>(
    start: NodeIndex,
    hops: usize,
    links: impl Fn(NodeIndex) -> Vec<Link<'g>>,
    mut allows: impl FnMut(usize, NodeIndex, &Link<'g>) -> bool,
    hides: impl Fn(&Link<'g>) -> bool,
) -> (Vec<Row<'g>>, usize) {
    let mut rows = Vec::new();
    let mut seen = HashSet::from([start]);
    let mut listed = HashSet::new();
    let mut hidden = HashSet::new();
    // Takes in a relationship, and returns the document that it is the
    // first to reach.
    let mut take = |hop, from, link: Link<'g>| {
        if !allows(hop, from, &link) || listed.contains(&key(from, &link)) {
            return None;
        }
        if hides(&link) {
            hidden.insert(key(from, &link));
            return None;
        }
        listed.insert(key(from, &link));
        rows.push(Row { hop, from, link });
        link.far.filter(|&far| seen.insert(far))
    };
    let mut frontier = vec![start];
    for hop in 1..=hops {
        let mut next = Vec::new();
        for &from in &frontier {
            next.extend(links(from).into_iter().filter_map(|l| take(hop, from, l)));
        }
        frontier = next;
    }
    let left_out = left_out(&hidden, &listed);
    (rows, left_out)
}

/// How many of the `hidden` relationships an answer with the `listed` ones
/// leaves out. One that ended and was declared again is listed, although the
/// dates in the metadata of the two differ.
pub fn left_out(hidden: &HashSet<Key<'_>>, listed: &HashSet<Key<'_>>) -> usize {
    if hidden.is_empty() {
        return 0;
    }
    let listed: HashSet<_> = listed.iter().map(undated).collect();
    let hidden = hidden.iter().map(undated);
    hidden.filter(|one| !listed.contains(one)).count()
}

/// `key` without the dates between which the relationship holds.
fn undated<'g>((ends, metadata): &Key<'g>) -> (Ends<'g>, Map<String, Value>) {
    let mut fields = metadata.as_object().cloned().unwrap_or_default();
    fields.retain(|name, _| name != "validFrom" && name != "validUntil");
    (*ends, fields)
}

impl Graph {
    /// The relationships of `node` by type, those it declares first, then by
    /// the path at the other end: an order that does not depend on how they
    /// are stored.
    pub(crate) fn ordered(&self, node: NodeIndex) -> Vec<Link<'_>> {
        let mut links = self.links(node);
        links.sort_by(|a, b| {
            let far = |link: &Link<'_>| link.far.map_or("", |far| self.source(far));
            cmp_utf16(&a.relation.edge_type, &b.relation.edge_type)
                .then(a.direction.cmp(&b.direction))
                .then_with(|| cmp_utf16(far(a), far(b)))
        });
        links
    }

    /// Whether what `link` leads to, or the relationship itself, does not
    /// hold at the instant. The document a query starts from is never hidden.
    pub(crate) fn hides(&self, start: NodeIndex, link: &Link<'_>) -> bool {
        let far = link.far.filter(|&far| far != start);
        self.out_of_window(link) || far.is_some_and(|far| self.lapsed(far))
    }
}
