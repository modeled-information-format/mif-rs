//! What an agent reads of the documents found (design, "Context assembly").

use std::collections::BTreeSet;

use mif_retrieval_core::{Citation, DocId, DocMeta, Freshness, Principal, Stage};
use mif_retrieval_graph::{Graph, MAX_RELATIONSHIPS, Page, Related, RelationshipQuery};
use mif_retrieval_store::{Index, PassageKey, StoreError};

use crate::PipelineError;
use crate::block::{Shown, block};

/// The most tokens of a page of context.
pub const CONTEXT_TOKENS: usize = 8_000;
/// The most relationships of a document in it.
pub const MAX_LINES: usize = 6;
/// The type of a relationship to a document that says otherwise.
const CONFLICT: &str = "conflicts-with";

/// A document in the context.
#[derive(Debug, Clone, PartialEq)]
pub struct Piece {
    /// The document.
    pub doc: DocId,
    /// The heading of the section that the text is from.
    pub heading: Option<String>,
    /// What answers best: a short section whole, or of a longer one whole
    /// lines around the passage that was found.
    pub text: String,
    /// Which of those it is.
    pub shown: Shown,
    /// Where the section is, when the text is not all of it.
    pub longer: Option<Place>,
    /// Some of its relationships: those to other documents in the list first. Those
    /// that differ only in their metadata are there once.
    pub relationships: Vec<Related>,
    /// How many it has.
    pub relationships_total: usize,
    /// The documents that it says otherwise than, or that do so of it.
    pub conflicts_with: Vec<DocId>,
    /// What it cites.
    pub citations: Vec<Citation>,
    /// How fresh it is at the instant of the graph.
    pub freshness: Freshness,
    /// How many tokens its text and its relationships have.
    pub tokens: usize,
}

/// Where a section is in the text of its document, in characters.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Place {
    /// How many come before it.
    pub offset: usize,
    /// How many it has.
    pub chars: usize,
}

/// Puts together what an agent reads of `documents`, best first, each with the
/// passage that was found, or none to take its beginning.
///
/// Each gives what [`block`] shows of its section, and where the section is
/// when that is not all of it. No line is cut. The first that does not fit in
/// the `most` tokens of the context, which `count` counts, ends it, but for the
/// very first, which is always there.
///
/// # Errors
///
/// Fails when the index does.
pub fn assemble(
    index: &Index,
    graph: &Graph,
    who: &Principal,
    documents: &[(DocId, Option<PassageKey>)],
    most: usize,
    count: &dyn Fn(&str) -> usize,
) -> Result<Vec<Piece>, PipelineError> {
    let listed: BTreeSet<&DocId> = documents.iter().map(|(doc, _)| doc).collect();
    let mut left = most;
    let mut pieces = Vec::new();
    for (doc, passage) in documents {
        let read = read(index, who, doc, *passage).map_err(|error| PipelineError::Store {
            stage: Stage::Assemble,
            error,
        })?;
        // The index has lost it since the search.
        let Some(read) = read else { continue };
        let (relationships, relationships_total, conflicts_with) = related(graph, doc, &listed);
        let lines = relationships
            .iter()
            .map(|r| count(&format!("{} {}", r.edge_type, graph.far_name(r))));
        let lines: usize = lines.sum();
        let (text, shown) = block(&read.section, &read.passage);
        let longer = (shown != Shown::Section).then_some(read.place);
        let tokens = count(&text) + lines;
        if tokens > left && !pieces.is_empty() {
            break;
        }
        left = left.saturating_sub(tokens);
        pieces.push(Piece {
            doc: doc.clone(),
            heading: read.heading,
            text,
            shown,
            longer,
            relationships,
            relationships_total,
            conflicts_with,
            citations: read.citations,
            freshness: read.meta.freshness(graph.at()),
            tokens,
        });
    }
    Ok(pieces)
}

/// What the index holds of a document that its context needs.
struct Read {
    meta: DocMeta,
    heading: Option<String>,
    section: String,
    /// Where the section is.
    place: Place,
    passage: String,
    citations: Vec<Citation>,
}

fn read(
    index: &Index,
    who: &Principal,
    doc: &DocId,
    passage: Option<PassageKey>,
) -> Result<Option<Read>, StoreError> {
    let found = passage.map(|key| index.passage(key, who)).transpose()?;
    let Some(rows) = index.rows(doc, who)? else {
        return Ok(None);
    };
    // Where only a version that it replaced was found: how it begins.
    let found = found.flatten().or_else(|| rows.passages.first().cloned());
    let Some(found) = found else { return Ok(None) };
    let section = found.section.and_then(|place| rows.sections.get(place));
    let before = rows.sections.iter().take(found.section.unwrap_or_default());
    // The sections of a text have a line end between them.
    let before = before.map(|section| section.text.chars().count() + 1);
    let place = Place {
        offset: before.sum(),
        chars: section.map_or(0, |section| section.text.chars().count()),
    };
    Ok(Some(Read {
        place,
        section: section.map_or_else(|| found.body.clone(), |section| section.text.clone()),
        heading: found.heading,
        passage: found.body,
        citations: rows.names.citations,
        meta: rows.meta,
    }))
}

/// Some of the relationships of `doc` that hold, those to the documents of
/// `listed` first and each type to a document once, how many it has, and the
/// documents that it conflicts with.
fn related(
    graph: &Graph,
    doc: &DocId,
    listed: &BTreeSet<&DocId>,
) -> (Vec<Related>, usize, Vec<DocId>) {
    let query = RelationshipQuery {
        page: Page {
            limit: MAX_RELATIONSHIPS,
            offset: 0,
        },
        ..RelationshipQuery::of(vec![doc.clone()])
    };
    // Only a document that the graph does not have has none.
    let found = graph.relationships(&query);
    let (mut found, total) = found.map_or_else(
        |_| (Vec::new(), 0),
        |found| (found.relationships, found.total),
    );
    let conflicts = found.iter().filter(|r| r.edge_type == CONFLICT);
    let mut against: Vec<DocId> = Vec::new();
    for other in conflicts.filter_map(|r| r.to.as_ref()) {
        if !against.contains(other) {
            against.push(other.clone());
        }
    }
    // A result names no metadata, and two that differ only in it would read alike.
    let mut said = BTreeSet::new();
    found.retain(|r| {
        let far = r.to.as_ref().map(ToString::to_string);
        said.insert((
            r.edge_type.clone(),
            r.direction,
            far.or_else(|| r.target.clone()),
        ))
    });
    found.sort_by_key(|r| !r.to.as_ref().is_some_and(|to| listed.contains(to)));
    found.truncate(MAX_LINES);
    (found, total, against)
}
