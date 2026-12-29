//! How a document stands at the graph's instant, and which version to read
//! in its place: a port of the plugin's `standingOf` and `currentVersion`.

use std::collections::HashSet;

use mif_retrieval_core::DocId;
use mif_retrieval_store::GraphDoc;
use petgraph::graph::NodeIndex;
use serde::Serialize;

use crate::graph::{Direction, Graph};

/// How a document stands at an instant.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Standing {
    /// It holds.
    Current,
    /// A document in force supersedes it.
    Superseded,
    /// It does not hold any more.
    Expired,
    /// It does not hold yet.
    NotYetValid,
}

/// When a document began: when it starts to hold, else when it was recorded,
/// else when it was created.
pub fn began(doc: &GraphDoc) -> Option<mif_retrieval_core::Instant> {
    doc.valid_from.or(doc.recorded_at).or(doc.created)
}

impl Graph {
    /// How the document `id` stands at the instant; none when there is no such
    /// document.
    pub fn standing(&self, id: &DocId) -> Option<Standing> {
        self.node(id).ok().map(|node| self.stands(node))
    }

    /// The document to read in place of `id`, which is history: the nearest
    /// current one that supersedes it, through versions that have themselves
    /// ended, and the first by path among several as near.
    pub fn current_version(&self, id: &DocId) -> Option<&DocId> {
        let version = self.version(self.node(id).ok()?)?;
        self.at_node(version).map(|doc| &doc.id)
    }

    /// Whether the document has begun. One that supersedes another and does
    /// not say when it starts to hold begins when it was recorded, so that it
    /// does not stand for what it replaced only later.
    fn begun(&self, node: NodeIndex) -> bool {
        let Some(doc) = self.at_node(node) else {
            return false;
        };
        let at = self.at();
        let later = |when: Option<_>| when.is_some_and(|when| when > at);
        let replaces = || {
            !self
                .superseding(node, Direction::Outgoing, false)
                .is_empty()
        };
        !(later(doc.valid_from) || (later(began(doc)) && replaces()))
    }

    fn ended(&self, node: NodeIndex) -> bool {
        let until = self.at_node(node).and_then(|doc| doc.window().until);
        until.is_some_and(|until| until <= self.at())
    }

    pub(crate) fn stands(&self, node: NodeIndex) -> Standing {
        if !self.begun(node) {
            return Standing::NotYetValid;
        }
        if self.ended(node) {
            return Standing::Expired;
        }
        let replacements = self.superseding(node, Direction::Incoming, true);
        let in_force = |&other: &NodeIndex| self.begun(other) && !self.ended(other);
        if replacements.iter().any(in_force) {
            Standing::Superseded
        } else {
            Standing::Current
        }
    }

    pub(crate) fn version(&self, node: NodeIndex) -> Option<NodeIndex> {
        let mut seen = HashSet::from([node]);
        let mut frontier = vec![node];
        while !frontier.is_empty() {
            let newer = frontier
                .iter()
                .flat_map(|&from| self.superseding(from, Direction::Incoming, true));
            let newer: Vec<NodeIndex> = newer.filter(|&node| seen.insert(node)).collect();
            let stands = |&node: &NodeIndex| self.stands(node);
            if let Some(node) = newer.iter().find(|n| stands(n) == Standing::Current) {
                return Some(*node);
            }
            // What replaced a version that has not begun is later still.
            frontier = newer;
            frontier.retain(|n| stands(n) != Standing::NotYetValid);
        }
        None
    }
}
