//! `models.toml`: which search models there are, and which are used.

use std::collections::BTreeMap;
use std::fmt;

use serde::Deserialize;

use crate::{
    Embedder, GteModernBert, MiniLm, MiniLmCrossEncoder, ModelError, Qwen3Reranker, Reranker,
};

/// A model as it is at one commit of its repository.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct ModelId {
    /// The repository on Hugging Face.
    pub repository: String,
    /// The full commit.
    pub revision: String,
}

impl fmt::Display for ModelId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}@{}", self.repository, self.revision)
    }
}

/// How an embedder is loaded.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(tag = "implementation", rename_all = "kebab-case")]
#[non_exhaustive]
pub enum EmbedderEntry {
    /// [`GteModernBert`].
    #[serde(rename = "gte-modernbert")]
    GteModernBert(ModelId),
    /// [`MiniLm`].
    MifEmbed(ModelId),
}

impl EmbedderEntry {
    /// The repository and revision of the model.
    pub const fn id(&self) -> &ModelId {
        match self {
            Self::GteModernBert(id) | Self::MifEmbed(id) => id,
        }
    }
}

/// How a reranker is loaded.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(tag = "implementation", rename_all = "kebab-case")]
#[non_exhaustive]
pub enum RerankerEntry {
    /// [`MiniLmCrossEncoder`].
    #[serde(rename = "minilm-cross-encoder")]
    MiniLmCrossEncoder(ModelId),
    /// [`Qwen3Reranker`].
    #[serde(rename = "qwen3-reranker")]
    Qwen3Reranker(ModelId),
}

impl RerankerEntry {
    /// The repository and revision of the model.
    pub const fn id(&self) -> &ModelId {
        match self {
            Self::MiniLmCrossEncoder(id) | Self::Qwen3Reranker(id) => id,
        }
    }
}

/// The contents of a `models.toml`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Models {
    /// The name of the embedder to use.
    pub embedder: String,
    /// The name of the reranker to use.
    pub reranker: String,
    /// The embedders by name.
    pub embedders: BTreeMap<String, EmbedderEntry>,
    /// The rerankers by name.
    pub rerankers: BTreeMap<String, RerankerEntry>,
}

impl Models {
    /// The models this release is built and measured with.
    pub fn built_in() -> Result<Self, ModelError> {
        Self::parse(include_str!("../models.toml"))
    }

    /// The calibration of entity linking for the built-in models, as JSON.
    pub const BUILT_IN_CALIBRATION: &str = include_str!("../calibration.json");

    /// Reads a `models.toml`. The models it selects must be among those it
    /// lists, and every revision must be a full commit: a branch such as
    /// `main` would let the files change under an index.
    pub fn parse(text: &str) -> Result<Self, ModelError> {
        let models: Self = toml::from_str(text).map_err(|e| ModelError::Config(e.to_string()))?;
        let ids = models
            .embedders
            .values()
            .map(EmbedderEntry::id)
            .chain(models.rerankers.values().map(RerankerEntry::id));
        for id in ids {
            let hex = |b: u8| matches!(b, b'0'..=b'9' | b'a'..=b'f');
            if id.revision.len() != 40 || !id.revision.bytes().all(hex) {
                return Err(ModelError::Config(format!(
                    "the revision '{}' of {} is not a full commit",
                    id.revision, id.repository
                )));
            }
        }
        models.selected_embedder()?;
        models.selected_reranker()?;
        Ok(models)
    }

    /// These models with the embedder `name` selected.
    pub fn with_embedder(self, name: &str) -> Result<Self, ModelError> {
        let models = Self {
            embedder: name.to_string(),
            ..self
        };
        models.selected_embedder()?;
        Ok(models)
    }

    /// These models with the reranker `name` selected.
    pub fn with_reranker(self, name: &str) -> Result<Self, ModelError> {
        let models = Self {
            reranker: name.to_string(),
            ..self
        };
        models.selected_reranker()?;
        Ok(models)
    }

    /// The entry of the selected embedder.
    pub fn selected_embedder(&self) -> Result<&EmbedderEntry, ModelError> {
        self.embedders
            .get(&self.embedder)
            .ok_or_else(|| ModelError::Config(format!("no embedder '{}'", self.embedder)))
    }

    /// The configured reranker.
    pub fn selected_reranker(&self) -> Result<&RerankerEntry, ModelError> {
        self.rerankers
            .get(&self.reranker)
            .ok_or_else(|| ModelError::Config(format!("no reranker '{}'", self.reranker)))
    }

    /// Loads the selected embedder, downloading it the first time.
    pub fn load_embedder(&self) -> Result<Box<dyn Embedder>, ModelError> {
        Ok(match self.selected_embedder()? {
            EmbedderEntry::GteModernBert(id) => Box::new(GteModernBert::load(id)?),
            EmbedderEntry::MifEmbed(id) => Box::new(MiniLm::load(id)?),
        })
    }

    /// Loads the selected reranker, downloading it the first time.
    pub fn load_reranker(&self) -> Result<Box<dyn Reranker>, ModelError> {
        Ok(match self.selected_reranker()? {
            RerankerEntry::MiniLmCrossEncoder(id) => Box::new(MiniLmCrossEncoder::load(id)?),
            RerankerEntry::Qwen3Reranker(id) => Box::new(Qwen3Reranker::load(id)?),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_built_in_file_selects_the_default_models() {
        let models = Models::built_in().unwrap();
        assert!(matches!(
            models.selected_embedder().unwrap(),
            EmbedderEntry::MifEmbed(id) if id.repository == mif_embed::MODEL_ID
        ));
        let other = models.clone().with_embedder("gte-modernbert-base").unwrap();
        assert!(matches!(
            other.selected_embedder().unwrap(),
            EmbedderEntry::GteModernBert(_)
        ));
        assert!(models.with_embedder("gte-modernbert").is_err());
    }

    #[test]
    fn what_cannot_be_used_is_refused() {
        let good = include_str!("../models.toml");
        for (from, to, why) in [
            (
                "233902d25c440f23af6f7d6e94d2946bac0bee0a",
                "main",
                "not a full commit",
            ),
            ("embedder = \"all", "embedder = \"other", "no embedder"),
            ("reranker = \"ms", "reranker = \"other", "no reranker"),
            ("\"mif-embed\"", "\"magic\"", "magic"),
            ("reranker =", "rerankr =", "rerankr"),
        ] {
            let error = Models::parse(&good.replace(from, to))
                .unwrap_err()
                .to_string();
            assert!(error.contains(why), "{error}");
        }
    }
}
