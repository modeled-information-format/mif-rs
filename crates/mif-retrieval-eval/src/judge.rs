//! Extension points for model-graded metrics (decision D16). Nothing
//! implements them: every metric of the concept is deterministic.

use crate::EvalError;
use crate::arms::Ranking;
use crate::gold::GoldItem;

/// Writes an answer from retrieved context.
pub trait Reader {
    /// The answer to `item` from what `ranking` found.
    fn read(&self, item: &GoldItem, ranking: &Ranking) -> Result<String, EvalError>;
}

/// Grades an answer.
pub trait Judge {
    /// How well `answer` is supported by what `ranking` found, from 0 to 1.
    fn grade(&self, item: &GoldItem, ranking: &Ranking, answer: &str) -> Result<f64, EvalError>;
}
