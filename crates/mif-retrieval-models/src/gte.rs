//! The larger embedder, gte-modernbert-base.

use candle_core::{D, Tensor};
use candle_transformers::models::modernbert::{Config, ModernBert};
use serde::Deserialize;

use crate::checkpoint::{Checkpoint, Input, Tokens};
use crate::workers::each;
use crate::{Embedder, ModelError, ModelId};

/// An embedder of the `ModernBERT` architecture whose vector is that of the
/// first token.
pub struct GteModernBert {
    id: ModelId,
    model: ModernBert,
    tokens: Tokens,
    dims: usize,
}

/// The part of `1_Pooling/config.json` that says how a text's vector is made
/// from those of its tokens.
#[derive(Deserialize)]
struct Pooling {
    word_embedding_dimension: usize,
    pooling_mode_cls_token: bool,
}

impl GteModernBert {
    /// Loads the model `id`, downloading it the first time.
    pub fn load(id: &ModelId) -> Result<Self, ModelError> {
        let files = Checkpoint::open(id)?;
        let config: Config = files.json("config.json")?;
        let pooling_file = "1_Pooling/config.json";
        let pooling: Pooling = files.json(pooling_file)?;
        if !pooling.pooling_mode_cls_token || pooling.word_embedding_dimension != config.hidden_size
        {
            return Err(files.unusable(pooling_file, &"only pooling by the first token is known"));
        }
        // The file leaves out the `model.` that candle asks for. The first
        // layer has no norm before attention: the embeddings have one.
        let model = files.weights(
            |name| name.strip_prefix("model.").unwrap_or(name),
            &["layers.0.attn_norm.weight"],
            |vb| ModernBert::load(vb, &config),
        )?;
        Ok(Self {
            id: id.clone(),
            model,
            tokens: files.tokenizer()?,
            dims: config.hidden_size,
        })
    }

    fn run(&self, input: &Input) -> candle_core::Result<Vec<f32>> {
        let first = self
            .model
            .forward(&input.ids, &input.mask)?
            .narrow(1, 0, 1)?;
        normalized(&first.squeeze(1)?.contiguous()?)?
            .squeeze(0)?
            .to_vec1()
    }
}

/// The rows of `vectors`, each scaled to length 1.
fn normalized(vectors: &Tensor) -> candle_core::Result<Tensor> {
    vectors.broadcast_div(&vectors.sqr()?.sum_keepdim(D::Minus1)?.sqrt()?)
}

impl Embedder for GteModernBert {
    fn id(&self) -> &ModelId {
        &self.id
    }

    fn dims(&self) -> usize {
        self.dims
    }

    fn count_tokens(&self, text: &str) -> usize {
        self.tokens.count(text)
    }

    fn embed_passages(&self, texts: &[&str]) -> Result<Vec<Vec<f32>>, ModelError> {
        each(texts, |text| Ok(self.run(&self.tokens.read(*text)?)?))
    }

    fn embed_query(&self, text: &str) -> Result<Vec<f32>, ModelError> {
        Ok(self.embed_passages(&[text])?.pop().unwrap_or_default())
    }
}
