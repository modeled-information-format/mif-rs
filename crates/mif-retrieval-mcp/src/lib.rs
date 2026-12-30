//! The mif-retrieval Model Context Protocol (MCP) server over standard input
//! and output.
//!
//! An [`Engine`] answers the eleven tools for one principal, from one index,
//! and [`serve_stdio`] lets an MCP client call them. The server has resources,
//! prompts, a skill, a view, and events beside the tools. Everything that comes from
//! a document is under the `untrusted` key of an answer.

mod answer;
mod args;
mod ask;
mod claims;
mod complete;
mod concept;
mod concepts;
mod engine;
mod entity;
mod envelope;
mod error;
mod events;
mod gaps;
mod impact;
mod namesakes;
mod pages;
mod pointer;
mod prompts;
mod question;
mod relations;
mod resources;
mod search;
mod server;
mod skill;
mod subscribe;
mod tool;
mod updates;
mod view;

pub use engine::{Engine, Settings, Watch};
pub use error::{Refusal, ServeError, ToolError};
pub use server::serve_stdio;
pub use updates::{UpdateState, Updates};
