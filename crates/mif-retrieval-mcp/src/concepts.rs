//! `mif_retrieval_read_concepts`.

use mif_retrieval_core::{DocId, Freshness, Instant, Stage};
use mif_retrieval_graph::{Follow, Graph};
use schemars::JsonSchema;
use serde::Serialize;
use serde_json::{Map, Value};

use crate::answer::{Answer, Body, DocRef};
use crate::concept::{doc_replacing, text_of};
use crate::engine::{Engine, Work};
use crate::envelope::Text;
use crate::pages::{self, Wanted};
use crate::relations::{OnPath, on_path};
use crate::{ToolError, args};

/// The most documents of a call.
const MOST: usize = 20;
/// The most hops from the document that they are read about to one of them.
const HOPS: usize = 4;

/// What the server says of a page.
#[derive(Serialize, JsonSchema)]
pub struct Says {
    #[schemars(with = "String")]
    as_of: Instant,
    /// How many characters the documents have together.
    total_chars: usize,
    /// The offset of the next page, when there is one.
    #[serde(skip_serializing_if = "Option::is_none")]
    next_offset: Option<usize>,
    /// What stands for the content, to ask for the next page with.
    revision: String,
}

/// A document, or the part of it that is on the page.
#[derive(Serialize, JsonSchema)]
struct Read {
    #[serde(flatten)]
    doc: DocRef,
    #[schemars(with = "String")]
    freshness: Freshness,
    #[serde(skip_serializing_if = "Option::is_none")]
    replaced_by: Option<DocRef>,
    /// The shortest chain of relationships from the document that they are
    /// read about; empty when none leads here.
    #[serde(skip_serializing_if = "Option::is_none")]
    relation: Option<Vec<OnPath>>,
    /// How many characters of the document come before this text.
    from: usize,
    /// How many characters this text has.
    chars: usize,
    /// How many characters the document has.
    total_chars: usize,
    text: Text,
}

/// The documents of the page.
#[derive(Serialize, JsonSchema)]
pub struct Documents {
    concepts: Vec<Read>,
}

/// The answer of the tool.
pub type Output = Body<Says, Documents>;

impl Engine {
    pub(crate) fn concepts(
        &self,
        arguments: Map<String, Value>,
        now: Instant,
        work: &mut Work<'_>,
    ) -> Result<Answer, ToolError> {
        let asked: args::ReadConcepts = args::read(arguments)?;
        args::within("concepts", asked.concepts.len(), 1, MOST)?;
        let wanted = Wanted::of(asked.max_chars, asked.offset)?;
        let graph = self.graph(work, asked.as_of.unwrap_or(now))?;
        let about = asked.about.as_deref();
        let about = about.map(|name| work.resolve(&graph, name));
        let about = about.transpose()?;
        let mut documents = Vec::new();
        for name in &asked.concepts {
            let id = work.resolve(&graph, name)?;
            let rows = self.rows(work, &id)?;
            let rows = rows.ok_or_else(|| ToolError::NoConcept(name.clone()))?;
            documents.push((id, rows.meta, text_of(&rows.sections)));
        }
        let hashes = documents
            .iter()
            .map(|(id, meta, _)| (id, meta.content_hash.as_str()));
        let revision = pages::revision(hashes);
        pages::same(asked.revision.as_deref(), &revision)?;
        let texts: Vec<&str> = documents.iter().map(|(.., text)| text.as_str()).collect();
        let page = wanted.page(&texts)?;
        let mut concepts = Vec::with_capacity(page.parts.len());
        for part in page.parts {
            let Some((id, meta, _)) = documents.get(part.text) else {
                continue;
            };
            let relation = about
                .as_ref()
                .map(|about| relation(&graph, about, id, work));
            let relation = relation.transpose()?;
            concepts.extend(DocRef::of(&graph, id).map(|doc| Read {
                doc,
                freshness: meta.freshness(graph.at()),
                replaced_by: doc_replacing(&graph, id),
                relation,
                from: part.from,
                chars: part.chars,
                total_chars: part.total,
                text: Text {
                    doc: id.clone(),
                    text: part.shown.to_string(),
                },
            }));
        }
        let says = Says {
            as_of: graph.at(),
            total_chars: page.total,
            next_offset: page.next,
            revision,
        };
        let count = concepts.len();
        let untrusted = Documents { concepts };
        Answer::of(count, &Output { says, untrusted })
    }
}

/// The shortest chain of relationships from `about` to `id`.
fn relation(
    graph: &Graph,
    about: &DocId,
    id: &DocId,
    work: &mut Work<'_>,
) -> Result<Vec<OnPath>, ToolError> {
    let follow = Follow::default();
    let found = work.step(Stage::Graph, |_| graph.paths(about, id, HOPS, 1, &follow))?;
    let path = found.paths.into_iter().next();
    Ok(path.map_or_else(Vec::new, |path| on_path(graph, path)))
}
