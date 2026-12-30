//! The tools that follow relationships.

use std::collections::BTreeMap;

use mif_retrieval_core::{DocId, Instant, Stage};
use mif_retrieval_graph::{
    ChangeKind, Counts, DeclaredTo, Declares, Direction, EndReason, Graph, MAX_DEPTH, MAX_HOPS,
    MAX_NEIGHBORHOOD_DEPTH, MAX_PATH_STEPS, Omitted, Page, PathStep, Related, RelationshipQuery,
    Texts, Via,
};
use mif_retrieval_store::Filter;
use schemars::JsonSchema;
use serde::Serialize;
use serde_json::{Map, Value, json};

use crate::answer::{Answer, Body, DocRef, Listed};
use crate::engine::{Engine, Work, known_types};
use crate::entity::EntityOf;
use crate::envelope::{Metadata, Name, Text};
use crate::{ToolError, args};

/// The most documents whose relationships are listed together.
const MAX_CONCEPTS: usize = 10;

/// Numbers of relationships by type.
#[derive(Serialize, JsonSchema)]
pub struct NamedCounts {
    /// Those that the document declares.
    #[schemars(with = "BTreeMap<String, usize>")]
    outgoing: BTreeMap<Name, usize>,
    /// Those declared to it.
    #[schemars(with = "BTreeMap<String, usize>")]
    incoming: BTreeMap<Name, usize>,
}

impl From<Counts> for NamedCounts {
    fn from(counts: Counts) -> Self {
        let named = |side: BTreeMap<String, usize>| {
            let side = side.into_iter().map(|(name, n)| (Name(name), n));
            side.collect()
        };
        Self {
            outgoing: named(counts.outgoing),
            incoming: named(counts.incoming),
        }
    }
}

/// A relationship of a listing.
#[derive(Serialize, JsonSchema)]
pub struct Row {
    hop: usize,
    /// The document that it was read from; none when an entity was asked about.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<String>")]
    from: Option<DocId>,
    #[serde(rename = "type")]
    edge_type: Name,
    #[schemars(with = "String")]
    direction: Direction,
    #[serde(skip_serializing_if = "Option::is_none")]
    to: Option<DocRef>,
    /// The target as written, when it leads to no document.
    #[serde(skip_serializing_if = "Option::is_none")]
    target: Option<Name>,
    /// The entity that the target names, when only a record describes it.
    #[serde(skip_serializing_if = "Option::is_none")]
    entity: Option<EntityOf>,
    strength: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    metadata: Option<Metadata>,
    #[serde(skip_serializing_if = "Option::is_none")]
    counts: Option<NamedCounts>,
}

impl Row {
    pub fn of(graph: &Graph, related: Related) -> Self {
        Self {
            hop: related.hop,
            from: Some(related.from),
            edge_type: Name(related.edge_type),
            direction: related.direction,
            to: related.to.and_then(|id| DocRef::of(graph, &id)),
            target: related.target.map(Name),
            entity: related.entity.map(Into::into),
            strength: related.strength,
            metadata: Metadata::of(related.metadata),
            counts: related.counts.map(Into::into),
        }
    }

    /// A relationship that a document declares to the entity asked about.
    fn to_entity(graph: &Graph, declared: Declares) -> Self {
        Self {
            hop: 1,
            from: None,
            edge_type: Name(declared.edge_type),
            direction: Direction::Incoming,
            to: DocRef::of(graph, &declared.from),
            target: None,
            entity: None,
            strength: declared.strength,
            metadata: Metadata::of(declared.metadata),
            counts: None,
        }
    }
}

#[derive(Serialize, JsonSchema)]
pub struct RelationshipsSay {
    #[serde(flatten)]
    listed: Listed,
    /// With a second document: the hops to it; null when nothing leads there.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<usize>")]
    hops: Option<Value>,
}

#[derive(Serialize, JsonSchema)]
pub struct NeighborhoodSays {
    #[schemars(with = "String")]
    as_of: Instant,
    total_nodes: usize,
    total_edges: usize,
    #[schemars(with = "LeftOut")]
    omitted: Omitted,
    /// The offset of the next page of documents, when there is one.
    #[serde(skip_serializing_if = "Option::is_none")]
    next_offset: Option<usize>,
}

/// How [`Omitted`] is written.
#[derive(JsonSchema)]
#[expect(dead_code, reason = "only its schema is used")]
struct LeftOut {
    /// Documents that are on other pages.
    nodes: usize,
    /// Relationships that are on other pages.
    edges: usize,
    /// Documents that do not hold then.
    expired: usize,
    /// Relationships that lead to no document.
    unresolved: usize,
}

#[derive(Serialize, JsonSchema)]
struct Neighbor {
    #[serde(flatten)]
    doc: DocRef,
    hop: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    text: Option<Text>,
}

#[derive(Serialize, JsonSchema)]
struct Between {
    #[schemars(with = "String")]
    from: DocId,
    #[serde(rename = "type")]
    edge_type: Name,
    #[schemars(with = "String")]
    to: DocId,
    #[serde(skip_serializing_if = "Option::is_none")]
    metadata: Option<Metadata>,
}

#[derive(Serialize, JsonSchema)]
pub struct PathsSay {
    #[schemars(with = "String")]
    as_of: Instant,
    /// Null when there is no path.
    hops: Option<usize>,
    total: u64,
    /// How many lines are about both documents, on this page and the others.
    #[serde(skip_serializing_if = "Option::is_none")]
    lines_total: Option<usize>,
    /// How many of them are in one of the two documents.
    #[serde(skip_serializing_if = "Option::is_none")]
    lines_within: Option<usize>,
    /// The `lines_offset` of the next page of them, when there is one.
    #[serde(skip_serializing_if = "Option::is_none")]
    lines_next_offset: Option<usize>,
}

#[derive(Serialize, JsonSchema)]
pub struct OnPath {
    #[serde(flatten)]
    doc: DocRef,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    to_next: Vec<WayOn>,
    /// The line that links the document and the next, where one does.
    #[serde(skip_serializing_if = "Option::is_none")]
    stated: Option<StatedOn>,
}

/// A line that links two documents of a path.
#[derive(Serialize, JsonSchema)]
struct StatedOn {
    /// The document that the line is in: one of the two.
    doc: Option<DocRef>,
    line: usize,
    text: Text,
}

#[derive(Serialize, JsonSchema)]
struct WayOn {
    #[serde(rename = "type")]
    edge_type: Name,
    #[schemars(with = "String")]
    direction: Direction,
    #[serde(skip_serializing_if = "Option::is_none")]
    metadata: Option<Metadata>,
}

#[derive(Serialize, JsonSchema)]
pub struct DependentsSay {
    #[serde(flatten)]
    listed: Listed,
    concepts: usize,
}

#[derive(Serialize, JsonSchema)]
struct Dependent {
    doc: DocRef,
    line: usize,
    text: Text,
    /// The line of the call that it rests on. It is the caller's, but quotes
    /// the document that changed.
    rests_on: Name,
    #[schemars(with = "String")]
    via: Via,
    shared_sources: Vec<DocRef>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    shared_figures: Vec<Name>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    declares: Vec<Name>,
}

#[derive(Serialize, JsonSchema)]
pub struct ChangesSay {
    #[schemars(with = "String")]
    since: Instant,
    #[schemars(with = "String")]
    until: Instant,
    /// When the index was built, if `until` is later: a change to a document
    /// after this instant is not in the answer. For a release it is the time of
    /// the load, and its documents can be older.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<String>")]
    complete_until: Option<Instant>,
    total: usize,
    superseded: usize,
    ended: usize,
    created: usize,
    modified: usize,
    /// How many changes there are by the entity type of the document.
    #[schemars(with = "BTreeMap<String, usize>")]
    entity_types: BTreeMap<Name, usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    next_offset: Option<usize>,
}

/// The answer of `list_relationships`.
pub type Relationships = Body<RelationshipsSay, Rows>;
/// The answer of `expand_neighborhood`.
pub type Neighborhood = Body<NeighborhoodSays, Nodes>;
/// The answer of `find_path`.
pub type Paths = Body<PathsSay, Ways>;
/// The answer of `list_dependents`.
pub type Dependents = Body<DependentsSay, Lines>;
/// The answer of `list_changes`.
pub type Changes = Body<ChangesSay, Changed>;

#[derive(Serialize, JsonSchema)]
pub struct Rows {
    concepts: Vec<OfConcept>,
    /// The entity asked about, when only a record describes it.
    #[serde(skip_serializing_if = "Option::is_none")]
    entity: Option<EntityOf>,
    /// The relationship types in use.
    types: Vec<Name>,
    relationships: Vec<Row>,
}

#[derive(Serialize, JsonSchema)]
struct OfConcept {
    concept: Option<DocRef>,
    relationship_counts: NamedCounts,
}

#[derive(Serialize, JsonSchema)]
pub struct Nodes {
    nodes: Vec<Neighbor>,
    edges: Vec<Between>,
}

#[derive(Serialize, JsonSchema)]
pub struct Ways {
    paths: Vec<Vec<OnPath>>,
    /// With `include_text`, the lines that are about both documents: those of
    /// each that are about the other, then those of other documents. They
    /// need no relationship between the two. The kinds are those of
    /// `trace_impact`, and a "possible-conflict" is a lead to read.
    #[serde(skip_serializing_if = "Option::is_none")]
    together: Option<Vec<crate::impact::Stated>>,
}

#[derive(Serialize, JsonSchema)]
pub struct Lines {
    dependents: Vec<Dependent>,
}

#[derive(Serialize, JsonSchema)]
pub struct Changed {
    changes: Vec<Change>,
}

/// A document that was replaced, stopped holding, was created, or was changed.
#[derive(Serialize, JsonSchema)]
struct Change {
    /// "superseded", "ended", "created", or "modified". For "modified", `at`
    /// is when the document was last changed: the index holds one version of
    /// a document and does not say what changed in it.
    #[schemars(with = "String")]
    kind: ChangeKind,
    #[schemars(with = "String")]
    at: Instant,
    from: Option<DocRef>,
    /// What replaced it.
    #[serde(skip_serializing_if = "Option::is_none")]
    to: Option<DocRef>,
    /// Why it ended.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<String>")]
    reason: Option<EndReason>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    replaced_by: Vec<DocRef>,
}

/// What documents declare to the entity that `names` is, when it is one that
/// only a record describes.
fn of_entity(
    graph: &Graph,
    asked: &args::ListRelationships,
    names: &[String],
    work: &mut Work<'_>,
) -> Result<Option<Answer>, ToolError> {
    let [name] = names else {
        return Ok(None);
    };
    let Some((entity, _)) = graph.entity(name.trim()) else {
        return Ok(None);
    };
    let alone = matches!(asked.combine, args::Combined::Each)
        && asked.depth.unwrap_or(1) == 1
        && asked.path.is_empty()
        && asked.path_to.is_none();
    if !alone {
        return Err(ToolError::OnlyRecord(name.trim().to_string()));
    }
    let follow = args::follow(asked.types.clone(), asked.direction, asked.include_expired);
    let page = args::page(asked.limit, 50, asked.offset);
    let mut found = if follow.direction == Some(Direction::Outgoing) {
        // Those that the record of an entity holds are not in the graph.
        DeclaredTo::default()
    } else {
        work.step(Stage::Graph, |_| {
            Ok::<_, ToolError>(graph.declared_to(&entity.path, &follow, page))
        })?
    };
    if asked.counts_only {
        found.relationships.clear();
        found.next_offset = None;
    }
    let says = RelationshipsSay {
        listed: Listed {
            as_of: graph.at(),
            total: found.total,
            excluded_expired: found.excluded_expired,
            next_offset: found.next_offset,
        },
        hops: None,
    };
    let rows = found.relationships.into_iter();
    let untrusted = Rows {
        concepts: Vec::new(),
        entity: Some(entity.into()),
        types: found.types.into_keys().map(Name).collect(),
        relationships: rows.map(|row| Row::to_entity(graph, row)).collect(),
    };
    let count = untrusted.relationships.len();
    Answer::of(count, &Relationships { says, untrusted }).map(Some)
}

impl Engine {
    pub(crate) fn relationships(
        &self,
        arguments: Map<String, Value>,
        now: Instant,
        work: &mut Work<'_>,
    ) -> Result<Answer, ToolError> {
        let mut asked: args::ListRelationships = args::read(arguments)?;
        let names = std::mem::take(&mut asked.concept).list();
        args::within("the number of concept", names.len(), 1, MAX_CONCEPTS)?;
        args::within("the length of path", asked.path.len(), 0, MAX_PATH_STEPS)?;
        let depth = args::within("depth", asked.depth.unwrap_or(1), 1, MAX_DEPTH)?;
        let graph = self.graph(work, asked.as_of.unwrap_or(now))?;
        known_types(&graph, &asked.types)?;
        known_types(&graph, asked.path.iter().map(|hop| &hop.edge_type))?;
        if let Some(answer) = of_entity(&graph, &asked, &names, work)? {
            return Ok(answer);
        }
        let concepts: Result<Vec<DocId>, _> = names
            .iter()
            .map(|name| work.resolve(&graph, name))
            .collect();
        let path_to = asked.path_to.as_deref();
        let path_to = path_to.map(|name| work.resolve(&graph, name));
        let path = asked.path.into_iter().map(|hop| PathStep {
            edge_type: hop.edge_type,
            direction: match hop.direction {
                args::OneWay::Outgoing => Direction::Outgoing,
                args::OneWay::Incoming => Direction::Incoming,
            },
        });
        let query = RelationshipQuery {
            concepts: concepts?,
            combine: asked.combine.into(),
            depth,
            follow: args::follow(asked.types, asked.direction, asked.include_expired),
            path: path.collect(),
            path_to: path_to.transpose()?,
            neighbor_counts: asked.neighbor_counts,
            counts_only: asked.counts_only,
            page: args::page(asked.limit, 50, asked.offset),
        };
        let found = work.step(Stage::Graph, |_| graph.relationships(&query))?;
        let concepts = found.concepts.into_iter().map(|c| OfConcept {
            concept: DocRef::of(&graph, &c.id),
            relationship_counts: c.relationship_counts.into(),
        });
        let concepts = concepts.collect();
        let says = RelationshipsSay {
            listed: Listed {
                as_of: graph.at(),
                total: found.total,
                excluded_expired: found.excluded_expired,
                next_offset: found.next_offset,
            },
            hops: query.path_to.is_some().then(|| json!(found.hops)),
        };
        let types = found.types.into_iter().map(Name).collect();
        let rows = found.relationships.into_iter();
        let untrusted = Rows {
            concepts,
            entity: None,
            types,
            relationships: rows.map(|row| Row::of(&graph, row)).collect(),
        };
        let count = untrusted.relationships.len();
        Answer::of(count, &Relationships { says, untrusted })
    }

    pub(crate) fn neighborhood(
        &self,
        arguments: Map<String, Value>,
        now: Instant,
        work: &mut Work<'_>,
    ) -> Result<Answer, ToolError> {
        let asked: args::ExpandNeighborhood = args::read(arguments)?;
        let depth = asked.depth.unwrap_or(1);
        let depth = args::within("depth", depth, 1, MAX_NEIGHBORHOOD_DEPTH)?;
        let graph = self.graph(work, asked.as_of.unwrap_or(now))?;
        known_types(&graph, &asked.types)?;
        let follow = args::follow(asked.types, asked.direction, asked.include_expired);
        let page = Page {
            limit: asked.limit.unwrap_or(25),
            offset: asked.offset,
        };
        let found = work.step(Stage::Graph, |_| {
            graph.neighborhood(&asked.id, depth, page, &follow)
        })?;
        let mut nodes = Vec::with_capacity(found.nodes.len());
        for node in found.nodes {
            let text = if asked.include_text {
                self.summary(&node.id, work)?
            } else {
                None
            };
            let doc = DocRef::of(&graph, &node.id);
            nodes.extend(doc.map(|doc| Neighbor {
                doc,
                hop: node.hop,
                text,
            }));
        }
        let edges = found.edges.into_iter().map(|edge| Between {
            from: edge.from,
            edge_type: Name(edge.edge_type),
            to: edge.to,
            metadata: Metadata::of(edge.metadata),
        });
        let edges: Vec<Between> = edges.collect();
        let says = NeighborhoodSays {
            as_of: graph.at(),
            total_nodes: found.total_nodes,
            total_edges: found.total_edges,
            omitted: found.omitted,
            next_offset: found.next_offset,
        };
        Answer::of(
            nodes.len(),
            &Neighborhood {
                says,
                untrusted: Nodes { nodes, edges },
            },
        )
    }

    /// The summary of `id`, or else its first passage.
    fn summary(&self, id: &DocId, work: &mut Work<'_>) -> Result<Option<Text>, ToolError> {
        let rows = self.rows(work, id)?;
        let text = rows.and_then(|rows| {
            let first = rows.passages.into_iter().next().map(|p| p.body);
            rows.meta.summary.or(first)
        });
        Ok(text.map(|text| Text {
            doc: id.clone(),
            text,
        }))
    }

    pub(crate) fn paths(
        &self,
        arguments: Map<String, Value>,
        now: Instant,
        work: &mut Work<'_>,
    ) -> Result<Answer, ToolError> {
        let asked: args::FindPath = args::read(arguments)?;
        let hops = args::within("max_hops", asked.max_hops.unwrap_or(4), 1, MAX_HOPS)?;
        let graph = self.graph(work, asked.as_of.unwrap_or(now))?;
        known_types(&graph, &asked.types)?;
        let follow = args::follow(asked.types, asked.direction, asked.include_expired);
        let limit = asked.limit.unwrap_or(3);
        let from = work.resolve(&graph, &asked.from)?;
        let to = work.resolve(&graph, &asked.to)?;
        let who = &self.settings.who;
        let lines = args::page(asked.lines_limit, 10, asked.lines_offset);
        let (found, stated, both) = work.step(Stage::Graph, |index| {
            let found = graph.paths(&from, &to, hops, limit, &follow)?;
            let ids = |path: &Vec<mif_retrieval_graph::Step>| {
                let ids = path.iter().map(|step| step.id.clone());
                let next = path.iter().skip(1).map(|step| step.id.clone());
                ids.zip(next).collect::<Vec<_>>()
            };
            let pairs: Vec<(DocId, DocId)> = found.paths.iter().flat_map(ids).collect();
            if !asked.include_text {
                return Ok((found, Vec::new(), None));
            }
            let texts = Texts::load(index, who)?;
            let stated = graph.stated(&texts, &pairs);
            let both = graph.together(&texts, (&from, &to), asked.include_expired, lines)?;
            Ok::<_, mif_retrieval_graph::GraphError>((found, stated, Some(both)))
        })?;
        let mut stated = stated.into_iter();
        let paths = found.paths.into_iter();
        let paths = paths.map(|path| {
            let mut path = on_path(&graph, path);
            let joined = path.len().saturating_sub(1);
            for step in path.iter_mut().take(joined) {
                let line = stated.next().flatten();
                step.stated = line.map(|line| StatedOn {
                    doc: DocRef::of(&graph, &line.id),
                    line: line.line,
                    text: Text {
                        doc: line.id,
                        text: line.text,
                    },
                });
            }
            path
        });
        let paths: Vec<Vec<OnPath>> = paths.collect();
        let says = PathsSay {
            as_of: graph.at(),
            hops: found.hops,
            total: found.total,
            lines_total: both.as_ref().map(|both| both.total),
            lines_within: both.as_ref().map(|both| both.within),
            lines_next_offset: both.as_ref().and_then(|both| both.next_offset),
        };
        let together = both.map(|both| crate::impact::stated(&graph, both.said));
        Answer::of(
            paths.len(),
            &Paths {
                says,
                untrusted: Ways { paths, together },
            },
        )
    }

    pub(crate) fn dependents(
        &self,
        arguments: Map<String, Value>,
        now: Instant,
        work: &mut Work<'_>,
    ) -> Result<Answer, ToolError> {
        let asked: args::ListDependents = args::read(arguments)?;
        args::within("the number of old_lines", asked.old_lines.len(), 1, 50)?;
        let graph = self.graph(work, asked.as_of.unwrap_or(now))?;
        let id = work.resolve(&graph, &asked.concept)?;
        let who = &self.settings.who;
        let page = args::page(asked.limit, 25, asked.offset);
        let found = work.step(Stage::Graph, |index| {
            let texts = Texts::load(index, who)?;
            graph.dependents(&texts, &id, &asked.old_lines, asked.include_expired, page)
        })?;
        let names = |list: Vec<String>| list.into_iter().map(Name).collect();
        let lines = found.dependents.into_iter().filter_map(|line| {
            Some(Dependent {
                doc: DocRef::of(&graph, &line.id)?,
                line: line.line,
                text: Text {
                    doc: line.id,
                    text: line.text,
                },
                rests_on: Name(line.rests_on),
                via: line.via,
                shared_sources: DocRef::all(&graph, &line.shared_sources),
                shared_figures: names(line.shared_figures),
                declares: names(line.declares),
            })
        });
        let dependents: Vec<Dependent> = lines.collect();
        let says = DependentsSay {
            listed: Listed {
                as_of: graph.at(),
                total: found.total,
                excluded_expired: found.excluded_expired,
                next_offset: found.next_offset,
            },
            concepts: found.concepts,
        };
        Answer::of(
            dependents.len(),
            &Dependents {
                says,
                untrusted: Lines { dependents },
            },
        )
    }

    pub(crate) fn changes(
        &self,
        arguments: Map<String, Value>,
        now: Instant,
        work: &mut Work<'_>,
    ) -> Result<Answer, ToolError> {
        let asked: args::ListChanges = args::read(arguments)?;
        let until = asked.until.unwrap_or(now);
        if asked.since > until {
            let reason = "`since` must not be after `until`".to_string();
            return Err(ToolError::Argument(reason));
        }
        let graph = self.graph(work, until)?;
        let filter = Filter {
            namespaces: asked.namespace.list(),
            entity_types: asked.entity_type.list(),
            concept_types: asked.concept_type.list(),
            at: None,
        };
        let page = args::page(asked.limit, 50, asked.offset);
        let kinds: Vec<ChangeKind> = asked.kinds.into_iter().map(ChangeKind::from).collect();
        let found = work.stages.time(Stage::Graph, || {
            graph.changes_of(asked.since, until, &kinds, &filter, page)
        });
        let changes = found.changes.into_iter().map(|change| Change {
            kind: change.kind,
            at: change.at,
            from: DocRef::of(&graph, &change.from),
            to: change.to.and_then(|id| DocRef::of(&graph, &id)),
            reason: change.reason,
            replaced_by: DocRef::all(&graph, &change.replaced_by),
        });
        let changes: Vec<Change> = changes.collect();
        let says = ChangesSay {
            since: asked.since,
            until,
            complete_until: work
                .age
                .map(|age| age.built_at)
                .filter(|built_at| *built_at < until),
            total: found.total,
            superseded: found.superseded,
            ended: found.ended,
            created: found.created,
            modified: found.modified,
            entity_types: found
                .entity_types
                .into_iter()
                .map(|(entity_type, n)| (Name(entity_type), n))
                .collect(),
            next_offset: found.next_offset,
        };
        Answer::of(
            changes.len(),
            &Changes {
                says,
                untrusted: Changed { changes },
            },
        )
    }
}

/// The documents of a path.
pub fn on_path(graph: &Graph, path: Vec<mif_retrieval_graph::Step>) -> Vec<OnPath> {
    let steps = path.into_iter().filter_map(|step| {
        let ways = step.to_next.into_iter().map(|way| WayOn {
            edge_type: Name(way.edge_type),
            direction: way.direction,
            metadata: Metadata::of(way.metadata),
        });
        let to_next = ways.collect();
        DocRef::of(graph, &step.id).map(|doc| OnPath {
            doc,
            to_next,
            stated: None,
        })
    });
    steps.collect()
}
