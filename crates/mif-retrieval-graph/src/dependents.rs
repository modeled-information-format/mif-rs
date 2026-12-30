//! The lines of other documents that rest on lines of one that changed: a
//! port of the plugin's `dependentLines` and of its reading of links.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::LazyLock;

use mif_retrieval_core::{DocId, Principal, Section, Target, cmp_utf16, resolve_target};
use mif_retrieval_store::Index;
use petgraph::graph::NodeIndex;
use serde::Serialize;

use crate::GraphError;
use crate::claims::{figures, is_heading, prose_lines, stems};
use crate::graph::{Direction, Graph, Page};
use crate::pattern::Pattern;
use crate::standing::Standing;

/// The most lines in an answer.
const MAX_DEPENDENTS: usize = 100;

/// The text of every document that a principal may see.
#[derive(Debug, Clone, Default)]
pub struct Texts(Vec<(DocId, Vec<Section>)>);

impl Texts {
    /// Loads what `who` may see.
    pub fn load(index: &Index, who: &Principal) -> Result<Self, GraphError> {
        Ok(Self(index.texts(who)?))
    }

    /// The sections of each document.
    pub(crate) fn docs(&self) -> &[(DocId, Vec<Section>)] {
        &self.0
    }

    /// The sections of each document.
    pub const fn new(texts: Vec<(DocId, Vec<Section>)>) -> Self {
        Self(texts)
    }
}

/// The line of a document that links another.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Stated {
    /// The document the line is in.
    pub id: DocId,
    /// The line's number in the document's file, from 1.
    pub line: usize,
    /// The line, whole.
    pub text: String,
}

impl Graph {
    /// For each pair of documents, the first line of the first that links
    /// the second, or else the first line of the second that links the first:
    /// where their relationship is written out, when it is. A line with four
    /// content stems or more outside its links comes before one that only
    /// lists links.
    pub fn stated(&self, texts: &Texts, pairs: &[(DocId, DocId)]) -> Vec<Option<Stated>> {
        let links = Links::new(self);
        let sections: HashMap<&DocId, &Vec<Section>> = texts
            .0
            .iter()
            .map(|(id, sections)| (id, sections))
            .collect();
        let line = |from: &DocId, to: &DocId| {
            let (node, far) = (self.node(from).ok()?, self.node(to).ok()?);
            let numbered = sections.get(from)?.iter();
            let numbered = numbered.flat_map(|s| (s.start_line..).zip(s.text.split('\n')));
            let prose = prose_lines(numbered).into_iter();
            let prose = prose.filter(|line| line.text.contains('['));
            let linking = prose.filter(|line| links.sources(line.text, node).contains(&far));
            let linking: Vec<_> = linking.collect();
            // A line that tells something, before one that only lists links.
            let tells = linking.iter().find(|line| stems(line.text).len() >= 4);
            let found = tells.or_else(|| linking.first())?;
            Some(Stated {
                id: from.clone(),
                line: found.line,
                text: found.text.trim().to_string(),
            })
        };
        let stated = pairs.iter().map(|(a, b)| line(a, b).or_else(|| line(b, a)));
        stated.collect()
    }
}

/// Why a line rests on an old one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Via {
    /// It cites the document that changed, or one that it supersedes.
    CitesChangedConcept,
    /// It cites a document that the old line cites.
    CitesSameSource,
}

/// A line that rests on an old one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Dependent {
    /// The document the line is in.
    pub id: DocId,
    /// The line's number in the document's file, from 1.
    pub line: usize,
    /// The line.
    pub text: String,
    /// The old line it rests on.
    pub rests_on: String,
    /// Why it does.
    pub via: Via,
    /// The documents that both cite.
    pub shared_sources: Vec<DocId>,
    /// The figures and dates that both assert.
    pub shared_figures: Vec<String>,
    /// The types of the relationships that its document declares to the one
    /// that changed.
    pub declares: Vec<String>,
}

/// The lines that rest on old ones.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Dependents {
    /// How many lines there are, on this page and the others.
    pub total: usize,
    /// How many documents they are in.
    pub concepts: usize,
    /// How many lines were left out because their document is history.
    pub excluded_expired: usize,
    /// The lines of this page, by the path of their document and then by line.
    pub dependents: Vec<Dependent>,
    /// The offset of the next page, when there is one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub next_offset: Option<usize>,
}

static WIKI: LazyLock<Pattern> =
    LazyLock::new(|| Pattern::new(r"(!?)\[\[([^\]|#]*)(?:#[^\]|]*)?(?:\|[^\]]*)?\]\]"));
static MARKDOWN: LazyLock<Pattern> = LazyLock::new(|| {
    Pattern::new(r#"(!?)\[(?:[^\]]*)\]\(\s*(<[^>]*>|[^)\s]+)(?:\s+"[^"]*")?\s*\)"#)
});

/// A link of a line to a document.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Linked {
    /// The document it leads to.
    pub(crate) node: NodeIndex,
    /// Where it starts in the line, in bytes.
    pub(crate) at: usize,
    /// Where it ends.
    pub(crate) end: usize,
}

/// Finds the documents that a line links.
pub(crate) struct Links<'g> {
    graph: &'g Graph,
    paths: HashMap<&'g str, NodeIndex>,
    /// The documents by file name without `.md`, in lower case.
    names: HashMap<String, Vec<NodeIndex>>,
}

impl<'g> Links<'g> {
    pub(crate) fn new(graph: &'g Graph) -> Self {
        let mut paths = HashMap::new();
        let mut names: HashMap<String, Vec<NodeIndex>> = HashMap::new();
        for doc in graph.docs() {
            let Ok(node) = graph.node(&doc.id) else {
                continue;
            };
            paths.insert(doc.source.as_str(), node);
            let name = doc.source.rsplit('/').next().unwrap_or_default();
            let name = without_md(name).to_lowercase();
            names.entry(name).or_default().push(node);
        }
        Self {
            graph,
            paths,
            names,
        }
    }

    /// The links of `line` of the document at `from` to other documents, in
    /// their order. An embedded file is not a citation, nor is a link to the
    /// document itself.
    pub(crate) fn links(&self, line: &str, from: NodeIndex) -> Vec<Linked> {
        let source = self.graph.source(from);
        let linked = |pattern: &Pattern, find: &dyn Fn(&str) -> Option<NodeIndex>| {
            let links = pattern.all(line).filter(|link| link[1].is_empty());
            let found = links.filter_map(|l| {
                let all = l.get(0)?;
                Some(Linked {
                    node: find(&l[2])?,
                    at: all.start(),
                    end: all.end(),
                })
            });
            found.filter(|link| link.node != from).collect()
        };
        let mut found: Vec<Linked> = linked(&WIKI, &|to| self.wiki(to, source));
        found.extend(linked(&MARKDOWN, &|to| self.resolved(to, source)));
        found.sort_by_key(|link| link.at);
        found
    }

    /// The documents that `line` of the document at `from` links, each once,
    /// in their order.
    pub(crate) fn sources(&self, line: &str, from: NodeIndex) -> Vec<NodeIndex> {
        let mut seen = HashSet::new();
        let nodes = self.links(line, from).into_iter().map(|link| link.node);
        nodes.filter(|&node| seen.insert(node)).collect()
    }

    /// A Markdown link's target.
    fn resolved(&self, target: &str, from: &str) -> Option<NodeIndex> {
        match resolve_target(target, from) {
            Target::Path(path) => self.paths.get(path.as_str()).copied(),
            Target::ConceptUrn(urn) => self.graph.node(&DocId::parse(&urn).ok()?).ok(),
            Target::Entity(urn) => self.graph.node(&self.graph.described(&urn)?).ok(),
            Target::OtherUrn(_) | Target::External(_) | Target::Empty => None,
        }
    }

    /// A wiki link's target, as Obsidian reads it: a path, or a file name in
    /// whatever folder, the shortest path when several have it.
    fn wiki(&self, target: &str, from: &str) -> Option<NodeIndex> {
        let target = without_md(target.trim());
        if target.is_empty() {
            return None;
        }
        let file = format!("{target}.md");
        let direct = self.paths.get(file.trim_start_matches('/')).copied();
        let path = |target: &str| match resolve_target(target, from) {
            Target::Path(path) => self.paths.get(path.as_str()).copied(),
            _ => None,
        };
        if let Some(node) = direct.or_else(|| path(&file)) {
            return Some(node);
        }
        let name = target.rsplit('/').next()?.to_lowercase();
        let file = file.to_lowercase();
        let named = self.names.get(&name)?.iter().copied();
        let source = |node: NodeIndex| self.graph.source(node);
        let length = |node| source(node).encode_utf16().count();
        named
            .filter(|&n| !target.contains('/') || source(n).to_lowercase().ends_with(&file))
            .min_by(|&a, &b| {
                let shorter = length(a).cmp(&length(b));
                shorter.then_with(|| cmp_utf16(source(a), source(b)))
            })
    }
}

/// `name` without a final `.md` in any case.
fn without_md(name: &str) -> &str {
    let cut = name.len().saturating_sub(3);
    let md = name
        .get(cut..)
        .is_some_and(|end| end.eq_ignore_ascii_case(".md"));
    if md { &name[..cut] } else { name }
}

/// An old line, and what it has in common with one that rests on it.
struct Old {
    text: String,
    sources: HashSet<NodeIndex>,
    figures: HashSet<String>,
    words: BTreeSet<String>,
}

impl Old {
    fn new(links: &Links<'_>, changed: NodeIndex, text: &str) -> Self {
        let found = figures(text);
        Self {
            text: text.to_string(),
            sources: links.sources(text, changed).into_iter().collect(),
            figures: found.figures.into_iter().chain(found.dates).collect(),
            words: stems(text),
        }
    }
}

/// What a line says, to hold against old ones.
struct Line {
    sources: Vec<NodeIndex>,
    figures: Vec<String>,
    words: BTreeSet<String>,
}

impl Line {
    /// Why the line rests on `old`, with the documents and the figures they
    /// share: both cite one document, or the line cites the changed one, and
    /// they share a figure and a word, or three words.
    fn rests_on(
        &self,
        old: &Old,
        changed: &HashSet<NodeIndex>,
    ) -> Option<(Via, Vec<NodeIndex>, Vec<String>)> {
        let of = |set: &HashSet<NodeIndex>| -> Vec<NodeIndex> {
            let sources = self.sources.iter().filter(|s| set.contains(s));
            sources.copied().collect()
        };
        let (via, sources) = match (of(changed), of(&old.sources)) {
            (direct, _) if !direct.is_empty() => (Via::CitesChangedConcept, direct),
            (_, same) if !same.is_empty() => (Via::CitesSameSource, same),
            _ => return None,
        };
        let mut seen = HashSet::new();
        let figures = self.figures.iter().filter(|f| old.figures.contains(*f));
        let figures: Vec<String> = figures.filter(|f| seen.insert(*f)).cloned().collect();
        let words = self.words.intersection(&old.words).count();
        let rests = words >= 3 || (words >= 1 && !figures.is_empty());
        rests.then_some((via, sources, figures))
    }
}

impl Graph {
    /// The lines of other documents that rest on `old_lines`, which the
    /// document `changed` had and has no more, at most 100 of them.
    pub fn dependents(
        &self,
        texts: &Texts,
        changed: &DocId,
        old_lines: &[String],
        include_expired: bool,
        page: Page,
    ) -> Result<Dependents, GraphError> {
        let changed = self.node(changed)?;
        let links = Links::new(self);
        let old = old_lines.iter().flat_map(|lines| lines.split('\n'));
        let old = old
            .map(str::trim)
            .filter(|line| !is_heading(line) && !line.is_empty());
        let old = old.map(|line| Old::new(&links, changed, line));
        let old: Vec<Old> = old.collect();
        let same = self.replaced_by(changed);
        let (mut found, mut excluded) = (Vec::new(), 0);
        let mut docs: Vec<(NodeIndex, &Vec<Section>)> = texts
            .0
            .iter()
            .filter_map(|(id, sections)| Some((self.node(id).ok()?, sections)))
            .filter(|(node, _)| !old.is_empty() && !same.contains(node))
            .collect();
        // Nodes are in the order of paths.
        docs.sort_by_key(|(node, _)| *node);
        for (node, sections) in docs {
            let resting = self.resting(&links, node, sections, &old, (changed, &same));
            let history = !include_expired && self.stands(node) != Standing::Current;
            if history {
                excluded += resting.len();
            } else {
                found.extend(resting);
            }
        }
        let concepts: HashSet<&DocId> = found.iter().map(|line| &line.id).collect();
        let (concepts, total) = (concepts.len(), found.len());
        let (dependents, next_offset) = page.of(found, MAX_DEPENDENTS);
        Ok(Dependents {
            total,
            concepts,
            excluded_expired: excluded,
            dependents,
            next_offset,
        })
    }

    /// The document at `node` and every one that it supersedes, at any depth.
    /// A line written against an earlier version still rests on this one.
    pub(crate) fn replaced_by(&self, node: NodeIndex) -> HashSet<NodeIndex> {
        let mut same = HashSet::from([node]);
        let mut todo = vec![node];
        while let Some(node) = todo.pop() {
            let older = self.superseding(node, Direction::Outgoing, false);
            todo.extend(older.into_iter().filter(|&older| same.insert(older)));
        }
        same
    }

    /// The lines of the document at `node` that rest on one of `old`.
    fn resting(
        &self,
        links: &Links<'_>,
        node: NodeIndex,
        sections: &[Section],
        old: &[Old],
        (changed, same): (NodeIndex, &HashSet<NodeIndex>),
    ) -> Vec<Dependent> {
        let numbered = sections
            .iter()
            .flat_map(|section| (section.start_line..).zip(section.text.split('\n')));
        let mut found = Vec::new();
        for prose in prose_lines(numbered) {
            let sources = links.sources(prose.text, node);
            if sources.is_empty() {
                continue;
            }
            let asserted = figures(prose.text);
            let line = Line {
                sources,
                figures: [asserted.figures, asserted.dates].concat(),
                words: stems(prose.text),
            };
            let rests = old
                .iter()
                .find_map(|old| Some((old, line.rests_on(old, same)?)));
            let (Some(doc), Some((old, (via, sources, figures)))) = (self.at_node(node), rests)
            else {
                continue;
            };
            found.push(Dependent {
                id: doc.id.clone(),
                line: prose.line,
                text: prose.text.trim().to_string(),
                rests_on: old.text.clone(),
                via,
                shared_sources: self.ids(sources),
                shared_figures: figures,
                declares: self.declared(node, changed),
            });
        }
        found
    }

    /// The types of the relationships that `from` declares to `to`.
    pub(crate) fn declared(&self, from: NodeIndex, to: NodeIndex) -> Vec<String> {
        let links = self.links(from).into_iter();
        let links = links.filter(|l| l.direction == Direction::Outgoing && l.far == Some(to));
        let types: BTreeSet<&str> = links.map(|l| l.relation.edge_type.as_str()).collect();
        types.into_iter().map(str::to_string).collect()
    }
}
