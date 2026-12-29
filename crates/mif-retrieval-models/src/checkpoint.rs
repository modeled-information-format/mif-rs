//! Fetching a model's files and checking its weights.

use std::collections::{BTreeSet, HashMap};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};

use candle_core::{DType, Device, Shape, Tensor};
use candle_nn::{Init, VarBuilder, var_builder::SimpleBackend};
use hf_hub::api::sync::{ApiBuilder, ApiRepo};
use hf_hub::{Cache, Repo, RepoType};
use serde::de::DeserializeOwned;
use tokenizers::{Encoding, Tokenizer, TruncationParams};

use crate::{ModelError, ModelId};

/// The most tokens of a text that a model reads, its own included. A passage
/// with its header has fewer than 320. The limit is for questions, which may
/// be any length: the work grows with the square of it.
pub const MAX_TOKENS: usize = 512;

/// The files of one model at one revision.
pub struct Checkpoint<'a> {
    id: &'a ModelId,
    cache: Cache,
    repo: ApiRepo,
}

impl<'a> Checkpoint<'a> {
    /// The files of `id`, in the cache folder that `mif-embed` uses too:
    /// [`mif_core::Folders::models`].
    pub fn open(id: &'a ModelId) -> Result<Self, ModelError> {
        let folder = mif_core::Folders::load()
            .and_then(|folders| folders.models())
            .map_err(ModelError::NoCacheDir)?;
        let cache = Cache::new(folder);
        // The models are public. Without this, a Hugging Face login saved on
        // the machine would be sent with every request.
        let api = ApiBuilder::from_cache(cache.clone())
            .with_token(None)
            .with_progress(false)
            .build()
            .map_err(|source| ModelError::Fetch {
                model: id.to_string(),
                file: "(client)".to_string(),
                source: Box::new(source),
            })?;
        let repo = api.repo(Repo::with_revision(
            id.repository.clone(),
            RepoType::Model,
            id.revision.clone(),
        ));
        Ok(Self { id, cache, repo })
    }

    /// The path of `file`, downloaded unless it is cached.
    fn path(&self, file: &str) -> Result<PathBuf, ModelError> {
        self.repo.get(file).map_err(|source| ModelError::Fetch {
            model: self.id.to_string(),
            file: file.to_string(),
            source: Box::new(source),
        })
    }

    /// Puts `files` in the cache as the repository's `main`, for a library that
    /// loads that. A `main` that is there already is left as it is.
    pub fn cache_as_main(&self, files: &[&str]) -> Result<(), ModelError> {
        // First, so that a cache `mif-embed` filled is used without a network.
        // Which commit it holds is checked once it is loaded.
        let main = self.cache.model(self.id.repository.clone());
        if files.iter().all(|file| main.get(file).is_some()) {
            return Ok(());
        }
        for file in files {
            self.path(file)?;
        }
        main.create_ref(&self.id.revision)
            .map_err(|e| self.unusable("refs/main", &e))
    }

    fn bytes(&self, file: &str) -> Result<Vec<u8>, ModelError> {
        std::fs::read(self.path(file)?).map_err(|e| self.unusable(file, &e))
    }

    /// The error that `file` cannot be used.
    pub fn unusable(&self, file: &str, reason: &dyn std::fmt::Display) -> ModelError {
        ModelError::File {
            model: self.id.to_string(),
            file: file.to_string(),
            reason: reason.to_string(),
        }
    }

    /// Reads the JSON file `file`.
    pub fn json<T: DeserializeOwned>(&self, file: &str) -> Result<T, ModelError> {
        serde_json::from_slice(&self.bytes(file)?).map_err(|e| self.unusable(file, &e))
    }

    /// The model's tokenizer.
    pub fn tokenizer(&self) -> Result<Tokens, ModelError> {
        let file = "tokenizer.json";
        let mut counting =
            Tokenizer::from_bytes(self.bytes(file)?).map_err(|e| self.unusable(file, &e))?;
        counting.with_padding(None);
        counting
            .with_truncation(None)
            .map_err(|e| self.unusable(file, &e))?;
        let mut reading = counting.clone();
        reading
            .with_truncation(Some(TruncationParams {
                max_length: MAX_TOKENS,
                ..TruncationParams::default()
            }))
            .map_err(|e| self.unusable(file, &e))?;
        // Only markers that the file calls special can be read as text, and it
        // does not call all of them that (`<think>`, for example).
        let mut json: serde_json::Value = self.json(file)?;
        let added = json.get_mut("added_tokens").and_then(|t| t.as_array_mut());
        for marker in added.into_iter().flatten() {
            if let Some(special) = marker.get_mut("special") {
                *special = true.into();
            }
        }
        let mut plain =
            Tokenizer::from_bytes(json.to_string()).map_err(|e| self.unusable(file, &e))?;
        plain.with_padding(None);
        plain
            .with_truncation(None)
            .map_err(|e| self.unusable(file, &e))?;
        plain.set_encode_special_tokens(true);
        Ok(Tokens {
            counting,
            reading,
            plain,
        })
    }

    /// Loads the weights with `load`, and fails unless it asked for exactly
    /// the tensors in the file.
    ///
    /// `rename` gives the name in the file of a tensor the architecture asks
    /// for. `known` are names, as in the file, that may differ: buffers the
    /// architecture computes itself, and layers it can do without.
    pub fn weights<T>(
        &self,
        rename: fn(&str) -> &str,
        known: &[&str],
        load: impl FnOnce(VarBuilder<'static>) -> candle_core::Result<T>,
    ) -> Result<T, ModelError> {
        let file = "model.safetensors";
        let tensors = candle_core::safetensors::load_buffer(&self.bytes(file)?, &Device::Cpu)
            .map_err(|e| self.unusable(file, &e))?;
        load_checked(&self.id.to_string(), tensors, rename, known, load)
    }
}

fn load_checked<T>(
    model: &str,
    tensors: HashMap<String, Tensor>,
    rename: fn(&str) -> &str,
    known: &[&str],
    load: impl FnOnce(VarBuilder<'static>) -> candle_core::Result<T>,
) -> Result<T, ModelError> {
    let names: BTreeSet<String> = tensors.keys().cloned().collect();
    let asked = Arc::new(Mutex::new(BTreeSet::new()));
    let weights = Weights {
        tensors,
        rename,
        asked: Arc::clone(&asked),
    };
    let loaded = load(VarBuilder::from_backend(
        Box::new(weights),
        DType::F32,
        Device::Cpu,
    ));
    let asked = asked.lock().unwrap_or_else(PoisonError::into_inner).clone();
    let differ = |a: &BTreeSet<String>, b: &BTreeSet<String>| -> Vec<String> {
        a.difference(b)
            .filter(|name| !known.contains(&name.as_str()))
            .cloned()
            .collect()
    };
    let (missing, unexpected) = (differ(&asked, &names), differ(&names, &asked));
    if missing.is_empty() && (unexpected.is_empty() || loaded.is_err()) {
        return Ok(loaded?);
    }
    Err(ModelError::TensorNames {
        model: model.to_string(),
        missing,
        unexpected,
    })
}

/// Weights that remember which of them were asked for.
struct Weights {
    tensors: HashMap<String, Tensor>,
    rename: fn(&str) -> &str,
    asked: Arc<Mutex<BTreeSet<String>>>,
}

impl SimpleBackend for Weights {
    fn get(
        &self,
        shape: Shape,
        name: &str,
        _: Init,
        dtype: DType,
        device: &Device,
    ) -> candle_core::Result<Tensor> {
        let tensor = self.get_unchecked(name, dtype, device)?;
        if *tensor.shape() == shape {
            return Ok(tensor);
        }
        candle_core::bail!("{name} has shape {:?}, not {shape:?}", tensor.shape())
    }

    fn get_unchecked(
        &self,
        name: &str,
        dtype: DType,
        device: &Device,
    ) -> candle_core::Result<Tensor> {
        let name = (self.rename)(name);
        self.asked
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(name.to_string());
        self.tensors.get(name).map_or_else(
            || candle_core::bail!("no tensor {name}"),
            |tensor| tensor.to_device(device)?.to_dtype(dtype),
        )
    }

    fn contains_tensor(&self, name: &str) -> bool {
        self.tensors.contains_key((self.rename)(name))
    }
}

/// A model's tokenizer, for counting and for reading.
pub struct Tokens {
    counting: Tokenizer,
    reading: Tokenizer,
    plain: Tokenizer,
}

impl Tokens {
    /// The number of tokens in `text`, without the ones the model adds. A text
    /// the tokenizer refuses counts as its bytes, which are never fewer.
    pub fn count(&self, text: &str) -> usize {
        self.counting
            .encode_fast(text, false)
            .map_or(text.len(), |encoding| encoding.len())
    }

    /// The tokens of `text` and none that the model adds. The model's markers
    /// in it are read as such only if `markers` is set.
    pub fn ids(&self, text: &str, markers: bool) -> Result<Vec<u32>, ModelError> {
        let tokenizer = if markers { &self.counting } else { &self.plain };
        let encoding = tokenizer
            .encode_fast(text, false)
            .map_err(|e| ModelError::Tokenize(e.to_string()))?;
        Ok(encoding.get_ids().to_vec())
    }

    /// `text`, or a pair, as the model reads it.
    pub fn read<'s>(
        &self,
        text: impl Into<tokenizers::EncodeInput<'s>>,
    ) -> Result<Input, ModelError> {
        let encoding = self
            .reading
            .encode_fast(text, true)
            .map_err(|e| ModelError::Tokenize(e.to_string()))?;
        Ok(Input::new(&encoding)?)
    }
}

/// A text, or a pair, as the model reads it: tensors of one row.
pub struct Input {
    /// The tokens.
    pub ids: Tensor,
    /// Which text of a pair a token is from.
    pub types: Tensor,
    /// 1 for each token.
    pub mask: Tensor,
}

impl Input {
    fn new(encoding: &Encoding) -> candle_core::Result<Self> {
        let row = |values: &[u32]| Tensor::new(values, &Device::Cpu)?.unsqueeze(0);
        Ok(Self {
            ids: row(encoding.get_ids())?,
            types: row(encoding.get_type_ids())?,
            mask: row(encoding.get_attention_mask())?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn load(names: &[&str], known: &[&str]) -> Result<Tensor, ModelError> {
        let zeros = || Tensor::zeros(2, DType::F16, &Device::Cpu).unwrap();
        let tensors = names.iter().map(|n| ((*n).to_string(), zeros())).collect();
        load_checked(
            "a/model@1",
            tensors,
            |name| name.strip_prefix("model.").unwrap_or(name),
            known,
            |vb| {
                let _ = vb.pp("model").get(2, "optional").ok();
                vb.pp("model").get(2, "needed")
            },
        )
    }

    #[test]
    fn weights_load_when_the_names_agree() {
        assert_eq!(
            load(&["needed", "optional"], &[]).unwrap().dtype(),
            DType::F32
        );
        load(&["needed", "buffer"], &["buffer", "optional"]).unwrap();
    }

    #[test]
    fn names_that_differ_are_listed() {
        // One the loader would have gone without is told too.
        let error = load(&["needed"], &[]).unwrap_err().to_string();
        assert!(
            error.contains("missing: optional; unexpected: none"),
            "{error}"
        );
        let error = load(&["model.needed", "optional"], &[])
            .unwrap_err()
            .to_string();
        assert!(
            error.contains("missing: needed; unexpected: model.needed"),
            "{error}"
        );
        let error = load(&["needed", "optional", "extra"], &[])
            .unwrap_err()
            .to_string();
        assert!(error.contains("unexpected: extra"), "{error}");
    }
}
