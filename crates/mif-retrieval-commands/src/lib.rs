//! The commands of `mif-retrieval`, for every program that offers them.
//!
//! [`Command`] is a set of subcommands for `clap`. A program flattens it into its
//! own, runs what was asked for with [`Options`], and prints what comes back. No
//! command prints an answer or ends the process itself. Two things of a command
//! do not come back: what it logs, and what `serve` writes to its client.
//!
//! `index` and `serve` replace the panic hook of the process (see
//! [`std::panic::set_hook`]) unless their log is off, and do not put the earlier one
//! back: a panic is then logged without its message, which may quote a document. This
//! suits a program that ends after one command. A program that goes on sets its own
//! hook again.
//!
//! Only a program may depend on this crate, because it holds command-line code
//! ([ADR-027](https://modeled-information-format.github.io/mif-rs/adr/adr-027-merge-mif-retrieval-into-mif-rs/)).
//!
//! # Examples
//!
//! ```rust
//! use clap::Parser;
//! use mif_problem::ToProblem;
//! use mif_retrieval_commands::{Command, Options};
//!
//! #[derive(Parser)]
//! struct Program {
//!     #[command(subcommand)]
//!     command: Command,
//! }
//!
//! let program = Program::parse_from(["program", "search", "no-such-folder", "What is new?"]);
//! let error = program.command.run(&Options::default()).unwrap_err();
//! assert_eq!(error.to_problem().exit_code, Some(2));
//! ```

mod entities;
mod graph;
mod index;
mod log;
mod open;
mod options;
mod program;
mod search;
mod serve;
mod settings;
mod update;

use clap::Subcommand;

pub use crate::log::quiet_panics;
pub use crate::options::Options;
pub use crate::program::{finish, with_threads_set};
pub use crate::settings::CommandError;

/// A command.
#[derive(Debug, Subcommand)]
pub enum Command {
    /// Bring the index of a bundle up to date with its documents.
    Index(index::IndexArgs),
    /// Search the index of a bundle.
    Search(search::SearchArgs),
    /// What the other documents say of one document: what a change to it
    /// touches, conflicts first.
    Impact(graph::ImpactArgs),
    /// How two documents are connected: by relationships, and by the lines
    /// that are about both.
    Connect(graph::ConnectArgs),
    /// What was created, changed, replaced, and ended in a period.
    Changes(graph::ChangesArgs),
    /// What the documents lack: relationships declared on one side only,
    /// targets that are no document, and what documents of a type usually
    /// have.
    Gaps(graph::GapsArgs),
    /// Serve the index of a bundle to an agent, over the Model Context
    /// Protocol.
    Serve(serve::ServeArgs),
    /// Entities that may be one: list, accept, and take back.
    #[command(subcommand)]
    Entities(entities::EntitiesCommand),
}

impl Command {
    /// Runs the command as `options` say, and returns its answer, with a line
    /// break at the end. The answer of `serve`, once its client has left, is
    /// empty.
    ///
    /// `index` and `serve` replace the panic hook of the process for good, unless
    /// their log is off.
    ///
    /// # Errors
    ///
    /// Returns why the command failed, which is also a problem
    /// ([`mif_problem::ToProblem`]) with an exit code.
    pub fn run(self, options: &Options) -> Result<String, CommandError> {
        options.use_cache_dir()?;
        match self {
            Self::Index(args) => args.run(options),
            Self::Search(args) => args.run(options),
            Self::Impact(args) => args.run(options),
            Self::Connect(args) => args.run(options),
            Self::Changes(args) => args.run(options),
            Self::Gaps(args) => args.run(options),
            Self::Serve(args) => args.run(options),
            Self::Entities(command) => command.run(options),
        }
    }
}
