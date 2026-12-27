//! Local sentence-embedding inference for the [MIF (Modeled Information
//! Format)](https://mif-spec.dev) ecosystem, via [`candle`](https://github.com/huggingface/candle).
//!
//! [`Embedder`] loads `sentence-transformers/all-MiniLM-L6-v2` (384-dimensional,
//! mean-pooled, L2-normalized sentence embeddings) from the Hugging Face Hub on
//! first use, caching the model files in [`mif_core::Folders::models`] so
//! later runs are offline. Inference runs on CPU only.
//!
//! [`passages`] splits a MIF document into the passages worth embedding, and
//! [`Embedder::embed_passages`] embeds them in batches.

pub mod passages;

use std::path::PathBuf;

use candle_core::{DType, Device, Tensor};
use candle_nn::VarBuilder;
use candle_transformers::models::bert::{BertModel, Config as BertConfig, DTYPE};
use hf_hub::api::sync::{Api, ApiBuilder};
use mif_problem::{
    Applicability, CodeAction, ProblemDetails, ProblemMeta, SuggestedFix, ToProblem,
};
use tokenizers::{Tokenizer, TruncationParams};

/// The model identity this crate embeds with (its Hugging Face Hub id).
///
/// Public so consumers governing scores by model (e.g. a calibration
/// artifact's `embedding_model` field) can compare against the model
/// actually in use instead of duplicating this string.
pub const MODEL_ID: &str = "sentence-transformers/all-MiniLM-L6-v2";

/// How many passages [`Embedder::embed_passages`] runs through the model in
/// one forward pass.
const PASSAGE_BATCH_SIZE: usize = 16;

/// Alias retained for this crate's internal call sites.
const MODEL_REPO: &str = MODEL_ID;

/// Output embedding dimensionality of `sentence-transformers/all-MiniLM-L6-v2`.
pub const EMBEDDING_DIM: usize = 384;

/// Whether the vectors this crate produces are L2-normalized.
///
/// They are: [`Embedder::embed`] mean-pools and then normalizes to unit
/// length. A consumer recording an `EmbeddingReference` states `normalized`
/// from this constant instead of assuming it.
pub const NORMALIZED: bool = true;

/// One passage of a document with its embedding, from
/// [`Embedder::embed_document`].
#[derive(Debug, Clone, PartialEq)]
pub struct EmbeddedPassage {
    /// The body heading the passage was taken from; see
    /// [`passages::Passage::heading`].
    pub heading: Option<String>,
    /// The passage's own text; see [`passages::Passage::body`].
    pub text: String,
    /// Where that text sits in the document's body; see
    /// [`passages::Passage::span`].
    pub span: Option<passages::Span>,
    /// The index of the section the passage came from; see
    /// [`passages::Passage::section`].
    pub section: Option<usize>,
    /// The passage's embedding vector.
    pub vector: Vec<f32>,
}

/// Errors from loading the embedding model or running inference.
#[derive(Debug, thiserror::Error)]
pub enum EmbedError {
    /// The folder for downloaded models could not be found.
    #[error(transparent)]
    Folders(#[from] mif_core::FoldersError),
    /// Failed to initialize the Hugging Face Hub API client.
    #[error("failed to initialize the Hugging Face Hub client: {0}")]
    HubClient(#[source] hf_hub::api::sync::ApiError),
    /// Failed to fetch a required model file from the Hugging Face Hub.
    #[error("failed to fetch '{file}' from '{repo}': {source}")]
    Fetch {
        /// The Hugging Face Hub repository the file was fetched from.
        repo: &'static str,
        /// The name of the file that failed to fetch.
        file: &'static str,
        /// The underlying Hub API error.
        #[source]
        source: hf_hub::api::sync::ApiError,
    },
    /// Failed to read a locally cached model file.
    #[error("failed to read '{path}': {source}")]
    ReadFile {
        /// The path that failed to read.
        path: String,
        /// The underlying I/O error.
        #[source]
        source: std::io::Error,
    },
    /// The model's `config.json` was not valid JSON or did not match the
    /// expected BERT config shape.
    #[error("failed to parse model config: {0}")]
    Config(#[from] serde_json::Error),
    /// Failed to load the tokenizer definition from `tokenizer.json`.
    #[error("failed to load tokenizer: {0}")]
    LoadTokenizer(#[source] tokenizers::Error),
    /// Failed to load the model weights into the BERT architecture.
    #[error("failed to load model weights: {0}")]
    Model(#[source] candle_core::Error),
    /// Failed to tokenize input text.
    #[error("failed to tokenize input text: {0}")]
    Tokenize(#[source] tokenizers::Error),
    /// A tensor operation failed during inference.
    #[error("model inference failed: {0}")]
    Inference(#[from] candle_core::Error),
}

impl EmbedError {
    const fn meta(&self) -> ProblemMeta {
        match self {
            // Carries its own `ProblemMeta`; `to_problem` delegates to it.
            Self::Folders(_) => ProblemMeta {
                slug: "delegated",
                version: "v1",
                title: "Delegated error",
                status: 500,
                exit_code: 1,
            },
            Self::HubClient(_) => ProblemMeta {
                slug: "hub-client-init-failure",
                version: "v1",
                title: "Failed to initialize the Hugging Face Hub client",
                status: 500,
                exit_code: 1,
            },
            Self::Fetch { .. } => ProblemMeta {
                slug: "model-fetch-failure",
                version: "v1",
                title: "Failed to fetch a model file from the Hugging Face Hub",
                status: 503,
                exit_code: 1,
            },
            Self::ReadFile { .. } => ProblemMeta {
                slug: "read-cached-model-file-failure",
                version: "v1",
                title: "Failed to read a locally cached model file",
                status: 500,
                exit_code: 1,
            },
            Self::Config(_) => ProblemMeta {
                slug: "invalid-model-config",
                version: "v1",
                title: "Model config.json is not valid or unexpected",
                status: 500,
                exit_code: 1,
            },
            Self::LoadTokenizer(_) => ProblemMeta {
                slug: "load-tokenizer-failure",
                version: "v1",
                title: "Failed to load the tokenizer definition",
                status: 500,
                exit_code: 1,
            },
            Self::Model(_) => ProblemMeta {
                slug: "load-model-weights-failure",
                version: "v1",
                title: "Failed to load model weights",
                status: 500,
                exit_code: 1,
            },
            Self::Tokenize(_) => ProblemMeta {
                slug: "tokenize-failure",
                version: "v1",
                title: "Failed to tokenize input text",
                status: 422,
                exit_code: 2,
            },
            Self::Inference(_) => ProblemMeta {
                slug: "inference-failure",
                version: "v1",
                title: "Model inference failed",
                status: 500,
                exit_code: 1,
            },
        }
    }
}

impl ToProblem for EmbedError {
    fn to_problem(&self) -> ProblemDetails {
        if let Self::Folders(inner) = self {
            return inner.to_problem();
        }
        let internal = || {
            (
                SuggestedFix::new(
                    "This indicates an internal problem with mif-embed or the cached model \
                     files. Try clearing the model cache directory and retrying, or report it \
                     upstream if the problem persists.",
                    Applicability::Unspecified,
                ),
                CodeAction::new(
                    "Clear the model cache and retry",
                    "quickfix",
                    Applicability::Unspecified,
                ),
            )
        };

        let mut problem = self
            .meta()
            .into_details(env!("CARGO_PKG_NAME"), self.to_string());

        match self {
            // The file was downloaded, so it is not for the user to mend.
            Self::ReadFile { source, .. } if source.kind() == std::io::ErrorKind::InvalidData => {
                problem
                    .with_suggested_fix(SuggestedFix::new(
                        "The downloaded model file is damaged. Delete it, then retry: it is \
                         downloaded again.",
                        Applicability::MaybeIncorrect,
                    ))
                    .with_code_action(CodeAction::new(
                        "Delete the damaged model file",
                        "quickfix",
                        Applicability::MaybeIncorrect,
                    ))
            },
            Self::ReadFile { source, .. } => {
                let (status, fix, action) = mif_problem::classify_io_error(source);
                problem.status = status;
                problem.with_suggested_fix(fix).with_code_action(action)
            },
            Self::Fetch { .. } => {
                let (fix, action) = (
                    SuggestedFix::new(
                        "Check network connectivity to huggingface.co and retry.",
                        Applicability::MaybeIncorrect,
                    ),
                    CodeAction::new(
                        "Retry the model fetch",
                        "quickfix",
                        Applicability::MaybeIncorrect,
                    ),
                );
                problem
                    .with_retry_after(30)
                    .with_suggested_fix(fix)
                    .with_code_action(action)
            },
            Self::Tokenize(_) => {
                let (fix, action) = (
                    SuggestedFix::new(
                        "Supply text the tokenizer can encode (valid UTF-8, non-empty).",
                        Applicability::MaybeIncorrect,
                    ),
                    CodeAction::new(
                        "Fix the input text",
                        "quickfix",
                        Applicability::MaybeIncorrect,
                    ),
                );
                problem.with_suggested_fix(fix).with_code_action(action)
            },
            _ => {
                let (fix, action) = internal();
                problem.with_suggested_fix(fix).with_code_action(action)
            },
        }
    }
}

/// Loads `sentence-transformers/all-MiniLM-L6-v2` once and computes
/// normalized sentence embeddings from it.
///
/// Construction fetches the model's `config.json`, `tokenizer.json`, and
/// `model.safetensors` from the Hugging Face Hub on first use (cached in
/// [`mif_core::Folders::models`] afterward), and loads them into a CPU-only
/// `candle` BERT model. Reuse one `Embedder` across calls to [`Self::embed`]
/// rather than reloading the model per call.
pub struct Embedder {
    model: BertModel,
    tokenizer: Tokenizer,
    device: Device,
    /// The Hugging Face Hub commit the cached model files came from, read
    /// from the hub cache's `snapshots/<commit>/` layout; `None` when the
    /// files were not laid out that way.
    model_revision: Option<String>,
}

impl std::fmt::Debug for Embedder {
    // `candle_transformers::models::bert::BertModel` does not implement
    // `Debug`, so this is hand-written rather than derived.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Embedder")
            .field("device", &self.device)
            .finish_non_exhaustive()
    }
}

impl Embedder {
    /// Fetches (or loads from cache) and initializes the embedding model.
    ///
    /// # Errors
    ///
    /// Returns [`EmbedError`] if the folder for models
    /// ([`mif_core::Folders`]) cannot be found, the model files cannot be fetched from the Hugging Face Hub,
    /// or the fetched files cannot be parsed/loaded as a BERT model.
    pub fn load() -> Result<Self, EmbedError> {
        let api = ApiBuilder::new()
            .with_cache_dir(mif_core::Folders::load()?.models()?)
            .build()
            .map_err(EmbedError::HubClient)?;
        let repo = Api::model(&api, MODEL_REPO.to_string());

        let config_path = fetch(&repo, "config.json")?;
        let tokenizer_path = fetch(&repo, "tokenizer.json")?;
        let weights_path = fetch(&repo, "model.safetensors")?;

        let config_text = read_to_string(&config_path)?;
        let config: BertConfig = serde_json::from_str(&config_text)?;

        let mut tokenizer =
            Tokenizer::from_file(&tokenizer_path).map_err(EmbedError::LoadTokenizer)?;
        tokenizer
            .with_truncation(Some(TruncationParams {
                max_length: config.max_position_embeddings,
                ..TruncationParams::default()
            }))
            .map_err(EmbedError::LoadTokenizer)?;

        let weights = read(&weights_path)?;
        let device = Device::Cpu;
        let vb = VarBuilder::from_buffered_safetensors(weights, DTYPE, &device)
            .map_err(EmbedError::Model)?;
        let model = BertModel::load(vb, &config).map_err(EmbedError::Model)?;
        let model_revision = snapshot_revision(&weights_path);

        Ok(Self {
            model,
            tokenizer,
            device,
            model_revision,
        })
    }

    /// The model identity this embedder runs: the Hugging Face Hub id in
    /// [`MODEL_ID`].
    #[must_use]
    pub const fn model_id(&self) -> &'static str {
        MODEL_ID
    }

    /// The Hugging Face Hub commit the loaded model files came from, when
    /// the local cache recorded it.
    #[must_use]
    pub fn model_revision(&self) -> Option<&str> {
        self.model_revision.as_deref()
    }

    /// Computes a 384-dimensional, mean-pooled, L2-normalized sentence
    /// embedding for `text`.
    ///
    /// # Errors
    ///
    /// Returns [`EmbedError`] if tokenization or model inference fails.
    pub fn embed(&self, text: &str) -> Result<Vec<f32>, EmbedError> {
        let encoding = self
            .tokenizer
            .encode(text, true)
            .map_err(EmbedError::Tokenize)?;

        let input_ids = Tensor::new(encoding.get_ids(), &self.device)?.unsqueeze(0)?;
        let token_type_ids = Tensor::new(encoding.get_type_ids(), &self.device)?.unsqueeze(0)?;
        let attention_mask =
            Tensor::new(encoding.get_attention_mask(), &self.device)?.unsqueeze(0)?;

        let sequence_output =
            self.model
                .forward(&input_ids, &token_type_ids, Some(&attention_mask))?;

        mean_pool(&sequence_output, &attention_mask)?
            .to_vec1::<f32>()
            .map_err(EmbedError::Inference)
    }

    /// The number of model tokens in `text`, not counting the two special
    /// tokens added around every input. Counts stop at the model's input
    /// window, so a very long text reports the window size.
    ///
    /// # Errors
    ///
    /// Returns [`EmbedError::Tokenize`] if tokenization fails.
    pub fn token_count(&self, text: &str) -> Result<usize, EmbedError> {
        // The tokenizer pads short inputs to a fixed length, so the count is
        // taken from the attention mask rather than the encoding's length.
        Ok(self
            .tokenizer
            .encode(text, false)
            .map_err(EmbedError::Tokenize)?
            .get_attention_mask()
            .iter()
            .filter(|attended| **attended != 0)
            .count())
    }

    /// Splits the JSON-LD projection of a MIF document into the passages to
    /// embed for it, sized with this embedder's own tokenizer. See
    /// [`passages::passages`] for what each passage holds.
    #[must_use]
    pub fn passages(&self, jsonld: &serde_json::Value) -> Vec<passages::Passage> {
        // A text the tokenizer rejects is sized by its byte length, which is
        // never smaller than its token count, so it is split rather than
        // passed through oversized.
        passages::passages(jsonld, &|text| self.token_count(text).unwrap_or(text.len()))
    }

    /// Splits the JSON-LD projection of a MIF document into passages and
    /// embeds each one: everything an ingest stores for the document.
    ///
    /// The result is never empty, and its first entry is the summary
    /// passage, whose vector stands for the document as a whole. This is the
    /// one place the text embedded for a document is decided, so every
    /// caller that ingests documents embeds them the same way.
    ///
    /// # Errors
    ///
    /// Returns [`EmbedError`] if tokenization or model inference fails.
    pub fn embed_document(
        &self,
        jsonld: &serde_json::Value,
    ) -> Result<Vec<EmbeddedPassage>, EmbedError> {
        let passages = self.passages(jsonld);
        let texts: Vec<&str> = passages.iter().map(|p| p.text.as_str()).collect();
        let vectors = self.embed_passages(&texts)?;
        Ok(passages
            .into_iter()
            .zip(vectors)
            .map(|(passage, vector)| EmbeddedPassage {
                heading: passage.heading,
                text: passage.body,
                span: passage.span,
                section: passage.section,
                vector,
            })
            .collect())
    }

    /// Computes one embedding per entry of `texts`, in order, running the
    /// model over several texts at a time. Each vector is what
    /// [`Self::embed`] returns for the same text, to within floating-point
    /// error.
    ///
    /// # Errors
    ///
    /// Returns [`EmbedError`] if tokenization or model inference fails.
    pub fn embed_passages<S: AsRef<str>>(&self, texts: &[S]) -> Result<Vec<Vec<f32>>, EmbedError> {
        let mut out = Vec::with_capacity(texts.len());
        for batch in texts.chunks(PASSAGE_BATCH_SIZE) {
            out.extend(self.embed_batch(batch)?);
        }
        Ok(out)
    }

    /// Embeds one batch: every text padded to the longest in the batch, with
    /// the padding masked out of both attention and pooling.
    fn embed_batch<S: AsRef<str>>(&self, texts: &[S]) -> Result<Vec<Vec<f32>>, EmbedError> {
        let mut encodings = Vec::with_capacity(texts.len());
        for text in texts {
            encodings.push(
                self.tokenizer
                    .encode(text.as_ref(), true)
                    .map_err(EmbedError::Tokenize)?,
            );
        }
        let width = encodings.iter().map(tokenizers::Encoding::len).max();
        let Some(width) = width else {
            return Ok(Vec::new());
        };

        let mut ids = Vec::with_capacity(texts.len() * width);
        let mut mask = Vec::with_capacity(texts.len() * width);
        for encoding in &encodings {
            let padding = width - encoding.len();
            ids.extend_from_slice(encoding.get_ids());
            ids.extend(std::iter::repeat_n(0_u32, padding));
            mask.extend_from_slice(encoding.get_attention_mask());
            mask.extend(std::iter::repeat_n(0_u32, padding));
        }
        let shape = (texts.len(), width);
        let input_ids = Tensor::from_vec(ids, shape, &self.device)?;
        let attention_mask = Tensor::from_vec(mask, shape, &self.device)?;
        let token_type_ids = input_ids.zeros_like()?;

        let sequence_output =
            self.model
                .forward(&input_ids, &token_type_ids, Some(&attention_mask))?;

        mean_pool_batch(&sequence_output, &attention_mask)?
            .to_vec2::<f32>()
            .map_err(EmbedError::Inference)
    }
}

/// The commit a cached hub file belongs to: the hub cache stores files under
/// `.../snapshots/<commit>/<file>`, so the parent directory's name is the
/// revision when its own parent is `snapshots`.
fn snapshot_revision(path: &std::path::Path) -> Option<String> {
    let snapshot = path.parent()?;
    (snapshot.parent()?.file_name()? == "snapshots")
        .then(|| snapshot.file_name()?.to_str().map(str::to_owned))
        .flatten()
}

/// Fetches `file` from `repo`, caching it locally.
fn fetch(repo: &hf_hub::api::sync::ApiRepo, file: &'static str) -> Result<PathBuf, EmbedError> {
    repo.get(file).map_err(|source| EmbedError::Fetch {
        repo: MODEL_REPO,
        file,
        source,
    })
}

/// Reads a cached model file as UTF-8 text.
fn read_to_string(path: &std::path::Path) -> Result<String, EmbedError> {
    std::fs::read_to_string(path).map_err(|source| EmbedError::ReadFile {
        path: path.display().to_string(),
        source,
    })
}

/// Reads a cached model file as raw bytes.
fn read(path: &std::path::Path) -> Result<Vec<u8>, EmbedError> {
    std::fs::read(path).map_err(|source| EmbedError::ReadFile {
        path: path.display().to_string(),
        source,
    })
}

/// Mean-pools `sequence_output` (`(1, seq_len, hidden)`) over non-padding
/// tokens per `attention_mask` (`(1, seq_len)`), then L2-normalizes the
/// result, returning a `(hidden,)` tensor.
fn mean_pool(sequence_output: &Tensor, attention_mask: &Tensor) -> Result<Tensor, EmbedError> {
    let mask = attention_mask.to_dtype(DType::F32)?.unsqueeze(2)?;
    let summed = sequence_output.broadcast_mul(&mask)?.sum(1)?;
    let counts = mask.sum(1)?;
    let pooled = summed.broadcast_div(&counts)?.squeeze(0)?;

    let norm = pooled.sqr()?.sum_keepdim(0)?.sqrt()?;
    Ok(pooled.broadcast_div(&norm)?)
}

/// The batched form of [`mean_pool`]: pools `sequence_output`
/// (`(batch, seq_len, hidden)`) over each row's non-padding tokens per
/// `attention_mask` (`(batch, seq_len)`) and L2-normalizes each row,
/// returning a `(batch, hidden)` tensor.
fn mean_pool_batch(
    sequence_output: &Tensor,
    attention_mask: &Tensor,
) -> Result<Tensor, EmbedError> {
    let mask = attention_mask.to_dtype(DType::F32)?.unsqueeze(2)?;
    let summed = sequence_output.broadcast_mul(&mask)?.sum(1)?;
    let counts = mask.sum(1)?;
    let pooled = summed.broadcast_div(&counts)?;

    let norm = pooled.sqr()?.sum_keepdim(1)?.sqrt()?;
    Ok(pooled.broadcast_div(&norm)?)
}

#[cfg(test)]
mod tests {
    use mif_problem::{Applicability, ToProblem};

    use super::{EMBEDDING_DIM, EmbedError, Embedder};

    #[test]
    fn a_damaged_model_file_is_to_be_downloaded_again() {
        let problem = EmbedError::ReadFile {
            path: "config.json".to_owned(),
            source: std::io::ErrorKind::InvalidData.into(),
        }
        .to_problem();
        assert_eq!(problem.status, 500);
        let fix = problem.suggested_fix.unwrap().description;
        assert!(fix.contains("downloaded again"), "{fix}");
    }

    #[test]
    fn read_file_error_status_is_classified_by_the_underlying_error_kind() {
        let not_found = EmbedError::ReadFile {
            path: "/nonexistent/config.json".to_string(),
            source: std::io::Error::from(std::io::ErrorKind::NotFound),
        }
        .to_problem();
        assert_eq!(not_found.status, 404);
        assert_eq!(
            not_found.suggested_fix.unwrap().applicability,
            Applicability::MaybeIncorrect
        );

        let generic_fault = EmbedError::ReadFile {
            path: "/cache/config.json".to_string(),
            source: std::io::Error::from(std::io::ErrorKind::Other),
        }
        .to_problem();
        assert_eq!(generic_fault.status, 500);
        assert_eq!(
            generic_fault.suggested_fix.unwrap().applicability,
            Applicability::Unspecified
        );
    }

    #[test]
    fn remaining_error_variants_map_to_their_own_slug_and_status() {
        let cases: [(EmbedError, &str, u16); 5] = [
            (
                EmbedError::HubClient(hf_hub::api::sync::ApiError::LockAcquisition(
                    std::path::PathBuf::from("/tmp/lock"),
                )),
                "hub-client-init-failure",
                500,
            ),
            (
                EmbedError::Config(serde_json::from_str::<i32>("not json").unwrap_err()),
                "invalid-model-config",
                500,
            ),
            (
                EmbedError::LoadTokenizer(tokenizers::Error::from("bad tokenizer definition")),
                "load-tokenizer-failure",
                500,
            ),
            (
                EmbedError::Model(candle_core::Error::msg("bad weights")),
                "load-model-weights-failure",
                500,
            ),
            (
                EmbedError::Inference(candle_core::Error::msg("bad tensor op")),
                "inference-failure",
                500,
            ),
        ];

        for (error, slug, status) in cases {
            let problem = error.to_problem();
            assert_eq!(
                problem.problem_type,
                format!(
                    "https://modeled-information-format.github.io/mif-rs/references/errors/{slug}/v1"
                )
            );
            assert_eq!(problem.status, status);
            assert_eq!(
                problem.suggested_fix.unwrap().applicability,
                Applicability::Unspecified
            );
        }
    }

    #[test]
    fn tokenize_error_maps_to_a_client_side_status_and_input_fix() {
        let problem = EmbedError::Tokenize(tokenizers::Error::from("bad input text")).to_problem();
        assert_eq!(
            problem.problem_type,
            "https://modeled-information-format.github.io/mif-rs/references/errors/tokenize-failure/v1"
        );
        assert_eq!(problem.status, 422);
        assert_eq!(
            problem.suggested_fix.unwrap().applicability,
            Applicability::MaybeIncorrect
        );
    }

    #[test]
    fn read_to_string_wraps_a_missing_file_as_a_read_file_variant() {
        let path = std::path::Path::new("/nonexistent-mif-embed-test-path/config.json");
        let err = super::read_to_string(path).unwrap_err();
        assert!(matches!(err, EmbedError::ReadFile { .. }));
    }

    #[test]
    fn read_wraps_a_missing_file_as_a_read_file_variant() {
        let path = std::path::Path::new("/nonexistent-mif-embed-test-path/model.safetensors");
        let err = super::read(path).unwrap_err();
        assert!(matches!(err, EmbedError::ReadFile { .. }));
    }

    #[test]
    fn distinct_error_variants_map_to_distinct_problem_types() {
        let fetch = EmbedError::Fetch {
            repo: "sentence-transformers/all-MiniLM-L6-v2",
            file: "config.json",
            source: hf_hub::api::sync::ApiError::LockAcquisition(std::path::PathBuf::from(
                "/tmp/lock",
            )),
        }
        .to_problem();
        assert_eq!(
            fetch.problem_type,
            "https://modeled-information-format.github.io/mif-rs/references/errors/model-fetch-failure/v1"
        );
        assert_eq!(fetch.status, 503);
        assert_eq!(fetch.retry_after, Some(30));

        let no_cache = EmbedError::from(mif_core::FoldersError::NoHome {
            variable: "XDG_CACHE_HOME",
        })
        .to_problem();
        assert_eq!(
            no_cache.problem_type,
            "https://modeled-information-format.github.io/mif-rs/references/errors/no-home-folder/v1"
        );
        assert_eq!(no_cache.retry_after, None);
        assert_ne!(fetch.problem_type, no_cache.problem_type);
    }

    // `cargo test` runs tests in parallel threads within one process. Every
    // test below that calls `Embedder::load()` races the others to download
    // and lock the same model blob on a cold cache — `hf-hub`'s lock
    // acquisition is not reliably concurrent across platforms. Warming the
    // cache once, serialized through `Once`, means every real
    // `Embedder::load()` call below hits an already-populated cache and
    // never contends on the download lock.
    fn warm_embedding_model_cache() {
        static ONCE: std::sync::Once = std::sync::Once::new();
        ONCE.call_once(|| {
            let _ = Embedder::load();
        });
    }

    #[test]
    fn embedder_debug_output_names_the_type_without_dumping_internal_fields() {
        warm_embedding_model_cache();
        let embedder = match Embedder::load() {
            Ok(embedder) => embedder,
            Err(err) => {
                assert_ne!(
                    std::env::var("MIF_MODEL_REQUIRED").as_deref(),
                    Ok("1"),
                    "the embedding model is required and could not be loaded"
                );
                eprintln!("skipping: could not load embedding model: {err}");
                return;
            },
        };

        let debug_output = format!("{embedder:?}");
        assert!(debug_output.starts_with("Embedder"));
        assert!(debug_output.contains("device"));
    }

    #[test]
    fn embed_produces_a_unit_norm_384_dim_vector() {
        warm_embedding_model_cache();
        let embedder = match Embedder::load() {
            Ok(embedder) => embedder,
            Err(err) => {
                assert_ne!(
                    std::env::var("MIF_MODEL_REQUIRED").as_deref(),
                    Ok("1"),
                    "the embedding model is required and could not be loaded"
                );
                eprintln!("skipping: could not load embedding model: {err}");
                return;
            },
        };

        let embedding = match embedder.embed("The quick brown fox jumps over the lazy dog.") {
            Ok(embedding) => embedding,
            Err(err) => {
                assert_ne!(
                    std::env::var("MIF_MODEL_REQUIRED").as_deref(),
                    Ok("1"),
                    "the embedding model is required and could not be run"
                );
                eprintln!("skipping: could not run inference: {err}");
                return;
            },
        };

        assert_eq!(embedding.len(), EMBEDDING_DIM);
        let norm: f32 = embedding.iter().map(|v| v * v).sum::<f32>().sqrt();
        assert!((norm - 1.0).abs() < 1e-3, "expected unit norm, got {norm}");
    }

    #[test]
    fn embed_passages_matches_embed_for_texts_of_different_lengths() {
        warm_embedding_model_cache();
        let embedder = match Embedder::load() {
            Ok(embedder) => embedder,
            Err(err) => {
                assert_ne!(
                    std::env::var("MIF_MODEL_REQUIRED").as_deref(),
                    Ok("1"),
                    "the embedding model is required and could not be loaded"
                );
                eprintln!("skipping: could not load embedding model: {err}");
                return;
            },
        };
        // More texts than one batch holds, of very different lengths, so
        // both padding and batch boundaries are exercised.
        let texts: Vec<String> = (0..20)
            .map(|n| {
                format!(
                    "Passage {n}. {}",
                    "The campaign reaches educators. ".repeat(n % 7)
                )
            })
            .collect();

        let batched = embedder.embed_passages(&texts).unwrap();

        assert_eq!(batched.len(), texts.len());
        for (text, vector) in texts.iter().zip(&batched) {
            let single = embedder.embed(text).unwrap();
            assert_eq!(vector.len(), EMBEDDING_DIM);
            let cosine: f32 = single.iter().zip(vector).map(|(a, b)| a * b).sum();
            assert!(
                cosine > 0.9999,
                "batched vector drifted for {text:?}: {cosine}"
            );
        }
        assert!(embedder.embed_passages::<&str>(&[]).unwrap().is_empty());
    }

    #[test]
    fn token_count_excludes_special_tokens_and_adds_up_across_words() {
        warm_embedding_model_cache();
        let embedder = match Embedder::load() {
            Ok(embedder) => embedder,
            Err(err) => {
                assert_ne!(
                    std::env::var("MIF_MODEL_REQUIRED").as_deref(),
                    Ok("1"),
                    "the embedding model is required and could not be loaded"
                );
                eprintln!("skipping: could not load embedding model: {err}");
                return;
            },
        };

        assert_eq!(embedder.token_count("").unwrap(), 0);
        let whole = embedder.token_count("campaign management").unwrap();
        let parts =
            embedder.token_count("campaign").unwrap() + embedder.token_count("management").unwrap();
        assert_eq!(whole, parts);
    }

    #[test]
    fn embedder_passages_stay_within_the_passage_token_limit() {
        warm_embedding_model_cache();
        let embedder = match Embedder::load() {
            Ok(embedder) => embedder,
            Err(err) => {
                assert_ne!(
                    std::env::var("MIF_MODEL_REQUIRED").as_deref(),
                    Ok("1"),
                    "the embedding model is required and could not be loaded"
                );
                eprintln!("skipping: could not load embedding model: {err}");
                return;
            },
        };
        let body = "Campaign planning covers email, web, events, and paid media. ".repeat(120);
        let document = serde_json::json!({
            "title": "Capability record: C04.02 Campaign Management",
            "entity": { "name": "Campaign Management", "definition": "The ability to run campaigns" },
            "content": format!("## Scope\n\n{body}"),
        });

        let passages = embedder.passages(&document);

        assert!(passages.len() > 3);
        for passage in &passages {
            let tokens = embedder.token_count(&passage.text).unwrap();
            assert!(
                tokens <= super::passages::PASSAGE_MAX_TOKENS,
                "{tokens} tokens"
            );
        }
    }

    #[test]
    fn embed_document_embeds_the_summary_first_and_every_section() {
        warm_embedding_model_cache();
        let embedder = match Embedder::load() {
            Ok(embedder) => embedder,
            Err(err) => {
                assert_ne!(
                    std::env::var("MIF_MODEL_REQUIRED").as_deref(),
                    Ok("1"),
                    "the embedding model is required and could not be loaded"
                );
                eprintln!("skipping: could not load embedding model: {err}");
                return;
            },
        };
        let document = serde_json::json!({
            "title": "Campaign Management",
            "entity": { "definition": "The ability to plan and run campaigns" },
            "content": "## Scope\n\nEmail and events.\n\n## Owner\n\nMarketing.",
        });

        let stored = embedder.embed_document(&document).unwrap();

        let headings: Vec<_> = stored.iter().map(|p| p.heading.as_deref()).collect();
        assert_eq!(headings, vec![None, Some("Scope"), Some("Owner")]);
        let summary = embedder
            .embed("Campaign Management\nThe ability to plan and run campaigns")
            .unwrap();
        let cosine: f32 = summary
            .iter()
            .zip(&stored[0].vector)
            .map(|(a, b)| a * b)
            .sum();
        assert!(cosine > 0.9999, "summary vector drifted: {cosine}");
        // A document with no text still yields its one summary passage.
        assert_eq!(
            embedder
                .embed_document(&serde_json::json!({}))
                .unwrap()
                .len(),
            1
        );
    }
}
