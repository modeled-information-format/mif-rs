//! Reranking, which must never cost a caller the answer.

use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender, SyncSender};
use std::time::{Duration, Instant};

use mif_retrieval_models::Reranker;

/// How long a search waits for the reranker.
const TIMEOUT: Duration = Duration::from_secs(5);

/// Whether a search put its best documents in the order of a reranker.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reranked {
    /// It did.
    Yes,
    /// No reranker is configured.
    Off,
    /// The reranker failed or took too long, for this reason; the documents
    /// are in the order they had without it.
    Failed(String),
}

/// What the worker is asked.
struct Job {
    question: String,
    passages: Vec<String>,
    /// When nobody waits for the answer any longer.
    deadline: Instant,
    answer: SyncSender<Result<Vec<f32>, String>>,
}

/// A reranker that answers in time or not at all.
///
/// It runs on one thread of its own, since a model cannot be stopped halfway: a question that comes
/// while the last one is still being read waits for it, instead of slowing
/// both down, and is skipped once its time is up.
#[derive(Debug)]
pub struct Reranking {
    jobs: Sender<Job>,
    candidates: usize,
    timeout: Duration,
}

impl Reranking {
    /// Reranks the first `candidates` documents of a search with `reranker`.
    #[must_use]
    pub fn new(reranker: Box<dyn Reranker>, candidates: usize) -> Self {
        Self::within(TIMEOUT, reranker, candidates)
    }

    fn within(timeout: Duration, reranker: Box<dyn Reranker>, candidates: usize) -> Self {
        let (jobs, queue) = mpsc::channel();
        std::thread::spawn(move || work(reranker.as_ref(), &queue, timeout));
        Self {
            jobs,
            candidates,
            timeout,
        }
    }

    /// How many documents are reranked.
    pub(crate) const fn candidates(&self) -> usize {
        self.candidates
    }

    /// The score of each passage from 0 to 1, or why there are none.
    pub(crate) fn score(&self, question: &str, passages: Vec<String>) -> Result<Vec<f32>, String> {
        let stopped = || "the reranker has stopped".to_string();
        let expected = passages.len();
        let (answer, scores) = mpsc::sync_channel(1);
        let job = Job {
            question: question.to_string(),
            passages,
            deadline: Instant::now() + self.timeout,
            answer,
        };
        self.jobs.send(job).map_err(|_| stopped())?;
        let scores = match scores.recv_timeout(self.timeout) {
            Ok(scores) => scores?,
            Err(RecvTimeoutError::Timeout) => {
                return Err(format!("the reranker took over {:?}", self.timeout));
            },
            Err(RecvTimeoutError::Disconnected) => return Err(stopped()),
        };
        if scores.len() != expected || scores.iter().any(|score| !score.is_finite()) {
            return Err("the reranker did not score every passage".to_string());
        }
        Ok(scores)
    }
}

/// Answers the jobs of `queue` until the [`Reranking`] is gone. One that has
/// waited so long that the model would probably answer too late is refused at
/// once, so that the time is there for the next one.
fn work(reranker: &dyn Reranker, queue: &Receiver<Job>, timeout: Duration) {
    let mut last = Duration::ZERO;
    for job in queue {
        let started = Instant::now();
        // One that has not waited is always tried, however long the last took.
        if job.deadline.saturating_duration_since(started) <= last.min(timeout / 2) {
            let _ = job.answer.send(Err("the reranker is busy".to_string()));
            continue;
        }
        let passages: Vec<&str> = job.passages.iter().map(String::as_str).collect();
        let scores = reranker.score(&job.question, &passages);
        last = started.elapsed();
        // Nobody may be waiting for the answer any longer.
        let _ = job.answer.send(scores.map_err(|e| e.to_string()));
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use mif_retrieval_models::{ModelError, ModelId};

    use super::*;

    /// Scores by length, after as many milliseconds as the question says.
    struct Slow(ModelId, Arc<AtomicUsize>);

    impl Reranker for Slow {
        fn id(&self) -> &ModelId {
            &self.0
        }
        fn score(&self, query: &str, passages: &[&str]) -> Result<Vec<f32>, ModelError> {
            self.1.fetch_add(1, Ordering::SeqCst);
            let wait = query
                .parse()
                .map_err(|_| ModelError::Config("no number".to_string()))?;
            std::thread::sleep(Duration::from_millis(wait));
            let length = |text: &&str| text.bytes().map(|_| 0.1).sum();
            Ok(passages.iter().map(length).collect())
        }
    }

    #[test]
    fn a_search_waits_so_long_and_no_longer() {
        let calls = Arc::new(AtomicUsize::new(0));
        let id = ModelId {
            repository: "a/b".to_string(),
            revision: "0".repeat(40),
        };
        let slow = Box::new(Slow(id.clone(), Arc::clone(&calls)));
        let reranking = Reranking::within(Duration::from_millis(800), slow, 2);
        let ask = |question: &str| reranking.score(question, vec!["aa".into(), "a".into()]);
        assert_eq!(ask("0").unwrap().len(), 2);
        assert!(ask("x").unwrap_err().contains("no number"));
        assert!(ask("1800").unwrap_err().contains("took over"));
        // It is still busy with the last one, and this one is never read.
        assert!(ask("1").unwrap_err().contains("took over"));
        std::thread::sleep(Duration::from_millis(1000));
        // However long that took, a new one is tried.
        assert_eq!(ask("2").unwrap().len(), 2);
        assert_eq!(calls.load(Ordering::SeqCst), 4);

        // The second would be read too late, and the third has the time.
        // The times leave 200 ms and more for a machine that is slow to wake
        // a thread: with 50 ms, the runners of the macOS checks let the second
        // in, which then cost the third its time.
        let slow = Box::new(Slow(id, Arc::clone(&calls)));
        let reranking = Reranking::within(Duration::from_millis(2400), slow, 2);
        let late = |after: u64| {
            std::thread::sleep(Duration::from_millis(after));
            reranking.score("1500", vec!["aa".into(), "a".into()])
        };
        let [one, two, three] = std::thread::scope(|scope| {
            [0, 100, 900]
                .map(|after| scope.spawn(move || late(after)))
                .map(|thread| thread.join().unwrap())
        });
        assert!(one.is_ok() && three.is_ok(), "{one:?} {three:?}");
        assert!(two.unwrap_err().contains("busy"));
    }
}
