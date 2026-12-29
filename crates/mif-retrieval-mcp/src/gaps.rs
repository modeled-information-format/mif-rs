//! The tool that says what is missing among all the documents.

use std::collections::BTreeMap;

use mif_retrieval_core::{Instant, Stage};
use mif_retrieval_graph::{Direction, GapKind, GapQuery};
use schemars::JsonSchema;
use serde::Serialize;
use serde_json::{Map, Value};

use crate::answer::{Answer, Body, DocRef};
use crate::engine::{Engine, Work, known_types};
use crate::envelope::Name;
use crate::{ToolError, args};

/// The answer of `find_gaps`.
pub type Output = Body<Says, Found>;

/// What the server says of the gaps.
#[derive(Serialize, JsonSchema)]
pub struct Says {
    /// The instant that the answer is for.
    #[schemars(with = "String")]
    as_of: Instant,
    /// How many gaps there are, on this page and the others.
    total: usize,
    /// How many there are of each kind: "one-sided", "broken-target",
    /// "missing-usual".
    #[schemars(with = "BTreeMap<String, usize>")]
    kinds: BTreeMap<GapKind, usize>,
    /// The offset of the next page, when there is one.
    #[serde(skip_serializing_if = "Option::is_none")]
    next_offset: Option<usize>,
}

/// The gaps, and the rules that make them gaps.
#[derive(Serialize, JsonSchema)]
pub struct Found {
    /// The relationship types that answer each other in these documents.
    inverses: Vec<Pair>,
    /// The relationships that nearly all documents of an entity type have.
    usual: Vec<Rule>,
    gaps: Vec<Lacking>,
}

/// Two relationship types that answer each other.
#[derive(Serialize, JsonSchema)]
struct Pair {
    #[serde(rename = "type")]
    edge_type: Name,
    inverse: Name,
    /// In how many pairs of documents the type is answered.
    have: usize,
    /// Of how many pairs that have it.
    of: usize,
}

/// A relationship that is usual for an entity type.
#[derive(Serialize, JsonSchema)]
struct Rule {
    entity_type: Name,
    #[serde(rename = "type")]
    edge_type: Name,
    /// "outgoing": they declare it. "incoming": they are the target of it.
    #[schemars(with = "String")]
    direction: Direction,
    have: usize,
    of: usize,
}

/// A gap.
#[derive(Serialize, JsonSchema)]
struct Lacking {
    /// "one-sided": `other` declares `type` to `doc`, which does not declare
    /// `expected` back. "broken-target": `doc` declares `type` to `target`,
    /// which no document is. "missing-usual": `doc` does not declare `type`,
    /// or is not the target of it, as `have` of `of` of its entity type are;
    /// a lead, since it may differ for a reason.
    #[schemars(with = "String")]
    kind: GapKind,
    doc: DocRef,
    #[serde(skip_serializing_if = "Option::is_none")]
    other: Option<DocRef>,
    #[serde(rename = "type")]
    edge_type: Name,
    #[serde(skip_serializing_if = "Option::is_none")]
    expected: Option<Name>,
    #[serde(skip_serializing_if = "Option::is_none")]
    target: Option<Name>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<String>")]
    direction: Option<Direction>,
    /// How many follow the rule that makes this a gap.
    #[serde(skip_serializing_if = "is_zero")]
    have: usize,
    /// Of how many.
    #[serde(skip_serializing_if = "is_zero")]
    of: usize,
}

#[expect(
    clippy::trivially_copy_pass_by_ref,
    reason = "serde passes a reference"
)]
const fn is_zero(n: &usize) -> bool {
    *n == 0
}

impl Engine {
    pub(crate) fn gaps(
        &self,
        arguments: Map<String, Value>,
        now: Instant,
        work: &mut Work<'_>,
    ) -> Result<Answer, ToolError> {
        let asked: args::FindGaps = args::read(arguments)?;
        let graph = self.graph(work, asked.as_of.unwrap_or(now))?;
        known_types(&graph, &asked.types)?;
        let query = GapQuery {
            kinds: asked.kinds.into_iter().map(GapKind::from).collect(),
            entity_types: asked.entity_type.list(),
            types: asked.types,
            include_expired: asked.include_expired,
            page: args::page(asked.limit, 25, asked.offset),
        };
        let found = work.stages.time(Stage::Graph, || graph.gaps(&query));
        let gaps = found.gaps.into_iter().filter_map(|gap| {
            Some(Lacking {
                kind: gap.kind,
                doc: DocRef::of(&graph, &gap.id)?,
                other: gap.other.and_then(|id| DocRef::of(&graph, &id)),
                edge_type: Name(gap.edge_type),
                expected: gap.expected.map(Name),
                target: gap.target.map(Name),
                direction: gap.direction,
                have: gap.have,
                of: gap.of,
            })
        });
        let gaps: Vec<Lacking> = gaps.collect();
        let inverses = found.inverses.into_iter().map(|pair| Pair {
            edge_type: Name(pair.edge_type),
            inverse: Name(pair.inverse),
            have: pair.have,
            of: pair.of,
        });
        let usual = found.usual.into_iter().map(|rule| Rule {
            entity_type: Name(rule.entity_type),
            edge_type: Name(rule.edge_type),
            direction: rule.direction,
            have: rule.have,
            of: rule.of,
        });
        let says = Says {
            as_of: graph.at(),
            total: found.total,
            kinds: found.kinds,
            next_offset: found.next_offset,
        };
        Answer::of(
            gaps.len(),
            &Output {
                says,
                untrusted: Found {
                    inverses: inverses.collect(),
                    usual: usual.collect(),
                    gaps,
                },
            },
        )
    }
}
