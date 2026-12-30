//! Hybrid retrieval: full-text and vector search, fused.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::Arc;

use mif_ontology::CalibrationConfig;
use mif_retrieval_core::{DocId, DocMeta, Instant, Principal, Stage, StageTimes, trust_factor};
use mif_retrieval_graph::{RankGraph, Seeds, Tie, TypeWeights, Walked};
use mif_retrieval_models::Embedder;
use mif_retrieval_store::{Filter, Hit, Index, PassageKey, StoreError};

use crate::asked::{Asked, Order};
use crate::kept::{Graphs, Source};
use crate::links::{links, named, without};
use crate::phrases::{phrase_places, phrases};
use crate::route::route;
use crate::support::{Stated, is_there, stated};
use crate::{
    Link, PipelineError, Plan, Reranked, Reranking, Route, Routing, Walk, date_expression,
};

/// The constant of reciprocal rank fusion (RRF).
const RRF: f64 = 60.0;
/// The most documents a search returns.
pub const DEPTH: usize = 50;
/// How many of the first documents of each list a search that uses the
/// relationships always keeps.
const KEPT: usize = 10;
/// From how many of the best documents [`Walk::Neighbors`] goes on.
const EXPANDED: usize = 10;

/// How to search.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Mode {
    /// As the routing says for the kind of question.
    #[default]
    Auto,
    /// By words and by meaning, fused.
    Hybrid,
    /// By meaning alone; the score is the cosine.
    Semantic,
    /// By words, by meaning, and over the graph, fused, whatever the kind of
    /// question.
    Graph,
}

/// What to search for.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Query {
    /// The question.
    pub text: String,
    /// How to search.
    pub mode: Mode,
    /// The instant the answer is for. Without one it is the instant that a date
    /// expression in the question names, outside of the names in it, or else
    /// that of the request.
    pub as_of: Option<Instant>,
    /// Whether to return documents that do not hold at that instant too.
    pub include_expired: bool,
    /// Namespaces to search, each with those below it; all when empty.
    pub namespaces: Vec<String>,
    /// Entity types to search; all when empty.
    pub entity_types: Vec<String>,
    /// Concept types to search; all when empty.
    pub concept_types: Vec<String>,
}

/// What a search found.
#[derive(Debug, Clone, PartialEq)]
pub struct Found {
    /// The instant the documents were chosen for.
    pub as_of: Instant,
    /// The documents, best first, each once; at most [`DEPTH`]. Those that the
    /// question names or asks for may come before others with a higher score.
    pub documents: Vec<Candidate>,
    /// Whether the first of them are in the order of a reranker.
    pub reranked: Reranked,
    /// The kind of question, where it made a difference.
    pub route: Option<Route>,
    /// What the question names, where the mode looks for names: `Auto` with a
    /// routing that uses the graph, and `Graph`.
    pub links: Vec<Link>,
    /// Whether a relationship that the question states is missing from the
    /// index, so that what was found does not answer it. Only a search over the
    /// graph can tell.
    pub unsupported: bool,
    /// What the graph added, when it took part.
    pub graph: Option<Trace>,
    /// How long each stage took.
    pub stages: StageTimes,
}

/// What a walk over the graph did.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Trace {
    /// What the question names.
    pub links: Vec<Link>,
    /// The documents that the walk started from.
    pub seeds: BTreeSet<DocId>,
    /// Every document that it reached, with the fewest hops from a seed.
    pub reached: BTreeMap<DocId, usize>,
    /// The relationships between two documents that were found.
    pub ties: Vec<Tie>,
}

/// A document that may answer the question.
#[derive(Debug, Clone, PartialEq)]
pub struct Candidate {
    /// The document.
    pub doc: DocId,
    /// Its passage in the search that ranked it higher; the closest in
    /// meaning when both ranked it the same.
    pub passage: PassageKey,
    /// The score that ranked it: the reranker's, or else the fused one, or the
    /// cosine of a search by meaning alone, each times the factors that are
    /// switched on. They cannot be compared.
    pub score: f64,
}

/// What besides relevance counts in the score of a document.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Factors {
    /// Whether a document that has decayed ranks lower.
    pub freshness: bool,
    /// Whether a less trusted document ranks lower.
    pub trust: bool,
}

impl Factors {
    /// What to multiply the score of `doc` by at `at`.
    fn of(self, doc: &DocMeta, at: Instant) -> f64 {
        let freshness = doc
            .strength(at)
            .filter(|_| self.freshness)
            .map_or(1.0, |strength| 0.2_f64.mul_add(strength, 0.8));
        let trust = if self.trust {
            trust_factor(doc.trust_level.as_deref())
        } else {
            1.0
        };
        freshness * trust
    }
}

/// Searches an index with the model it was built with.
pub struct Searcher<'a> {
    index: &'a Index,
    embedder: &'a dyn Embedder,
    reranking: Option<&'a Reranking>,
    factors: Factors,
    routing: Routing,
    walk: Walk,
    calibration: CalibrationConfig,
    watch: Option<Watch<'a>>,
    graphs: Option<Arc<Graphs>>,
}

/// Is told of each stage that begins, and says whether to go on.
type Watch<'a> = &'a dyn Fn(Stage) -> bool;

/// The documents before any is reranked, and the graph that was walked.
struct Ranked {
    documents: Vec<Candidate>,
    graph: Option<(Arc<RankGraph>, Trace)>,
    unsupported: bool,
}

/// What was understood of a question.
struct Understood {
    /// The instant that it is about, when it says one.
    instant: Option<Instant>,
    route: Option<Route>,
    plan: Plan,
    links: Vec<Link>,
    stated: Vec<Stated>,
    asked: Option<Asked>,
    order: Order,
}

impl<'a> Searcher<'a> {
    /// A searcher of `index`.
    ///
    /// # Errors
    ///
    /// Fails when `index` was built with another model than `embedder`.
    pub fn new(index: &'a Index, embedder: &'a dyn Embedder) -> Result<Self, PipelineError> {
        let id = embedder.id();
        index
            .check_embedder(&id.repository, &id.revision, embedder.dims())
            .map_err(|error| PipelineError::Store {
                stage: Stage::Dense,
                error,
            })?;
        Ok(Self {
            index,
            embedder,
            reranking: None,
            factors: Factors::default(),
            routing: Routing::built_in()?,
            walk: Walk::Rank,
            calibration: CalibrationConfig::default(),
            watch: None,
            graphs: None,
        })
    }

    /// This searcher with the graphs that `graphs` keeps from one question to
    /// the next. Without them it makes a new one for each question.
    #[must_use]
    pub fn with_graphs(mut self, graphs: Arc<Graphs>) -> Self {
        self.graphs = Some(graphs);
        self
    }

    /// This searcher with `watch` told of each stage that begins. The search
    /// ends with [`PipelineError::Stopped`] when it returns false.
    #[must_use]
    pub const fn with_watch(mut self, watch: &'a dyn Fn(Stage) -> bool) -> Self {
        self.watch = Some(watch);
        self
    }

    fn begins(&self, stage: Stage) -> Result<(), PipelineError> {
        let goes_on = self.watch.is_none_or(|watch| watch(stage));
        goes_on.then_some(()).ok_or(PipelineError::Stopped(stage))
    }

    /// This searcher with `routing` in place of the built-in one.
    #[must_use]
    pub const fn with_routing(mut self, routing: Routing) -> Self {
        self.routing = routing;
        self
    }

    /// This searcher with `walk` as what [`Mode::Graph`] does.
    #[must_use]
    pub const fn with_walk(mut self, walk: Walk) -> Self {
        self.walk = walk;
        self
    }

    /// This searcher with `calibration` for how alike a question must be to an
    /// entity to be about it.
    #[must_use]
    pub fn with_calibration(mut self, calibration: CalibrationConfig) -> Self {
        self.calibration = calibration;
        self
    }

    /// This searcher with its best documents reranked, when there is a
    /// reranker.
    #[must_use]
    pub const fn with_reranking(mut self, reranking: Option<&'a Reranking>) -> Self {
        self.reranking = reranking;
        self
    }

    /// This searcher with `factors` in the score, in every mode but
    /// [`Mode::Auto`], where the routing says which count.
    #[must_use]
    pub const fn with_factors(mut self, factors: Factors) -> Self {
        self.factors = factors;
        self
    }

    /// The documents that `who` may see for `query`, asked at `now`.
    ///
    /// # Errors
    ///
    /// Fails when the model or the index does.
    pub fn search(
        &self,
        query: &Query,
        who: &Principal,
        now: Instant,
    ) -> Result<Found, PipelineError> {
        let mut stages = StageTimes::default();
        self.begins(Stage::Embed)?;
        let vector = stages.time(Stage::Embed, || self.embedder.embed_query(&query.text))?;
        let mut found = self.search_with(query, &vector, who, now)?;
        for (stage, time) in stages.0 {
            // What the question says of what it names may be embedded too.
            *found.stages.0.entry(stage).or_default() += time;
        }
        Ok(found)
    }

    /// [`Self::search`] with the question's vector. In [`Mode::Auto`], what a
    /// question says of what it names has a vector of its own.
    ///
    /// # Errors
    ///
    /// Fails when the model or the index does.
    pub fn search_with(
        &self,
        query: &Query,
        vector: &[f32],
        who: &Principal,
        now: Instant,
    ) -> Result<Found, PipelineError> {
        let mut stages = StageTimes::default();
        let failed = |stage| move |error| PipelineError::Store { stage, error };
        self.begins(Stage::Understand)?;
        let mut understood = stages
            .time(Stage::Understand, || {
                self.understand(query, vector, who, now)
            })
            .map_err(failed(Stage::Understand))?;
        let as_of = understood.instant.unwrap_or(now);
        let filter = Filter {
            namespaces: query.namespaces.clone(),
            entity_types: query.entity_types.clone(),
            concept_types: query.concept_types.clone(),
            at: (!query.include_expired).then_some(as_of),
        };
        if let Some(asked) = &understood.asked {
            let vector = match asked.says() {
                Some(said) => {
                    self.begins(Stage::Embed)?;
                    stages.time(Stage::Embed, || self.embedder.embed_query(said))?
                },
                None => Vec::new(),
            };
            understood.order = stages
                .time(Stage::Understand, || {
                    asked.order(&vector, self.index, filter.at, who)
                })
                .map_err(failed(Stage::Understand))?;
        }
        let Ranked {
            mut documents,
            graph,
            unsupported,
        } = self.candidates(query, vector, &understood, &filter, who, &mut stages)?;
        let reranked = match self.reranking {
            None => Reranked::Off,
            Some(reranking) => {
                self.begins(Stage::Rerank)?;
                stages
                    .time(Stage::Rerank, || {
                        self.rerank(reranking, &query.text, &mut documents, who)
                    })
                    .map_err(failed(Stage::Rerank))?
            },
        };
        let first = match (&reranked, self.reranking) {
            (Reranked::Yes, Some(reranking)) => reranking.candidates().min(documents.len()),
            _ => 0,
        };
        let below = |least: f64| documents[..first].iter().all(|found| found.score < least);
        let unsupported = unsupported
            || (graph.is_some()
                && reranked == Reranked::Yes
                && self.routing.abstain_threshold.is_some_and(below));
        // A reranked document stays ahead of those that were not.
        let (best, rest) = documents.split_at_mut(first);
        let factors = understood.plan.factors();
        self.weigh(best, factors, as_of, who)
            .and_then(|()| self.weigh(rest, factors, as_of, who))
            .map_err(failed(Stage::Fuse))?;
        understood.order.apply(&mut documents[first..]);
        let graph = graph.map(|(graph, mut trace)| {
            trace.ties = graph.ties(documents.iter().map(|found| &found.doc));
            trace
        });
        Ok(Found {
            as_of,
            documents,
            reranked,
            route: understood.route,
            links: understood.links,
            unsupported,
            graph,
            stages,
        })
    }

    /// The documents for `query` before any is reranked.
    fn candidates(
        &self,
        query: &Query,
        vector: &[f32],
        understood: &Understood,
        filter: &Filter,
        who: &Principal,
        stages: &mut StageTimes,
    ) -> Result<Ranked, PipelineError> {
        let failed = |stage| move |error| PipelineError::Store { stage, error };
        self.begins(Stage::Dense)?;
        let dense = stages
            .time(Stage::Dense, || self.index.dense(vector, filter, who))
            .map_err(failed(Stage::Dense))?;
        if query.mode == Mode::Semantic {
            return Ok(Ranked {
                documents: closest(dense, &Order::default()),
                graph: None,
                unsupported: false,
            });
        }
        self.begins(Stage::Lexical)?;
        let lexical = stages
            .time(Stage::Lexical, || {
                self.index.lexical(&query.text, filter, who)
            })
            .map_err(failed(Stage::Lexical))?;
        let lists = [dense, lexical];
        let Some(walk) = understood.plan.graph else {
            return Ok(Ranked {
                documents: stages.time(Stage::Fuse, || best_of(&lists, &understood.order)),
                graph: None,
                unsupported: false,
            });
        };
        self.begins(Stage::Graph)?;
        stages
            .time(Stage::Graph, || {
                self.walk(walk, understood, &lists, filter.at, who)
            })
            .map_err(failed(Stage::Graph))
    }

    /// What kind of question `query` is, what it names, and what to do about
    /// it. What does not matter for that is not found out.
    fn understand(
        &self,
        query: &Query,
        vector: &[f32],
        who: &Principal,
        now: Instant,
    ) -> Result<Understood, StoreError> {
        let text = &query.text;
        let mut instant = query.as_of;
        if instant.is_none() && date_expression(text, now).is_some() {
            // The date of "the fire of March 2025" is a part of its name.
            let named = named(text, &self.index.called(who)?);
            instant = date_expression(&without(text, &named), now);
        }
        let mut understood = Understood {
            instant,
            route: None,
            plan: Plan {
                graph: None,
                freshness: self.factors.freshness,
                trust: self.factors.trust,
            },
            links: Vec::new(),
            stated: Vec::new(),
            asked: None,
            order: Order::default(),
        };
        match query.mode {
            Mode::Hybrid | Mode::Semantic => return Ok(understood),
            Mode::Auto if self.routing.is_plain() => {
                understood.plan = self.routing.plan(Route::Factual);
                return Ok(understood);
            },
            Mode::Auto | Mode::Graph => {},
        }
        let (links, places) = links(self.index, text, vector, who, &self.calibration)?;
        let types = self.index.edge_types(who)?;
        let in_use: Vec<&str> = types.iter().map(String::as_str).collect();
        // A core type that nothing uses says nothing here. "Used by" is the core
        // type `used-by`, but where no document has that type, the words may
        // stand for one that they do not name, such as `executed-by`.
        let phrases = phrases(
            &self.index.link_phrases()?,
            &in_use,
            &self.index.index_meta()?.inverse_types,
        );
        understood.stated = stated(text, &links, &places, &in_use, &phrases);
        if query.mode == Mode::Graph {
            understood.plan.graph = Some(self.walk);
        } else {
            let mut known: Vec<&str> = TypeWeights::core_types().collect();
            known.extend(&in_use);
            // "Looks after" is no word about time.
            let mut silent = places.clone();
            silent.extend(phrase_places(text, &places, &phrases));
            let by_phrase = silent.len() > places.len();
            let mut route = route(text, instant.is_some(), links.len(), &silent, known);
            if route == Route::Factual && links.len() == 1 && by_phrase {
                route = Route::Relational;
            }
            understood.plan = self.routing.plan(route);
            understood.route = Some(route);
            if self.routing.linked_first && !places.is_empty() {
                understood.asked = Asked::read(text, &links, &places, self.index.kinds(who)?);
            }
        }
        understood.links = links;
        Ok(understood)
    }

    /// The documents of `lists` by what `walk` makes of them and of the graph
    /// at `at`.
    fn walk(
        &self,
        walk: Walk,
        understood: &Understood,
        lists: &[Vec<Hit>; 2],
        at: Option<Instant>,
        who: &Principal,
    ) -> Result<Ranked, StoreError> {
        let Understood {
            plan,
            links,
            stated,
            ..
        } = understood;
        let source = match &self.graphs {
            Some(graphs) => graphs.source(self.index, who)?,
            None => Arc::new(Source::read(self.index, who)?),
        };
        let named = links.iter().filter_map(|link| link.document.clone());
        let typed = self.routing.typed_weights;
        let graph = source.graph(at, typed, plan.trust, &named.collect());
        let entity = |link: &Link| {
            let weight = if link.tier == 1 { 1.0 } else { 0.5 };
            (link.entity.clone(), weight)
        };
        let mut seeds = Seeds {
            entities: links.iter().map(entity).collect(),
            passages: Vec::new(),
        };
        // Each document that passes the filter is in the first list, with the
        // passage that is closest to the question.
        let passages: HashMap<&DocId, PassageKey> =
            lists[0].iter().map(|hit| (&hit.doc, hit.passage)).collect();
        let hits = |documents: Vec<(DocId, f64)>| -> Vec<Hit> {
            let hits = documents.into_iter().filter_map(|(doc, score)| {
                let passage = *passages.get(&doc)?;
                Some(Hit {
                    doc,
                    passage,
                    score,
                })
            });
            hits.collect()
        };
        let order = &understood.order;
        let (documents, walked) = match walk {
            Walk::Names => {
                let mut walked = graph.rank(&seeds, self.routing.damping);
                let documents = std::mem::take(&mut walked.documents);
                (closest(hits(documents), order), walked)
            },
            Walk::Rank => {
                let best = best_of(lists, &Order::default());
                let passages = best.iter().map(|found| (found.passage, found.score));
                seeds.passages = passages.collect();
                let mut walked = graph.rank(&seeds, self.routing.damping);
                let mut near = hits(std::mem::take(&mut walked.documents));
                near.truncate(DEPTH);
                let [dense, lexical] = lists;
                // The walk has two votes, as many as the two searches of the text
                // together. With one, a document that only relationships lead to
                // was lost behind those that hold the question's words.
                let all = [dense.clone(), lexical.clone(), near.clone(), near];
                (best_with_firsts(&all, order), walked)
            },
            Walk::Neighbors => {
                let best = best_of(lists, order);
                let first = best.iter().take(EXPANDED);
                let first: Vec<_> = first.map(|c| (c.doc.clone(), c.score)).collect();
                let mut near = hits(graph.expand(&first));
                near.truncate(DEPTH);
                let seeds: BTreeSet<DocId> = first.into_iter().map(|(doc, _)| doc).collect();
                let mut reached: BTreeMap<DocId, usize> =
                    near.iter().map(|hit| (hit.doc.clone(), 1)).collect();
                reached.extend(seeds.iter().map(|doc| (doc.clone(), 0)));
                let walked = Walked {
                    documents: Vec::new(),
                    seeds,
                    reached,
                };
                let best = best.into_iter().map(|found| Hit {
                    doc: found.doc,
                    passage: found.passage,
                    score: found.score,
                });
                (best_of(&[best.collect(), near], order), walked)
            },
        };
        let trace = Trace {
            links: links.clone(),
            seeds: walked.seeds,
            reached: walked.reached,
            ties: Vec::new(),
        };
        Ok(Ranked {
            documents,
            graph: Some((graph, trace)),
            unsupported: !is_there(stated, &source.rows, at),
        })
    }

    /// Gives the first of `documents` the scores of the reranker.
    fn rerank(
        &self,
        reranking: &Reranking,
        question: &str,
        documents: &mut [Candidate],
        who: &Principal,
    ) -> Result<Reranked, StoreError> {
        let first = reranking.candidates().min(documents.len());
        let mut passages = Vec::with_capacity(first);
        for candidate in &documents[..first] {
            let passage = self.index.passage(candidate.passage, who)?;
            passages.push(passage.map_or_else(String::new, |passage| passage.text()));
        }
        Ok(match reranking.score(question, passages) {
            Ok(scores) => {
                for (candidate, score) in documents.iter_mut().zip(scores) {
                    candidate.score = f64::from(score);
                }
                Reranked::Yes
            },
            Err(reason) => Reranked::Failed(reason),
        })
    }

    /// Applies `factors` to `documents` and puts them in the order of their
    /// scores; equal ones keep theirs.
    fn weigh(
        &self,
        documents: &mut [Candidate],
        factors: Factors,
        at: Instant,
        who: &Principal,
    ) -> Result<(), StoreError> {
        if factors != Factors::default() {
            for candidate in &mut *documents {
                let doc = self.index.doc(&candidate.doc, who)?;
                candidate.score *= doc.map_or(1.0, |doc| factors.of(&doc, at));
            }
        }
        documents.sort_by(|a, b| b.score.total_cmp(&a.score));
        Ok(())
    }
}

/// The first [`DEPTH`] documents of one list by `order`, with the scores they
/// have there.
fn closest(hits: Vec<Hit>, order: &Order) -> Vec<Candidate> {
    let candidates = hits.into_iter().map(|hit| Candidate {
        doc: hit.doc,
        passage: hit.passage,
        score: hit.score,
    });
    let mut documents: Vec<Candidate> = candidates.collect();
    order.apply(&mut documents);
    documents.truncate(DEPTH);
    documents
}

/// The first [`DEPTH`] documents of `lists`, by RRF and then by `order`.
fn best_of(lists: &[Vec<Hit>], order: &Order) -> Vec<Candidate> {
    let mut documents = fuse(lists);
    order.apply(&mut documents);
    documents.truncate(DEPTH);
    documents
}

/// As [`best_of`], but the first [`KEPT`] documents of each list are always
/// among them, where those that `order` prefers leave room: neither the text nor
/// the relationships can push out what the other found best.
fn best_with_firsts(lists: &[Vec<Hit>], order: &Order) -> Vec<Candidate> {
    let mut documents = fuse(lists);
    order.apply(&mut documents);
    let preferred = documents.iter().filter(|found| order.prefers(&found.doc));
    let preferred = preferred.count();
    let firsts: BTreeSet<&DocId> = lists
        .iter()
        .flat_map(|list| firsts(list))
        .filter(|doc| !order.prefers(doc))
        .collect();
    let mut room = DEPTH.saturating_sub(firsts.len()).max(preferred);
    documents.retain(|found| {
        let first = firsts.contains(&found.doc);
        let stays = first || room > 0;
        if stays && !first {
            room -= 1;
        }
        stays
    });
    documents.truncate(DEPTH);
    documents
}

/// The first [`KEPT`] documents of `list`, without those that are worth the
/// same as the next one: nothing says which of these are better.
fn firsts(list: &[Hit]) -> impl Iterator<Item = &DocId> {
    let next = list.get(KEPT).map(|hit| hit.score);
    let first = list.iter().take(KEPT);
    let first = first.filter(move |hit| Some(hit.score) != next);
    first.map(|hit| &hit.doc)
}

/// The documents of `lists`, best first by RRF.
fn fuse(lists: &[Vec<Hit>]) -> Vec<Candidate> {
    // Each document with its best share so far, which says whose passage it has.
    let mut documents: HashMap<DocId, (Candidate, f64)> = HashMap::new();
    for list in lists {
        for (hit, share) in shares(list) {
            let (candidate, best) = documents.entry(hit.doc.clone()).or_insert_with(|| {
                let candidate = Candidate {
                    doc: hit.doc.clone(),
                    passage: hit.passage,
                    score: 0.0,
                };
                (candidate, share)
            });
            candidate.score += share;
            if share > *best {
                (candidate.passage, *best) = (hit.passage, share);
            }
        }
    }
    let mut documents: Vec<Candidate> = documents.into_values().map(|(c, _)| c).collect();
    documents.sort_by(|a, b| b.score.total_cmp(&a.score).then_with(|| a.doc.cmp(&b.doc)));
    documents
}

/// What each hit adds to its document's score. Hits with the same score have
/// the same rank: text that many documents share matches equally in all, and
/// an order made up among them must not decide anything.
fn shares(hits: &[Hit]) -> impl Iterator<Item = (&Hit, f64)> {
    let mut rank = 0.0;
    let mut previous = None;
    hits.iter().zip(1_u32..).map(move |(hit, place)| {
        if previous != Some(hit.score) {
            (rank, previous) = (f64::from(place), Some(hit.score));
        }
        (hit, 1.0 / (RRF + rank))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hit(number: u8, passage: i64, score: f64) -> Hit {
        let doc = format!("urn:mif:00000000-0000-4000-8000-00000000000{number}");
        Hit {
            doc: doc.parse().unwrap(),
            passage: PassageKey(passage),
            score,
        }
    }

    /// The document with this number, worth less than those before it.
    fn numbered(number: u32) -> Hit {
        Hit {
            doc: format!("urn:mif:00000000-0000-4000-8000-{number:012}")
                .parse()
                .unwrap(),
            passage: PassageKey(i64::from(number)),
            score: -f64::from(number),
        }
    }

    #[test]
    fn a_document_in_both_lists_comes_first_with_its_better_passage() {
        let dense = vec![hit(1, 10, 0.9), hit(2, 20, 0.8)];
        let lexical = vec![hit(2, 21, 7.0), hit(3, 30, 5.0)];
        let found = fuse(&[dense, lexical]);
        let passages: Vec<_> = found.iter().map(|c| c.passage).collect();
        assert_eq!(passages, [PassageKey(21), PassageKey(10), PassageKey(30)]);
        assert!((found[0].score - (1.0 / 62.0 + 1.0 / 61.0)).abs() < 1e-12);
    }

    #[test]
    fn equal_scores_share_a_rank_and_at_most_the_depth_is_returned() {
        let list = vec![hit(1, 1, 0.5), hit(2, 2, 0.5), hit(3, 3, 0.4)];
        let added: Vec<f64> = shares(&list).map(|(_, share)| share).collect();
        assert_eq!(added, [1.0 / 61.0, 1.0 / 61.0, 1.0 / 63.0]);

        let many = (0..60).map(numbered);
        assert_eq!(
            best_of(&[many.collect(), Vec::new()], &Order::default()).len(),
            DEPTH
        );
    }
    #[test]
    fn many_related_documents_do_not_push_out_the_best_of_the_text() {
        let near: Vec<Hit> = (0..50).map(numbered).collect();
        let lists = [Vec::new(), vec![numbered(60)], near.clone(), near];
        let order = Order::default();
        let holds = |found: &[Candidate], n| found.iter().any(|c| c.doc == numbered(n).doc);
        assert!(!holds(&best_of(&lists, &order), 60));

        let found = best_with_firsts(&lists, &order);
        assert_eq!(found.len(), DEPTH);
        assert!(holds(&found, 60) && holds(&found, 48) && !holds(&found, 49));
    }
    #[test]
    fn the_best_of_the_text_does_not_push_out_what_the_question_asks_for() {
        let text: Vec<Hit> = (100..110).map(numbered).collect();
        let near: Vec<Hit> = (0..50).map(numbered).collect();
        let asked = (0..45).map(|n| (numbered(n).doc, (1, 0)));
        let order = Order(asked.collect());
        let found = best_with_firsts(&[text, near], &order);
        assert_eq!(found.len(), DEPTH);
        let holds = |n| found.iter().any(|c| c.doc == numbered(n).doc);
        assert!((0..45).all(holds) && (100..105).all(holds));
    }

    #[test]
    fn documents_worth_the_same_are_not_cut_by_their_identifier() {
        let mut list: Vec<Hit> = (0..20).map(numbered).collect();
        for hit in &mut list[8..] {
            hit.score = -8.0;
        }
        assert_eq!(firsts(&list).count(), 8);
        assert_eq!(firsts(&list[..9]).count(), 9);
    }
}
