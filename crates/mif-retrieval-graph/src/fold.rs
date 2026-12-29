//! Folding superseded documents in a ranked list into their current version:
//! a port of the plugin's `foldHits`.

use std::cmp::Reverse;
use std::collections::{HashMap, HashSet};

use mif_retrieval_core::DocId;
use petgraph::graph::NodeIndex;
use serde::Serialize;

use crate::graph::Graph;
use crate::standing::{Standing, began};

/// The most older versions that a row carries; the rest are counted.
pub const MAX_SUPERSEDED_NOTES: usize = 3;

/// How to fold a ranked list.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FoldOptions {
    /// Whether to fold and leave out nothing: every hit is a row, with how it
    /// stands and what replaces it.
    pub include_expired: bool,
    /// The document whose neighbors the hits are. It is no row, and neither
    /// are the versions it replaced.
    pub anchor: Option<DocId>,
}

/// A row of a folded list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FoldRow<T> {
    /// The document.
    pub id: DocId,
    /// Its own hit; none when it is listed only for one that it replaced.
    pub hit: Option<T>,
    /// How it stands; none when the graph does not have it.
    pub standing: Option<Standing>,
    /// The hits of versions it replaced, the one that ended last first.
    pub superseded: Vec<(DocId, T)>,
    /// How many more such versions were hit.
    pub superseded_more: usize,
    /// The current version, when this row is history.
    pub replaced_by: Option<DocId>,
}

/// A ranked list in which history stands under what replaced it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Folded<T> {
    /// The rows, best first.
    pub rows: Vec<FoldRow<T>>,
    /// Hits left out: not yet valid, or ended with nothing in their place.
    pub excluded: usize,
    /// Hits folded into the document that replaced them.
    pub folded: usize,
    /// Hits that are the anchor's own older versions, left out.
    pub own: usize,
}

/// The rows as they are made.
struct Listing<'g, T> {
    graph: &'g Graph,
    rows: Vec<FoldRow<T>>,
    /// The place of each document's row.
    places: HashMap<DocId, usize>,
    /// The nodes of the older versions of each row.
    noted: HashMap<usize, HashSet<NodeIndex>>,
}

impl<T> Listing<'_, T> {
    /// The place of the row of `id`, made at the end when there is none.
    fn place(&mut self, id: &DocId) -> usize {
        let next = self.rows.len();
        let place = *self.places.entry(id.clone()).or_insert(next);
        if place == next {
            self.rows.push(FoldRow {
                id: id.clone(),
                hit: None,
                standing: self.graph.standing(id),
                superseded: Vec::new(),
                superseded_more: 0,
                replaced_by: None,
            });
        }
        place
    }

    /// Lists `id` with its own hit, the first of several.
    fn keep(&mut self, id: &DocId, hit: T, replaced_by: Option<DocId>) {
        let place = self.place(id);
        if let Some(row) = self.rows.get_mut(place) {
            row.hit.get_or_insert(hit);
            row.replaced_by = replaced_by;
        }
    }

    /// Puts the hit of `old` under `version`; false when it is there already.
    fn note(&mut self, version: &DocId, (node, old): (NodeIndex, DocId), hit: T) -> bool {
        let place = self.place(version);
        let new = self.noted.entry(place).or_default().insert(node);
        if let Some(row) = self.rows.get_mut(place).filter(|_| new) {
            row.superseded.push((old, hit));
        }
        new
    }
}

impl Graph {
    /// Folds `hits`, best first, at the graph's instant.
    ///
    /// A hit that is current stays. One that is history goes under its current
    /// version, which takes the hit's place unless it already ranks higher;
    /// with no such version it is left out and counted. Documents that
    /// supersede each other all still hold.
    pub fn fold<T>(&self, hits: Vec<(DocId, T)>, options: &FoldOptions) -> Folded<T> {
        let mut list = Listing {
            graph: self,
            rows: Vec::new(),
            places: HashMap::new(),
            noted: HashMap::new(),
        };
        let (mut excluded, mut folded) = (0, 0);
        for (id, hit) in hits {
            let Ok(node) = self.node(&id) else {
                list.keep(&id, hit, None);
                continue;
            };
            let standing = self.stands(node);
            let version = match standing {
                Standing::Current => None,
                Standing::NotYetValid if !options.include_expired => None,
                _ => self.version(node).and_then(|node| self.at_node(node)),
            };
            let version = version.map(|doc| &doc.id);
            let stays = matches!(standing, Standing::Current | Standing::Superseded);
            match version {
                Some(version) if !options.include_expired => {
                    folded += usize::from(list.note(version, (node, id), hit));
                },
                None if !options.include_expired && !stays => excluded += 1,
                version => list.keep(&id, hit, version.cloned()),
            }
        }
        let own = self.finish(&mut list, options.anchor.as_ref());
        Folded {
            rows: list.rows,
            excluded,
            folded: folded - own,
            own,
        }
    }

    /// Orders and cuts the older versions of each row, takes out the row of
    /// the anchor, and returns how many older versions that row had.
    fn finish<T>(&self, list: &mut Listing<'_, T>, anchor: Option<&DocId>) -> usize {
        let ended = |id: &DocId| {
            let doc = self.doc(id);
            doc.and_then(|doc| doc.window().until.or_else(|| began(doc)))
        };
        let anchor = anchor.and_then(|anchor| list.places.get(anchor).copied());
        let own = anchor.and_then(|place| list.rows.get(place));
        let own = own.map_or(0, |row| row.superseded.len());
        for row in &mut list.rows {
            row.superseded.sort_by_key(|(id, _)| Reverse(ended(id)));
            row.superseded_more = row.superseded.len().saturating_sub(MAX_SUPERSEDED_NOTES);
            row.superseded.truncate(MAX_SUPERSEDED_NOTES);
        }
        if let Some(place) = anchor {
            list.rows.remove(place);
        }
        own
    }
}
