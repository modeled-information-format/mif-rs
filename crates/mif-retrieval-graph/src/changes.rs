//! What changed over a period: a port of the plugin's `changesBetween`.

use std::collections::{BTreeMap, HashSet};

use mif_retrieval_core::{DocId, Instant};
use mif_retrieval_store::Filter;
use petgraph::graph::NodeIndex;
use serde::Serialize;

use crate::graph::{Direction, Graph, Page};
use crate::standing::began;

/// The most changes in an answer.
const MAX_CHANGES: usize = 200;

/// The kind of a change.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ChangeKind {
    /// A document stopped holding, and nothing replaced it in the period.
    Ended,
    /// A document was replaced by another.
    Superseded,
    /// A document was created.
    Created,
    /// A document that was created before the period was changed; the
    /// instant is that of its last change.
    Modified,
}

impl ChangeKind {
    /// The kinds that the plugin lists.
    pub const PLUGIN: [Self; 2] = [Self::Ended, Self::Superseded];
}

/// Why a document stopped holding.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum EndReason {
    /// Its `validUntil` passed.
    #[serde(rename = "validUntil")]
    ValidUntil,
    /// Its `ttl` ran out.
    #[serde(rename = "ttl")]
    Ttl,
}

/// A change.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Change {
    /// What happened.
    pub kind: ChangeKind,
    /// When the replacement began, or the document stopped holding, was
    /// created, or was last changed.
    pub at: Instant,
    /// The document that was replaced, stopped holding, was created, or was
    /// changed.
    pub from: DocId,
    /// The document that replaced it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub to: Option<DocId>,
    /// Why it stopped holding.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<EndReason>,
    /// The documents that supersede one that stopped holding, and began
    /// outside the period.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub replaced_by: Vec<DocId>,
}

/// What changed over a period.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Changes {
    /// How many changes there are, on this page and the others.
    pub total: usize,
    /// How many of them are supersessions.
    pub superseded: usize,
    /// How many of them are endings.
    pub ended: usize,
    /// How many of them are documents that were created.
    pub created: usize,
    /// How many of them are documents that were changed.
    pub modified: usize,
    /// How many there are by the entity type of the document; those of a
    /// document without one are not counted here.
    pub entity_types: BTreeMap<String, usize>,
    /// The changes of this page, oldest first.
    pub changes: Vec<Change>,
    /// The offset of the next page, when there is one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub next_offset: Option<usize>,
}

/// A change by node. Nodes are in the order of paths, so that this sorts as
/// the design says: time, kind, from, to.
type Row = (Instant, ChangeKind, NodeIndex, Option<NodeIndex>);

impl Graph {
    /// What changed from `since` to `until`, both included: every supersession
    /// whose replacement began then, and every document that stopped holding
    /// then without one.
    ///
    /// `filter` is asked about the documents of a change, apart from its
    /// instant: a supersession is kept when it lets either through.
    pub fn changes(&self, since: Instant, until: Instant, filter: &Filter, page: Page) -> Changes {
        self.changes_of(since, until, &ChangeKind::PLUGIN, filter, page)
    }

    /// What changed from `since` to `until`, both included, of the `kinds`,
    /// or of every kind when there are none: as [`Graph::changes`], and
    /// every document that was created then, and every document created
    /// before that was last changed then.
    pub fn changes_of(
        &self,
        since: Instant,
        until: Instant,
        kinds: &[ChangeKind],
        filter: &Filter,
        page: Page,
    ) -> Changes {
        let filter = Filter {
            at: None,
            ..filter.clone()
        };
        let lets = |node| self.at_node(node).is_some_and(|doc| filter.lets(doc));
        let mut rows = self.rows(since, until);
        rows.retain(|&(_, kind, from, to)| {
            (kinds.is_empty() || kinds.contains(&kind)) && (lets(from) || to.is_some_and(lets))
        });
        rows.sort_unstable();
        let total = rows.len();
        let of = |kind| rows.iter().filter(|r| r.1 == kind).count();
        let counts = [
            ChangeKind::Ended,
            ChangeKind::Superseded,
            ChangeKind::Created,
        ];
        let [ended, superseded, created] = counts.map(of);
        let mut entity_types = BTreeMap::new();
        let typed = rows
            .iter()
            .filter_map(|row| self.at_node(row.2)?.entity_type.clone());
        for entity_type in typed {
            *entity_types.entry(entity_type).or_insert(0) += 1;
        }
        let (rows, next_offset) = page.of(rows, MAX_CHANGES);
        let changes = rows.into_iter().filter_map(|row| self.change(row));
        Changes {
            total,
            superseded,
            ended,
            created,
            modified: total - ended - superseded - created,
            entity_types,
            changes: changes.collect(),
            next_offset,
        }
    }

    fn rows(&self, since: Instant, until: Instant) -> Vec<Row> {
        let within = |when: Option<Instant>| when.filter(|when| (since..=until).contains(when));
        let docs = || {
            let nodes = self.docs().filter_map(|doc| self.node(&doc.id).ok());
            nodes.filter_map(|node| Some((node, self.at_node(node)?)))
        };
        let mut rows = Vec::new();
        let mut replaced = HashSet::new();
        for (node, doc) in docs() {
            let Some(at) = within(began(doc)) else {
                continue;
            };
            for old in self.superseding(node, Direction::Outgoing, false) {
                rows.push((at, ChangeKind::Superseded, old, Some(node)));
                replaced.insert(old);
            }
        }
        let ended = docs().filter(|(node, _)| !replaced.contains(node));
        rows.extend(ended.filter_map(|(node, doc)| {
            let at = within(doc.window().until)?;
            Some((at, ChangeKind::Ended, node, None))
        }));
        rows.extend(docs().filter_map(|(node, doc)| {
            let created = within(doc.created).map(|at| (at, ChangeKind::Created));
            let modified = || within(doc.modified).map(|at| (at, ChangeKind::Modified));
            let (at, kind) = created.or_else(modified)?;
            Some((at, kind, node, None))
        }));
        rows
    }

    fn change(&self, (at, kind, from, to): Row) -> Option<Change> {
        let doc = self.at_node(from)?;
        let ended = kind == ChangeKind::Ended;
        let reason = if doc.valid_until == Some(at) {
            EndReason::ValidUntil
        } else {
            EndReason::Ttl
        };
        let others = if ended {
            self.superseding(from, Direction::Incoming, false)
        } else {
            Vec::new()
        };
        Some(Change {
            kind,
            at,
            from: doc.id.clone(),
            to: to.and_then(|to| self.at_node(to)).map(|doc| doc.id.clone()),
            reason: ended.then_some(reason),
            replaced_by: self.ids(others),
        })
    }
}
