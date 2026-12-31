//! What a search says of the tools that answer a question better than it
//! does: the search knows which documents a question names and whether it is
//! about time, and the tools for those are other ones.

use mif_retrieval_core::{DocId, Instant};
use mif_retrieval_graph::Graph;
use schemars::JsonSchema;
use serde::Serialize;
use serde_json::{Map, Value, json};

use crate::tool::Tool;

/// The fewest characters of a title of one word that a question can name.
const WORD: usize = 4;

/// A tool that answers more of the question than the search does.
#[derive(Debug, Serialize, JsonSchema)]
pub struct Pointer {
    /// The tool to call.
    tool: &'static str,
    /// The arguments to call it with, as far as the question gives them.
    arguments: Map<String, Value>,
    /// What it answers.
    answers: &'static str,
}

impl Pointer {
    fn new(tool: Tool, arguments: Value, answers: &'static str) -> Self {
        let arguments = match arguments {
            Value::Object(map) => map,
            _ => Map::new(),
        };
        Self {
            tool: tool.name(),
            arguments,
            answers,
        }
    }
}

/// Whether `text` has `name` at `at` as whole words.
fn whole(text: &str, at: usize, name: &str) -> bool {
    let edge = |c: Option<char>| c.is_none_or(|c| !c.is_alphanumeric());
    edge(text[..at].chars().next_back()) && edge(text[at + name.len()..].chars().next())
}

/// What can end a name and tell it from another, as in "C++" and "C#".
pub const SYMBOLS: [char; 2] = ['+', '#'];

/// Whether `text` has `name` anywhere as whole words, in the same case. "C++"
/// and "C#" do not have "C", but "Scout+Worker" has "Scout".
pub fn has_word(text: &str, name: &str) -> bool {
    text.match_indices(name).any(|(at, name)| {
        let after = &text[at + name.len()..];
        let rest = after.trim_start_matches(SYMBOLS);
        let is_longer = rest.len() < after.len() && !rest.starts_with(char::is_alphanumeric);
        whole(text, at, name) && !is_longer
    })
}

/// The documents whose whole title the question has, in the order of their
/// place in it, each once. A title of several words is found whatever its
/// case; a title of one word, of [`WORD`] characters or more, as it is
/// written. Of titles that share a place the longest is taken.
pub fn named(graph: &Graph, question: &str) -> Vec<DocId> {
    let lower = question.to_lowercase();
    // The lower case of some characters has another length, and then the
    // places of the two texts differ: only the titles of one word are found.
    let folds = lower.len() == question.len();
    let mut found: Vec<(usize, usize, &DocId)> = Vec::new();
    for doc in graph.docs() {
        let title = doc.title.as_deref().unwrap_or_default().trim();
        // A date or a number is no name, though a document has it as title.
        if !title.chars().any(char::is_alphabetic) {
            continue;
        }
        let several = title.split_whitespace().count() >= 2;
        let place = if several && folds {
            let title = title.to_lowercase();
            let places = lower.match_indices(title.as_str());
            let mut places = places.filter(|(at, name)| whole(&lower, *at, name));
            places.next().map(|(at, name)| (at, name.len()))
        } else if !several && title.chars().count() >= WORD {
            let mut places = question.match_indices(title);
            let mut places = places
                .by_ref()
                .filter(|(at, name)| whole(question, *at, name));
            places.next().map(|(at, name)| (at, name.len()))
        } else {
            None
        };
        found.extend(place.map(|(at, len)| (at, len, &doc.id)));
    }
    // The longest first, so that a title within another is left out.
    found.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)).then(a.2.cmp(b.2)));
    let mut taken: Vec<(usize, usize, &DocId)> = Vec::new();
    for (at, len, id) in found {
        let apart = |&(start, length, _): &(usize, usize, &DocId)| {
            at + len <= start || start + length <= at
        };
        if taken.iter().all(apart) {
            taken.push((at, len, id));
        }
    }
    taken.sort_by_key(|&(at, ..)| at);
    taken.into_iter().map(|(.., id)| id.clone()).collect()
}

/// The first date that the question has in full, as `2026-01-31` or with a
/// time after it.
pub fn dated(question: &str) -> Option<Instant> {
    let edge = |c: char| !(c.is_ascii_alphanumeric() || c == '-' || c == ':');
    let words = question
        .split_whitespace()
        .map(|word| word.trim_matches(edge));
    let mut dates = words.filter(|word| word.len() >= 10 && word.as_bytes().get(4) == Some(&b'-'));
    dates.find_map(|word| word.parse().ok())
}

/// The tools for a question that names the documents `named`, and that is
/// about time when `temporal`, from the date `dated` when it has one.
pub fn pointers(named: &[DocId], temporal: bool, dated: Option<Instant>) -> Vec<Pointer> {
    let mut pointers = Vec::new();
    if let [from, to, ..] = named {
        pointers.push(Pointer::new(
            Tool::FindPath,
            json!({"from": from, "to": to, "include_text": true}),
            "How the two documents that the question names are connected: the relationships \
             between them, and the lines anywhere that are about both.",
        ));
    }
    for concept in named.iter().take(2) {
        pointers.push(Pointer::new(
            Tool::TraceImpact,
            json!({"concept": concept}),
            "What the other documents say of a document that the question names, conflicts \
             first: what a change to it touches.",
        ));
    }
    if temporal || dated.is_some() {
        let arguments = dated.map_or_else(|| json!({}), |since| json!({"since": since}));
        pointers.push(Pointer::new(
            Tool::ListChanges,
            arguments,
            "What was created, changed, replaced, and ended over a period. A search answers \
             for one instant only; give `since`, and `until` for a period that has ended.",
        ));
    }
    pointers
}

#[cfg(test)]
mod tests {
    use mif_retrieval_core::DocId;
    use mif_retrieval_graph::Graph;
    use mif_retrieval_store::GraphDoc;

    use super::{dated, named, pointers};

    fn id(n: u128) -> DocId {
        format!("urn:mif:{:08x}-0000-4000-8000-{n:012x}", 0)
            .parse()
            .unwrap()
    }

    fn graph(titles: &[&str]) -> Graph {
        let doc = |(n, title): (u128, &&str)| GraphDoc {
            id: id(n),
            source: format!("{n}.md"),
            title: Some((*title).to_string()),
            namespace: None,
            concept_type: None,
            entity_type: None,
            created: None,
            modified: None,
            recorded_at: None,
            valid_from: None,
            valid_until: None,
            lapses_at: None,
        };
        let docs: Vec<GraphDoc> = (1..).zip(titles).map(doc).collect();
        Graph::new(docs, Vec::new(), "2026-01-01T00:00:00Z".parse().unwrap())
    }

    #[test]
    fn a_question_names_the_documents_whose_whole_title_it_has() {
        let g = graph(&["Pump", "Gale Rule", "Rule", "Gale", "Tap"]);
        // The longest of those that share a place; one word as it is written;
        // three letters are too few.
        let found = named(
            &g,
            "does the gale rule bind the Pump, the pumps or the Tap?",
        );
        assert_eq!(found, [id(2), id(1)]);
        assert_eq!(named(&g, "what is a pump"), []);
        let g = graph(&["2026-01-31", "Pump"]);
        assert_eq!(named(&g, "the Pump since 2026-01-31"), [id(2)]);
        let since = "2026-01-31T00:00:00Z".parse().ok();
        assert_eq!(dated("the Pump since 2026-01-31?"), since);
        assert_eq!(dated("the Pump since last week, or 2026"), None);
    }

    #[test]
    fn the_tools_are_those_for_what_the_question_has() {
        let tools = |named: &[DocId], temporal, dated| {
            let pointers = pointers(named, temporal, dated);
            pointers.iter().map(|p| p.tool).collect::<Vec<_>>()
        };
        assert_eq!(tools(&[], false, None), Vec::<&str>::new());
        assert_eq!(tools(&[id(1)], false, None), ["mif_retrieval_trace_impact"]);
        let since = "2026-01-01T00:00:00Z".parse().ok();
        assert_eq!(
            tools(&[id(1), id(2), id(3)], true, since),
            [
                "mif_retrieval_find_path",
                "mif_retrieval_trace_impact",
                "mif_retrieval_trace_impact",
                "mif_retrieval_list_changes",
            ]
        );
        let dated = pointers(&[], false, since);
        assert_eq!(dated[0].arguments["since"], "2026-01-01T00:00:00Z");
        assert!(pointers(&[], true, None)[0].arguments.is_empty());
    }
}
