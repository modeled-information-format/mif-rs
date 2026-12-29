//! What is written to the log (design, "Logging").
//!
//! An event has no field for free text: every string is the name of a value,
//! the type of a problem, a version, a place in the source, or an identifier
//! that this program made. So no question, document, or credential can be in
//! the log, whatever the level.

use std::collections::BTreeMap;
use std::fmt;
use std::time::Duration;

use mif_problem::ProblemDetails;
use serde::{Serialize, Serializer};
use ulid::Ulid;

use crate::Instant;

/// How serious an event is, the least serious last.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Level {
    /// The program failed.
    Error,
    /// A part of a request failed or was left out.
    Warn,
    /// Something was done.
    Info,
}

/// An identifier made for a request or a run: a ULID, which sorts by time.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct EventId(Ulid);

impl EventId {
    /// A new one.
    #[must_use]
    #[expect(
        clippy::new_without_default,
        reason = "no two are the same, so none is the default"
    )]
    pub fn new() -> Self {
        Self(Ulid::generate())
    }
}

impl fmt::Display for EventId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

impl Serialize for EventId {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

/// The type of a problem, without its detail, which may quote an argument or a
/// document.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ProblemType(String);

impl From<&ProblemDetails> for ProblemType {
    fn from(problem: &ProblemDetails) -> Self {
        Self(problem.problem_type.clone())
    }
}

/// How a request or a run ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// It did what was asked.
    Ok,
    /// There was no answer to give.
    Abstained,
    /// It failed.
    Failed(ProblemType),
}

impl Serialize for Outcome {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(match self {
            Self::Ok => "ok",
            Self::Abstained => "abstained",
            Self::Failed(ProblemType(problem)) => problem,
        })
    }
}

/// A part of the work on a question, in the order they run.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Stage {
    /// Reading the question: its date and filters.
    Understand,
    /// Turning the question into a vector.
    Embed,
    /// Searching by words.
    Lexical,
    /// Searching by meaning.
    Dense,
    /// Following relationships.
    Graph,
    /// Putting the rankings together.
    Fuse,
    /// Reranking.
    Rerank,
    /// Putting the answer together.
    Assemble,
}

impl fmt::Display for Stage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Understand => "understand",
            Self::Embed => "embed",
            Self::Lexical => "lexical",
            Self::Dense => "dense",
            Self::Graph => "graph",
            Self::Fuse => "fuse",
            Self::Rerank => "rerank",
            Self::Assemble => "assemble",
        })
    }
}

/// How long each stage that ran took, in milliseconds.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct StageTimes(pub BTreeMap<Stage, f64>);

impl StageTimes {
    /// Runs `work` and adds its time to that of `stage`.
    pub fn time<T>(&mut self, stage: Stage, work: impl FnOnce() -> T) -> T {
        let started = std::time::Instant::now();
        let result = work();
        *self.0.entry(stage).or_default() += milliseconds(started.elapsed());
        result
    }
}

/// `time` in milliseconds, to the microsecond.
#[must_use]
pub fn milliseconds(time: Duration) -> f64 {
    (time.as_secs_f64() * 1e6).round() / 1e3
}

/// What became of a stage that did not do its work.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum StageResult {
    /// The request was answered without it.
    Fallback,
    /// The request failed.
    Failed,
}

/// Whether the server came or went.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Lifecycle {
    /// It can be asked.
    Started,
    /// It cannot any longer.
    Stopped,
}

/// An event.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "event", rename_all = "lowercase")]
#[non_exhaustive]
pub enum Event {
    /// A request was finished.
    Request {
        /// The request.
        request_id: EventId,
        /// The tool that was called.
        tool: &'static str,
        /// How it ended.
        outcome: Outcome,
        /// How long it took.
        duration_ms: f64,
        /// How long each stage took.
        stages: StageTimes,
        /// How many results it has.
        results: usize,
        /// When the index that answered was built.
        index_version: Option<Instant>,
    },
    /// A stage of a request did not do its work.
    Stage {
        /// The request.
        request_id: EventId,
        /// The stage.
        stage: Stage,
        /// What became of it.
        result: StageResult,
        /// Why.
        problem_type: ProblemType,
    },
    /// A run of the indexer ended.
    Index {
        /// The run.
        run_id: EventId,
        /// How it ended.
        outcome: Outcome,
        /// Documents that were not in the index before.
        added: usize,
        /// Documents of which something was written.
        changed: usize,
        /// Documents that are no longer in it.
        removed: usize,
        /// Documents that were not indexed as they are; the report names them.
        skipped: usize,
        /// How long it took.
        duration_ms: f64,
        /// When the index was built; none when the run failed.
        index_version: Option<Instant>,
    },
    /// The server started or stopped.
    Lifecycle {
        /// Which of both.
        state: Lifecycle,
        /// The version of this program.
        version: &'static str,
        /// When its index was built.
        index_version: Option<Instant>,
    },
    /// The program has a defect and stopped what it was doing. The message,
    /// which may quote anything, is not in the log.
    Panic {
        /// The source file.
        file: String,
        /// The line in it.
        line: u32,
    },
}

impl Event {
    /// How serious it is.
    #[must_use]
    pub const fn level(&self) -> Level {
        match self {
            Self::Panic { .. } => Level::Error,
            Self::Stage { .. }
            | Self::Index {
                outcome: Outcome::Failed(_),
                ..
            } => Level::Warn,
            Self::Request { .. } | Self::Index { .. } | Self::Lifecycle { .. } => Level::Info,
        }
    }

    /// One line of the log: JSON, without a line break.
    ///
    /// ```
    /// use mif_retrieval_core::{Event, Instant};
    ///
    /// let event = Event::Panic { file: "src/lib.rs".to_string(), line: 7 };
    /// assert_eq!(
    ///     event.line(Instant::parse("2026-12-16").unwrap()).unwrap(),
    ///     r#"{"at":"2026-12-16T00:00:00Z","level":"error","event":"panic","file":"src/lib.rs","line":7}"#
    /// );
    /// ```
    ///
    /// # Errors
    ///
    /// Fails when a number cannot be written as JSON.
    pub fn line(&self, at: Instant) -> serde_json::Result<String> {
        #[derive(Serialize)]
        struct Line<'a> {
            at: Instant,
            level: Level,
            #[serde(flatten)]
            event: &'a Event,
        }
        serde_json::to_string(&Line {
            at,
            level: self.level(),
            event: self,
        })
    }
}

#[cfg(test)]
mod tests {
    use mif_problem::ProblemMeta;

    use super::*;

    #[test]
    fn a_problem_is_logged_without_its_detail() {
        let problem = ProblemMeta {
            slug: "some-problem",
            version: "v1",
            title: "Some problem",
            status: 400,
            exit_code: 2,
        }
        .into_details("a", "the question 'canary'".to_string());
        let request_id = EventId::new();
        let failed = Event::Request {
            request_id,
            tool: "search",
            outcome: Outcome::Failed((&problem).into()),
            duration_ms: 1.5,
            stages: StageTimes([(Stage::Dense, 0.5), (Stage::Embed, 1.0)].into()),
            results: 0,
            index_version: None,
        };
        let fallback = Event::Stage {
            request_id,
            stage: Stage::Rerank,
            result: StageResult::Fallback,
            problem_type: (&problem).into(),
        };
        let at = Instant::parse("2026-12-16").unwrap();
        for (event, level) in [(failed, "info"), (fallback, "warn")] {
            let line = event.line(at).unwrap();
            assert!(!line.contains("canary") && !line.contains('\n'), "{line}");
            assert!(line.contains("/some-problem/v1\""), "{line}");
            assert!(line.contains(&format!("\"level\":\"{level}\"")), "{line}");
            assert!(line.contains(&request_id.to_string()), "{line}");
        }
    }

    #[test]
    fn the_times_of_a_stage_add_up_in_the_order_of_the_stages() {
        let mut times = StageTimes::default();
        times.time(Stage::Fuse, || ());
        let pause = || std::thread::sleep(Duration::from_millis(2));
        times.time(Stage::Embed, pause);
        times.time(Stage::Embed, pause);
        assert!(times.0[&Stage::Embed] >= 4.0, "{times:?}");
        let order: Vec<Stage> = times.0.into_keys().collect();
        assert_eq!(order, [Stage::Embed, Stage::Fuse]);
    }
}
