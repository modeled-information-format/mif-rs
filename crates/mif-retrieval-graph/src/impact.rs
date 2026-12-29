//! What other documents say of one document: the lines that cite or name it,
//! and the lines that have its own terms and speak of trouble (design, "What
//! other documents say of one").

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use mif_retrieval_core::{DocId, Section, cmp_utf16};
use petgraph::graph::NodeIndex;
use serde::Serialize;

use crate::GraphError;
use crate::claims::{prose, prose_lines, stems};
use crate::dependents::{Links, Texts};
use crate::graph::{Graph, Page};
use crate::standing::Standing;

/// The most lines in an answer.
pub const MAX_IMPACT: usize = 100;
/// How many of a document's own terms count.
const TERMS: usize = 25;
/// How many times a document has a term of its own.
const OFTEN: usize = 3;
/// One document in this many may have a term that is a document's own.
const RARE_IN: usize = 50;
/// How many documents may have such a term in a small index.
const RARE: usize = 3;
/// The fewest characters of a word of a term, and of an identifier.
const WORD: usize = 4;
/// The fewest content stems of a line that tells something.
const TELLS: usize = 4;
/// The starts of the words that speak of trouble.
const TROUBLE: [&str; 14] = [
    "risk",
    "conflict",
    "tension",
    "violat",
    "shadow",
    "workaround",
    "bypass",
    "contradict",
    "blocked",
    "blocker",
    "unresolved",
    "breach",
    "deviat",
    "noncompl",
];
/// The words that speak of trouble and are the start of words that do not.
const TROUBLE_WORDS: [&str; 12] = [
    "depart",
    "departs",
    "departed",
    "departing",
    "departure",
    "departures",
    "exception",
    "exceptions",
    "gap",
    "gaps",
    "waiver",
    "waivers",
];
/// The words after which a word does not speak of trouble.
const DENIED: [&str; 6] = ["no", "not", "without", "never", "none", "nor"];
/// The words that, within [`NEAR`] words after one of [`DENIED`], say that
/// something is left out.
const LEFT_OUT: [&str; 12] = [
    "mention",
    "mentions",
    "mentioned",
    "name",
    "names",
    "named",
    "cover",
    "covers",
    "covered",
    "address",
    "addresses",
    "addressed",
];
/// How many words after a denial a word of [`LEFT_OUT`] belongs to it.
const NEAR: usize = 6;
/// The words that, right after a word of trouble or at the start of the next
/// cell of its table, say that there is none.
const NONE: [&str; 4] = ["none", "no", "not", "nil"];
/// How many other documents and identifiers a line has that is about them
/// all, and so not about one of them.
const CROWD: usize = 4;

/// What a line is to the document.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ImpactKind {
    /// It cites or names the document and speaks of trouble.
    Conflict,
    /// It does neither, has one of the document's own terms, and speaks of
    /// trouble: a lead to read.
    PossibleConflict,
    /// It cites or names the document and tells something.
    States,
    /// It cites or names the document and tells nothing more.
    Lists,
}

/// A line that another document has about the document.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Said {
    /// The document the line is in.
    pub id: DocId,
    /// The line's number in the document's file, from 1.
    pub line: usize,
    /// The heading of its section.
    pub heading: Option<String>,
    /// The head of its table, when it is a row of one.
    pub head: Option<String>,
    /// The line, whole.
    pub text: String,
    /// What it is to the document.
    pub kind: ImpactKind,
    /// Whether it links the document; it names it otherwise, or neither.
    pub cites: bool,
    /// Its words that speak of trouble.
    pub trouble: Vec<String>,
    /// The document's own terms that it has.
    pub shared_terms: Vec<String>,
    /// The types of the relationships that its document declares to the
    /// document.
    pub declares: Vec<String>,
    /// The types of those that the document declares to its document.
    pub declared_by: Vec<String>,
    /// The other documents that have the same line.
    pub repeated_in: Vec<DocId>,
}

/// What other documents say of a document.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Impact {
    /// How many lines there are, on this page and the others.
    pub total: usize,
    /// How many documents they are in.
    pub concepts: usize,
    /// How many there are of each kind.
    pub kinds: BTreeMap<ImpactKind, usize>,
    /// How many lines were left out because their document is history.
    pub excluded_expired: usize,
    /// The document's own terms, the one that weighs most first.
    pub terms: Vec<String>,
    /// The lines of this page.
    pub said: Vec<Said>,
    /// The offset of the next page, when there is one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub next_offset: Option<usize>,
}

/// `line` in lower case without the addresses of its links: what is between
/// `](` and `)`, and between `[[` and `|`.
fn shown(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut rest = line;
    while !rest.is_empty() {
        let skipped = rest.strip_prefix("](").and_then(|after| {
            let end = after.find(')')?;
            after.get(end + 1..)
        });
        let skipped = skipped.or_else(|| {
            let after = rest.strip_prefix("[[")?;
            let end = after.find(['|', ']'])?;
            after.get(end..)?.strip_prefix('|')
        });
        if let Some(after) = skipped {
            out.push(' ');
            rest = after;
            continue;
        }
        let mut chars = rest.chars();
        if let Some(c) = chars.next() {
            out.extend(c.to_lowercase());
        }
        rest = chars.as_str();
    }
    out
}

/// The words of `shown` text: letters and digits, with hyphens within.
fn words(shown: &str) -> Vec<&str> {
    let parts = shown.split(|c: char| !(c.is_alphanumeric() || c == '-'));
    let parts = parts.map(|word| word.trim_matches('-'));
    parts.filter(|word| !word.is_empty()).collect()
}

/// The terms of a line: its words of [`WORD`] characters or more, and the
/// pairs of them that are next to each other.
fn terms(words: &[&str]) -> Vec<String> {
    let long: Vec<&str> = words
        .iter()
        .copied()
        .filter(|word| word.chars().count() >= WORD)
        .collect();
    let pairs = long.windows(2).map(|pair| pair.join(" "));
    let mut terms: Vec<String> = long.iter().map(ToString::to_string).collect();
    terms.extend(pairs);
    terms
}

/// The words of a line that speak of trouble, each once: a word of
/// [`TROUBLE`] that is not denied, a denial with what is left out ("not
/// mention"), and "open question".
fn trouble(words: &[&str]) -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    let mut before = "";
    let mut denial: Option<(usize, &str)> = None;
    for (at, &word) in words.iter().enumerate() {
        let speaks =
            TROUBLE.iter().any(|start| word.starts_with(start)) || TROUBLE_WORDS.contains(&word);
        let none = words.get(at + 1).is_some_and(|next| NONE.contains(next));
        let speaks = speaks && !none;
        let left_out = denial.filter(|&(from, _)| at - from <= NEAR && LEFT_OUT.contains(&word));
        let said = if speaks && !DENIED.contains(&before) {
            Some(word.to_string())
        } else if let Some((_, denied)) = left_out {
            Some(format!("{denied} {word}"))
        } else if before == "open" && word.starts_with("question") {
            Some(format!("open {word}"))
        } else {
            None
        };
        if let Some(said) = said.filter(|said| !found.contains(said)) {
            found.push(said);
        }
        if DENIED.contains(&word) {
            denial = Some((at, word));
        }
        before = word;
    }
    found
}

/// The words of a line that speak of trouble, each once, cell by cell of a
/// table: the words of a cell do not when the next cell starts with one of
/// [`NONE`].
fn troubles(outside: &str) -> Vec<String> {
    let cells: Vec<Vec<&str>> = outside.split('|').map(words).collect();
    let mut found: Vec<String> = Vec::new();
    for (at, cell) in cells.iter().enumerate() {
        let answer = cells.iter().skip(at + 1).find(|cell| !cell.is_empty());
        let none = answer.and_then(|cell| cell.first());
        if none.is_some_and(|first| NONE.contains(first)) {
            continue;
        }
        for word in trouble(cell) {
            if !found.contains(&word) {
                found.push(word);
            }
        }
    }
    found
}

/// How many words of a line are identifiers, each once: four characters or
/// more with a letter and a digit, and none of `names`.
fn identifiers(outside: &str, names: &[String]) -> usize {
    let mut seen: HashSet<&str> = HashSet::new();
    let identifies = |word: &&str| {
        word.chars().count() >= WORD
            && word.chars().any(|c| c.is_ascii_digit())
            && word.chars().any(char::is_alphabetic)
            && !names.iter().any(|name| name == word)
    };
    let found = words(outside).into_iter().filter(identifies);
    found.filter(|word| seen.insert(word)).count()
}

/// Whether `text` has `name` between characters that are not part of a word.
/// A full stop or a hyphen before a letter or digit is part of one, so that
/// `C07` is not in `C07.01`.
fn has_name(text: &str, name: &str) -> bool {
    let joins = |c: char| c == '.' || c == '-';
    text.match_indices(name).any(|(at, _)| {
        let before = text.get(..at).and_then(|before| before.chars().next_back());
        let mut after = text.get(at + name.len()..).unwrap_or_default().chars();
        let (next, then) = (after.next(), after.next());
        let open = before.is_none_or(|c| !c.is_alphanumeric() && c != '-');
        let closed = match (next, then) {
            (Some(c), _) if c.is_alphanumeric() => false,
            (Some(c), Some(then)) if joins(c) && then.is_alphanumeric() => false,
            _ => true,
        };
        open && closed
    })
}

/// The lines of a document with their numbers, from its sections.
fn numbered(sections: &[Section]) -> Vec<(usize, &str)> {
    let lines = sections
        .iter()
        .flat_map(|section| (section.start_line..).zip(section.text.split('\n')));
    lines.collect()
}

/// The head of the table that the line at `at` is a row of.
fn head_of(lines: &[(usize, &str)], at: usize) -> Option<String> {
    let row = |at: usize| {
        let line = lines.get(at).map(|(_, text)| text.trim_start());
        line.is_some_and(|text| text.starts_with('|'))
    };
    if !row(at) {
        return None;
    }
    let mut first = at;
    while first > 0 && row(first - 1) {
        first -= 1;
    }
    let head = lines.get(first).filter(|_| first < at);
    head.map(|(_, text)| text.trim().to_string())
}

/// The names of the document at `node`, in lower case: its title of two
/// words or more, and the words of its title that have a digit and that no
/// other title has.
fn names(graph: &Graph, node: NodeIndex) -> Vec<String> {
    let title = |doc: &mif_retrieval_store::GraphDoc| doc.title.clone().unwrap_or_default();
    let own = graph.at_node(node).map(title).unwrap_or_default();
    let own = own.to_lowercase();
    let word = |word: &str| -> String {
        let trimmed = word.trim_matches(|c: char| !c.is_alphanumeric());
        trimmed.to_string()
    };
    let mut others: HashSet<String> = HashSet::new();
    for doc in graph.docs() {
        if graph.node(&doc.id).ok() != Some(node) {
            let title = title(doc).to_lowercase();
            others.extend(title.split_whitespace().map(word));
        }
    }
    let mine = own.split_whitespace().map(word);
    let identifies = |word: &String| {
        word.chars().count() >= WORD
            && word.chars().any(|c| c.is_ascii_digit())
            && !others.contains(word)
    };
    let mut names: Vec<String> = mine.filter(identifies).collect();
    if own.split_whitespace().count() >= 2 {
        names.push(own.trim().to_string());
    }
    names
}

/// The lines that are about two documents at once.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Together {
    /// How many lines there are, on this page and the others.
    pub total: usize,
    /// How many of them are in one of the two documents, before lines with
    /// the same text are made one.
    pub within: usize,
    /// The lines of this page; the kind of one is the graver of its two.
    pub said: Vec<Said>,
    /// The offset of the next page, when there is one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub next_offset: Option<usize>,
}

/// A line that was found, before the page is cut.
struct Found {
    said: Said,
    node: NodeIndex,
    episodic: bool,
    weight: f64,
}

impl Found {
    fn copy(&self) -> Self {
        Self {
            said: self.said.clone(),
            node: self.node,
            episodic: self.episodic,
            weight: self.weight,
        }
    }
}

impl Graph {
    /// What other documents say of `concept`: the lines that cite or name it,
    /// and those that have its own terms and speak of trouble, conflicts
    /// first, at most 100 of them.
    pub fn impact(
        &self,
        texts: &Texts,
        concept: &DocId,
        include_expired: bool,
        page: Page,
    ) -> Result<Impact, GraphError> {
        let (found, excluded, own) = self.found(texts, concept, include_expired, None)?;
        let said = folded(found);
        let concepts: HashSet<&DocId> = said.iter().map(|line| &line.id).collect();
        let mut kinds = BTreeMap::new();
        for line in &said {
            *kinds.entry(line.kind).or_insert(0) += 1;
        }
        let (concepts, total) = (concepts.len(), said.len());
        let (said, next_offset) = page.of(said, MAX_IMPACT);
        Ok(Impact {
            total,
            concepts,
            kinds,
            excluded_expired: excluded,
            terms: own.order,
            said,
            next_offset,
        })
    }

    /// The lines that are about two documents at once: those of each that
    /// are about the other, and those of other documents that are about
    /// both. A line is about a document as in [`Graph::impact`], so that the
    /// two need no relationship and no link between them; in the other of
    /// the two, a title of one word names a document too, and a line of
    /// another document cites or names one of the two at least.
    ///
    /// The lines of the two come first, then by the graver of a line's two
    /// kinds, a line that only lists one of them last.
    pub fn together(
        &self,
        texts: &Texts,
        (from, to): (&DocId, &DocId),
        include_expired: bool,
        page: Page,
    ) -> Result<Together, GraphError> {
        let ends = [self.node(from)?, self.node(to)?];
        let (of_from, ..) = self.found(texts, from, include_expired, Some(ends[1]))?;
        let (of_to, ..) = self.found(texts, to, include_expired, Some(ends[0]))?;
        let place = |found: &Found| (found.node, found.said.line);
        let mut other: HashMap<_, Found> = of_to.into_iter().map(|f| (place(&f), f)).collect();
        let mut lines = Vec::new();
        for mut found in of_from {
            let twin = other.remove(&place(&found));
            let within = found.node == ends[1];
            let Some(twin) = twin.or_else(|| within.then(|| found.copy())) else {
                continue;
            };
            let kinds = [found.said.kind, twin.said.kind];
            // A line that neither cites nor names either is about neither.
            if !within && kinds == [ImpactKind::PossibleConflict; 2] {
                continue;
            }
            let lists = kinds.contains(&ImpactKind::Lists);
            let graver = kinds[0].min(kinds[1]);
            found.said.kind = if lists { ImpactKind::Lists } else { graver };
            let words = twin.said.trouble.into_iter();
            let more: Vec<String> = words
                .filter(|word| !found.said.trouble.contains(word))
                .collect();
            found.said.trouble.extend(more);
            lines.push((!within, lists, found));
        }
        // What is left of the other's is about both when it is in the first.
        let rest = other.into_values().filter(|found| found.node == ends[0]);
        lines.extend(rest.map(|found| (false, found.said.kind == ImpactKind::Lists, found)));
        lines.sort_by_key(|(elsewhere, lists, found)| {
            let said = &found.said;
            (
                *elsewhere,
                *lists,
                said.kind,
                found.episodic,
                found.node,
                said.line,
            )
        });
        let within = lines.iter().filter(|(elsewhere, ..)| !elsewhere).count();
        let said = folded(lines.into_iter().map(|(.., found)| found).collect());
        let total = said.len();
        let (said, next_offset) = page.of(said, MAX_IMPACT);
        Ok(Together {
            total,
            within,
            said,
            next_offset,
        })
    }

    /// Every line that is about the document, in the order of an answer, how
    /// many were left out as history, and the document's own terms. In the
    /// document `near` a title of one word names the document too.
    fn found(
        &self,
        texts: &Texts,
        concept: &DocId,
        include_expired: bool,
        near: Option<NodeIndex>,
    ) -> Result<(Vec<Found>, usize, Own), GraphError> {
        let subject = self.node(concept)?;
        let links = Links::new(self);
        let same = self.replaced_by(subject);
        let names = names(self, subject);
        // In the document `near`, which is asked about with this one, its
        // title is its name though it is one word.
        let title = self.at_node(subject).and_then(|doc| doc.title.as_deref());
        let title = title.map(|title| title.trim().to_lowercase());
        let word = title.filter(|title| title.chars().count() >= WORD && !names.contains(title));
        let loose: Vec<String> = names.iter().cloned().chain(word).collect();
        let docs: Vec<(NodeIndex, &Vec<Section>)> = {
            let docs = texts.docs().iter();
            let mut docs: Vec<_> = docs
                .filter_map(|(id, sections)| Some((self.node(id).ok()?, sections)))
                .collect();
            // Nodes are in the order of paths.
            docs.sort_by_key(|(node, _)| *node);
            docs
        };
        let own = own_terms(&docs, subject);
        let (mut found, mut excluded) = (Vec::new(), 0);
        for &(node, sections) in docs.iter().filter(|(node, _)| !same.contains(node)) {
            let names = if near == Some(node) { &loose } else { &names };
            let about = self.about(&links, node, sections, (subject, &same), (names, &own));
            if !include_expired && self.stands(node) != Standing::Current {
                excluded += about.len();
            } else {
                found.extend(about);
            }
        }
        found.sort_by(|a, b| {
            let key = |f: &Found| (f.said.kind, f.episodic, !f.said.cites);
            let by_weight = if a.said.kind == ImpactKind::PossibleConflict {
                b.weight.total_cmp(&a.weight)
            } else {
                std::cmp::Ordering::Equal
            };
            let place = |f: &Found| (f.node, f.said.line);
            key(a)
                .cmp(&key(b))
                .then(by_weight)
                .then_with(|| place(a).cmp(&place(b)))
        });
        Ok((found, excluded, own))
    }

    /// The lines of the document at `node` that are about the `subject`.
    fn about(
        &self,
        links: &Links<'_>,
        node: NodeIndex,
        sections: &[Section],
        (subject, same): (NodeIndex, &HashSet<NodeIndex>),
        (names, own): (&[String], &Own),
    ) -> Vec<Found> {
        let Some(doc) = self.at_node(node) else {
            return Vec::new();
        };
        let rows = numbered(sections);
        let heading = |line: usize| {
            let section = sections
                .iter()
                .find(|s| s.start_line <= line && line <= s.end_line);
            section.and_then(|section| section.heading.clone())
        };
        let mut found = Vec::new();
        for row in prose_lines(rows.iter().copied()) {
            let text = shown(row.text);
            let sources = if row.text.contains('[') {
                links.sources(row.text, node)
            } else {
                Vec::new()
            };
            let cites = sources.iter().any(|source| same.contains(source));
            let about = cites || names.iter().any(|name| has_name(&text, name));
            // A link's text is the title of another document, not what the line says.
            let outside = prose(row.text).to_lowercase();
            let trouble = troubles(&outside);
            // A line about many documents is not about this one.
            let others = sources
                .iter()
                .filter(|source| !same.contains(source))
                .count()
                + identifiers(&outside, names);
            // A line that repeats one of the document's own says nothing more.
            let said = stems(row.text);
            let repeats =
                |own: &BTreeSet<String>| said.intersection(own).count() * 5 >= said.len() * 4;
            let echo = said.len() >= TELLS && own.lines.iter().any(repeats);
            let speaks = !trouble.is_empty() && others < CROWD && !echo;
            let mut shared: Vec<String> = terms(&words(&outside));
            shared.retain(|term| own.weights.contains_key(term));
            shared.sort_by(|a, b| cmp_utf16(a, b));
            shared.dedup();
            let kind = match (about, speaks) {
                (true, true) => ImpactKind::Conflict,
                (true, false) if said.len() >= TELLS && !echo => ImpactKind::States,
                (true, false) => ImpactKind::Lists,
                (false, true) if !shared.is_empty() => ImpactKind::PossibleConflict,
                (false, _) => continue,
            };
            let weight = shared.iter().filter_map(|term| own.weights.get(term)).sum();
            let at = rows.iter().position(|&(line, _)| line == row.line);
            found.push(Found {
                said: Said {
                    id: doc.id.clone(),
                    line: row.line,
                    heading: heading(row.line),
                    head: at.and_then(|at| head_of(&rows, at)),
                    text: row.text.trim().to_string(),
                    kind,
                    cites,
                    trouble,
                    shared_terms: shared,
                    declares: self.declared(node, subject),
                    declared_by: self.declared(subject, node),
                    repeated_in: Vec::new(),
                },
                node,
                episodic: doc.concept_type.as_deref() == Some("episodic"),
                weight,
            });
        }
        found
    }
}

/// The lines in their order, those of one kind with the same text as one.
fn folded(found: Vec<Found>) -> Vec<Said> {
    let mut said: Vec<Said> = Vec::new();
    let mut first: HashMap<(ImpactKind, String), usize> = HashMap::new();
    for line in found.into_iter().map(|found| found.said) {
        let key = (line.kind, line.text.clone());
        let earlier = first.get(&key).and_then(|&at| said.get_mut(at));
        if let Some(earlier) = earlier {
            if earlier.id != line.id && !earlier.repeated_in.contains(&line.id) {
                earlier.repeated_in.push(line.id);
            }
        } else {
            first.insert(key, said.len());
            said.push(line);
        }
    }
    said
}

/// A document's own terms.
struct Own {
    /// The stems of each of its lines that tells something.
    lines: Vec<BTreeSet<String>>,
    weights: HashMap<String, f64>,
    /// The one that weighs most first.
    order: Vec<String>,
}

/// The terms that the document at `subject` has often and few others have.
fn own_terms(docs: &[(NodeIndex, &Vec<Section>)], subject: NodeIndex) -> Own {
    let of = |sections: &[Section]| {
        let mut counts: HashMap<String, usize> = HashMap::new();
        for line in prose_lines(numbered(sections)) {
            // The text of a link is the title of another document.
            let text = prose(line.text).to_lowercase();
            for term in terms(&words(&text)) {
                *counts.entry(term).or_insert(0) += 1;
            }
        }
        counts
    };
    let subject = docs.iter().find(|(node, _)| *node == subject);
    let mine = subject
        .map(|(_, sections)| of(sections))
        .unwrap_or_default();
    let mut often: HashMap<&str, (usize, usize)> = mine
        .iter()
        .filter(|&(_, &count)| count >= OFTEN)
        .map(|(term, &count)| (term.as_str(), (count, 0)))
        .collect();
    for (_, sections) in docs {
        for term in of(sections).keys() {
            if let Some((_, have)) = often.get_mut(term.as_str()) {
                *have += 1;
            }
        }
    }
    let rare = (docs.len() / RARE_IN).max(RARE);
    #[expect(clippy::cast_precision_loss, reason = "counts of documents are small")]
    let weight = |count: usize, have: usize| count as f64 * (docs.len() as f64 / have as f64).ln();
    let mut order: Vec<(String, f64)> = often
        .into_iter()
        .filter(|&(_, (_, have))| (2..=rare).contains(&have))
        .map(|(term, (count, have))| (term.to_string(), weight(count, have)))
        .collect();
    order.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| cmp_utf16(&a.0, &b.0)));
    order.truncate(TERMS);
    let lines = subject.map(|(_, sections)| prose_lines(numbered(sections)));
    let lines = lines.unwrap_or_default().into_iter();
    let lines = lines.map(|line| stems(line.text));
    Own {
        lines: lines.filter(|stems| stems.len() >= TELLS).collect(),
        weights: order.iter().cloned().collect(),
        order: order.into_iter().map(|(term, _)| term).collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_of_trouble_are_found_unless_denied() {
        let said = |line: &str| trouble(&words(&shown(line)));
        assert_eq!(
            said("A Risk: it bypasses [the rule](risk.md)."),
            ["risk", "bypasses"]
        );
        assert_eq!(
            said("No exception is needed, and nothing is at risk."),
            ["risk"]
        );
        assert!(said("It is brisk, without conflict.").is_empty());
        assert!(said("The departmental team is exceptional.").is_empty());
        assert!(said("Risks: none. Conflict: no, as far as we know.").is_empty());
        assert!(troubles("| conflict with the peak | none for the pilot |").is_empty());
        assert_eq!(
            troubles("| conflict with the peak | the pilot runs in it |"),
            ["conflict"]
        );
        let names = ["rule-0042".to_string()];
        let text = "rule-0042, rule-0043, adr-7 on 2026-01-01 and rule-0043";
        assert_eq!(identifiers(text, &names), 2);
    }

    #[test]
    fn a_name_is_whole() {
        assert!(has_name("see adr-012, and more", "adr-012"));
        assert!(has_name("(adr-012)", "adr-012"));
        assert!(!has_name("see adr-0123", "adr-012"));
        assert!(!has_name("c07.01 is another", "c07"));
        assert!(has_name("it is c07.", "c07"));
        assert!(!has_name("pre-adr-012", "adr-012"));
    }

    #[test]
    fn terms_are_long_words_and_their_pairs() {
        let text = shown("A point-to-point feed [[notes/x|of the Ledger]]");
        assert_eq!(
            terms(&words(&text)),
            [
                "point-to-point",
                "feed",
                "ledger",
                "point-to-point feed",
                "feed ledger"
            ]
        );
    }
}
