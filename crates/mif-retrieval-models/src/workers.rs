//! Running a model on many texts at once.

use std::num::NonZeroUsize;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, PoisonError};

use crate::ModelError;

/// The variable that sets how many threads candle uses for one text.
///
/// candle runs the parts of every computation in one pool, which it makes once
/// with this many threads. [`Embedder`](crate::Embedder)s and
/// [`Reranker`](crate::Reranker)s run a text on each processor instead, so
/// they are about twice as fast when this is `1`: the texts then do not wait
/// for each other. A program has to set it before it starts, as the
/// `mif-retrieval` binary does.
pub const THREADS_VARIABLE: &str = "RAYON_NUM_THREADS";

/// The result of `run` for each of `items`, in their order. Each processor
/// takes one item at a time, so nothing is padded to the length of another.
pub fn each<I: Sync, T: Send>(
    items: &[I],
    run: impl Fn(&I) -> Result<T, ModelError> + Sync,
) -> Result<Vec<T>, ModelError> {
    if let [item] = items {
        return Ok(vec![run(item)?]);
    }
    let next = AtomicUsize::new(0);
    let results = Mutex::new(Vec::with_capacity(items.len()));
    let work = || {
        while let Some((i, item)) = take(&next, items) {
            let result = run(item);
            results
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push((i, result));
        }
    };
    let processors = std::thread::available_parallelism().map_or(1, NonZeroUsize::get);
    std::thread::scope(|scope| {
        for _ in 0..processors.min(items.len()) {
            scope.spawn(work);
        }
    });
    let mut results = results.into_inner().unwrap_or_else(PoisonError::into_inner);
    results.sort_by_key(|(i, _)| *i);
    results.into_iter().map(|(_, result)| result).collect()
}

/// The next of `items` that no worker has taken, with its position.
fn take<'a, I>(next: &AtomicUsize, items: &'a [I]) -> Option<(usize, &'a I)> {
    let i = next.fetch_add(1, Ordering::Relaxed);
    Some((i, items.get(i)?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn results_are_in_the_order_of_the_items() {
        let items: Vec<u64> = (0..200).collect();
        let slow_first = |n: &u64| {
            std::thread::sleep(std::time::Duration::from_micros(200 - n));
            Ok(n * 2)
        };
        let doubled: Vec<u64> = items.iter().map(|n| n * 2).collect();
        assert_eq!(each(&items, slow_first).unwrap(), doubled);
        assert!(each(&[], slow_first).unwrap().is_empty());
        assert_eq!(each(&[4], slow_first).unwrap(), [8]);
    }

    #[test]
    fn one_failure_fails_the_whole() {
        let result = each(&[1, 2, 3], |n| match n {
            2 => Err(ModelError::Config(String::new())),
            _ => Ok(*n),
        });
        assert!(matches!(result, Err(ModelError::Config(_))));
    }
}
