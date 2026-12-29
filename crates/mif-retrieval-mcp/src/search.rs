//! `mif_retrieval_search`.

use mif_retrieval_core::{DocId, Freshness, Instant, Stage};
use mif_retrieval_graph::{Direction, FoldOptions, FoldRow, Graph};
use mif_retrieval_pipeline::{
    CONTEXT_TOKENS, Candidate, DEPTH, Found, Mode, Piece, PipelineError, Query, Reranked, Route,
    Searcher, assemble,
};
use schemars::JsonSchema;
use serde::Serialize;
use serde_json::{Map, Value};

use crate::answer::{Answer, Body, DocRef, Listed};
use crate::concept::Source;
use crate::engine::{Engine, Work, resolve};
use crate::envelope::{Name, Text};
use crate::pointer::{Pointer, dated, pointers};
use crate::question::{Matched, Question, all_named, question};
use crate::{ToolError, args};

/// The longest question.
const MAX_QUERY: usize = 1_000;

/// What the server says of the results.
#[derive(Serialize, JsonSchema)]
pub struct Says {
    #[serde(flatten)]
    listed: Listed,
    mode: &'static str,
    reranked: bool,
    folded_superseded: usize,
    /// The tools that answer more of the question than a search does, when
    /// it names documents or is about time. Call them for the answer; the
    /// results below are only the passages nearest to the question.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    better_asked: Vec<Pointer>,
}

/// A result.
#[derive(Serialize, JsonSchema)]
struct Hit {
    #[serde(flatten)]
    doc: DocRef,
    /// Its own score, or that of the version it replaced.
    score: f64,
    #[schemars(with = "String")]
    freshness: Freshness,
    #[serde(skip_serializing_if = "Option::is_none")]
    replaced_by: Option<DocRef>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    superseded: Vec<DocRef>,
    #[serde(skip_serializing_if = "is_zero")]
    superseded_more: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    heading: Option<Name>,
    /// What answers best, in whole lines.
    text: Text,
    /// What the text is: its whole "section"; a "block" of a longer section,
    /// which is the paragraph, list, or table rows that were found, rows under
    /// the head of their table; or the "passage" that was found, where it is a
    /// part of one very long line.
    shows: &'static str,
    /// Where the section is, when the text is not all of it: `get_concept`
    /// reads it from that offset.
    #[serde(skip_serializing_if = "Option::is_none")]
    section: Option<Longer>,
    /// Some of its relationships, those to other results first.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    relationships: Vec<Line>,
    /// How many it has; `list_relationships` has them all.
    relationships_total: usize,
    /// The documents that it contradicts, or that contradict it.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    conflicts_with: Vec<DocRef>,
    /// What it cites.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    citations: Vec<Source>,
}

/// Where a section is in its document, in characters.
#[derive(Serialize, JsonSchema)]
struct Longer {
    /// How many come before it.
    offset: usize,
    /// How many it has.
    chars: usize,
}

/// A relationship of a result.
#[derive(Serialize, JsonSchema)]
struct Line {
    #[serde(rename = "type")]
    edge_type: Name,
    /// Whether the result declares it, or the other document.
    #[schemars(with = "String")]
    direction: Direction,
    /// The other document.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<String>")]
    id: Option<DocId>,
    /// Its title, or what is written where there is no document.
    title: Name,
}

#[expect(clippy::trivially_copy_pass_by_ref, reason = "serde asks for it")]
const fn is_zero(n: &usize) -> bool {
    *n == 0
}

/// The answer of the tool.
pub type Output = Body<Says, Results>;

/// The results, best first.
#[derive(Serialize, JsonSchema)]
pub struct Results {
    /// What is declared of the documents that the question names, and
    /// between them: facts to check the results against. The server does not
    /// say whether the documents answer the question. A question that asks
    /// for a relationship that these do not show has no answer in what is
    /// declared, though a text may still state one.
    #[serde(skip_serializing_if = "Option::is_none")]
    question: Option<Question>,
    results: Vec<Hit>,
}

impl Engine {
    pub(crate) fn search(
        &self,
        arguments: Map<String, Value>,
        now: Instant,
        work: &mut Work<'_>,
    ) -> Result<Answer, ToolError> {
        let asked: args::Search = args::read(arguments)?;
        check(&asked)?;
        let query = Query {
            text: asked.query.clone().unwrap_or_default(),
            mode: match asked.mode {
                _ if asked.similar_to.is_some() => Mode::Semantic,
                args::Mode::Auto => Mode::Auto,
                args::Mode::Hybrid => Mode::Hybrid,
                args::Mode::Semantic => Mode::Semantic,
                args::Mode::Graph => Mode::Graph,
            },
            as_of: asked.as_of,
            include_expired: asked.include_expired,
            namespaces: asked.namespace.list(),
            entity_types: asked.entity_type.list(),
            concept_types: asked.concept_type.list(),
        };
        let (mut found, graph, anchor) = match &asked.similar_to {
            None => {
                let found = self.find(&query, now, work)?;
                let graph = self.graph(work, found.as_of)?;
                (found, graph, None)
            },
            Some(name) => {
                let graph = self.graph(work, asked.as_of.unwrap_or(now))?;
                let anchor = resolve(&graph, name)?;
                let found = self.nearest(&query, &anchor, now, work)?;
                (found, graph, Some(anchor))
            },
        };
        if let Some(least) = asked.min_cosine {
            found.documents.retain(|candidate| candidate.score >= least);
        }
        let hits = found.documents.into_iter().map(|c| (c.doc.clone(), c));
        let options = FoldOptions {
            include_expired: asked.include_expired,
            anchor,
        };
        let folded = graph.fold(hits.collect(), &options);
        let total = folded.rows.len();
        let limit = asked.limit.unwrap_or(10).clamp(1, DEPTH);
        let mut results = Vec::new();
        let rows = folded.rows.into_iter().skip(asked.offset);
        let rows: Vec<_> = rows.take(limit).collect();
        let wanted = rows.iter().map(|row| {
            let passage = row.hit.as_ref().map(|hit| hit.passage);
            (row.id.clone(), passage)
        });
        let wanted: Vec<_> = wanted.collect();
        let count = |text: &str| self.settings.embedder.count_tokens(text);
        let who = &self.settings.who;
        let pieces = work.step(Stage::Assemble, |index| {
            assemble(index, &graph, who, &wanted, CONTEXT_TOKENS, &count)
        })?;
        // All of them are gone when none has one.
        let mut read = if pieces.is_empty() { limit } else { 0 };
        let mut rows = rows.into_iter();
        for piece in pieces {
            // One that the index has lost since the search has no piece.
            let row = rows
                .by_ref()
                .inspect(|_| read += 1)
                .find(|row| row.id == piece.doc);
            results.extend(row.and_then(|row| hit(&graph, row, piece)));
        }
        let next = asked.offset.saturating_add(read);
        work.abstained = found.unsupported;
        // A date that the question has is the instant that was searched for.
        let read = (asked.as_of.is_none() && found.as_of != now).then_some(found.as_of);
        let dated = read.or_else(|| dated(&query.text));
        let temporal = found.route == Some(Route::Temporal);
        let first = asked.similar_to.is_none() && asked.offset == 0;
        let names = if first {
            all_named(&graph, &query.text, &found.links)
        } else {
            Vec::new()
        };
        // What is only like the question is no name to send a reader after.
        let sure = names.iter().filter(|(_, how)| *how != Matched::Alike);
        let sure: Vec<DocId> = sure.map(|(id, _)| id.clone()).collect();
        let better_asked = pointers(&sure, first && temporal, dated.filter(|_| first));
        let question = question(&graph, &names);
        let says = Says {
            listed: Listed {
                as_of: found.as_of,
                total,
                excluded_expired: folded.excluded,
                next_offset: (next < total).then_some(next),
            },
            mode: if query.mode == Mode::Semantic {
                "semantic"
            } else if found.graph.is_some() {
                "graph"
            } else {
                "hybrid"
            },
            reranked: found.reranked == Reranked::Yes,
            folded_superseded: folded.folded,
            better_asked,
        };
        let untrusted = Results { question, results };
        Answer::of(untrusted.results.len(), &Output { says, untrusted })
    }

    /// The documents for a question.
    fn find(&self, query: &Query, now: Instant, work: &mut Work<'_>) -> Result<Found, ToolError> {
        let settings = &self.settings;
        let reranks = query.mode != Mode::Semantic;
        let reranking = settings.reranking.as_ref().ok().and_then(Option::as_ref);
        let watch = |stage| work.begins(stage).is_ok();
        let searcher = Searcher::new(&work.index, settings.embedder.as_ref())?
            .with_watch(&watch)
            .with_reranking(reranking.filter(|_| reranks))
            .with_routing(settings.routing.clone())
            .with_calibration(settings.calibration.clone());
        let found = searcher
            .search(query, &settings.who, now)
            .map_err(stopped)?;
        work.stages.0.extend(found.stages.0.clone());
        work.not_reranked = reranks
            && (settings.reranking.is_err() || matches!(found.reranked, Reranked::Failed(_)));
        Ok(found)
    }

    /// The documents nearest in meaning to `anchor`: to the middle of its
    /// passages.
    fn nearest(
        &self,
        query: &Query,
        anchor: &DocId,
        now: Instant,
        work: &mut Work<'_>,
    ) -> Result<Found, ToolError> {
        let rows = self.rows(work, anchor)?;
        let middle = middle(&rows.map(|rows| rows.vectors).unwrap_or_default());
        let settings = &self.settings;
        let watch = |stage| work.begins(stage).is_ok();
        let searcher = Searcher::new(&work.index, settings.embedder.as_ref())?.with_watch(&watch);
        let found = searcher.search_with(query, &middle, &settings.who, now);
        let found = found.map_err(stopped)?;
        work.stages.0.extend(found.stages.0.clone());
        Ok(found)
    }
}

/// A search ends early only when nobody waits for it any more.
fn stopped(error: PipelineError) -> ToolError {
    match error {
        PipelineError::Stopped(_) => ToolError::Cancelled,
        error => error.into(),
    }
}

/// The result of a row, with what is read of its document.
fn hit(graph: &Graph, row: FoldRow<Candidate>, piece: Piece) -> Option<Hit> {
    let score = row.hit.as_ref().map(|hit| hit.score);
    let score = score.or_else(|| row.superseded.first().map(|(_, hit)| hit.score));
    let lines = piece.relationships.into_iter().map(|related| {
        let title = related.to.as_ref().and_then(|to| graph.doc(to));
        let title = title.map(|doc| doc.name().to_string()).or(related.target);
        Line {
            edge_type: Name(related.edge_type),
            direction: related.direction,
            id: related.to,
            title: Name(title.unwrap_or_default()),
        }
    });
    Some(Hit {
        doc: DocRef::of(graph, &row.id)?,
        score: score.unwrap_or_default(),
        freshness: piece.freshness,
        replaced_by: row.replaced_by.and_then(|id| DocRef::of(graph, &id)),
        superseded: DocRef::all(graph, row.superseded.iter().map(|(id, _)| id)),
        superseded_more: row.superseded_more,
        heading: piece.heading.map(Name),
        text: Text {
            doc: row.id,
            text: piece.text,
        },
        shows: piece.shown.name(),
        section: piece.longer.map(|place| Longer {
            offset: place.offset,
            chars: place.chars,
        }),
        relationships: lines.collect(),
        relationships_total: piece.relationships_total,
        conflicts_with: DocRef::all(graph, &piece.conflicts_with),
        citations: piece.citations.into_iter().map(Source::from).collect(),
    })
}

fn check(asked: &args::Search) -> Result<(), ToolError> {
    let refuse = |reason: &str| Err(ToolError::Argument(reason.to_string()));
    match (&asked.query, &asked.similar_to) {
        (Some(_), Some(_)) | (None, None) => {
            return refuse("give `query` or `similar_to`, and not both");
        },
        (Some(query), None) if query.trim().is_empty() || query.chars().count() > MAX_QUERY => {
            return refuse("`query` must have from 1 to 1,000 characters");
        },
        (None, Some(_)) if matches!(asked.mode, args::Mode::Hybrid | args::Mode::Graph) => {
            return refuse("`similar_to` is by meaning alone; leave out `mode`");
        },
        _ => {},
    }
    let by_cosine = asked.similar_to.is_some() || asked.mode == args::Mode::Semantic;
    if asked.min_cosine.is_some() && !by_cosine {
        return refuse("`min_cosine` needs `similar_to` or the mode \"semantic\"");
    }
    Ok(())
}

/// The middle of `vectors`, which are of one length.
fn middle(vectors: &[Vec<f32>]) -> Vec<f32> {
    let mut sum = vec![0.0; vectors.first().map_or(0, Vec::len)];
    for vector in vectors {
        for (sum, x) in sum.iter_mut().zip(vector) {
            *sum += x;
        }
    }
    sum
}
