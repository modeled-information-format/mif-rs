//! The small models: the default embedder and the fallback reranker.

use candle_nn::{Linear, Module, linear};
use candle_transformers::models::bert::{BertModel, Config};

use crate::checkpoint::{Checkpoint, Input, Tokens};
use crate::workers::each;
use crate::{Embedder, ModelError, ModelId, Reranker};

/// The embedder of `mif-embed`, which the phase 0 baselines were made with.
pub struct MiniLm {
    id: ModelId,
    embedder: mif_embed::Embedder,
}

impl MiniLm {
    /// Loads the model `id`, downloading it the first time.
    ///
    /// `mif-embed` loads whatever commit the cache calls `main`, and would
    /// download it with a Hugging Face login saved on the machine. So the
    /// files are put in the cache first, without one, and another commit than
    /// `id`'s is refused.
    pub fn load(id: &ModelId) -> Result<Self, ModelError> {
        let files = Checkpoint::open(id)?;
        files.cache_as_main(&["config.json", "tokenizer.json", "model.safetensors"])?;
        let embedder = mif_embed::Embedder::load()?;
        let (repository, revision) = (embedder.model_id(), embedder.model_revision());
        if repository != id.repository || revision != Some(id.revision.as_str()) {
            let found = format!("mif-embed loaded {repository}@{}", revision.unwrap_or("?"));
            return Err(files.unusable("refs/main", &found));
        }
        Ok(Self {
            id: id.clone(),
            embedder,
        })
    }
}

/// How many bytes of a text are counted at once. The model's tokenizer stops at
/// the longest text that the model reads, and a token has at least one byte.
const MOST_COUNTED: usize = 120;

/// `text` in parts of at most `most` bytes, between words unless one is longer.
/// The tokens of the parts are those of the text, since no token has a space.
fn parts(text: &str, most: usize) -> impl Iterator<Item = &str> {
    let mut rest = text;
    std::iter::from_fn(move || {
        if rest.is_empty() {
            return None;
        }
        let within = rest.floor_char_boundary(most);
        let end = if within == rest.len() {
            within
        } else {
            let space = rest.get(..within)?.rfind(char::is_whitespace);
            space.filter(|space| *space > 0).unwrap_or(within)
        };
        let end = if end == 0 { rest.len() } else { end };
        let (part, left) = rest.split_at_checked(end)?;
        rest = left;
        Some(part)
    })
}

impl Embedder for MiniLm {
    fn id(&self) -> &ModelId {
        &self.id
    }

    fn dims(&self) -> usize {
        384
    }

    fn count_tokens(&self, text: &str) -> usize {
        let parts = parts(text, MOST_COUNTED);
        let counts = parts.map(|part| self.embedder.token_count(part).unwrap_or(part.len()));
        counts.sum()
    }

    fn embed_passages(&self, texts: &[&str]) -> Result<Vec<Vec<f32>>, ModelError> {
        each(texts, |text| self.embed_query(text))
    }

    fn embed_query(&self, text: &str) -> Result<Vec<f32>, ModelError> {
        Ok(self.embedder.embed(text)?)
    }
}

/// A small BERT that reads the question and the passage together.
pub struct MiniLmCrossEncoder {
    id: ModelId,
    model: BertModel,
    pooler: Linear,
    classifier: Linear,
    tokens: Tokens,
}

impl MiniLmCrossEncoder {
    /// Loads the model `id`, downloading it the first time.
    pub fn load(id: &ModelId) -> Result<Self, ModelError> {
        let files = Checkpoint::open(id)?;
        let config: Config = files.json("config.json")?;
        let size = config.hidden_size;
        let (model, pooler, classifier) = files.weights(
            |name| name,
            &["bert.embeddings.position_ids"],
            |vb| {
                Ok((
                    BertModel::load(vb.pp("bert"), &config)?,
                    linear(size, size, vb.pp("bert.pooler.dense"))?,
                    linear(size, 1, vb.pp("classifier"))?,
                ))
            },
        )?;
        Ok(Self {
            id: id.clone(),
            model,
            pooler,
            classifier,
            tokens: files.tokenizer()?,
        })
    }

    fn run(&self, input: &Input) -> candle_core::Result<f32> {
        let output = self
            .model
            .forward(&input.ids, &input.types, Some(&input.mask))?;
        let first = output.narrow(1, 0, 1)?.squeeze(1)?.contiguous()?;
        let pooled = self.pooler.forward(&first)?.tanh()?;
        self.classifier
            .forward(&pooled)?
            .flatten_all()?
            .get(0)?
            .to_scalar()
    }
}

impl Reranker for MiniLmCrossEncoder {
    fn id(&self) -> &ModelId {
        &self.id
    }

    fn score(&self, query: &str, passages: &[&str]) -> Result<Vec<f32>, ModelError> {
        each(passages, |passage| {
            // The model gives a logit, which may be negative.
            let logit = self.run(&self.tokens.read((query, *passage))?)?;
            Ok(1.0 / (1.0 + (-logit).exp()))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_parts_of_a_text_are_short_and_have_all_of_it() {
        let long = "x".repeat(50);
        let text = format!("één twee  drie\n{long} vier 🌱🌱🌱🌱🌱🌱 vijf ");
        for most in 1..130 {
            let parts: Vec<&str> = parts(&text, most).collect();
            assert_eq!(parts.concat(), text, "{most}");
            assert!(most < 4 || parts.iter().all(|part| part.len() <= most));
        }
        let words: Vec<&str> = parts("one two three", 8).collect();
        assert_eq!(words, ["one two", " three"]);
    }
}
