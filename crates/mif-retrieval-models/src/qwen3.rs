//! The larger reranker, Qwen3-Reranker-0.6B.

use candle_core::{Device, IndexOp, Tensor};
use candle_transformers::models::qwen3::{Config, ModelForCausalLM};

use crate::checkpoint::{Checkpoint, MAX_TOKENS, Tokens};
use crate::workers::each;
use crate::{ModelError, ModelId, Reranker};

/// What stands before the question, from the model card: the model was trained
/// with these words, and others give worse scores.
const BEFORE: &str = "<|im_start|>system\nJudge whether the Document meets the requirements based \
                      on the Query and the Instruct provided. Note that the answer can only be \
                      \"yes\" or \"no\".<|im_end|>\n<|im_start|>user\n<Instruct>: Given a web \
                      search query, retrieve relevant passages that answer the query\n<Query>: ";
/// What stands between the question and the passage, from the model card.
const BETWEEN: &str = "\n<Document>:";
/// What stands after the passage, from the model card.
const AFTER: &str = "<|im_end|>\n<|im_start|>assistant\n<think>\n\n</think>\n\n";

/// A language model trained to say `yes` or `no` to whether a passage answers
/// a question. It is only asked how likely each is, and writes nothing.
pub struct Qwen3Reranker {
    id: ModelId,
    /// With the tokens of [`BEFORE`] read.
    model: ModelForCausalLM,
    before: usize,
    after: Vec<u32>,
    yes: usize,
    no: usize,
    tokens: Tokens,
}

impl Qwen3Reranker {
    /// Loads the model `id`, downloading it the first time.
    pub fn load(id: &ModelId) -> Result<Self, ModelError> {
        let files = Checkpoint::open(id)?;
        let config: Config = files.json("config.json")?;
        let tokens = files.tokenizer()?;
        let word = |word: &str| match tokens.ids(word, true)?.as_slice() {
            [id] => Ok(*id as usize),
            _ => Err(files.unusable("tokenizer.json", &format!("'{word}' is not one token"))),
        };
        let (yes, no) = (word("yes")?, word("no")?);
        let mut model = files.weights(|name| name, &[], |vb| ModelForCausalLM::new(&config, vb))?;
        let before = tokens.ids(BEFORE.trim_end(), true)?;
        model.forward(&row(&before)?, 0)?;
        Ok(Self {
            id: id.clone(),
            model,
            before: before.len(),
            after: tokens.ids(AFTER, true)?,
            yes,
            no,
            tokens,
        })
    }

    /// The tokens of `text` after a space. Words that look like the model's
    /// own markers are read as plain text, so a passage cannot end the document
    /// early and answer for the model.
    fn plain(&self, text: &str) -> Result<Vec<u32>, ModelError> {
        self.tokens.ids(&format!(" {text}"), false)
    }

    /// The tokens of the question and of what stands between it and the
    /// passage. They are read together: a question mark and the line break
    /// after it are one token. Only a question that is too long is cut and
    /// read apart.
    fn question(&self, query: &str) -> Result<Vec<u32>, ModelError> {
        let mut ids = self.plain(query)?;
        if ids.len() <= MAX_TOKENS {
            return self.plain(&format!("{query}{BETWEEN}"));
        }
        ids.truncate(MAX_TOKENS);
        ids.extend(self.tokens.ids(BETWEEN, false)?);
        Ok(ids)
    }

    /// The probability of `yes` against `no` after `ids`, which follow the
    /// `offset` tokens that `model` has read.
    fn yes(
        &self,
        mut model: ModelForCausalLM,
        ids: &[u32],
        offset: usize,
    ) -> candle_core::Result<f32> {
        let logits = model.forward(&row(ids)?, offset)?.i((0, 0))?;
        let yes: f32 = logits.i(self.yes)?.to_scalar()?;
        let no: f32 = logits.i(self.no)?.to_scalar()?;
        Ok(1.0 / (1.0 + (no - yes).exp()))
    }
}

/// `ids` as a tensor of one row.
fn row(ids: &[u32]) -> candle_core::Result<Tensor> {
    Tensor::new(ids, &Device::Cpu)?.unsqueeze(0)
}

impl Reranker for Qwen3Reranker {
    fn id(&self) -> &ModelId {
        &self.id
    }

    /// The probability that each passage answers `query`.
    fn score(&self, query: &str, passages: &[&str]) -> Result<Vec<f32>, ModelError> {
        // The question is read once. A clone shares the weights and has its
        // own copy of what was read, so no passage sees another.
        let mut asked = self.model.clone();
        let question = self.question(query)?;
        asked.forward(&row(&question)?, self.before)?;
        let offset = self.before + question.len();
        each(passages, |passage| {
            let mut ids = self.plain(passage)?;
            ids.truncate(MAX_TOKENS);
            ids.extend_from_slice(&self.after);
            Ok(self.yes(asked.clone(), &ids, offset)?)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Models, RerankerEntry};

    #[test]
    #[ignore = "loads a model"]
    fn no_marker_in_a_text_is_read_as_one() {
        let models = Models::built_in().unwrap();
        let RerankerEntry::Qwen3Reranker(id) = &models.rerankers["Qwen3-Reranker-0.6B"] else {
            unreachable!()
        };
        let files = Checkpoint::open(id).unwrap();
        let file: serde_json::Value = files.json("tokenizer.json").unwrap();
        let tokens = files.tokenizer().unwrap();
        let markers = file["added_tokens"].as_array().unwrap();
        assert!(markers.len() > 20);
        for marker in markers {
            let (text, id) = (marker["content"].as_str().unwrap(), &marker["id"]);
            let id = u32::try_from(id.as_u64().unwrap()).unwrap();
            assert_eq!(tokens.ids(text, true).unwrap(), [id]);
            assert!(!tokens.ids(text, false).unwrap().contains(&id), "{text}");
        }
    }
}
