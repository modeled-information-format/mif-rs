//! `mif_retrieval_get_concept`.

use mif_retrieval_core::{Citation, DocId, DocMeta, Freshness, Instant, Names, Section, Stage};
use mif_retrieval_graph::{Counts, Graph, RelationshipQuery};
use schemars::JsonSchema;
use serde::Serialize;
use serde_json::{Map, Value};

use crate::answer::{Answer, Body, DocRef};
use crate::args::Part;
use crate::engine::{Engine, Work, resolve};
use crate::entity::EntityRead;
use crate::envelope::{Name, Text};
use crate::pages::{self, Wanted};
use crate::relations::NamedCounts;
use crate::{ToolError, args};

#[derive(Serialize, JsonSchema)]
pub struct Says {
    #[schemars(with = "String")]
    as_of: Instant,
    /// How many characters the text has, on this page and the others.
    total_chars: usize,
    /// The offset of the next page, when there is one.
    #[serde(skip_serializing_if = "Option::is_none")]
    next_offset: Option<usize>,
    /// What stands for the content, to ask for the next page with.
    revision: String,
}

/// A document, to read.
#[derive(Serialize, JsonSchema)]
struct Concept {
    #[serde(flatten)]
    doc: DocRef,
    #[serde(skip_serializing_if = "Option::is_none")]
    namespace: Option<Name>,
    #[serde(skip_serializing_if = "Option::is_none")]
    summary: Option<Text>,
    #[serde(flatten)]
    time: Time,
    #[serde(skip_serializing_if = "Option::is_none")]
    replaced_by: Option<DocRef>,
    relationship_counts: NamedCounts,
    headings: Vec<Name>,
    text: Text,
    #[serde(skip_serializing_if = "Option::is_none")]
    citations: Option<Vec<Source>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    provenance: Option<Provenance>,
    #[serde(skip_serializing_if = "Option::is_none")]
    entities: Option<Vec<EntityRef>>,
}

/// When a document holds, and how fresh it is.
#[derive(Serialize, JsonSchema)]
struct Time {
    #[schemars(with = "String")]
    freshness: Freshness,
    #[serde(skip_serializing_if = "Option::is_none")]
    strength: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<String>")]
    created: Option<Instant>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<String>")]
    modified: Option<Instant>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<String>")]
    valid_from: Option<Instant>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<String>")]
    valid_until: Option<Instant>,
}

/// What a document cites.
#[derive(Serialize, JsonSchema)]
pub struct Source {
    url: Name,
    #[serde(skip_serializing_if = "Option::is_none")]
    title: Option<Name>,
    #[serde(skip_serializing_if = "Option::is_none")]
    role: Option<Name>,
    #[serde(rename = "type", skip_serializing_if = "Option::is_none")]
    citation_type: Option<Name>,
    #[serde(skip_serializing_if = "Option::is_none")]
    relevance: Option<f64>,
}

#[derive(Serialize, JsonSchema)]
struct Provenance {
    #[serde(skip_serializing_if = "Option::is_none")]
    source_type: Option<Name>,
    #[serde(skip_serializing_if = "Option::is_none")]
    trust_level: Option<Name>,
    #[serde(skip_serializing_if = "Option::is_none")]
    confidence: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<String>")]
    recorded_at: Option<Instant>,
    #[serde(skip_serializing_if = "Option::is_none")]
    release: Option<Name>,
}

#[derive(Serialize, JsonSchema)]
struct EntityRef {
    urn: Name,
    #[serde(skip_serializing_if = "Option::is_none")]
    name: Option<Name>,
    #[serde(skip_serializing_if = "Option::is_none")]
    role: Option<Name>,
}

/// The answer of the tool.
pub type Output = Body<Says, One>;

/// The document, or an entity that no document defines.
#[derive(Serialize, JsonSchema)]
pub struct One {
    #[serde(skip_serializing_if = "Option::is_none")]
    concept: Option<Concept>,
    /// What the identifier of an entity leads to, when only a record in
    /// `.mif/entities/` describes it.
    #[serde(skip_serializing_if = "Option::is_none")]
    entity: Option<EntityRead>,
}

impl Engine {
    pub(crate) fn concept(
        &self,
        arguments: Map<String, Value>,
        now: Instant,
        work: &mut Work<'_>,
    ) -> Result<Answer, ToolError> {
        let asked: args::GetConcept = args::read(arguments)?;
        let wanted = Wanted::of(asked.max_chars, asked.offset)?;
        let at = asked.as_of.unwrap_or(now);
        let graph = self.graph(work, at)?;
        if let Some((entity, record)) = EntityRead::of(&graph, asked.concept.trim(), work)? {
            return entity_answer(entity, &record, &asked, wanted, at);
        }
        let id = resolve(&graph, &asked.concept)?;
        let gone = || ToolError::NoConcept(asked.concept.clone());
        let (doc, rows) = DocRef::of(&graph, &id)
            .zip(self.rows(work, &id)?)
            .ok_or_else(gone)?;
        let revision = pages::revision([(&id, rows.meta.content_hash.as_str())]);
        pages::same(asked.revision.as_deref(), &revision)?;
        let whole = match &asked.section {
            None => rows.sections.as_slice(),
            Some(heading) => under(&rows.sections, heading)?,
        };
        let whole = text_of(whole);
        let page = wanted.page(&[&whole])?;
        let text = page.parts.first().map_or("", |part| part.shown).to_string();
        let has = |part| asked.include.contains(&part);
        let meta = rows.meta;
        let of_doc = |text| Text {
            doc: id.clone(),
            text,
        };
        let replaced_by = doc_replacing(&graph, &id);
        let concept = Concept {
            doc,
            time: time(&meta, at),
            replaced_by,
            relationship_counts: counts(&graph, &id, work)?.into(),
            headings: headings(&rows.sections),
            text: of_doc(text),
            citations: has(Part::Citations).then(|| sources(&rows.names)),
            entities: has(Part::Entities).then(|| entities(&rows.names)),
            provenance: has(Part::Provenance).then(|| Provenance {
                source_type: meta.source_type.map(Name),
                trust_level: meta.trust_level.map(Name),
                confidence: meta.confidence,
                recorded_at: meta.recorded_at,
                release: meta.release.map(Name),
            }),
            namespace: meta.namespace.map(Name),
            summary: meta.summary.map(of_doc),
        };
        let says = Says {
            as_of: at,
            total_chars: page.total,
            next_offset: page.next,
            revision,
        };
        let untrusted = One {
            concept: Some(concept),
            entity: None,
        };
        Answer::of(1, &Output { says, untrusted })
    }
}

/// The answer about `entity`, whose record says `record`.
fn entity_answer(
    entity: EntityRead,
    record: &str,
    asked: &args::GetConcept,
    wanted: Wanted,
    at: Instant,
) -> Result<Answer, ToolError> {
    if !asked.include.is_empty() {
        let reason = "`include` is about a document, and this identifier leads to the record of an \
                      entity: ask again without it, and read the record's text";
        return Err(ToolError::Argument(reason.to_string()));
    }
    if let Some(section) = &asked.section {
        return Err(ToolError::NoSection {
            section: section.clone(),
            headings: Vec::new(),
        });
    }
    let revision = pages::revision_of([entity.urn(), record]);
    pages::same(asked.revision.as_deref(), &revision)?;
    let page = wanted.page(&[record])?;
    let text = page.parts.first().map_or("", |part| part.shown);
    let says = Says {
        as_of: at,
        total_chars: page.total,
        next_offset: page.next,
        revision,
    };
    let untrusted = One {
        concept: None,
        entity: Some(entity.with_text(text)),
    };
    Answer::of(1, &Output { says, untrusted })
}

/// The text of `sections`.
pub fn text_of(sections: &[Section]) -> String {
    let texts: Vec<&str> = sections.iter().map(|s| s.text.as_str()).collect();
    texts.join("\n")
}

/// The current version of `id`, when it is history.
pub fn doc_replacing(graph: &Graph, id: &DocId) -> Option<DocRef> {
    let current = graph.current_version(id)?;
    (current != id).then(|| DocRef::of(graph, current))?
}

fn counts(graph: &Graph, id: &DocId, work: &mut Work<'_>) -> Result<Counts, ToolError> {
    let query = RelationshipQuery {
        counts_only: true,
        ..RelationshipQuery::of(vec![id.clone()])
    };
    let found = work.step(Stage::Graph, |_| graph.relationships(&query))?;
    let mut concepts = found.concepts.into_iter();
    Ok(concepts
        .next()
        .map(|c| c.relationship_counts)
        .unwrap_or_default())
}

fn time(meta: &DocMeta, at: Instant) -> Time {
    Time {
        freshness: meta.freshness(at),
        strength: meta.strength(at),
        created: meta.created,
        modified: meta.modified,
        valid_from: meta.valid_from,
        valid_until: meta.window().until,
    }
}

fn headings(sections: &[Section]) -> Vec<Name> {
    let headings = sections
        .iter()
        .filter_map(|section| section.heading.clone());
    headings.map(Name).collect()
}

/// The sections of `sections` from the one with the heading `wanted` to the
/// next of its level.
fn under<'s>(sections: &'s [Section], wanted: &str) -> Result<&'s [Section], ToolError> {
    let same = |heading: &str| heading.trim().to_lowercase();
    let name = same(wanted.trim_start_matches('#'));
    let start = sections
        .iter()
        .position(|s| s.heading.as_deref().is_some_and(|h| same(h) == name));
    let Some((first, rest)) = start.and_then(|start| sections[start..].split_first()) else {
        let headings = sections.iter().filter_map(|s| s.heading.clone());
        return Err(ToolError::NoSection {
            section: wanted.to_string(),
            headings: headings.collect(),
        });
    };
    let level = |s: &Section| {
        s.text
            .trim_start()
            .chars()
            .take_while(|c| *c == '#')
            .count()
    };
    let below = rest.iter().take_while(|s| level(s) > level(first)).count();
    let start = start.unwrap_or_default();
    Ok(&sections[start..=start + below])
}

fn sources(names: &Names) -> Vec<Source> {
    let sources = names.citations.iter().cloned();
    sources.map(Source::from).collect()
}

impl From<Citation> for Source {
    fn from(cited: Citation) -> Self {
        Self {
            url: Name(cited.url),
            title: cited.title.map(Name),
            role: cited.role.map(Name),
            citation_type: cited.citation_type.map(Name),
            relevance: cited.relevance,
        }
    }
}

fn entities(names: &Names) -> Vec<EntityRef> {
    let entities = names.mentions.iter().map(|mention| {
        let known = names.entities.iter().find(|e| e.urn == mention.entity);
        EntityRef {
            urn: Name(mention.entity.clone()),
            name: known.map(|entity| Name(entity.name.clone())),
            role: mention.role.clone().map(Name),
        }
    });
    entities.collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_section_holds_those_below_it() {
        let section = |line: &str| Section {
            heading: line
                .strip_prefix('#')
                .map(|h| h.trim_matches(['#', ' ']).to_string()),
            text: format!("{line}\ntext"),
            start_line: 1,
            end_line: 2,
        };
        let all = ["intro", "# T", "## A", "### B", "## C"].map(section);
        let names = |wanted: &str| -> Vec<&str> {
            let found = under(&all, wanted).unwrap();
            found
                .iter()
                .map(|s| s.heading.as_deref().unwrap())
                .collect()
        };
        assert_eq!(names("## a"), ["A", "B"]);
        assert_eq!(names("C"), ["C"]);
        assert_eq!(names("T"), ["T", "A", "B", "C"]);
        let Err(ToolError::NoSection { headings, .. }) = under(&all, "D") else {
            unreachable!();
        };
        assert_eq!(headings, ["T", "A", "B", "C"]);
    }
}
