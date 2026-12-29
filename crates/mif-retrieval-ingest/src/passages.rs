//! Splitting a document into sections and passages with contextual headers
//! (Requirement 4.3).

use mif_embed::passages;
use mif_retrieval_core::{DocId, Edge, EdgeOrigin, Passage, Scope, Section};

use crate::Reading;

/// The most tokens a header holds.
pub const HEADER_MAX_TOKENS: usize = 64;

/// The most relationships a header names.
const RELATED_MAX: usize = 6;

/// What the header of every passage of a document says about the document.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Context {
    /// The title.
    pub title: Option<String>,
    /// The entity type.
    pub entity_type: Option<String>,
    /// The namespace.
    pub namespace: Option<String>,
    /// The relationships, as [`related`] gives them.
    pub related: Vec<String>,
}

/// The sections of a document, with the lines they are on in its file.
pub fn sections(reading: &Reading) -> Vec<Section> {
    // The splitter counts from the first line of the content.
    let line = |line: usize| reading.first_line + line - 1;
    passages::sections(&reading.document.projection)
        .into_iter()
        .map(|section| Section {
            heading: section.heading,
            text: section.text,
            start_line: line(section.span.start_line),
            end_line: line(section.span.end_line),
        })
        .collect()
}

/// The passages of a document. `count_tokens` is the embedding model's, and
/// decides how long a passage and its header may be.
pub fn split(
    reading: &Reading,
    context: &Context,
    count_tokens: &dyn Fn(&str) -> usize,
) -> Vec<Passage> {
    passages::passages(&reading.document.projection, count_tokens)
        .into_iter()
        .map(|passage| Passage {
            section: passage.section,
            header: header(context, passage.heading.as_deref(), count_tokens),
            heading: passage.heading,
            body: passage.body,
        })
        .collect()
}

/// The passages with the headers that `context` gives them now.
pub fn with_headers(
    mut passages: Vec<Passage>,
    context: &Context,
    count_tokens: &dyn Fn(&str) -> usize,
) -> Vec<Passage> {
    for passage in &mut passages {
        passage.header = header(context, passage.heading.as_deref(), count_tokens);
    }
    passages
}

/// The relationships that a document's headers name, in the order of its
/// frontmatter: each the type and the title of the target.
///
/// A target is named only when it has the document's own scope. Whoever reads
/// the document reads its headers, and the title of a document they may not
/// see is not theirs to read.
pub fn related<'a>(
    edges: &[Edge],
    scope: &Scope,
    target: impl Fn(&DocId) -> Option<(&'a Scope, &'a str)>,
) -> Vec<String> {
    edges
        .iter()
        .filter(|edge| edge.origin == EdgeOrigin::Relationship && !edge.derived)
        .filter_map(|edge| {
            let (target_scope, title) = target(edge.dst.as_ref()?)?;
            let title = one_line(title);
            (target_scope == scope && !title.is_empty())
                .then(|| format!("{} {title}", edge.edge_type))
        })
        .take(RELATED_MAX)
        .collect()
}

/// The header of a passage under `heading`, in at most [`HEADER_MAX_TOKENS`].
///
/// What does not fit goes in this order: relationships from the last, the
/// namespace, then words from the end of the title or the heading, whichever
/// is longer.
fn header(
    context: &Context,
    heading: Option<&str>,
    count_tokens: &dyn Fn(&str) -> usize,
) -> String {
    let part = |text: Option<&str>| one_line(text.unwrap_or_default());
    let mut parts = Parts {
        title: part(context.title.as_deref()),
        entity_type: part(context.entity_type.as_deref()),
        namespace: part(context.namespace.as_deref()),
        heading: part(heading),
        related: &context.related[..context.related.len().min(RELATED_MAX)],
    };
    loop {
        let text = parts.text();
        if count_tokens(&text) <= HEADER_MAX_TOKENS || !parts.shorten() {
            return text;
        }
    }
}

/// The parts of a header, each empty when there is none.
struct Parts<'a> {
    title: String,
    entity_type: String,
    namespace: String,
    heading: String,
    related: &'a [String],
}

impl Parts<'_> {
    fn text(&self) -> String {
        let about = joined(&[&self.title, &self.entity_type, &self.namespace], " | ");
        let related = if self.related.is_empty() {
            String::new()
        } else {
            format!("Related: {}", self.related.join("; "))
        };
        joined(&[&about, &self.heading, &related], "\n")
    }

    /// Takes away the least useful piece. Returns `false` when none is left.
    fn shorten(&mut self) -> bool {
        if let Some((_, rest)) = self.related.split_last() {
            self.related = rest;
        } else if !self.namespace.is_empty() {
            self.namespace.clear();
        } else if self.title.is_empty() && self.heading.is_empty() {
            let left = !self.entity_type.is_empty();
            self.entity_type.clear();
            return left;
        } else if self.title.len() >= self.heading.len() {
            cut(&mut self.title);
        } else {
            cut(&mut self.heading);
        }
        true
    }
}

/// Cuts the last word of `text`, or half of its only one.
fn cut(text: &mut String) {
    let end = text.rfind(' ').unwrap_or_else(|| {
        let middle = text.chars().count() / 2;
        text.char_indices().nth(middle).map_or(0, |(i, _)| i)
    });
    text.truncate(end);
}

fn joined(parts: &[&str], separator: &str) -> String {
    let parts: Vec<&str> = parts.iter().filter(|p| !p.is_empty()).copied().collect();
    parts.join(separator)
}

fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(text: &str) -> usize {
        text.split_whitespace().count()
    }

    fn context(related: usize) -> Context {
        Context {
            title: Some("Copper\n Rings".to_string()),
            entity_type: Some("note".to_string()),
            namespace: Some("growers/notes".to_string()),
            related: (0..related).map(|i| format!("cites Doc {i}")).collect(),
        }
    }

    #[test]
    fn a_header_says_what_the_design_says() {
        assert_eq!(
            header(&context(2), Some("Use"), &words),
            "Copper Rings | note | growers/notes\nUse\nRelated: cites Doc 0; cites Doc 1"
        );
        assert_eq!(
            header(&context(9), None, &words).matches("cites").count(),
            6
        );
    }

    #[test]
    fn what_is_missing_leaves_no_gap() {
        let untitled = Context {
            title: None,
            ..context(0)
        };
        assert_eq!(
            header(&untitled, Some("Use"), &words),
            "note | growers/notes\nUse"
        );
        assert_eq!(
            header(&context(0), None, &words),
            "Copper Rings | note | growers/notes"
        );
        assert_eq!(header(&Context::default(), Some("Use"), &words), "Use");
        assert_eq!(header(&Context::default(), None, &words), "");
    }

    #[test]
    fn a_long_header_loses_the_least_useful_first() {
        let long = |n: usize| vec!["word"; n].join(" ");
        // Six words about the document, 49 of heading, one of label: room
        // for two relationships of four words.
        let mut full = context(6);
        full.related = vec!["cites a b c".to_string(); 6];
        let text = header(&full, Some(&long(49)), &words);
        assert_eq!(text.matches("cites").count(), 2, "{text}");
        assert!(text.contains("growers/notes") && words(&text) <= HEADER_MAX_TOKENS);
        // None, and not the namespace either.
        let text = header(&full, Some(&long(58)), &words);
        assert!(
            !text.contains("Related") && text.contains("growers/notes"),
            "{text}"
        );
        let text = header(&full, Some(&long(60)), &words);
        assert!(text.starts_with("Copper Rings | note\nword"), "{text}");
        assert_eq!(words(&text), HEADER_MAX_TOKENS);
        // A title and a heading that are both too long share the room.
        full.title = Some(long(100));
        let text = header(&full, Some(&long(100)), &words);
        assert_eq!(words(&text), HEADER_MAX_TOKENS);
        let lines: Vec<usize> = text.lines().map(words).collect();
        assert!(lines[0].abs_diff(lines[1]) <= 3, "{lines:?}");
    }

    #[test]
    fn one_endless_word_is_cut_too() {
        let letters = |text: &str| text.chars().count();
        let endless = Context {
            title: Some("é".repeat(5_000)),
            entity_type: Some("e".repeat(5_000)),
            ..Context::default()
        };
        assert!(
            letters(&header(&endless, Some(&"h".repeat(5_000)), &letters)) <= HEADER_MAX_TOKENS
        );
    }
}
