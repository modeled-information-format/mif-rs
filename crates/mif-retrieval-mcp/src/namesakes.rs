//! The other documents that a name can mean: those that have it, as whole
//! words, in a longer title.

use mif_retrieval_core::DocId;
use mif_retrieval_graph::Graph;
use schemars::JsonSchema;
use serde::Serialize;

use crate::answer::DocRef;
use crate::envelope::Name;
use crate::pointer::has_word;

/// The most of them that are listed for a name.
const MOST: usize = 5;

/// A name that was taken for one document, and that others have in their titles.
#[derive(Debug, Serialize, JsonSchema)]
pub struct Namesakes {
    /// The name, as it was given.
    name: Name,
    /// The document that it was taken for, whose whole title it is.
    #[schemars(with = "String")]
    taken_for: DocId,
    /// Others that may be meant, those with the most relationships first. To
    /// ask about one, call the tool again with its `id`.
    others: Vec<DocRef>,
    /// How many others there are, listed or not.
    others_total: usize,
}

impl Namesakes {
    /// The others for `name`, which was taken for the document `id`; none when
    /// it is not the title of that document, or no other title has it.
    pub fn of(graph: &Graph, name: &str, id: &DocId) -> Option<Self> {
        let title = graph.doc(id)?.name().trim().to_lowercase();
        if title != name.trim().to_lowercase() {
            return None;
        }
        let others = others(graph, id);
        (!others.is_empty()).then(|| Self {
            name: name.trim().into(),
            taken_for: id.clone(),
            others: DocRef::all(graph, others.iter().take(MOST).map(|(id, _)| id)),
            others_total: others.len(),
        })
    }

    /// Whether it is about the same document as `other`, and so about the same
    /// name, whatever its case.
    pub fn is_of(&self, other: &Self) -> bool {
        self.taken_for == other.taken_for
    }
}

/// The documents that have the title of `id` as whole words in a longer one,
/// each with how many relationships it has, those with the most first. A title
/// without a letter, such as a date, is no name.
pub fn others(graph: &Graph, id: &DocId) -> Vec<(DocId, usize)> {
    let Some(doc) = graph.doc(id) else {
        return Vec::new();
    };
    let title = doc.name().trim().to_lowercase();
    if !title.chars().any(char::is_alphabetic) {
        return Vec::new();
    }
    let longer = graph.docs().filter(|other| {
        let other = other.name().trim().to_lowercase();
        other != title && has_word(&other, &title)
    });
    let mut found: Vec<(DocId, usize)> = longer
        .map(|other| (other.id.clone(), relationships(graph, &other.id)))
        .collect();
    found.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    found
}

/// How many relationships with other documents the document `id` has that hold.
pub fn relationships(graph: &Graph, id: &DocId) -> usize {
    let types = graph.by_type(id).unwrap_or_default();
    let holding = types
        .iter()
        .map(|t| (t.declares + t.declared_by).saturating_sub(t.not_holding));
    holding.sum()
}
