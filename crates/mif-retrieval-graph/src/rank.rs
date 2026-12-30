//! Personalized PageRank over documents, their passages, and the entities they
//! name (design, "Personalized PageRank").

use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};

use mif_retrieval_core::{DocId, Instant, Window, trust_factor};
use mif_retrieval_store::{PassageKey, RankSource, kept};

use crate::TypeWeights;
use crate::graph::{SUPERSEDED_BY, SUPERSEDES};

/// How far from a seed a ranking reaches.
const MAX_HOPS: usize = 3;
/// The most nodes that a ranking walks.
const MAX_NODES: usize = 20_000;
/// The most rounds of a ranking, and the change below which it stops.
const ROUNDS: usize = 100;
const STOP: f64 = 1e-6;
/// Scores are compared to this many parts of 1, so that two documents that are
/// placed alike in the graph have the same one.
const PARTS: f64 = 1e9;

/// How a [`RankGraph`] is made.
#[derive(Debug, Clone, Copy)]
pub struct RankOptions<'a> {
    /// The instant that documents and relationships must hold at; none for
    /// those of any time.
    pub at: Option<Instant>,
    /// How much an edge of each type counts.
    pub weights: &'a TypeWeights,
    /// Whether the edges of a less trusted document count less.
    pub trust: bool,
    /// Documents that are in the graph whether they hold at the instant or not,
    /// with those that they supersede: what a question about an earlier day
    /// names is what is known today.
    pub named: &'a BTreeSet<DocId>,
}

/// Where a ranking starts, each with how much of it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Seeds {
    /// Passages.
    pub passages: Vec<(PassageKey, f64)>,
    /// Entities, or documents, by identifier.
    pub entities: Vec<(String, f64)>,
}

/// What a ranking came to.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Walked {
    /// The documents, best first, with their scores; equal ones in the order
    /// of their identifiers.
    pub documents: Vec<(DocId, f64)>,
    /// The documents that it started from.
    pub seeds: BTreeSet<DocId>,
    /// Every document that it reached, with the fewest hops from a seed.
    pub reached: BTreeMap<DocId, usize>,
}

/// A typed relationship between two documents, as authored.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Tie {
    /// The document that declares it.
    pub source: DocId,
    /// The type.
    pub edge_type: String,
    /// The document that it leads to.
    pub target: DocId,
}

/// A relationship between two of the nodes that are documents.
#[derive(Debug)]
struct Relation {
    source: usize,
    edge_type: String,
    target: usize,
    weight: f64,
}

/// The documents that hold at an instant, with what joins them.
///
/// The first nodes are the documents, then come the passages, then the
/// entities that are no documents. Every edge is walked both ways.
#[derive(Debug)]
pub struct RankGraph {
    docs: Vec<DocId>,
    /// The documents and the other entities.
    named: HashMap<String, usize>,
    /// The passages, with their documents.
    passages: HashMap<PassageKey, (usize, usize)>,
    passage_of: Vec<usize>,
    relations: Vec<Relation>,
    /// The neighbors of each node, with how much the edge to each counts.
    edges: Vec<Vec<(usize, f64)>>,
}

impl RankGraph {
    /// The graph of what `source` has that holds at the instant of `options`.
    #[must_use]
    pub fn new(source: &RankSource, options: &RankOptions<'_>) -> Self {
        let holds = |window: &Window| options.at.is_none_or(|at| window.contains(at));
        let named = versions(source, options.named);
        let docs = source.docs.iter();
        let docs = docs.filter(|doc| holds(&doc.window()) || named.contains(&doc.id));
        let mut docs: Vec<DocId> = docs.map(|doc| doc.id.clone()).collect();
        docs.sort();
        let named = docs.iter().enumerate();
        let mut graph = Self {
            named: named.map(|(n, id)| (id.to_string(), n)).collect(),
            edges: vec![Vec::new(); docs.len()],
            docs,
            passages: HashMap::new(),
            passage_of: Vec::new(),
            relations: Vec::new(),
        };
        graph.add_passages(source);
        graph.add_entities(source, options.weights.of_mention());
        for edge in source.edges.iter().filter(|edge| !edge.derived) {
            let window = Window {
                from: edge.valid_from,
                until: edge.valid_until,
            };
            let end = |id: &DocId| graph.named.get(id.as_str()).copied();
            let ends = end(&edge.src).zip(edge.dst.as_ref().and_then(end));
            let Some((from, to)) = ends.filter(|(a, b)| a != b && holds(&window)) else {
                continue;
            };
            let trust = if options.trust {
                trust_factor(source.trust.get(&edge.src).map(String::as_str))
            } else {
                1.0
            };
            let weight = f64::from(edge.strength) * options.weights.of(edge) * trust;
            if weight > 0.0 {
                graph.relations.push(Relation {
                    source: from,
                    edge_type: edge.edge_type.clone(),
                    target: to,
                    weight,
                });
                graph.join(from, to, weight);
            }
        }
        graph
    }

    fn join(&mut self, a: usize, b: usize, weight: f64) {
        self.edges[a].push((b, weight));
        self.edges[b].push((a, weight));
    }

    fn node(&mut self) -> usize {
        self.edges.push(Vec::new());
        self.edges.len() - 1
    }

    /// Joins each document to its passages. All of them together count 1 to
    /// it, so that a long document passes on as much to others as a short one.
    fn add_passages(&mut self, source: &RankSource) {
        let mut held: Vec<f64> = vec![0.0; self.docs.len()];
        for (key, doc) in &source.passages {
            if let Some(&doc) = self.named.get(doc.as_str()) {
                let node = self.node();
                self.passages.insert(*key, (node, doc));
                self.passage_of.push(doc);
                held[doc] += 1.0;
            }
        }
        let first = self.docs.len();
        for (n, &doc) in self.passage_of.iter().enumerate() {
            self.edges[first + n].push((doc, 1.0));
            self.edges[doc].push((first + n, 1.0 / held[doc]));
        }
    }

    /// Joins each document to the entities it names, after the merges.
    fn add_entities(&mut self, source: &RankSource, weight: f64) {
        for (merged, kept) in &source.merged {
            let both = self.named.get(merged).zip(self.named.get(kept));
            if let Some((&merged, &kept)) = both {
                self.join(merged, kept, weight);
            }
        }
        // A document that does not hold is no entity either.
        let lapsed = source.docs.iter().map(|doc| doc.id.as_str());
        let lapsed: BTreeSet<&str> = lapsed.filter(|id| !self.named.contains_key(*id)).collect();
        let mut ties = BTreeSet::new();
        for (doc, entity) in &source.mentions {
            let Some(&doc) = self.named.get(doc.as_str()) else {
                continue;
            };
            let kept = kept(&source.merged, entity);
            if lapsed.contains(kept) {
                continue;
            }
            let known = self.named.get(kept).copied();
            let entity = known.unwrap_or_else(|| {
                let node = self.node();
                self.named.insert(kept.to_string(), node);
                node
            });
            if doc != entity && ties.insert((doc, entity)) {
                self.join(doc, entity, weight);
            }
        }
        // A question may name the one that was merged.
        for merged in source.merged.keys() {
            if let Some(&kept) = self.named.get(kept(&source.merged, merged)) {
                self.named.entry(merged.clone()).or_insert(kept);
            }
        }
    }

    /// The document at `node`, for one that is a document.
    fn doc(&self, node: usize) -> Option<&DocId> {
        self.docs.get(node)
    }

    /// The documents by how often a walk from `seeds` is at them, or at their
    /// best passage, when it follows an edge with the probability `damping`
    /// and starts again otherwise.
    #[must_use]
    pub fn rank(&self, seeds: &Seeds, damping: f64) -> Walked {
        let mut starts: BTreeMap<usize, f64> = BTreeMap::new();
        let mut walked = Walked::default();
        let passages = seeds.passages.iter().filter_map(|(key, weight)| {
            let (node, doc) = self.passages.get(key)?;
            Some((*node, Some(*doc), *weight))
        });
        let entities = seeds.entities.iter().filter_map(|(id, weight)| {
            let node = *self.named.get(id)?;
            Some((node, Some(node), *weight))
        });
        for (node, doc, weight) in passages.chain(entities) {
            if weight > 0.0 {
                *starts.entry(node).or_default() += weight;
                walked.seeds.extend(doc.and_then(|n| self.doc(n)).cloned());
            }
        }
        let total: f64 = starts.values().sum();
        if total <= 0.0 {
            return walked;
        }
        let near = self.near(starts.keys().copied());
        // The nodes that are walked, by their places among them.
        let places: HashMap<usize, usize> = near.iter().zip(0..).map(|(n, i)| (n.0, i)).collect();
        let mut start = vec![0.0; near.len()];
        for (node, weight) in &starts {
            if let Some(&place) = places.get(node) {
                start[place] = weight / total;
            }
        }
        let edges: Vec<Vec<(usize, f64)>> = near
            .iter()
            .map(|(node, _)| {
                let kept = self.edges[*node].iter();
                let kept = kept.filter_map(|(to, w)| Some((*places.get(to)?, *w)));
                let kept: Vec<(usize, f64)> = kept.collect();
                let out: f64 = kept.iter().map(|(_, w)| w).sum();
                kept.into_iter().map(|(to, w)| (to, w / out)).collect()
            })
            .collect();
        let mass = iterate(&edges, &start, damping);

        let mut sums: BTreeMap<usize, (f64, f64)> = BTreeMap::new();
        for ((node, hops), mass) in near.iter().zip(mass) {
            if *node < self.docs.len() {
                sums.entry(*node).or_default().0 = mass;
                let doc = self.docs[*node].clone();
                walked.reached.insert(doc, *hops);
            } else if let Some(&doc) = self.passage_of.get(*node - self.docs.len()) {
                let best = &mut sums.entry(doc).or_default().1;
                *best = best.max(mass);
            }
        }
        let scored = sums.into_iter().filter_map(|(node, (own, best))| {
            let score = ((own + best) * PARTS).round() / PARTS;
            Some((self.doc(node)?.clone(), score)).filter(|(_, score)| *score > 0.0)
        });
        walked.documents = scored.collect();
        walked
            .documents
            .sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        walked
    }

    /// The nodes within [`MAX_HOPS`] of `starts`, nearest first, with how far
    /// each is.
    fn near(&self, starts: impl Iterator<Item = usize>) -> Vec<(usize, usize)> {
        let mut near: Vec<(usize, usize)> = Vec::new();
        let mut seen = BTreeSet::new();
        let mut waiting: VecDeque<(usize, usize)> = starts.map(|node| (node, 0)).collect();
        while let Some((node, hops)) = waiting.pop_front() {
            if near.len() == MAX_NODES {
                break;
            }
            if !seen.insert(node) {
                continue;
            }
            near.push((node, hops));
            if hops < MAX_HOPS {
                let next = self.edges[node].iter().filter(|(to, _)| !seen.contains(to));
                waiting.extend(next.map(|(to, _)| (*to, hops + 1)));
            }
        }
        near
    }

    /// The documents one relationship away from those in `from`, best first by
    /// how much the relationship counts times the score of the document that
    /// it was reached from.
    #[must_use]
    pub fn expand(&self, from: &[(DocId, f64)]) -> Vec<(DocId, f64)> {
        let scores: HashMap<usize, f64> = from
            .iter()
            .filter_map(|(doc, score)| Some((*self.named.get(doc.as_str())?, *score)))
            .collect();
        let ways = self.relations.iter().flat_map(|r| {
            let (a, b) = (r.source, r.target);
            [(a, b, r.weight), (b, a, r.weight)]
        });
        let mut found: BTreeMap<usize, f64> = BTreeMap::new();
        for (near, far, weight) in ways {
            if let Some(score) = scores.get(&near) {
                let best = found.entry(far).or_default();
                *best = best.max(score * weight);
            }
        }
        let found = found.into_iter();
        let mut found: Vec<(DocId, f64)> = found
            .filter_map(|(node, score)| Some((self.doc(node)?.clone(), score)))
            .collect();
        found.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        found
    }

    /// The relationships with both ends among `docs`, in order, each once.
    #[must_use]
    pub fn ties<'d>(&self, docs: impl IntoIterator<Item = &'d DocId>) -> Vec<Tie> {
        let docs = docs.into_iter().filter_map(|d| self.named.get(d.as_str()));
        let docs: BTreeSet<usize> = docs.copied().collect();
        let among = |r: &&Relation| docs.contains(&r.source) && docs.contains(&r.target);
        let ties = self.relations.iter().filter(among).map(|r| Tie {
            source: self.docs[r.source].clone(),
            edge_type: r.edge_type.clone(),
            target: self.docs[r.target].clone(),
        });
        let ties: BTreeSet<Tie> = ties.collect();
        ties.into_iter().collect()
    }
}

/// The documents `named`, and those that they supersede, one after another.
#[must_use]
pub fn versions(source: &RankSource, named: &BTreeSet<DocId>) -> BTreeSet<DocId> {
    let mut all = named.clone();
    let mut waiting: Vec<DocId> = named.iter().cloned().collect();
    while let Some(doc) = waiting.pop() {
        let edges = source.edges.iter().filter(|e| !e.derived);
        let older = edges.filter_map(|e| match e.edge_type.as_str() {
            SUPERSEDES if e.src == doc => e.dst.as_ref(),
            SUPERSEDED_BY if e.dst.as_ref() == Some(&doc) => Some(&e.src),
            _ => None,
        });
        for older in older {
            if all.insert(older.clone()) {
                waiting.push(older.clone());
            }
        }
    }
    all
}

/// How often a walk is at each node. What a node with no edge has starts again.
fn iterate(edges: &[Vec<(usize, f64)>], start: &[f64], damping: f64) -> Vec<f64> {
    let mut mass = start.to_vec();
    for _ in 0..ROUNDS {
        let stuck = edges.iter().zip(&mass).filter(|(out, _)| out.is_empty());
        let stuck: f64 = stuck.map(|(_, mass)| mass).sum();
        let again = damping.mul_add(stuck, 1.0 - damping);
        let mut next: Vec<f64> = start.iter().map(|start| start * again).collect();
        for (out, mass) in edges.iter().zip(&mass) {
            for (to, share) in out {
                next[*to] += damping * mass * share;
            }
        }
        let change: f64 = next.iter().zip(&mass).map(|(a, b)| (a - b).abs()).sum();
        mass = next;
        if change < STOP {
            break;
        }
    }
    mass
}
