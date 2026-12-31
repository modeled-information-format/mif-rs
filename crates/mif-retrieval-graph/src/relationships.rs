//! The relationships of documents, listed, counted, compared, and followed:
//! a port of the plugin's `mif_vault_list_relationships`.

use std::collections::{BTreeMap, BTreeSet, HashSet};

use mif_retrieval_core::{DocId, cmp_utf16, relationship_token};
use petgraph::graph::NodeIndex;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::graph::{Direction, Follow, Graph, Link, Page};
use crate::paths::MAX_HOPS;
use crate::walk::{Row, key, left_out, walk};
use crate::{EntityRecorded, GraphError};

/// The most hops that a listing follows.
pub const MAX_DEPTH: usize = 3;
/// The most steps of a path of types.
pub const MAX_PATH_STEPS: usize = 4;
/// The most relationships in an answer.
pub const MAX_RELATIONSHIPS: usize = 100;

/// What to do with the relationships of several documents.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Combine {
    /// List those of each.
    #[default]
    Each,
    /// The documents related to all of them.
    Intersect,
    /// The documents related to any of them.
    Union,
    /// The documents related to the first and to none of the others.
    Subtract,
}

/// One hop of a path of types.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PathStep {
    /// The type to follow.
    pub edge_type: String,
    /// The direction to follow it in.
    pub direction: Direction,
}

/// Which relationships to list.
#[derive(Debug, Clone)]
pub struct RelationshipQuery {
    /// The documents asked about.
    pub concepts: Vec<DocId>,
    /// What to do with the relationships of several.
    pub combine: Combine,
    /// How many hops to follow.
    pub depth: usize,
    /// Which relationships count.
    pub follow: Follow,
    /// One type and direction per hop, in place of the depth, types, and
    /// direction; none when empty.
    pub path: Vec<PathStep>,
    /// A second document: list the path to it that is found first.
    pub path_to: Option<DocId>,
    /// Whether to count the relationships of each document listed.
    pub neighbor_counts: bool,
    /// Whether to count only, and list nothing.
    pub counts_only: bool,
    /// Which part of the list.
    pub page: Page,
}

/// How many relationships of each type a document declares, and how many
/// others declare to it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Counts {
    /// Those it declares.
    pub outgoing: BTreeMap<String, usize>,
    /// Those declared to it.
    pub incoming: BTreeMap<String, usize>,
}

/// A document asked about, with all its relationships counted.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Summary {
    /// The document.
    pub id: DocId,
    /// Its relationships, whatever the filters: they show what else is there.
    pub relationship_counts: Counts,
}

/// A relationship of a listing.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Related {
    /// How many hops from the document asked about, from 1.
    pub hop: usize,
    /// The document it was read from.
    pub from: DocId,
    /// Its type.
    #[serde(rename = "type")]
    pub edge_type: String,
    /// Which end `from` is.
    pub direction: Direction,
    /// The document at the other end, when there is one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub to: Option<DocId>,
    /// The target as written, when it leads to no document.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub target: Option<String>,
    /// The entity that the target names, when no document defines it and a
    /// record describes it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub entity: Option<EntityRecorded>,
    /// Its strength, from 0 to 1.
    pub strength: f64,
    /// Its metadata, or `null`.
    #[serde(skip_serializing_if = "Value::is_null")]
    pub metadata: Value,
    /// The relationships of the document at the other end, when asked for.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub counts: Option<Counts>,
}

/// The relationships of some documents.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Relationships {
    /// The documents asked about.
    pub concepts: Vec<Summary>,
    /// How many relationships there are, on this page and the others.
    pub total: usize,
    /// How many relationships were left out because they, or what they lead
    /// to, do not hold at the instant.
    pub excluded_expired: usize,
    /// The types of all the relationships.
    pub types: Vec<String>,
    /// With a second document: the hops to it, when there is a path.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hops: Option<usize>,
    /// The relationships of this page.
    pub relationships: Vec<Related>,
    /// The offset of the next page, when there is one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub next_offset: Option<usize>,
}

impl RelationshipQuery {
    /// The relationships of `concepts`, one hop away and in both directions.
    pub const fn of(concepts: Vec<DocId>) -> Self {
        Self {
            concepts,
            combine: Combine::Each,
            depth: 1,
            follow: Follow {
                types: Vec::new(),
                direction: None,
                include_expired: false,
            },
            path: Vec::new(),
            path_to: None,
            neighbor_counts: false,
            counts_only: false,
            page: Page {
                limit: 50,
                offset: 0,
            },
        }
    }

    /// Fails when the parts of the query do not go together.
    fn check(&self, starts: usize) -> Result<(), GraphError> {
        let sets = self.combine != Combine::Each;
        let problem = if starts == 0 {
            "name at least one document"
        } else if sets && starts < 2 {
            "combine needs at least two different documents"
        } else if sets && !self.path.is_empty() {
            "combine compares each document's own relationships and cannot be used with path"
        } else if self.path.len() > MAX_PATH_STEPS {
            "path has more than 4 steps"
        } else if self.path_to.is_some() && (starts != 1 || sets || !self.path.is_empty()) {
            "path_to takes one document and cannot be used with combine or path"
        } else {
            return Ok(());
        };
        Err(GraphError::Query(problem))
    }

    /// Whether a relationship found at `hop` is followed.
    fn allows(&self, hop: usize, link: &Link<'_>) -> bool {
        if self.path.is_empty() {
            return self.follow.lets(link);
        }
        self.path.get(hop - 1).is_some_and(|step| {
            relationship_token(&step.edge_type) == link.relation.edge_type
                && step.direction == link.direction
        })
    }
}

/// The rows of an answer, before they are cut to a page.
#[derive(Default)]
struct Found<'g> {
    rows: Vec<Row<'g>>,
    excluded: usize,
    hops: Option<usize>,
}

impl Graph {
    /// The relationships that `query` asks for.
    ///
    /// Those of one document are in the order of hop, type, direction, and
    /// target; documents are in the order given. A path is in its own order.
    pub fn relationships(&self, query: &RelationshipQuery) -> Result<Relationships, GraphError> {
        let mut seen = HashSet::new();
        let mut starts = Vec::new();
        for id in &query.concepts {
            let node = self.node(id)?;
            starts.extend(seen.insert(node).then_some(node));
        }
        query.check(starts.len())?;
        let goal = query.path_to.as_ref().map(|to| self.node(to)).transpose()?;
        let concepts = starts.iter().filter_map(|&node| {
            Some(Summary {
                id: self.at_node(node)?.id.clone(),
                relationship_counts: self.counts(node),
            })
        });
        let concepts: Vec<Summary> = concepts.collect();
        if query.counts_only && goal.is_none() && query.combine == Combine::Each {
            return Ok(tallied(query, concepts));
        }
        let found = goal.map_or_else(
            || self.listed(query, &starts),
            |goal| self.path_rows(query, starts[0], goal),
        );
        let types: BTreeSet<&str> = found
            .rows
            .iter()
            .map(|r| &*r.link.relation.edge_type)
            .collect();
        let types = types.into_iter().map(str::to_string).collect();
        let total = found.rows.len();
        let (rows, next_offset) = query.page.of(found.rows, MAX_RELATIONSHIPS);
        let listed = rows.iter().filter(|_| !query.counts_only);
        Ok(Relationships {
            concepts,
            total,
            excluded_expired: found.excluded,
            types,
            hops: found.hops,
            relationships: listed.filter_map(|row| self.related(query, row)).collect(),
            next_offset: next_offset.filter(|_| !query.counts_only),
        })
    }

    /// The path from `start` to `goal` that is found first. A step that is
    /// declared under several conditions has a row for each: those of its type
    /// and direction that differ in their metadata.
    fn path_rows(&self, query: &RelationshipQuery, start: NodeIndex, goal: NodeIndex) -> Found<'_> {
        // The direction is not used: a path goes either way.
        let follow = Follow {
            direction: None,
            ..query.follow.clone()
        };
        let hides = |node| !follow.include_expired && self.lapsed(node);
        let search = self.search(start, goal, MAX_HOPS, &follow, hides);
        let mut found = Found {
            hops: search.hops,
            ..Found::default()
        };
        for row in search.first().unwrap_or_default() {
            let is_same = |link: &Link<'_>| {
                (link.far, link.direction) == (row.link.far, row.link.direction)
                    && link.relation.edge_type == row.link.relation.edge_type
            };
            let links = self.links(row.from).into_iter().filter(is_same);
            let ended = |link: &Link<'_>| !follow.include_expired && self.out_of_window(link);
            let (ended, mut holding): (Vec<_>, Vec<_>) = links.partition(ended);
            let mut listed = HashSet::new();
            holding.retain(|link| listed.insert(key(row.from, link)));
            let hidden = ended.iter().map(|link| key(row.from, link)).collect();
            let rows = holding.into_iter().map(|link| Row { link, ..row });
            found.rows.extend(rows);
            found.excluded += left_out(&hidden, &listed);
        }
        found
    }

    /// The relationships of each of `starts`, or of the sets they make.
    fn listed(&self, query: &RelationshipQuery, starts: &[NodeIndex]) -> Found<'_> {
        let hops = match (query.combine, query.path.len()) {
            (Combine::Each, 0) => query.depth.clamp(1, MAX_DEPTH),
            (Combine::Each, steps) => steps,
            _ => 1,
        };
        let mut excluded = 0;
        let mut lists = Vec::new();
        for &start in starts {
            let hides = |link: &Link<'_>| !query.follow.include_expired && self.hides(start, link);
            let allows = |hop: usize, _, link: &Link<'_>| query.allows(hop, link);
            let (mut rows, hidden) = walk(start, hops, |node| self.links(node), allows, hides);
            self.sort(&mut rows);
            excluded += hidden;
            lists.push(rows);
        }
        let rows = match query.combine {
            Combine::Each => lists.concat(),
            combine => self.combined(combine, &lists),
        };
        Found {
            rows,
            excluded,
            hops: None,
        }
    }

    /// One relationship to each document that the sets of far ends leave.
    fn combined<'g>(&self, combine: Combine, lists: &[Vec<Row<'g>>]) -> Vec<Row<'g>> {
        let far = |rows: &Vec<Row<'g>>| -> HashSet<NodeIndex> {
            rows.iter().filter_map(|row| row.link.far).collect()
        };
        let sets: Vec<HashSet<NodeIndex>> = lists.iter().map(far).collect();
        let others = sets.get(1..).unwrap_or_default();
        let first = lists.iter().take(if combine == Combine::Union {
            lists.len()
        } else {
            1
        });
        let mut seen = HashSet::new();
        let mut rows: Vec<Row<'g>> = Vec::new();
        for row in first.flatten() {
            let Some(far) = row.link.far else { continue };
            let kept = match combine {
                Combine::Intersect => others.iter().all(|set| set.contains(&far)),
                Combine::Subtract => !others.iter().any(|set| set.contains(&far)),
                Combine::Union | Combine::Each => true,
            };
            if kept && seen.insert(far) {
                rows.push(*row);
            }
        }
        self.sort(&mut rows);
        rows
    }

    /// Sorts rows by hop, type, direction, and target, then by the document
    /// they were read from.
    fn sort(&self, rows: &mut [Row<'_>]) {
        // What a relationship leads to: a path, or else the target as written.
        let target = |row: &Row<'_>| {
            let far = row.link.far.map(|far| self.source(far).to_string());
            far.unwrap_or_else(|| row.link.relation.target.clone())
        };
        rows.sort_by(|a, b| {
            let (x, y) = (&a.link, &b.link);
            a.hop
                .cmp(&b.hop)
                .then_with(|| cmp_utf16(&x.relation.edge_type, &y.relation.edge_type))
                .then(x.direction.cmp(&y.direction))
                .then_with(|| cmp_utf16(&target(a), &target(b)))
                .then_with(|| cmp_utf16(self.source(a.from), self.source(b.from)))
        });
    }

    fn counts(&self, node: NodeIndex) -> Counts {
        let mut counts = Counts::default();
        for link in self.links(node) {
            let side = match link.direction {
                Direction::Outgoing => &mut counts.outgoing,
                Direction::Incoming => &mut counts.incoming,
            };
            *side.entry(link.relation.edge_type.clone()).or_default() += 1;
        }
        counts
    }

    fn related(&self, query: &RelationshipQuery, row: &Row<'_>) -> Option<Related> {
        let (link, relation) = (row.link, row.link.relation);
        let far = link.far.and_then(|far| self.at_node(far));
        let counted = link.far.filter(|_| query.neighbor_counts);
        Some(Related {
            hop: row.hop,
            from: self.at_node(row.from)?.id.clone(),
            edge_type: relation.edge_type.clone(),
            direction: link.direction,
            to: far.map(|doc| doc.id.clone()),
            target: far.is_none().then(|| relation.target.clone()),
            entity: self.far_entity(&link),
            strength: decimal(relation.strength),
            metadata: relation.metadata.clone(),
            counts: counted.map(|far| self.counts(far)),
        })
    }
}

/// The number that `strength` was written as: 0.9, not the nearest to it that
/// the index can hold.
pub fn decimal(strength: f32) -> f64 {
    strength
        .to_string()
        .parse()
        .unwrap_or_else(|_| f64::from(strength))
}

/// The answer that only counts: the totals come from the counts of the
/// documents asked about, in the direction and of the types asked for.
fn tallied(query: &RelationshipQuery, concepts: Vec<Summary>) -> Relationships {
    let follow = &query.follow;
    let wanted: Vec<String> = follow.types.iter().map(|t| relationship_token(t)).collect();
    let mut types = BTreeSet::new();
    let mut total = 0;
    for counts in concepts.iter().map(|c| &c.relationship_counts) {
        let sides = [
            (Direction::Outgoing, &counts.outgoing),
            (Direction::Incoming, &counts.incoming),
        ];
        let sides = sides
            .iter()
            .filter(|(side, _)| follow.direction.is_none_or(|d| d == *side));
        for (edge_type, n) in sides.flat_map(|(_, counts)| counts.iter()) {
            if wanted.is_empty() || wanted.contains(edge_type) {
                types.insert(edge_type.clone());
                total += n;
            }
        }
    }
    Relationships {
        concepts,
        total,
        excluded_expired: 0,
        types: types.into_iter().collect(),
        hops: None,
        relationships: Vec::new(),
        next_offset: None,
    }
}
