//! Gold items and the files that hold them.

use std::path::Path;

use mif_retrieval_core::{DocId, Instant, Principal};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::EvalError;

/// The template a question was filled from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Template {
    /// One edge, or one entity's definition.
    SingleFact,
    /// Two or three edges through intermediate documents.
    Bridge,
    /// Two documents sharing an edge type to a common target.
    Comparison,
    /// Every document with a given edge to one target.
    Aggregation,
    /// A path read at an `as_of`.
    Temporal,
    /// A path that does not exist.
    Negative,
}

impl Template {
    /// Every template, in the order the split assigns them.
    ///
    /// Bridges come first because their edge-type sequences are the most
    /// varied; see [`crate::assign_splits`].
    pub const ALL: [Self; 6] = [
        Self::Bridge,
        Self::Comparison,
        Self::Aggregation,
        Self::Temporal,
        Self::Negative,
        Self::SingleFact,
    ];

    /// The template's stored token.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::SingleFact => "single-fact",
            Self::Bridge => "bridge",
            Self::Comparison => "comparison",
            Self::Aggregation => "aggregation",
            Self::Temporal => "temporal",
            Self::Negative => "negative",
        }
    }

    /// The question type the template's items are reported under.
    pub const fn question_type(self) -> QuestionType {
        match self {
            Self::SingleFact => QuestionType::SingleHop,
            Self::Bridge | Self::Comparison => QuestionType::MultiHop,
            Self::Aggregation => QuestionType::Aggregate,
            Self::Temporal => QuestionType::Temporal,
            Self::Negative => QuestionType::Abstain,
        }
    }
}

/// A question type; gates and adoption are decided per type.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum QuestionType {
    /// Answered by one edge or one document.
    SingleHop,
    /// Needs several documents.
    MultiHop,
    /// Asks for a set.
    Aggregate,
    /// Asks about an instant.
    Temporal,
    /// Has no answer in the corpus.
    Abstain,
}

impl QuestionType {
    /// The metric that decides adoption for this type.
    pub const fn primary_metric(self) -> &'static str {
        match self {
            Self::SingleHop => "recall@10",
            Self::MultiHop | Self::Temporal => "all-evidence-recall@10",
            Self::Aggregate => "recall@50",
            Self::Abstain => "abstention-accuracy",
        }
    }
}

/// Which part of the gold set an item belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Split {
    /// May be used to tune.
    Tuning,
    /// Never used to tune (Requirement 13.6).
    HeldOut,
}

/// One edge of a gold path, as authored.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct PathEdge {
    /// The source document.
    pub src: DocId,
    /// The edge type.
    #[serde(rename = "type")]
    pub edge_type: String,
    /// The target document.
    pub dst: DocId,
}

/// A name in a question and the document it means.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EntityLink {
    /// The text in the question.
    pub mention: String,
    /// The document whose entity it names.
    pub target: DocId,
}

/// The owner's verdict on an item.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Review {
    /// Good as generated.
    Accept,
    /// Not a usable question.
    Reject,
    /// Usable once corrected.
    Fix,
}

/// One question with its gold answer and evidence.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GoldItem {
    /// Stable identifier, from the corpus, template, and question.
    pub id: String,
    /// The template.
    pub template: Template,
    /// The question type.
    pub question_type: QuestionType,
    /// The question.
    pub question: String,
    /// The expected answer; empty when the item abstains.
    pub answer: String,
    /// The gold documents of each hop; empty when the item abstains.
    pub hops: Vec<Vec<DocId>>,
    /// The gold path's edges.
    pub path: Vec<PathEdge>,
    /// The edge types the question asks about, which decide the split.
    pub split_key: String,
    /// The documents the question names.
    pub entities: Vec<EntityLink>,
    /// Whether the right response is to abstain.
    pub abstain: bool,
    /// The instant asked about, when the question names one.
    pub as_of: Option<Instant>,
    /// Who asks: the narrowest principal that can read the evidence.
    pub principal: Principal,
    /// The split.
    pub split: Split,
    /// The owner's verdict, once reviewed.
    pub review: Option<Review>,
}

/// The first `len` hexadecimal digits of the SHA-256 of `text`.
pub(crate) fn digest(text: &str, len: usize) -> String {
    use std::fmt::Write;
    let mut hex = String::new();
    for byte in Sha256::digest(text.as_bytes()) {
        let _ = write!(hex, "{byte:02x}");
    }
    hex.truncate(len);
    hex
}

/// Puts items in the order a gold file holds them.
pub(crate) fn sort_items(items: &mut [GoldItem]) {
    items.sort_by(|a, b| (a.template, &a.split_key, &a.id).cmp(&(b.template, &b.split_key, &b.id)));
}

/// The items as JSON Lines, one item per line.
pub fn to_jsonl(items: &[GoldItem]) -> Result<String, EvalError> {
    let mut out = String::new();
    for item in items {
        let line = serde_json::to_string(item).map_err(|e| EvalError::Config(e.to_string()))?;
        out.push_str(&line);
        out.push('\n');
    }
    Ok(out)
}

/// Reads a gold file written by [`to_jsonl`].
pub fn read_gold(path: &Path) -> Result<Vec<GoldItem>, EvalError> {
    let text = std::fs::read_to_string(path).map_err(|source| EvalError::Io {
        path: path.display().to_string(),
        source,
    })?;
    text.lines()
        .enumerate()
        .map(|(n, line)| {
            serde_json::from_str(line)
                .map_err(|e| EvalError::Config(format!("{}:{}: {e}", path.display(), n + 1)))
        })
        .collect()
}
