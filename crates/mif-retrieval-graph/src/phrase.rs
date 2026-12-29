//! The typed relationship that a document's own text states toward a document
//! it links: a port of the plugin's `statedRelationship`.

use std::sync::LazyLock;

use mif_retrieval_core::DocId;
use serde::Serialize;

use crate::claims::prose_lines;
use crate::dependents::{Linked, Links, Texts};
use crate::graph::Graph;
use crate::pattern::Pattern;

static NEGATION: LazyLock<Pattern> =
    LazyLock::new(|| Pattern::new(r"(?i)\b(?:not|no|never|neither|nor|without|cannot)\b|n't\b"));
/// Where a clause ends. A table cell is a clause of its own.
static CLAUSE_END: LazyLock<Pattern> = LazyLock::new(|| {
    Pattern::new(r";|\.(?:\s|$)|\?|!|\||, (?:while|but|so|which|and the|and this)\b|\bbut\b")
});
/// What may stand between the subject of a clause and the relationship's name.
const AUXILIARY: &str = r"(?:(?:is|are|was|were|has|have|been|also|now|still|currently)\s+)*";
/// What may stand between the relationship's name and the link it is about.
static OBJECT_GAP: LazyLock<Pattern> =
    LazyLock::new(|| Pattern::new(r"(?i)^[\s,:*_]*(?:(?:and|or|the|a|an|its|both)\b[\s,:*_]*)*$"));
/// A verb without its ending.
static STEM: LazyLock<Pattern> = LazyLock::new(|| Pattern::new(r"^(.{3,}?)(?:ing|ed|es|s)$"));
/// A colon that ends a label ("Flows to: ...") or starts a clause.
static COLON: LazyLock<Pattern> = LazyLock::new(|| Pattern::new(r":\s"));
/// A link or an embed, to a document or to none.
static LINK: LazyLock<Pattern> =
    LazyLock::new(|| Pattern::new(r"!?\[\[[^\]]*\]\]|!?\[[^\]]*\]\([^)]*\)"));
/// Marks of emphasis, quotes, headings, and lists before a clause's words.
static MARKS: LazyLock<Pattern> =
    LazyLock::new(|| Pattern::new(r"[*_>#()]|^\s*(?:[-+]|\d+[.)])\s"));
static SPACES: LazyLock<Pattern> = LazyLock::new(|| Pattern::new(r"\s+"));
static ASIDE: LazyLock<Pattern> = LazyLock::new(|| Pattern::new(r"\([^)]*\)"));
static BLANKS: LazyLock<Pattern> = LazyLock::new(|| Pattern::new(r"\x1A+"));

/// What stands for a link in a line, so that punctuation inside a link is
/// not read as the sentence's. The plugin writes U+FFFC; one byte keeps every
/// place in the line where it was.
const BLANK: char = '\u{1a}';

/// A relationship that a text states.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct StatedRelationship {
    /// The relationship type, as it was offered.
    #[serde(rename = "type")]
    pub edge_type: String,
    /// The line that states it.
    pub evidence: String,
}

/// The name of a relationship type as a sentence would write it: `flows-to`
/// matches "flows to", "flowing to", and "flow to". A name that "by" follows
/// is the passive, and states the reverse.
fn phrase_pattern(name: &str) -> Option<Pattern> {
    let name = name.split_once(':').map_or(name, |(_, name)| name);
    let name = name.to_lowercase();
    let apart = |c: char| c == '-' || c == '_' || c == '\u{feff}' || c.is_whitespace();
    let mut words = name.split(apart).filter(|word| !word.is_empty());
    let verb = words.next()?;
    let rest: Vec<&str> = words.collect();
    let letters = |word: &&str| word.bytes().all(|byte| byte.is_ascii_lowercase());
    if !(letters(&verb) && rest.iter().all(letters)) {
        return None;
    }
    let stem = STEM.all(verb).next().and_then(|found| found.get(1));
    let stem = stem.map_or(verb, |stem| stem.as_str());
    let head = stem.strip_suffix('e').map_or_else(
        || format!("{stem}(?:e|s|es|ed|ing)?"),
        |stem| format!("{stem}(?:e|es|ed|ing)"),
    );
    let passive = if rest.last() == Some(&"by") {
        ""
    } else {
        r"(?!\s+by\b)"
    };
    let phrase = [&[head.as_str()], rest.as_slice()].concat().join(r"[\s-]+");
    Some(Pattern::new(&format!(r"(?i)\b{phrase}\b{passive}")))
}

/// What may stand before a relationship's name in its clause: nothing, or
/// the document as the subject ("it", "this rule", its `title`).
fn subject_pattern(title: Option<&str>) -> Pattern {
    let title = title.map(|title| title.trim().to_lowercase());
    let title = title.filter(|title| !title.is_empty()).map(|title| {
        let words = title.split_whitespace().map(fancy_regex::escape);
        format!("|{}", words.collect::<Vec<_>>().join(r"\s+"))
    });
    let title = title.unwrap_or_default();
    Pattern::new(&format!(
        r"^(?:(?:it|this\s+[\p{{L}}\p{{N}}-]+{title})\s+)?{AUXILIARY}$"
    ))
}

/// `text` with [`BLANK`] in place of every byte from a start to an end in
/// `spans`.
fn blanked(text: &str, spans: &[(usize, usize)]) -> String {
    let mut out = String::with_capacity(text.len());
    for (at, c) in text.char_indices() {
        if spans.iter().any(|&(start, end)| start <= at && at < end) {
            out.extend(std::iter::repeat_n(BLANK, c.len_utf8()));
        } else {
            out.push(c);
        }
    }
    out
}

/// The places of every match of `pattern` in `text`.
fn places(pattern: &Pattern, text: &str) -> Vec<(usize, usize)> {
    let found = pattern.all(text).filter_map(|found| found.get(0));
    found.map(|found| (found.start(), found.end())).collect()
}

/// A line with its links blanked, and where its clauses end.
struct Clauses {
    plain: String,
    ends: Vec<(usize, usize)>,
}

impl Clauses {
    fn new(text: &str, links: &[Linked]) -> Self {
        let spans: Vec<(usize, usize)> = links.iter().map(|link| (link.at, link.end)).collect();
        let plain = blanked(text, &spans);
        let plain = blanked(&plain, &places(&LINK, &plain));
        let ends = places(&CLAUSE_END, &plain);
        Self { plain, ends }
    }

    /// Whether the name from `start` to `end` states its relationship for
    /// one of `targets`, the places where the links to the target start: the
    /// name starts its clause, or follows only the document as its subject;
    /// the clause is no denial and no question; and a link to the target
    /// follows before the clause ends, with only other links, joining words,
    /// and asides between.
    fn states(&self, subject: &Pattern, (start, end): (usize, usize), targets: &[usize]) -> bool {
        let plain = self.plain.as_str();
        let before = self.ends.iter().filter(|clause| clause.1 <= start);
        let sentence = before.map(|clause| clause.1).max().unwrap_or(0);
        // A label ("Flows to: ...") names the relationship for what follows
        // it; any other colon starts a new clause.
        let colons = places(&COLON, plain.get(..start).unwrap_or_default());
        let from = colons
            .iter()
            .map(|colon| colon.1)
            .fold(sentence, usize::max);
        let after = self.ends.iter().filter(|clause| clause.0 >= end);
        let to = after.map(|clause| clause.0).min().unwrap_or(plain.len());
        let lead = plain.get(from..start).unwrap_or_default();
        let lead = MARKS.replace(lead, " ");
        let lead = SPACES.replace(&lead, " ").trim_start().to_lowercase();
        // A denial before a colon still governs what follows it ("Not true:
        // supersedes X"), and a question states nothing.
        let sentence = plain.get(sentence..start).unwrap_or_default();
        if plain.as_bytes().get(to) == Some(&b'?')
            || NEGATION.is_match(sentence)
            || !subject.is_match(&lead)
        {
            return false;
        }
        // The link is the name's object, so "bound by the same rules as [X]"
        // says nothing of X.
        let object = |at: usize| {
            let gap = plain.get(end..at).unwrap_or_default();
            let gap = BLANKS.replace(gap, " ");
            OBJECT_GAP.is_match(&ASIDE.replace(&gap, " "))
        };
        let mut targets = targets.iter().copied();
        targets.any(|at| at >= end && at < to && object(at))
    }
}

impl Graph {
    /// The typed relationship that the text of the document `from` states
    /// toward `to`, a document it links, out of the types `options`. A type
    /// is stated when its name starts a clause, or follows only the document
    /// as its subject ("it", "this rule", the document's title), is not
    /// negated or passive, and the link to `to` follows before the clause
    /// ends, with only other links and joining words between: "Flows to
    /// [Billing](billing.md)". A sentence with another subject is about that
    /// subject. Two different types stated for `to` are no statement: none.
    /// Nothing is read from the pair of entity types or from likeness.
    pub fn stated_relationship(
        &self,
        texts: &Texts,
        from: &DocId,
        to: &DocId,
        options: &[String],
    ) -> Option<StatedRelationship> {
        // A type that is offered twice is one type.
        let mut offered = std::collections::HashSet::new();
        let patterns = options.iter().filter(|option| offered.insert(*option));
        let patterns = patterns.filter_map(|option| Some((option, phrase_pattern(option)?)));
        let patterns: Vec<(&String, Pattern)> = patterns.collect();
        if patterns.is_empty() {
            return None;
        }
        let (node, target) = (self.node(from).ok()?, self.node(to).ok()?);
        let subject = subject_pattern(self.at_node(node)?.title.as_deref());
        let sections = texts.docs().iter().find(|(id, _)| id == from);
        let sections = sections.map(|(_, sections)| sections)?;
        let numbered = sections
            .iter()
            .flat_map(|section| (section.start_line..).zip(section.text.split('\n')));
        let links = Links::new(self);
        // Each type that is stated, once, with the first line that states it.
        let mut found: Vec<StatedRelationship> = Vec::new();
        for prose in prose_lines(numbered) {
            let all = links.links(prose.text, node);
            let targets = all.iter().filter(|link| link.node == target);
            let targets: Vec<usize> = targets.map(|link| link.at).collect();
            if targets.is_empty() {
                continue;
            }
            let clauses = Clauses::new(prose.text, &all);
            let stated = patterns.iter().filter(|(option, pattern)| {
                let mut names = places(pattern, &clauses.plain).into_iter();
                names.any(|name| clauses.states(&subject, name, &targets))
                    && !found.iter().any(|known| known.edge_type == **option)
            });
            let stated: Vec<StatedRelationship> = stated
                .map(|(option, _)| StatedRelationship {
                    edge_type: (*option).clone(),
                    evidence: prose.text.trim().to_string(),
                })
                .collect();
            found.extend(stated);
        }
        let one = found.len() == 1;
        found.pop().filter(|_| one)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_pattern_can_be_read() {
        let all = [
            &NEGATION,
            &CLAUSE_END,
            &OBJECT_GAP,
            &STEM,
            &COLON,
            &LINK,
            &MARKS,
            &SPACES,
            &ASIDE,
            &BLANKS,
        ];
        assert!(all.iter().all(|pattern| pattern.is_readable()));
        assert!(subject_pattern(Some("A (b) c-d")).is_readable());
        assert!(subject_pattern(None).is_readable());
        for name in ["flows-to", "bounded-by", "farm:supersedes"] {
            assert!(phrase_pattern(name).is_some_and(|pattern| pattern.is_readable()));
        }
        assert!(phrase_pattern("rfc-2119").is_none() && phrase_pattern("").is_none());
    }
}
