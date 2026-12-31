//! What a search says of the documents that a question names: what each has
//! declared, and what there is between them. Facts to check, and no verdict
//! on whether the documents answer the question (D64).

use std::collections::{BTreeMap, HashSet};

use mif_retrieval_core::DocId;
use mif_retrieval_graph::{Direction, Graph, Standing};
use mif_retrieval_pipeline::Link;
use schemars::JsonSchema;
use serde::Serialize;

use crate::answer::DocRef;
use crate::envelope::Name;
use crate::namesakes::{others, relationships};
use crate::pointer::{SYMBOLS, has_word, named};

/// The most documents of a question that facts are given of.
const NAMED: usize = 4;

/// The most namesakes of a document that are named beside it.
const BESIDE: usize = 2;

/// The documents that a question names, and what is declared.
#[derive(Serialize, JsonSchema)]
pub struct Question {
    /// The documents that the question names, those whose whole title it
    /// has first and in its order, each with how it is named, and
    /// how many relationships of each type each has, whatever their dates. A
    /// type that is not listed is one that the document has none of.
    names: Vec<Named>,
    /// What there is between each document and the next one named. One without
    /// relationships is left out for the one that is meant by its title: the
    /// only other that may be, or the one whose longer title the question has.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pairs: Vec<Pair>,
}

/// A document that the question names.
#[derive(Serialize, JsonSchema)]
struct Named {
    #[serde(flatten)]
    doc: DocRef,
    /// How the question names it: "title" when it has the whole title (one of
    /// a single word as it is written), "name" when it has a name of the
    /// document in any case,
    /// "part" when the name that it has is the title of another document
    /// without relationships, and only a part of the title of this one, which
    /// has some and may be what is meant,
    /// and "alike" when it has neither and the document is the one most like
    /// the whole question, which may not be what is meant.
    matched: Matched,
    relationships: Vec<Count>,
}

/// How many relationships of a type a document has.
#[derive(Serialize, JsonSchema)]
struct Count {
    #[serde(rename = "type")]
    edge_type: Name,
    /// How many the document declares.
    declares: usize,
    /// How many other documents declare to it.
    declared_by: usize,
    /// How many of the two do not hold at `as_of`, or lead to a document
    /// that does not.
    #[serde(skip_serializing_if = "is_zero")]
    not_holding: usize,
}

#[expect(clippy::trivially_copy_pass_by_ref, reason = "serde asks for it")]
const fn is_zero(n: &usize) -> bool {
    *n == 0
}

/// Two documents that the question names, one after the other.
#[derive(Serialize, JsonSchema)]
struct Pair {
    #[schemars(with = "String")]
    from: DocId,
    #[schemars(with = "String")]
    to: DocId,
    /// The relationships that one declares to the other; none when neither
    /// declares any.
    declared: Vec<Direct>,
    /// The relationships on the shortest path between the two; null when no
    /// path of at most six joins them.
    hops: Option<usize>,
    /// How many documents have a relationship with both.
    shared: usize,
}

/// A relationship between the two documents of a pair.
#[derive(Serialize, JsonSchema)]
struct Direct {
    #[serde(rename = "type")]
    edge_type: Name,
    /// "from" when the first declares it, "to" when the second does.
    declared_by: &'static str,
}

/// How a question names a document.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum Matched {
    /// It has the whole title; one of a single word, as written.
    Title,
    /// It has a name of the document, in any case.
    Name,
    /// It has a part of the title, which is the whole title of another.
    Part,
    /// The document is the one most like the whole question.
    Alike,
}

/// The documents that the question `text` names: those whose whole title it
/// has, in its order, then those that the search linked it to, each once.
pub fn all_named(graph: &Graph, text: &str, links: &[Link]) -> Vec<(DocId, Matched)> {
    let titled = named(graph, text)
        .into_iter()
        .map(|id| (id, Matched::Title));
    let mut all: Vec<(DocId, Matched)> = titled.collect();
    for link in links {
        let how = if link.tier == 1 && link.mention.is_some() {
            Matched::Name
        } else {
            Matched::Alike
        };
        let new = link.document.as_ref().filter(|id| graph.doc(id).is_some());
        let new = new.filter(|id| all.iter().all(|(held, _)| held != *id));
        all.extend(new.map(|id| (id.clone(), how)));
    }
    all
}

/// Whom a question is about, once its short names are looked into.
#[derive(Debug, Default)]
pub struct Meant {
    /// The documents to send a reader after, each once.
    pub sure: Vec<DocId>,
    /// The one document that may be meant in place of another.
    instead: BTreeMap<DocId, DocId>,
}

/// The words of `text` in lower case with one space between them, as the search
/// compares names: "Scout-Worker" is "scout worker". Only the symbols that end a
/// word stay, so that "C++" and "C#" are not "C".
fn spaced(text: &str) -> String {
    let words = text.split(|c: char| !c.is_alphanumeric() && !SYMBOLS.contains(&c));
    let words = words.filter_map(|word| {
        let name = word.trim_end_matches(SYMBOLS);
        let parts: Vec<&str> = name
            .split(SYMBOLS)
            .filter(|part| !part.is_empty())
            .collect();
        (!parts.is_empty()).then(|| parts.join(" ") + &word[name.len()..])
    });
    words.collect::<Vec<String>>().join(" ").to_lowercase()
}

/// Adds to `found`, after each document that has no relationships and whose
/// title the question `text` has, those that may be meant instead: the current
/// documents with some that have the title in a longer one. When there is just
/// one such, it takes the place of the document in what is returned, unless the
/// question names the two apart. `links` say by which words it names a document.
pub fn with_namesakes(
    graph: &Graph,
    text: &str,
    links: &[Link],
    found: &mut Vec<(DocId, Matched)>,
) -> Meant {
    let text = spaced(text);
    // A document that was found by another name has no namesakes by its title.
    let title = |id: &DocId| {
        let doc = graph.doc(id);
        doc.map_or_else(String::new, |doc| spaced(doc.name()))
    };
    let named = found.clone();
    // Whether the question has the title of `id`, and not only as a part of a
    // longer title, or a name of it that is not the title `short` of another: an
    // alias can be the same word.
    let is_named_apart = |id: &DocId, short: &str| {
        let mut sure = links.iter().filter(|link| link.tier == 1);
        // The search gives a mention without its symbols.
        let bare = |name: &str| name.replace(SYMBOLS, "");
        let short = bare(short);
        let mut titled = named.iter().filter(|(_, how)| *how == Matched::Title);
        titled.any(|(held, _)| held == id)
            || sure.any(|link| {
                let mention = link.mention.as_deref().map(spaced);
                link.document.as_ref() == Some(id)
                    && mention.is_some_and(|name| bare(&name) != short)
            })
    };
    let mut meant = Meant::default();
    let mut all = Vec::new();
    for (id, how) in std::mem::take(found) {
        // What is only like the question is no name to send a reader after.
        let is_name = how != Matched::Alike;
        let mut namesakes = Vec::new();
        let short = title(&id);
        if is_name && !short.is_empty() && has_word(&text, &short) && relationships(graph, &id) == 0
        {
            namesakes = others(graph, &id);
            let longer = namesakes.iter().map(|(other, _)| other);
            let longer = longer.filter(|other| is_named_apart(other, &short));
            let longer: Vec<DocId> = longer.cloned().collect();
            let without = |text: String, other: &DocId| text.replace(&title(other), " ");
            let rest = longer.iter().fold(text.clone(), without);
            namesakes.retain(|(other, count)| {
                *count > 0 && graph.standing(other) == Some(Standing::Current)
            });
            // Another with the very title is meant before one with a longer title,
            // when it has what the question can be about.
            let has_twin = named.iter().any(|(other, how)| {
                *how != Matched::Alike
                    && *other != id
                    && title(other) == short
                    && relationships(graph, other) > 0
                    && graph.standing(other) == Some(Standing::Current)
            });
            let instead = match (longer.first(), namesakes.as_slice()) {
                _ if has_twin => None,
                // The question has the short title only as a part of the longer.
                (Some(first), _) if !has_word(&rest, &short) => Some(first),
                (None, [(only, _)]) => Some(only),
                _ => None,
            };
            if let Some(instead) = instead {
                meant.instead.insert(id.clone(), instead.clone());
            }
        }
        let instead = meant.instead.get(&id).unwrap_or(&id);
        if is_name && !meant.sure.contains(instead) {
            meant.sure.push(instead.clone());
        }
        all.push((id, how));
        let new = namesakes.into_iter().map(|(other, _)| other);
        let new = new
            .filter(|other| named.iter().all(|(held, _)| held != other))
            .take(BESIDE);
        for other in new {
            if all.iter().all(|(held, _)| *held != other) {
                all.push((other, Matched::Part));
            }
        }
    }
    *found = all;
    meant
}

/// The facts of the documents `found`, the first [`NAMED`] of them and those that
/// may be meant instead; none when there are none.
pub fn question(graph: &Graph, found: &[(DocId, Matched)], meant: &Meant) -> Option<Question> {
    let mut asked = 0;
    let first = found.iter().take_while(|(_, how)| {
        asked += usize::from(*how != Matched::Part);
        asked <= NAMED
    });
    let found: Vec<&(DocId, Matched)> = first.collect();
    // Between a document and one that may be meant instead there is nothing to say.
    let asked = found.iter().filter(|(_, how)| *how != Matched::Part);
    let mut ids: Vec<&DocId> = asked
        .map(|(id, _)| meant.instead.get(id).unwrap_or(id))
        .collect();
    let mut seen = HashSet::new();
    ids.retain(|id| seen.insert(*id));
    let names = found.iter().filter_map(|(id, matched)| {
        let counts = graph.by_type(id).ok()?.into_iter().map(|count| Count {
            edge_type: Name(count.edge_type),
            declares: count.declares,
            declared_by: count.declared_by,
            not_holding: count.not_holding,
        });
        Some(Named {
            doc: DocRef::of(graph, id)?,
            matched: *matched,
            relationships: counts.collect(),
        })
    });
    let names: Vec<Named> = names.collect();
    let pairs = ids.windows(2).filter_map(|pair| {
        let [from, to] = pair else { return None };
        let between = graph.between(from, to).ok()?;
        let (from, to) = (*from, *to);
        let declared = between.declared.into_iter().map(|way| Direct {
            edge_type: Name(way.edge_type),
            declared_by: match way.direction {
                Direction::Outgoing => "from",
                Direction::Incoming => "to",
            },
        });
        Some(Pair {
            from: from.clone(),
            to: to.clone(),
            declared: declared.collect(),
            hops: between.hops,
            shared: between.shared,
        })
    });
    let pairs = pairs.collect();
    (!names.is_empty()).then_some(Question { names, pairs })
}
