//! The mif-retrieval pipeline.
//!
//! [`Searcher`] ranks the documents that a principal may see for a question,
//! by words and by meaning, among those that hold at an instant
//! ([`date_expression`]), and reranks the best when configured ([`Reranking`]).
//! Where [`Routing`] says so for a question's [`Route`], the graph that the
//! documents make with their relationships is a third ranking ([`Walk`]). The documents
//! that are related to what a question names, and of the kind that it asks for,
//! then come first.
//! [`assemble`] puts together what an agent reads of the documents found.

mod asked;
mod block;
mod context;
mod dates;
mod error;
mod hybrid;
mod kept;
mod links;
mod phrases;
mod rerank;
mod route;
mod support;

pub use block::{Shown, WHOLE_CHARS, block};
pub use context::{CONTEXT_TOKENS, MAX_LINES, Piece, Place, assemble};
pub use dates::date_expression;
pub use error::PipelineError;
pub use hybrid::{Candidate, DEPTH, Factors, Found, Mode, Query, Searcher, Trace};
pub use kept::Graphs;
pub use links::Link;
pub use rerank::{Reranked, Reranking};
pub use route::{Plan, Route, Routing, Walk};
