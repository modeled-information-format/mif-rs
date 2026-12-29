//! Whether the documents that a line links state its figures and dates, and
//! the lines that rest on an outside source instead: a port of the plugin's
//! `checkClaims` and `ClaimChecker`.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::LazyLock;

use mif_retrieval_core::{DocId, Instant, Section};
use petgraph::graph::NodeIndex;
use serde::Serialize;

use crate::citations::{citation_mismatches, text_urls, web_addresses};
use crate::claims::{FENCE, figures, prose_lines, stems};
use crate::dependents::{Links, Texts};
use crate::graph::Graph;
use crate::pattern::Pattern;
use crate::stated::Evidence;

/// A source tag: capital letters and digits, joined by hyphens, with a digit
/// last ("S3", "C-S1", "P-S23").
static TAG: LazyLock<Pattern> =
    LazyLock::new(|| Pattern::new(r"\b[A-Z][A-Z0-9]*(?:-[A-Z0-9]+)*\d\b"));
/// A list entry that defines a tag by starting with it ("3. S3. Pricing",
/// "- [S3] Pricing", "P-S23 Pricing").
static TAG_ENTRY: LazyLock<Pattern> = LazyLock::new(|| {
    Pattern::new(r"^\s*(?:(?:[-*+]|\d+[.)])\s+)?\[?([A-Z][A-Z0-9]*(?:-[A-Z0-9]+)*\d)\]?[.:)]?\s")
});
static PARENTHESES: LazyLock<Pattern> = LazyLock::new(|| Pattern::new(r"\(([^()]*)\)"));
/// A heading, its level, and its text. The class is what `.` matches in
/// JavaScript on one line.
static HEADING: LazyLock<Pattern> =
    LazyLock::new(|| Pattern::new(r"^(#{1,6})\s+([^\r\x{2028}\x{2029}]*)$"));
/// A line that labels its own arithmetic.
static COMPUTED: LazyLock<Pattern> = LazyLock::new(|| Pattern::new(r"(?i)\(computed\b"));

/// What the claim check reads of a document's frontmatter.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Frontmatter {
    /// Each top-level field, as `name: value`. Each is a passage of its own,
    /// so a figure in one field is not read against the words of another.
    pub fields: Vec<String>,
    /// The `url` of each citation that has one.
    pub citations: Vec<String>,
    /// The date the document is about, from its `date` field or its entity's.
    /// Without one, the date in the name of its file, the start of its
    /// validity, or the day it was created is taken, in that order.
    pub date: Option<Instant>,
}

/// What is wrong with a line, or with a citation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ClaimProblemKind {
    /// The line states a figure that no cited passage states.
    Figure,
    /// The line states a date that no cited document states.
    Date,
    /// An address is in the citations, and the text links it nowhere.
    CitationNotLinked,
    /// The text links an address that the citations lack.
    CitationNotListed,
}

/// A line that the documents it links do not bear out, or a citation that
/// the text and the frontmatter disagree on.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ClaimProblem {
    /// The document the line is in.
    pub id: DocId,
    /// What is wrong.
    pub kind: ClaimProblemKind,
    /// The line's number in the document's file, from 1; none for a citation.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub line: Option<usize>,
    /// The line, or the address.
    pub text: String,
    /// The figures or dates that no linked document states.
    pub missing: Vec<String>,
    /// The documents that the line links.
    pub sources: Vec<DocId>,
}

/// An outside source that a line names by tag.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Outside {
    /// The tag.
    pub tag: String,
    /// The address that the document lists for it.
    pub url: String,
}

/// A line that rests on an outside source the check cannot read.
///
/// The documents it links do not state its figures or dates, and it names, by
/// a source tag, an outside source that its document lists with a web
/// address. So the line is neither borne out nor wrong.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct UnverifiableLine {
    /// The document the line is in.
    pub id: DocId,
    /// The line's number in the document's file, from 1.
    pub line: usize,
    /// The line.
    pub text: String,
    /// The figures and dates that the linked documents do not state.
    pub missing: Vec<String>,
    /// The tags that the line, or a heading over it, names, each with the
    /// address that the document lists for it.
    pub outside: Vec<Outside>,
    /// The documents that the line links.
    pub sources: Vec<DocId>,
}

/// What a claim check found.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct ClaimReport {
    /// How many documents were read.
    pub concepts: usize,
    /// How many lines link a document, and so were checked.
    pub lines: usize,
    /// The lines and citations that do not hold, by document.
    pub problems: Vec<ClaimProblem>,
    /// The lines that rest on an outside source the check cannot read.
    pub unverifiable: Vec<UnverifiableLine>,
}

/// The tags that `text` names in parentheses: "(S3, S13)", "(console C-S1)".
fn tags_in(text: &str) -> Vec<String> {
    let mut tags = Vec::new();
    for group in PARENTHESES.all(text) {
        tags.extend(TAG.all(&group[1]).map(|tag| tag[0].to_string()));
    }
    tags
}

/// The outside sources that a document defines by tag: each of its `lines`
/// that starts with a tag and gives a web address. When the document has
/// citations, the address must be one of `cited` too. An entry with no
/// address defines no outside source.
fn outside_sources(lines: &[(usize, &str)], cited: &[String]) -> HashMap<String, String> {
    let cited = web_addresses(cited);
    let mut defined = HashMap::new();
    for (_, text) in lines {
        let entry = TAG_ENTRY.all(text).next();
        let Some(tag) = entry.as_ref().and_then(|entry| entry.get(1)) else {
            continue;
        };
        if defined.contains_key(tag.as_str()) {
            continue;
        }
        let mut urls = text_urls(text).into_iter();
        let url = urls.find(|url| cited.is_empty() || cited.contains(&url.as_str()));
        if let Some(url) = url {
            defined.insert(tag.as_str().to_string(), url);
        }
    }
    defined
}

/// For each of `lines`, the tags of the headings over it: a heading that
/// names a source tag names it for its section, and for the sections under it.
fn heading_tags(lines: &[(usize, &str)]) -> Vec<Vec<String>> {
    let mut open: Vec<(usize, Vec<String>)> = Vec::new();
    let mut fenced = false;
    let tags = lines.iter().map(|(_, text)| {
        if FENCE.is_match(text) {
            fenced = !fenced;
        }
        let heading = HEADING.all(text).next().filter(|_| !fenced);
        if let Some(heading) = heading {
            let level = heading[1].len();
            while open.last().is_some_and(|(above, _)| *above >= level) {
                open.pop();
            }
            open.push((level, tags_in(&heading[2])));
            return Vec::new();
        }
        open.iter().flat_map(|(_, tags)| tags.clone()).collect()
    });
    tags.collect()
}

/// What a line states that the documents it links do not.
#[derive(Default)]
struct Unstated {
    sources: Vec<NodeIndex>,
    figures: Vec<String>,
    dates: Vec<String>,
}

/// Reads a graph's documents once, and answers for any of them.
struct Checker<'g> {
    graph: &'g Graph,
    links: Links<'g>,
    bodies: HashMap<NodeIndex, &'g [Section]>,
    heads: HashMap<&'g DocId, &'g Frontmatter>,
    evidence: HashMap<NodeIndex, Evidence>,
}

impl Checker<'_> {
    /// What the document at `node` states: its lines, and each field of its
    /// frontmatter.
    fn evidence_of(&self, node: NodeIndex) -> Evidence {
        let doc = self.graph.at_node(node);
        let head = doc.and_then(|doc| self.heads.get(&doc.id));
        let body = self.bodies.get(&node).copied().unwrap_or_default();
        let body = body.iter().map(|section| section.text.as_str());
        let fields = head.into_iter().flat_map(|head| &head.fields);
        let name = self.graph.source(node).rsplit('/').next();
        let named = name.and_then(|name| Instant::parse(name.get(..10)?).ok());
        let when = head.and_then(|head| head.date).or(named);
        let when = when.or_else(|| doc.and_then(|doc| doc.valid_from.or(doc.created)));
        Evidence::new(body.chain(fields.map(String::as_str)), when)
    }

    /// What the line `text` of the document at `from` states that the
    /// documents it links do not. A figure must stand in a passage of a
    /// linked document that shares a content word with the line; a date must
    /// be stated by a linked document. A line that labels its own arithmetic
    /// "(computed: ...)" is exempt from the first.
    fn line(&mut self, text: &str, from: NodeIndex) -> Unstated {
        let sources = self.links.sources(text, from);
        if sources.is_empty() {
            return Unstated::default();
        }
        for &source in &sources {
            if !self.evidence.contains_key(&source) {
                let evidence = self.evidence_of(source);
                self.evidence.insert(source, evidence);
            }
        }
        let cited = sources
            .iter()
            .filter_map(|source| self.evidence.get(source));
        let cited: Vec<&Evidence> = cited.collect();
        let found = figures(text);
        let words = stems(text);
        let unstated = |claims: Vec<String>, states: &dyn Fn(&Evidence, &str) -> bool| {
            let unstated = |claim: &String| !cited.iter().any(|stated| states(stated, claim));
            let unstated: BTreeSet<String> = claims.into_iter().filter(unstated).collect();
            unstated.into_iter().collect::<Vec<_>>()
        };
        let figures = if COMPUTED.is_match(text) {
            Vec::new()
        } else {
            unstated(found.figures, &|stated, figure| {
                stated.states_figure(figure, &words)
            })
        };
        let dates = unstated(found.dates, &|stated, date| stated.states_date(date));
        Unstated {
            sources,
            figures,
            dates,
        }
    }

    /// Adds to `report` the problems of the document at `node`, its lines
    /// that rest on an outside source, and how many of its lines link a
    /// document.
    ///
    /// When a line names, in parentheses on the line or in a heading over it,
    /// a source tag that the document defines with a web address, what the
    /// linked documents do not state is unverifiable, and no problem. The
    /// linked documents are still read, and what they state passes; a tag
    /// that the document does not define, or defines with no address, changes
    /// nothing; a line with no tag is held to what it links.
    fn concept(&mut self, node: NodeIndex, report: &mut ClaimReport) {
        let Some(doc) = self.graph.at_node(node) else {
            return;
        };
        let cited = self
            .heads
            .get(&doc.id)
            .map(|head| head.citations.as_slice());
        let cited = cited.unwrap_or_default();
        let sections = self.bodies.get(&node).copied().unwrap_or_default();
        let lines = sections
            .iter()
            .flat_map(|section| (section.start_line..).zip(section.text.split('\n')));
        let lines: Vec<(usize, &str)> = lines.collect();
        let mut defined = None;
        let mut headed = None;
        for prose in prose_lines(lines.iter().map(|(_, text)| *text).enumerate()) {
            let found = self.line(prose.text, node);
            if found.sources.is_empty() {
                continue;
            }
            report.lines += 1;
            if found.figures.is_empty() && found.dates.is_empty() {
                continue;
            }
            let defined = defined.get_or_insert_with(|| outside_sources(&lines, cited));
            let headed = headed.get_or_insert_with(|| heading_tags(&lines));
            let over = headed.get(prose.line).cloned().unwrap_or_default();
            let mut seen = HashSet::new();
            let tags = tags_in(prose.text).into_iter().chain(over);
            let tags = tags.filter(|tag| seen.insert(tag.clone()));
            let outside = tags.filter_map(|tag| {
                let url = defined.get(&tag).cloned()?;
                Some(Outside { tag, url })
            });
            let outside: Vec<Outside> = outside.collect();
            let line = lines.get(prose.line).map_or(0, |(number, _)| *number);
            let text = prose.text.trim().to_string();
            let sources = self.graph.ids(found.sources);
            if !outside.is_empty() {
                report.unverifiable.push(UnverifiableLine {
                    id: doc.id.clone(),
                    line,
                    text,
                    missing: [found.figures, found.dates].concat(),
                    outside,
                    sources,
                });
                continue;
            }
            let kinds = [
                (ClaimProblemKind::Figure, found.figures),
                (ClaimProblemKind::Date, found.dates),
            ];
            let kinds = kinds.into_iter().filter(|(_, missing)| !missing.is_empty());
            report
                .problems
                .extend(kinds.map(|(kind, missing)| ClaimProblem {
                    id: doc.id.clone(),
                    kind,
                    line: Some(line),
                    text: text.clone(),
                    missing,
                    sources: sources.clone(),
                }));
        }
        let body: Vec<&str> = lines.iter().map(|(_, text)| *text).collect();
        let mismatches = citation_mismatches(&doc.id, cited, &body.join("\n"));
        report.problems.extend(mismatches);
    }
}

impl Graph {
    /// Holds each line of the documents `only`, or of every document by path,
    /// to the documents that the line links. `texts` has the text of the
    /// documents, and `heads` what their frontmatter says; a document that
    /// has no text there is read as an empty one, so what it cites is linked
    /// nowhere.
    pub fn check_claims(
        &self,
        texts: &Texts,
        heads: &[(DocId, Frontmatter)],
        only: Option<&[DocId]>,
    ) -> ClaimReport {
        let bodies = texts.docs().iter();
        let bodies = bodies.filter_map(|(id, body)| Some((self.node(id).ok()?, body.as_slice())));
        let bodies: HashMap<NodeIndex, &[Section]> = bodies.collect();
        let nodes: Vec<NodeIndex> = only.map_or_else(
            || {
                // Nodes are in the order of paths.
                let all = self.docs().filter_map(|doc| self.node(&doc.id).ok());
                let mut all: Vec<NodeIndex> = all.collect();
                all.sort_unstable();
                all
            },
            |only| only.iter().filter_map(|id| self.node(id).ok()).collect(),
        );
        let mut checker = Checker {
            graph: self,
            links: Links::new(self),
            bodies,
            heads: heads.iter().map(|(id, head)| (id, head)).collect(),
            evidence: HashMap::new(),
        };
        let mut report = ClaimReport::default();
        for node in nodes {
            report.concepts += 1;
            checker.concept(node, &mut report);
        }
        report
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_pattern_can_be_read() {
        let all = [&TAG, &TAG_ENTRY, &PARENTHESES, &HEADING, &COMPUTED];
        assert!(all.iter().all(|pattern| pattern.is_readable()));
    }
}
