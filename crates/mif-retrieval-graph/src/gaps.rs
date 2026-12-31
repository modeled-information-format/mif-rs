//! What the documents lack: relationships declared from one side only,
//! targets that no document has, and documents without a relationship that
//! is usual for their entity type (design, "What the documents lack").

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use mif_retrieval_core::{DocId, Target, cmp_utf16, relationship_token, resolve_target};
use petgraph::graph::NodeIndex;
use serde::Serialize;

use crate::graph::{Direction, Graph, Page};
use crate::standing::Standing;

/// The most gaps in an answer.
pub const MAX_GAPS: usize = 100;
/// The fewest pairs of a type, and documents of an entity type, that a rule
/// is learned from.
const ENOUGH: usize = 10;
/// A type answers another in this share of its pairs or more: three of five.
const INVERSE: (usize, usize) = (3, 5);
/// Documents of an entity type have a usual relationship in this share or
/// more: four in five.
const USUAL: (usize, usize) = (4, 5);

/// What is missing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum GapKind {
    /// Another document declares a relationship to the document, which does
    /// not declare the inverse back.
    OneSided,
    /// The target of a relationship is a document that is not there.
    BrokenTarget,
    /// The document lacks a relationship that is usual for its entity type.
    MissingUsual,
}

/// A gap.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Gap {
    /// What is missing.
    pub kind: GapKind,
    /// The document that the gap is at.
    pub id: DocId,
    /// The document that declares the relationship that is not answered.
    pub other: Option<DocId>,
    /// The type: what the other declares, what leads to no document, or what
    /// is usual.
    pub edge_type: String,
    /// The inverse type that the document does not declare.
    pub expected: Option<String>,
    /// The target that no document has, as written.
    pub target: Option<String>,
    /// Whether it is usual to declare the type or to be the target of it.
    pub direction: Option<Direction>,
    /// How many follow the rule.
    pub have: usize,
    /// Of how many.
    pub of: usize,
}

/// Two types that answer each other.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Inverse {
    /// A type.
    pub edge_type: String,
    /// The type that answers it.
    pub inverse: String,
    /// In how many pairs of documents it is answered.
    pub have: usize,
    /// Of how many pairs that have the type.
    pub of: usize,
}

/// A relationship that the documents of an entity type usually have.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Usual {
    /// The entity type.
    pub entity_type: String,
    /// The relationship type.
    pub edge_type: String,
    /// Whether they declare it or are the target of it.
    pub direction: Direction,
    /// How many have it.
    pub have: usize,
    /// Of how many.
    pub of: usize,
}

/// Which gaps to find.
#[derive(Debug, Clone)]
pub struct GapQuery {
    /// The kinds; all when empty.
    pub kinds: Vec<GapKind>,
    /// Only gaps at documents of these entity types; all when empty.
    pub entity_types: Vec<String>,
    /// Only gaps of these relationship types; all when empty.
    pub types: Vec<String>,
    /// Read documents and relationships that do not hold at the instant too.
    pub include_expired: bool,
    /// The part of the list.
    pub page: Page,
}

/// The gaps, and the rules that make them gaps.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Gaps {
    /// How many gaps there are, on this page and the others.
    pub total: usize,
    /// How many there are of each kind.
    pub kinds: BTreeMap<GapKind, usize>,
    /// The types that answer each other.
    pub inverses: Vec<Inverse>,
    /// The relationships that are usual for an entity type.
    pub usual: Vec<Usual>,
    /// The gaps of this page.
    pub gaps: Vec<Gap>,
    /// The offset of the next page, when there is one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub next_offset: Option<usize>,
}

/// Whether `have` of `of` is the `share` or more.
const fn at_least(have: usize, of: usize, share: (usize, usize)) -> bool {
    have * share.1 >= of * share.0
}

/// A gap with what it is ordered by.
struct Found {
    gap: Gap,
    node: NodeIndex,
    other: Option<NodeIndex>,
}

/// The relationships that hold between documents that hold.
struct Read<'g> {
    /// The types that each document declares to each other one.
    declared: HashMap<(NodeIndex, NodeIndex), BTreeSet<&'g str>>,
    /// The targets that lead to no document, with their type.
    broken: Vec<(NodeIndex, &'g str, &'g str)>,
    /// The documents that declare a relationship to an entity which only a
    /// record describes, with its type.
    to_records: BTreeSet<(NodeIndex, &'g str)>,
    /// The documents that were read, in the order of their paths.
    nodes: Vec<NodeIndex>,
}

impl Graph {
    /// The gaps that `query` asks for, the surest rule first.
    pub fn gaps(&self, query: &GapQuery) -> Gaps {
        let read = self.read(query.include_expired);
        let inverses = inverses(&read);
        let usual = self.usual(&read);
        let wanted = |kind: GapKind| query.kinds.is_empty() || query.kinds.contains(&kind);
        let mut found = Vec::new();
        if wanted(GapKind::OneSided) {
            found.extend(self.one_sided(&read, &inverses));
        }
        if wanted(GapKind::BrokenTarget) {
            found.extend(self.broken(&read));
        }
        if wanted(GapKind::MissingUsual) {
            found.extend(self.missing(&read, &usual));
        }
        let only: Vec<String> = query.types.iter().map(|t| relationship_token(t)).collect();
        let entity = |node: NodeIndex| self.at_node(node).and_then(|doc| doc.entity_type.clone());
        found.retain(|f| {
            let typed = only.is_empty()
                || only.contains(&f.gap.edge_type)
                || f.gap.expected.as_ref().is_some_and(|t| only.contains(t));
            let of_type = query.entity_types.is_empty()
                || entity(f.node).is_some_and(|e| query.entity_types.contains(&e));
            typed && of_type
        });
        found.sort_by(|a, b| {
            // The share of the rule, highest first, without division.
            let share = (b.gap.have * a.gap.of.max(1)).cmp(&(a.gap.have * b.gap.of.max(1)));
            a.gap
                .kind
                .cmp(&b.gap.kind)
                .then(share)
                .then_with(|| a.node.cmp(&b.node))
                .then_with(|| cmp_utf16(&a.gap.edge_type, &b.gap.edge_type))
                .then_with(|| a.other.cmp(&b.other))
                .then_with(|| a.gap.target.cmp(&b.gap.target))
        });
        let mut kinds = BTreeMap::new();
        for f in &found {
            *kinds.entry(f.gap.kind).or_insert(0) += 1;
        }
        let total = found.len();
        let gaps = found.into_iter().map(|f| f.gap).collect();
        let (gaps, next_offset) = query.page.of(gaps, MAX_GAPS);
        Gaps {
            total,
            kinds,
            inverses,
            usual,
            gaps,
            next_offset,
        }
    }

    /// The documents that hold, and the relationships that hold among them.
    fn read(&self, include_expired: bool) -> Read<'_> {
        let holds = |node: NodeIndex| include_expired || self.stands(node) == Standing::Current;
        let nodes = self.docs().filter_map(|doc| self.node(&doc.id).ok());
        let mut nodes: Vec<NodeIndex> = nodes.filter(|&node| holds(node)).collect();
        nodes.sort();
        let mut declared: HashMap<(NodeIndex, NodeIndex), BTreeSet<&str>> = HashMap::new();
        let mut broken = Vec::new();
        let mut to_records = BTreeSet::new();
        let links = nodes.iter().flat_map(|&node| {
            let links = self.links(node).into_iter();
            links.map(move |link| (node, link))
        });
        let links = links.filter(|(_, link)| {
            link.direction == Direction::Outgoing && (include_expired || !self.out_of_window(link))
        });
        for (node, link) in links {
            let edge_type = link.relation.edge_type.as_str();
            if link.far.is_none() && self.is_described(&link) {
                to_records.insert((node, edge_type));
            }
            let Some(far) = link.far else {
                broken.push((node, edge_type, link.relation.target.as_str()));
                continue;
            };
            if far != node && holds(far) {
                declared.entry((node, far)).or_default().insert(edge_type);
            }
        }
        Read {
            declared,
            broken,
            to_records,
            nodes,
        }
    }

    /// The relationships that the documents of an entity type usually have,
    /// by entity type, direction, and type.
    fn usual(&self, read: &Read<'_>) -> Vec<Usual> {
        let entity = |node: NodeIndex| {
            let doc = self.at_node(node);
            doc.and_then(|doc| doc.entity_type.as_deref())
        };
        let mut of: BTreeMap<&str, usize> = BTreeMap::new();
        for entity in read.nodes.iter().filter_map(|&node| entity(node)) {
            *of.entry(entity).or_insert(0) += 1;
        }
        let mut have: BTreeMap<(&str, Direction, &str), HashSet<NodeIndex>> = BTreeMap::new();
        for (node, direction, edge_type) in read.stated() {
            if let Some(entity) = entity(node) {
                let with = have.entry((entity, direction, edge_type)).or_default();
                with.insert(node);
            }
        }
        let rules = have.into_iter();
        let rules = rules.filter_map(|((entity, direction, edge_type), with)| {
            let of = of.get(entity).copied()?;
            let usual = of >= ENOUGH && at_least(with.len(), of, USUAL);
            usual.then(|| Usual {
                entity_type: entity.to_string(),
                edge_type: edge_type.to_string(),
                direction,
                have: with.len(),
                of,
            })
        });
        rules.collect()
    }

    /// The documents that do not answer a relationship with its inverse.
    fn one_sided(&self, read: &Read<'_>, inverses: &[Inverse]) -> Vec<Found> {
        let pairs = read.declared.iter().flat_map(|(&(from, to), types)| {
            let rules = inverses.iter();
            let rules = rules.filter(move |rule| types.contains(rule.edge_type.as_str()));
            rules.map(move |rule| (from, to, rule))
        });
        let found = pairs.filter_map(|(from, to, rule)| {
            let back = read.declared.get(&(to, from));
            let answered = back.is_some_and(|back| back.contains(rule.inverse.as_str()));
            let (doc, other) = (self.at_node(to)?, self.at_node(from)?);
            (!answered).then(|| Found {
                gap: Gap {
                    kind: GapKind::OneSided,
                    id: doc.id.clone(),
                    other: Some(other.id.clone()),
                    edge_type: rule.edge_type.clone(),
                    expected: Some(rule.inverse.clone()),
                    target: None,
                    direction: None,
                    have: rule.have,
                    of: rule.of,
                },
                node: to,
                other: Some(from),
            })
        });
        found.collect()
    }

    /// The relationships whose target is a document that is not there.
    fn broken(&self, read: &Read<'_>) -> Vec<Found> {
        let found = read.broken.iter().filter_map(|&(node, edge_type, target)| {
            let meant = resolve_target(target, self.source(node));
            let doc = self.at_node(node)?;
            matches!(meant, Target::Path(_) | Target::ConceptUrn(_)).then(|| Found {
                gap: Gap {
                    kind: GapKind::BrokenTarget,
                    id: doc.id.clone(),
                    other: None,
                    edge_type: edge_type.to_string(),
                    expected: None,
                    target: Some(target.to_string()),
                    direction: None,
                    have: 0,
                    of: 0,
                },
                node,
                other: None,
            })
        });
        found.collect()
    }

    /// The documents without a relationship that is usual for their entity
    /// type.
    fn missing(&self, read: &Read<'_>, usual: &[Usual]) -> Vec<Found> {
        let with: HashSet<(NodeIndex, Direction, &str)> = read.stated().collect();
        let rules = usual.iter().filter(|rule| rule.have < rule.of);
        let places = rules.flat_map(|rule| read.nodes.iter().map(move |&node| (rule, node)));
        let found = places.filter_map(|(rule, node)| {
            let doc = self.at_node(node)?;
            let of_type = doc.entity_type.as_deref() == Some(rule.entity_type.as_str());
            let has = with.contains(&(node, rule.direction, rule.edge_type.as_str()));
            (of_type && !has).then(|| Found {
                gap: Gap {
                    kind: GapKind::MissingUsual,
                    id: doc.id.clone(),
                    other: None,
                    edge_type: rule.edge_type.clone(),
                    expected: None,
                    target: None,
                    direction: Some(rule.direction),
                    have: rule.have,
                    of: rule.of,
                },
                node,
                other: None,
            })
        });
        found.collect()
    }
}

impl<'g> Read<'g> {
    /// Each end of each relationship: the document, whether it declares the
    /// relationship or is its target, and the type.
    fn ends(&self) -> impl Iterator<Item = (NodeIndex, Direction, &'g str)> + '_ {
        self.declared.iter().flat_map(|(&(from, to), types)| {
            types.iter().flat_map(move |&edge_type| {
                [
                    (from, Direction::Outgoing, edge_type),
                    (to, Direction::Incoming, edge_type),
                ]
            })
        })
    }

    /// [`Self::ends`], and the documents that declare a relationship to an entity
    /// which has only a record: for what is usual, that is a relationship too.
    fn stated(&self) -> impl Iterator<Item = (NodeIndex, Direction, &'g str)> + '_ {
        let recorded = self.to_records.iter();
        let recorded = recorded.map(|&(node, edge_type)| (node, Direction::Outgoing, edge_type));
        self.ends().chain(recorded)
    }

    /// Each relationship with each type that answers it: the type, and a
    /// type that the other document declares back.
    fn answers(&self) -> impl Iterator<Item = (&'g str, &'g str)> + '_ {
        self.declared.iter().flat_map(|(&(from, to), types)| {
            let back = self.declared.get(&(to, from));
            let back = back.into_iter().flatten().copied();
            back.flat_map(move |answer| types.iter().map(move |&edge_type| (edge_type, answer)))
        })
    }
}

/// The types that answer each other, by type.
fn inverses(read: &Read<'_>) -> Vec<Inverse> {
    let mut of: BTreeMap<&str, usize> = BTreeMap::new();
    let declared = read
        .ends()
        .filter(|&(_, direction, _)| direction == Direction::Outgoing);
    for (_, _, edge_type) in declared {
        *of.entry(edge_type).or_insert(0) += 1;
    }
    let mut answered: BTreeMap<&str, BTreeMap<&str, usize>> = BTreeMap::new();
    for (edge_type, answer) in read.answers() {
        let answers = answered.entry(edge_type).or_default();
        *answers.entry(answer).or_insert(0) += 1;
    }
    // The type that answers each most often, the first by name among equals.
    let best = |edge_type: &str| {
        let answers = answered.get(edge_type)?.iter();
        let best = answers.max_by(|a, b| a.1.cmp(b.1).then_with(|| cmp_utf16(b.0, a.0)))?;
        Some((*best.0, *best.1))
    };
    let enough = |edge_type: &str, have: usize| {
        let of = of.get(edge_type).copied().unwrap_or_default();
        (of >= ENOUGH && at_least(have, of, INVERSE)).then_some(of)
    };
    let rules = of.keys().filter_map(|&edge_type| {
        let (inverse, have) = best(edge_type)?;
        let (back, had) = best(inverse)?;
        let of = enough(edge_type, have)?;
        enough(inverse, had)?;
        (back == edge_type).then(|| Inverse {
            edge_type: edge_type.to_string(),
            inverse: inverse.to_string(),
            have,
            of,
        })
    });
    rules.collect()
}
