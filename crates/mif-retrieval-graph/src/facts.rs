//! What is declared of a document, and between two: facts that a reader can
//! check, where the server gives no verdict on a question (D64).

use std::collections::{BTreeMap, BTreeSet};

use mif_retrieval_core::DocId;
use petgraph::graph::NodeIndex;
use serde::Serialize;
use serde_json::Value;

use crate::GraphError;
use crate::graph::{Direction, Follow, Graph, Link};
use crate::paths::{MAX_HOPS, Way};

/// How many relationships of a type a document has.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Declared {
    /// The type.
    #[serde(rename = "type")]
    pub edge_type: String,
    /// How many the document declares.
    pub declares: usize,
    /// How many other documents declare to it.
    pub declared_by: usize,
    /// How many of the two do not hold at the instant, or lead to a document
    /// that does not.
    pub not_holding: usize,
}

/// What there is between two documents.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Between {
    /// The relationships that one declares to the other, as the first has
    /// them: outgoing where it declares. Each type and direction is there
    /// once, without metadata.
    pub declared: Vec<Way>,
    /// The relationships on the shortest path between them; none when no
    /// path of at most [`MAX_HOPS`] joins them.
    pub hops: Option<usize>,
    /// How many documents have a relationship with both.
    pub shared: usize,
}

impl Graph {
    /// The relationships of the document that hold at the instant and lead
    /// to a document that holds, as [`Graph::paths`] follows them.
    fn holding(&self, node: NodeIndex) -> impl Iterator<Item = (Link<'_>, NodeIndex)> {
        let links = self.links(node).into_iter();
        let links = links.filter(|link| !self.out_of_window(link));
        links.filter_map(|link| Some((link, link.far.filter(|far| !self.lapsed(*far))?)))
    }

    /// How many relationships with another document the document has of
    /// each type, in the order of the types, whatever their dates: a question
    /// may be about another time than the instant.
    pub fn by_type(&self, id: &DocId) -> Result<Vec<Declared>, GraphError> {
        let node = self.node(id)?;
        let mut counts: BTreeMap<&str, [usize; 3]> = BTreeMap::new();
        let links = self.links(node).into_iter();
        for (link, far) in links.filter_map(|link| Some((link, link.far?))) {
            let count = counts.entry(&link.relation.edge_type).or_default();
            match link.direction {
                Direction::Outgoing => count[0] += 1,
                Direction::Incoming => count[1] += 1,
            }
            count[2] += usize::from(self.out_of_window(&link) || self.lapsed(far));
        }
        let declared = counts.into_iter().map(|(name, count)| Declared {
            edge_type: name.to_string(),
            declares: count[0],
            declared_by: count[1],
            not_holding: count[2],
        });
        Ok(declared.collect())
    }

    /// What there is between two documents.
    pub fn between(&self, from: &DocId, to: &DocId) -> Result<Between, GraphError> {
        let (one, other) = (self.node(from)?, self.node(to)?);
        let direct = self.holding(one).filter(|(_, far)| *far == other);
        let declared: BTreeSet<(String, Direction)> = direct
            .map(|(link, _)| (link.relation.edge_type.clone(), link.direction))
            .collect();
        let declared = declared.into_iter().map(|(edge_type, direction)| Way {
            edge_type,
            direction,
            metadata: Value::Null,
        });
        let near =
            |node| -> BTreeSet<NodeIndex> { self.holding(node).map(|(_, far)| far).collect() };
        let shared = near(one).intersection(&near(other)).count();
        let paths = self.paths(from, to, MAX_HOPS, 1, &Follow::default())?;
        Ok(Between {
            declared: declared.collect(),
            hops: paths.hops,
            shared,
        })
    }
}
