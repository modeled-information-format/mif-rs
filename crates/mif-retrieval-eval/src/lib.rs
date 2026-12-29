//! The evaluation harness of `mif-retrieval`.
//!
//! [`Corpus`] reads a bundle of MIF documents, from a folder or from a Git commit, and
//! resolves the edges its documents author. [`generate`] walks those edges and
//! fills six question templates, giving the gold set ([`GoldItem`]) every
//! later stage is measured on. [`run_arm`] asks an [`Arm`], which is one way to
//! search, those questions, and [`summarize`] scores and compares the arms. A
//! [`GateSet`] and a [`Baseline`] say whether the scores are good enough.
//!
//! This is the harness behind `mif-retrieval eval`, and is made for that command
//! alone: its interface can change in any release before 1.0.

mod acceptance;
mod adopt;
mod arms;
mod bm25;
mod calibrate;
mod config;
mod corpus;
mod error;
mod gates;
mod generate;
mod gold;
mod graph;
mod judge;
mod metrics;
mod pipeline;
mod probe;
mod recorded;
mod report;
mod review;
mod split;
mod stats;
mod templates;
mod vectors;

pub use acceptance::{Acceptance, Gate, Served, UseCase, serve_and_ask};
pub use adopt::{Adoption, Scored, adoptions, adoptions_to_markdown};
pub use arms::{Arm, Asked, Bm25Arm, DEPTH, Found, GraphTrace, Ranking, StoreArm, StoreIndex};
pub use bm25::{Bm25, Hit, estimate_tokens};
pub use calibrate::{LinkSample, sweep};
pub use config::{AllowList, CorpusRules, EdgeRule, GoldLock, LockedCorpus, PluginLock};
pub use corpus::{Corpus, CorpusDoc, require_checkout};
pub use error::EvalError;
pub use gates::{GateSet, Measured};
pub use generate::{Generated, TemplateCount, generate};
pub use gold::{
    EntityLink, GoldItem, PathEdge, QuestionType, Review, Split, Template, read_gold, to_jsonl,
};
pub use judge::{Judge, Reader};
pub use metrics::{Scores, better, score};
pub use mif_store::SearchMode;
pub use pipeline::{ARMS, PipelineArm, PipelineIndex, Setup};
pub use probe::Probe;
pub use recorded::Recorded;
pub use report::{
    ArmScores, Baseline, BuildCost, Comparison, Group, Latency, Reranking, RunReport, RunSource,
    run_arm, summarize,
};
pub use review::{
    ACCEPTED_PERCENT, REJECTED_PERCENT, ReviewRecord, ReviewStatus, SAMPLE_SIZE, Tally,
    apply_reviews, mark_stale, read_reviews, reviews_to_jsonl,
};
pub use split::assign_splits;
pub use stats::{Interval, RESAMPLES, bootstrap, count, holm, mcnemar, mean, percentile};
pub use vectors::{Embedded, IndexedPassage, embed_corpus};

/// Writes `bytes` to `path`, creating its folder.
pub fn write_file(path: &std::path::Path, bytes: &[u8]) -> Result<(), EvalError> {
    let folder = path.parent().map_or(Ok(()), std::fs::create_dir_all);
    folder
        .and_then(|()| std::fs::write(path, bytes))
        .map_err(|source| EvalError::Io {
            path: path.display().to_string(),
            source,
        })
}
