//! The tool that says what a change to one document touches.

use std::collections::BTreeMap;

use mif_retrieval_core::{Instant, Stage};
use mif_retrieval_graph::{
    Follow, Graph, GraphError, ImpactKind, MAX_DEPTH, RelationshipQuery, Said, Texts,
};
use schemars::JsonSchema;
use serde::Serialize;
use serde_json::{Map, Value};

use crate::answer::{Answer, Body, DocRef, Listed};
use crate::engine::{Engine, Work, resolve};
use crate::envelope::{Name, Text};
use crate::relations::Row;
use crate::{ToolError, args};

/// The answer of `trace_impact`.
pub type Output = Body<Says, Found>;

/// What the server says of the lines and the relationships.
#[derive(Serialize, JsonSchema)]
pub struct Says {
    #[serde(flatten)]
    listed: Listed,
    /// How many documents the lines are in.
    concepts: usize,
    /// How many lines there are of each kind, on this page and the others:
    /// "conflict", "possible-conflict", "states", "lists".
    #[schemars(with = "BTreeMap<String, usize>")]
    kinds: BTreeMap<ImpactKind, usize>,
    /// How many relationships there are within `relationships_depth`, on this
    /// page and the others.
    relationships_total: usize,
    /// How many relationships were left out because they, or what they lead
    /// to, do not hold then.
    relationships_excluded_expired: usize,
    /// The `relationships_offset` of their next page, when there is one.
    #[serde(skip_serializing_if = "Option::is_none")]
    relationships_next_offset: Option<usize>,
}

/// What the documents say.
#[derive(Serialize, JsonSchema)]
pub struct Found {
    /// The document that was asked about.
    concept: Option<DocRef>,
    /// Its own terms, by which a possible conflict is found.
    terms: Vec<Name>,
    lines: Vec<Stated>,
    /// The relationships of the document in both directions, as
    /// `list_relationships` gives them, whether or not a line tells of them.
    relationships: Vec<Row>,
}

/// A line of another document.
#[derive(Serialize, JsonSchema)]
pub struct Stated {
    /// "conflict": it cites or names the document and speaks of trouble.
    /// "possible-conflict": it does neither, has terms of the document, and
    /// speaks of trouble; a lead to read, not a finding. "states": it cites
    /// or names the document and tells something. "lists": it only lists it.
    #[schemars(with = "String")]
    kind: ImpactKind,
    doc: DocRef,
    line: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    heading: Option<Name>,
    /// The head of the table that the line is a row of.
    #[serde(skip_serializing_if = "Option::is_none")]
    head: Option<Name>,
    /// The line, whole.
    text: Text,
    /// Whether the line links the document.
    cites: bool,
    /// Its words that speak of trouble.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    trouble: Vec<Name>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    shared_terms: Vec<Name>,
    /// The types of the relationships that its document declares to the
    /// document.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    declares: Vec<Name>,
    /// The types of those that the document declares to its document.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    declared_by: Vec<Name>,
    /// The other documents that have the same line.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    repeated_in: Vec<DocRef>,
}

/// The lines as an answer has them.
pub fn stated(graph: &Graph, said: Vec<Said>) -> Vec<Stated> {
    let names = |list: Vec<String>| list.into_iter().map(Name).collect();
    let lines = said.into_iter().filter_map(|said| {
        Some(Stated {
            kind: said.kind,
            doc: DocRef::of(graph, &said.id)?,
            line: said.line,
            heading: said.heading.map(Name),
            head: said.head.map(Name),
            text: Text {
                doc: said.id,
                text: said.text,
            },
            cites: said.cites,
            trouble: names(said.trouble),
            shared_terms: names(said.shared_terms),
            declares: names(said.declares),
            declared_by: names(said.declared_by),
            repeated_in: DocRef::all(graph, &said.repeated_in),
        })
    });
    lines.collect()
}

impl Engine {
    pub(crate) fn impact(
        &self,
        arguments: Map<String, Value>,
        now: Instant,
        work: &mut Work<'_>,
    ) -> Result<Answer, ToolError> {
        let asked: args::TraceImpact = args::read(arguments)?;
        let depth = asked.relationships_depth.unwrap_or(1);
        let depth = args::within("relationships_depth", depth, 1, MAX_DEPTH)?;
        let graph = self.graph(work, asked.as_of.unwrap_or(now))?;
        let id = resolve(&graph, &asked.concept)?;
        let who = &self.settings.who;
        let page = args::page(asked.limit, 25, asked.offset);
        let query = RelationshipQuery {
            depth,
            follow: Follow {
                include_expired: asked.include_expired,
                ..Follow::default()
            },
            page: args::page(asked.relationships_limit, 50, asked.relationships_offset),
            ..RelationshipQuery::of(vec![id.clone()])
        };
        let (found, related) = work.step(Stage::Graph, |index| {
            let texts = Texts::load(index, who)?;
            let found = graph.impact(&texts, &id, asked.include_expired, page)?;
            Ok::<_, GraphError>((found, graph.relationships(&query)?))
        })?;
        let names = |list: Vec<String>| list.into_iter().map(Name).collect();
        let lines = stated(&graph, found.said);
        let says = Says {
            listed: Listed {
                as_of: graph.at(),
                total: found.total,
                excluded_expired: found.excluded_expired,
                next_offset: found.next_offset,
            },
            concepts: found.concepts,
            kinds: found.kinds,
            relationships_total: related.total,
            relationships_excluded_expired: related.excluded_expired,
            relationships_next_offset: related.next_offset,
        };
        let rows = related.relationships.into_iter();
        let relationships: Vec<Row> = rows.map(|row| Row::of(&graph, row)).collect();
        Answer::of(
            lines.len() + relationships.len(),
            &Output {
                says,
                untrusted: Found {
                    concept: DocRef::of(&graph, &id),
                    terms: names(found.terms),
                    lines,
                    relationships,
                },
            },
        )
    }
}
