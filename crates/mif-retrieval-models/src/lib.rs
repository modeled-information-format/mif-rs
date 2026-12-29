//! The search models of mif-retrieval, which run locally in candle.
//!
//! An [`Embedder`] turns text into vectors and a [`Reranker`] scores how well
//! a passage answers a question. Neither generates text. [`Models`] says which
//! ones there are and at which revision, and loads them.

mod checkpoint;
mod error;
mod gte;
mod minilm;
mod models;
mod qwen3;
mod workers;

pub use error::ModelError;
pub use gte::GteModernBert;
pub use minilm::{MiniLm, MiniLmCrossEncoder};
pub use models::{EmbedderEntry, ModelId, Models, RerankerEntry};
pub use qwen3::Qwen3Reranker;
pub use workers::THREADS_VARIABLE;

/// Turns text into vectors whose closeness is closeness of meaning.
pub trait Embedder: Send + Sync {
    /// The repository and revision of the model.
    fn id(&self) -> &ModelId;

    /// The length of a vector.
    fn dims(&self) -> usize;

    /// The number of tokens in `text`, without the ones the model adds.
    fn count_tokens(&self, text: &str) -> usize;

    /// The vectors of passages, in their order, each of length 1.
    fn embed_passages(&self, texts: &[&str]) -> Result<Vec<Vec<f32>>, ModelError>;

    /// The vector of a question, of length 1.
    fn embed_query(&self, text: &str) -> Result<Vec<f32>, ModelError>;
}

/// Scores how well passages answer a question.
pub trait Reranker: Send + Sync {
    /// The repository and revision of the model.
    fn id(&self) -> &ModelId;

    /// The score of each passage from 0 to 1, in their order; higher is better.
    /// Scores of different rerankers cannot be compared.
    fn score(&self, query: &str, passages: &[&str]) -> Result<Vec<f32>, ModelError>;
}
