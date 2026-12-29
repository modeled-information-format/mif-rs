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
        if too_late(
            job.deadline.saturating_duration_since(started),
            last,
            timeout,
        ) {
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

/// Whether a question with the time `left` would probably be answered too late,
/// when the `last` one took so long. One that has not waited is always tried,
/// however long the last took.
fn too_late(left: Duration, last: Duration, timeout: Duration) -> bool {
    left <= last.min(timeout / 2)
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::{Arc, Mutex};

    use mif_retrieval_models::{ModelError, ModelId};

    use super::*;

    /// Scores by length. The question `held` is answered only when the test says so.
    struct Held {
        id: ModelId,
        calls: Arc<AtomicUsize>,
        release: Mutex<Receiver<()>>,
    }

    impl Reranker for Held {
        fn id(&self) -> &ModelId {
            &self.id
        }
        fn score(&self, query: &str, passages: &[&str]) -> Result<Vec<f32>, ModelError> {
            self.calls.fetch_add(1, Ordering::SeqCst);
            match query {
                "broken" => return Err(ModelError::Config("no number".to_string())),
                "held" => self.release.lock().unwrap().recv().unwrap(),
                _ => {},
            }
            let length = |text: &&str| text.bytes().map(|_| 0.1).sum();
            Ok(passages.iter().map(length).collect())
        }
    }

    /// The reranker, how often it was asked, and what ends the question `held`.
    fn held() -> (Held, Arc<AtomicUsize>, Sender<()>) {
        let calls = Arc::new(AtomicUsize::new(0));
        let (end, release) = mpsc::channel();
        let id = ModelId {
            repository: "a/b".to_string(),
            revision: "0".repeat(40),
        };
        let reranker = Held {
            id,
            calls: Arc::clone(&calls),
            release: Mutex::new(release),
        };
        (reranker, calls, end)
    }

    #[test]
    fn a_search_waits_so_long_and_no_longer() {
        let (reranker, calls, end) = held();
        let reranking = Reranking::within(Duration::from_secs(2), Box::new(reranker), 2);
        let ask = |question: &str| reranking.score(question, vec!["aa".into(), "a".into()]);
        assert_eq!(ask("first").unwrap().len(), 2);
        assert!(ask("broken").unwrap_err().contains("no number"));
        assert!(ask("held").unwrap_err().contains("took over"));
        // It is still busy with the last one, and this one is never read.
        assert!(ask("never read").unwrap_err().contains("took over"));
        end.send(()).unwrap();
        // However long that took, a new one is tried.
        assert_eq!(ask("new").unwrap().len(), 2);
        assert_eq!(calls.load(Ordering::SeqCst), 4);
    }

    #[test]
    fn a_question_whose_time_is_up_leaves_the_time_to_the_next() {
        let (reranker, calls, _end) = held();
        let (jobs, queue) = mpsc::channel();
        let now = Instant::now();
        let ask = |deadline| {
            let (answer, scores) = mpsc::sync_channel(1);
            let job = Job {
                question: "any".to_string(),
                passages: vec!["a".to_string()],
                deadline,
                answer,
            };
            jobs.send(job).unwrap();
            scores
        };
        let (late, next) = (ask(now), ask(now + Duration::from_secs(3600)));
        drop(jobs);
        work(&reranker, &queue, TIMEOUT);
        assert!(late.recv().unwrap().unwrap_err().contains("busy"));
        assert_eq!(next.recv().unwrap().unwrap().len(), 1);
        assert_eq!(calls.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn how_long_the_last_one_took_says_what_is_too_late() {
        let late = |left, last| {
            let of = Duration::from_millis;
            too_late(of(left), of(last), of(2400))
        };
        assert!(late(1000, 1500));
        assert!(!late(1800, 1500));
        assert!(late(100, 100) && !late(101, 100));
        // One that has not waited is tried, also after a very slow one.
        assert!(!late(2400, 60_000));
    }
}
