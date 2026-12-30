//! The graph that questions walk, kept from one to the next (design, "The graph
//! that is kept").

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use mif_retrieval_core::{DocId, Instant, Principal};
use mif_retrieval_graph::{RankGraph, RankOptions, TypeWeights, versions};
use mif_retrieval_store::{Index, RankSource, StoreError};

/// For how many principals at most the graphs are kept.
const PRINCIPALS: usize = 4;
/// How many graphs at most are kept for each: as a question about an earlier
/// day has another one than those about today.
const GRAPHS: usize = 4;

/// The graphs of an index, for the questions to come.
///
/// They are kept as long as the index names the same log of changes and the same
/// build. Each set of changes that is written to an index counts as a build, and
/// a new index file has a log of its own. In an index of before there was
/// a log, nothing says what changed, so nothing is kept.
#[derive(Debug, Default)]
pub struct Graphs(Mutex<Vec<Kept>>);

/// What is kept for one principal.
#[derive(Debug)]
struct Kept {
    who: Principal,
    build: Build,
    source: Arc<Source>,
}

/// The identifier of the log of changes, the number of the build, when the
/// documents were indexed, and the mark of the last changes. A copy of the file
/// that was put back has the log of the other and may come to the same number;
/// the mark tells them apart. An index that an older version wrote may have
/// none, and an older version leaves the mark as it is but raises the number.
type Build = (String, i64, Option<Instant>, Option<String>);

fn build(index: &Index) -> Result<Option<Build>, StoreError> {
    let Some(log) = index.change_log()? else {
        return Ok(None);
    };
    let built_at = index.index_meta()?.built_at;
    Ok(Some((log.id, log.build, built_at, index.written()?)))
}

impl Graphs {
    /// What a ranking over `index` walks for `who`, as the index is now.
    pub(crate) fn source(&self, index: &Index, who: &Principal) -> Result<Arc<Source>, StoreError> {
        let Some(now) = build(index)? else {
            return Ok(Arc::new(Source::read(index, who)?));
        };
        let is_it = |kept: &Kept| kept.build == now && kept.who == *who;
        if let Some(kept) = take(&self.0, is_it, |kept| Arc::clone(&kept.source)) {
            return Ok(kept);
        }
        let source = Arc::new(Source::read(index, who)?);
        // It is of one build only when none was written while it was read.
        if build(index)?.as_ref() == Some(&now) {
            let kept = Kept {
                who: who.clone(),
                build: now,
                source: Arc::clone(&source),
            };
            put(&self.0, PRINCIPALS, kept, |old, new| {
                old.build != new.build || old.who == new.who
            });
        }
        Ok(source)
    }
}

/// What a principal may see of the graph, with the graphs made of it.
#[derive(Debug)]
pub struct Source {
    /// The rows.
    pub(crate) rows: RankSource,
    /// The weight of each relationship type for which the bundle declares one.
    weights: BTreeMap<String, f64>,
    /// Every instant at which a document or a relationship begins or ceases to
    /// hold, in order. Between two of them the graph stays the same.
    bounds: Vec<Instant>,
    graphs: Mutex<Vec<(Key, Arc<RankGraph>)>>,
}

/// All that makes two graphs of the same rows differ.
#[derive(Debug, PartialEq, Eq)]
struct Key {
    /// How many of the bounds are past; none for documents of any time.
    past: Option<usize>,
    /// The documents that are in the graph although they do not hold.
    lapsed: BTreeSet<DocId>,
    /// Whether the types count differently.
    typed: bool,
    trust: bool,
}

impl Source {
    pub(crate) fn read(index: &Index, who: &Principal) -> Result<Self, StoreError> {
        let rows = index.rank_source(who)?;
        let docs = rows.docs.iter().map(|doc| {
            let window = doc.window();
            [window.from, window.until]
        });
        let edges = rows
            .edges
            .iter()
            .map(|edge| [edge.valid_from, edge.valid_until]);
        let mut bounds: Vec<Instant> = docs.chain(edges).flatten().flatten().collect();
        bounds.sort_unstable();
        bounds.dedup();
        Ok(Self {
            rows,
            weights: index.index_meta()?.type_weights,
            bounds,
            graphs: Mutex::default(),
        })
    }

    /// The graph at `at`, with the documents `named` whether they hold or not.
    /// The types count differently if `typed`, and the documents by their trust
    /// if `trust`.
    pub(crate) fn graph(
        &self,
        at: Option<Instant>,
        typed: bool,
        trust: bool,
        named: &BTreeSet<DocId>,
    ) -> Arc<RankGraph> {
        let key = Key {
            // A bound that is `at` is past: what begins then holds, and what
            // ends then does not.
            past: at.map(|at| self.bounds.partition_point(|bound| *bound <= at)),
            lapsed: self.lapsed(at, named),
            typed,
            trust,
        };
        if let Some(kept) = take(
            &self.graphs,
            |(held, _)| *held == key,
            |(_, g)| Arc::clone(g),
        ) {
            return kept;
        }
        let weights = if typed {
            TypeWeights::new(self.weights.clone())
        } else {
            TypeWeights::uniform()
        };
        let options = RankOptions {
            at,
            weights: &weights,
            trust,
            named,
        };
        let graph = Arc::new(RankGraph::new(&self.rows, &options));
        put(
            &self.graphs,
            GRAPHS,
            (key, Arc::clone(&graph)),
            |old, new| old.0 == new.0,
        );
        graph
    }

    /// Those of `named`, and of the versions that they supersede, that do not
    /// hold at `at`.
    fn lapsed(&self, at: Option<Instant>, named: &BTreeSet<DocId>) -> BTreeSet<DocId> {
        let Some(at) = at else {
            return BTreeSet::new();
        };
        let mut all = versions(&self.rows, named);
        let docs = self.rows.docs.iter();
        let holding: BTreeSet<&DocId> = docs
            .filter(|doc| doc.window().contains(at))
            .map(|doc| &doc.id)
            .collect();
        all.retain(|doc| !holding.contains(doc));
        all
    }
}

/// What `mutex` holds. It is whole after a panic too, since what is made goes in
/// only when it is ready.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// What `read` gives of the one of `kept` that `is_it`, which is then the last
/// that was asked for.
fn take<T, R>(kept: &Mutex<Vec<T>>, is_it: impl Fn(&T) -> bool, read: fn(&T) -> R) -> Option<R> {
    let mut all = lock(kept);
    let at = all.iter().position(is_it)?;
    all[at..].rotate_left(1);
    all.last().map(read)
}

/// Puts `new` last in `kept`, in place of those that it `replaces`, and takes
/// away the one that was not asked for the longest when there are more than
/// `most`. Nothing is made while others wait: two who ask for the same at once
/// both make it.
fn put<T>(kept: &Mutex<Vec<T>>, most: usize, new: T, replaces: fn(&T, &T) -> bool) {
    let mut all = lock(kept);
    all.retain(|old| !replaces(old, &new));
    all.push(new);
    if all.len() > most {
        all.remove(0);
    }
}
