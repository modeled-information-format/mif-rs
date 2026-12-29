//! Problem types of the search models.

use mif_problem::{ProblemDetails, ProblemMeta, ToProblem};

/// An error from loading or running a search model.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum ModelError {
    /// `models.toml` cannot be used.
    #[error("models.toml: {0}")]
    Config(String),
    /// The folder to keep models in is not known.
    #[error("the folder to keep models in is not known: {0}")]
    NoCacheDir(#[source] mif_core::FoldersError),
    /// A file is neither cached nor could be downloaded.
    #[error("cannot fetch '{file}' of {model}: {source}")]
    Fetch {
        /// The model.
        model: String,
        /// The file.
        file: String,
        /// The cause.
        source: Box<hf_hub::api::sync::ApiError>,
    },
    /// A file of the model is not what it should be.
    #[error("'{file}' of {model} cannot be used: {reason}")]
    File {
        /// The model.
        model: String,
        /// The file.
        file: String,
        /// The cause.
        reason: String,
    },
    /// The weights are not those of the architecture that was to load them.
    #[error(
        "the weights of {model} are not those this release expects; missing: {}; unexpected: {}",
        list(missing),
        list(unexpected)
    )]
    TensorNames {
        /// The model.
        model: String,
        /// Names the architecture asks for that the file does not have.
        missing: Vec<String>,
        /// Names in the file that the architecture does not ask for.
        unexpected: Vec<String>,
    },
    /// A text could not be split into tokens.
    #[error("cannot tokenize the text: {0}")]
    Tokenize(String),
    /// The computation failed.
    #[error("the model failed: {0}")]
    Inference(#[from] candle_core::Error),
    /// The phase 0 embedder failed.
    #[error(transparent)]
    MiniLm(#[from] mif_embed::EmbedError),
}

/// The first few of `names`, and how many more there are.
fn list(names: &[String]) -> String {
    const SHOWN: usize = 5;
    let shown = names.iter().take(SHOWN).cloned().collect::<Vec<_>>();
    match names.len() {
        0 => "none".to_string(),
        n if n > SHOWN => format!("{} and {} more", shown.join(", "), n - SHOWN),
        _ => shown.join(", "),
    }
}

impl ToProblem for ModelError {
    fn to_problem(&self) -> ProblemDetails {
        let (slug, title, status) = match self {
            Self::Config(_) => (
                "mif-retrieval-models-config",
                "Model configuration is not usable",
                400,
            ),
            Self::NoCacheDir(_) => ("mif-retrieval-models-no-cache-dir", "No cache folder", 500),
            Self::Fetch { .. } => ("mif-retrieval-models-fetch", "Model cannot be fetched", 503),
            Self::File { .. } | Self::TensorNames { .. } => (
                "mif-retrieval-models-files",
                "Model files are not usable",
                500,
            ),
            Self::Tokenize(_) | Self::Inference(_) | Self::MiniLm(_) => {
                ("mif-retrieval-models-failed", "Model failed", 500)
            },
        };
        ProblemMeta {
            slug,
            version: "v1",
            title,
            status,
            exit_code: 2,
        }
        .into_details(env!("CARGO_PKG_NAME"), self.to_string())
    }
}
