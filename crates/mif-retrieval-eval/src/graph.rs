//! The typed graph questions are built from.

use std::collections::{BTreeMap, BTreeSet};

use mif_retrieval_core::{DocId, Edge, EdgeOrigin, Instant, Window};

use crate::config::{CorpusRules, EdgeRule};
use crate::corpus::{Corpus, CorpusDoc};
use crate::gold::PathEdge;

/// An allowed edge between two documents of the corpus.
pub(crate) struct Link<'a> {
    pub(crate) src: &'a CorpusDoc,
    pub(crate) dst: &'a CorpusDoc,
    pub(crate) rule: &'a EdgeRule,
    /// When the edge and both its ends are valid: one window for each time the
    /// edge is authored.
    pub(crate) windows: Vec<Window>,
    /// Whether this is the reading of a symmetric edge against its direction.
    pub(crate) reversed: bool,
}

impl<'a> Link<'a> {
    /// What a question's wording tells of this link: the entity type it starts
    /// from and the edge type.
    pub(crate) fn step(&self) -> (Option<&'a str>, &'a str) {
        (self.src.entity_type(), self.rule.edge_type.as_str())
    }

    pub(crate) fn valid_at(&self, at: Instant) -> bool {
        self.windows.iter().any(|w| w.contains(at))
    }

    pub(crate) fn path_edge(&self) -> PathEdge {
        let (src, dst) = if self.reversed {
            (self.dst, self.src)
        } else {
            (self.src, self.dst)
        };
        PathEdge {
            src: src.id.clone(),
            edge_type: self.rule.edge_type.clone(),
            dst: dst.id.clone(),
        }
    }
}

/// Groups of links keyed by a document and an edge type.
pub(crate) type Groups<'g, 'a> = BTreeMap<(&'a DocId, &'a str), Vec<&'g Link<'a>>>;

/// The documents and allowed edges questions are built from.
pub(crate) struct Graph<'a> {
    pub(crate) rules: &'a CorpusRules,
    /// Documents a question may name, with their validity.
    pub(crate) docs: Vec<(&'a CorpusDoc, Window)>,
    pub(crate) links: Vec<Link<'a>>,
    /// `(document, edge type)` pairs with an edge that has no link: its target
    /// is dangling, excluded, or not a document.
    pub(crate) unlinked: BTreeSet<(&'a DocId, &'a str)>,
    /// `(document, edge type)` pairs with an edge from a document no question
    /// may name, so that a list of sources would leave one out.
    pub(crate) unlisted: BTreeSet<(&'a DocId, &'a str)>,
}

impl<'a> Graph<'a> {
    pub(crate) fn new(corpus: &'a Corpus, rules: &'a CorpusRules) -> Self {
        let mut titles: BTreeMap<&str, usize> = BTreeMap::new();
        for doc in corpus.docs() {
            *titles.entry(doc.title.as_str()).or_default() += 1;
        }
        // A question names a document by title, so the title must be unique.
        let usable =
            |doc: &CorpusDoc| titles.get(doc.title.as_str()) == Some(&1) && !rules.excludes(doc);
        let docs: Vec<_> = corpus
            .docs()
            .iter()
            .filter(|d| usable(d))
            .map(|d| (d, Window::of_document(&d.projection)))
            .collect();
        let windows: BTreeMap<&DocId, Window> = docs.iter().map(|(d, w)| (&d.id, *w)).collect();

        let mut graph = Self {
            rules,
            docs,
            links: Vec::new(),
            unlinked: BTreeSet::new(),
            unlisted: BTreeSet::new(),
        };
        for edge in corpus.edges().filter(|e| is_typed(e.origin)) {
            let rule = rules.edges.iter().find(|r| r.edge_type == edge.edge_type);
            if let Some(rule) = rule {
                graph.add(edge, rule, ends(corpus, &windows, edge));
            }
        }
        graph
    }

    pub(crate) fn at(&self, at: Instant) -> impl Iterator<Item = &Link<'a>> {
        self.links.iter().filter(move |l| l.valid_at(at))
    }

    fn add(&mut self, edge: &'a Edge, rule: &'a EdgeRule, ends: Option<Ends<'a>>) {
        let kind = rule.edge_type.as_str();
        let Some((src, dst, window)) = ends else {
            self.unlinked.insert((&edge.src, kind));
            if let Some(dst) = &edge.dst {
                self.unlisted.insert((dst, kind));
                self.unlisted
                    .extend(rule.symmetric.then_some((&edge.src, kind)));
                self.unlinked.extend(rule.symmetric.then_some((dst, kind)));
            }
            return;
        };
        self.link(src, dst, rule, window, false);
        if rule.symmetric {
            self.link(dst, src, rule, window, true);
        }
    }

    fn link(
        &mut self,
        src: &'a CorpusDoc,
        dst: &'a CorpusDoc,
        rule: &'a EdgeRule,
        window: Window,
        reversed: bool,
    ) {
        let known = self.links.iter_mut().find(|l| {
            l.src.id == src.id && l.dst.id == dst.id && l.rule.edge_type == rule.edge_type
        });
        if let Some(link) = known {
            link.windows.push(window);
            return;
        }
        self.links.push(Link {
            src,
            dst,
            rule,
            windows: vec![window],
            reversed,
        });
    }

    /// The only link in `links`, all from one document and of one type, when
    /// that document has no other edge of the type that a reader could follow.
    pub(crate) fn only<'g>(&self, links: &[&'g Link<'a>]) -> Option<&'g Link<'a>> {
        match links {
            [link] if !self.hides_target(link) => Some(link),
            _ => None,
        }
    }

    /// Whether the source of `link` has an edge of its type with no link.
    pub(crate) fn hides_target(&self, link: &Link<'a>) -> bool {
        self.unlinked
            .contains(&(&link.src.id, link.rule.edge_type.as_str()))
    }

    /// Whether a list of the sources of `link`'s target would be incomplete.
    pub(crate) fn hides_source(&self, link: &Link<'a>) -> bool {
        self.unlisted
            .contains(&(&link.dst.id, link.rule.edge_type.as_str()))
    }

    /// Links valid at `at`, by source and type.
    pub(crate) fn forward(&self, at: Instant) -> Groups<'_, 'a> {
        group(self.at(at), |l| l.src)
    }

    /// Links valid at `at`, by target and type.
    pub(crate) fn backward(&self, at: Instant) -> Groups<'_, 'a> {
        group(self.at(at), |l| l.dst)
    }

    /// Whether an allowed edge joins the two documents, in either direction
    /// and at any time.
    pub(crate) fn adjacent(&self, a: &CorpusDoc, b: &CorpusDoc) -> bool {
        self.links.iter().any(|l| {
            (l.src.id == a.id && l.dst.id == b.id) || (l.src.id == b.id && l.dst.id == a.id)
        })
    }
}

/// The two ends of an edge, and its validity.
type Ends<'a> = (&'a CorpusDoc, &'a CorpusDoc, Window);

const fn is_typed(origin: EdgeOrigin) -> bool {
    matches!(origin, EdgeOrigin::Relationship | EdgeOrigin::BodyLink)
}

/// Both ends of `edge` and its validity, when both are in `windows`.
fn ends<'a>(
    corpus: &'a Corpus,
    windows: &BTreeMap<&'a DocId, Window>,
    edge: &'a Edge,
) -> Option<Ends<'a>> {
    let target = edge.dst.as_ref().filter(|dst| **dst != edge.src)?;
    let own = Window {
        from: edge.valid_from,
        until: edge.valid_until,
    };
    let window = own
        .intersect(windows.get(&edge.src)?)
        .intersect(windows.get(target)?);
    Some((corpus.get(&edge.src)?, corpus.get(target)?, window))
}

pub(crate) fn group<'g, 'a: 'g>(
    links: impl Iterator<Item = &'g Link<'a>>,
    end: impl Fn(&Link<'a>) -> &'a CorpusDoc,
) -> Groups<'g, 'a> {
    let mut out: Groups<'g, 'a> = BTreeMap::new();
    for link in links {
        out.entry((&end(link).id, link.rule.edge_type.as_str()))
            .or_default()
            .push(link);
    }
    out
}
