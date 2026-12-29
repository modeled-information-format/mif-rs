//! Whether a model still computes what it computed for a file of vectors.
//!
//! The commit of a model says what its files are, and not what the program
//! makes of them: how it cuts a long text, or how it makes one vector of many.

use mif_retrieval_models::{Embedder, ModelError};
use serde::{Deserialize, Serialize};

use crate::EvalError;

/// How far apart two vectors of one text may be. Processors differ by about a
/// millionth; another way to compute them differs by far more.
const NEAR: f32 = 0.01;

/// What a model says about a few fixed texts, kept beside its vectors.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Probe {
    tokens: Vec<usize>,
    passages: Vec<Vec<f32>>,
    question: Vec<f32>,
}

/// A short text, one with letters outside ASCII, and one of about 1,100 tokens,
/// twice what the embedders read of a text (512, their own included). No part of the last is like another, so that
/// cutting it elsewhere changes its vector.
fn texts() -> [String; 3] {
    let beds = (1..=90_u32).map(|n| {
        let (year, seeds) = (1900 + n, n * n);
        format!("Bed {n} was dug in {year} and holds {seeds} seeds. ")
    });
    [
        "Copper rings keep slugs away from seedlings.".to_string(),
        "Één gärtner žije v 東京 🌱".to_string(),
        beds.collect::<Vec<_>>().concat(),
    ]
}

impl Probe {
    /// What `model` says now.
    pub fn of(model: &dyn Embedder) -> Result<Self, ModelError> {
        let texts = texts();
        let texts = texts.each_ref().map(String::as_str);
        Ok(Self {
            tokens: texts.iter().map(|text| model.count_tokens(text)).collect(),
            passages: model.embed_passages(&texts)?,
            question: model.embed_query(texts[0])?,
        })
    }

    /// Fails when `model` says something else now than it did for this.
    pub fn check(&self, model: &dyn Embedder) -> Result<(), EvalError> {
        let now = Self::of(model)?;
        let vectors = |probe: &Self| -> Vec<Vec<f32>> {
            let question = std::iter::once(&probe.question);
            probe.passages.iter().chain(question).cloned().collect()
        };
        let (before, after) = (vectors(self), vectors(&now));
        let same = self.tokens == now.tokens
            && before.len() == after.len()
            && before.iter().zip(&after).all(|(a, b)| near(a, b));
        if same {
            return Ok(());
        }
        Err(EvalError::Config(format!(
            "{} now computes other vectors or token counts than the kept ones; compute them \
             again (`just eval-cache` for the fixture's)",
            model.id()
        )))
    }
}

/// Whether `a` and `b` are of one length and close together. A value that is
/// no number is close to nothing.
fn near(a: &[f32], b: &[f32]) -> bool {
    let squares: f32 = a.iter().zip(b).map(|(x, y)| (x - y).powi(2)).sum();
    a.len() == b.len() && squares.sqrt() <= NEAR
}

#[cfg(test)]
mod tests {
    use mif_retrieval_models::Models;

    use super::*;

    /// Else a model that is made to read more or less would give the same
    /// vectors.
    #[test]
    #[ignore = "loads the models"]
    fn the_long_text_is_longer_than_any_embedder_reads() {
        let [_, _, long] = texts();
        let shorter = &long[..long.len() * 2 / 3];
        for name in ["all-MiniLM-L6-v2", "gte-modernbert-base"] {
            let models = Models::built_in().unwrap().with_embedder(name).unwrap();
            let model = models.load_embedder().unwrap();
            println!("{name}: {} tokens", model.count_tokens(&long));
            let start = std::time::Instant::now();
            Probe::of(model.as_ref()).unwrap();
            println!("{name}: a probe takes {:?}", start.elapsed());
            let vectors = model.embed_passages(&[&long, shorter]).unwrap();
            assert!(near(&vectors[0], &vectors[1]), "{name} reads all of it");
        }
    }
}
