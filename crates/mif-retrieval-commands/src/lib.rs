//! The commands of `mif-retrieval`, for every program that offers them.

mod entities;
mod graph;
mod index;
mod log;
mod open;
mod search;
mod serve;
mod settings;

use std::process::{Command as Process, ExitCode};

use clap::Subcommand;
use mif_retrieval_models::THREADS_VARIABLE;

pub use crate::log::quiet_panics;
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
    /// Runs the command, and returns what it prints.
    ///
    /// # Errors
    ///
    /// Fails when the command does.
    pub fn run(self) -> Result<String, CommandError> {
        match self {
            Self::Index(args) => args.run(),
            Self::Search(args) => args.run(),
            Self::Impact(args) => args.run(),
            Self::Connect(args) => args.run(),
            Self::Changes(args) => args.run(),
            Self::Gaps(args) => args.run(),
            Self::Serve(args) => args.run(),
            Self::Entities(command) => command.run(),
        }
    }
}

/// Starts this program again with [`THREADS_VARIABLE`] set, unless it is, and
/// returns how that went. The search models are about twice as fast with it,
/// and a program cannot safely set a variable for itself.
pub fn with_threads_set() -> Option<ExitCode> {
    if std::env::var_os(THREADS_VARIABLE).is_some() {
        return None;
    }
    let mut again = Process::new(std::env::current_exe().ok()?);
    again
        .args(std::env::args_os().skip(1))
        .env(THREADS_VARIABLE, "1");
    run(again)
}

/// Puts `program` in the place of this one. Returns only when it cannot be
/// started, and then this one carries on, if slower.
#[cfg(unix)]
fn run(mut program: Process) -> Option<ExitCode> {
    let _ = std::os::unix::process::CommandExt::exec(&mut program);
    None
}

/// Runs `program` and passes its exit code on.
#[cfg(not(unix))]
fn run(mut program: Process) -> Option<ExitCode> {
    let code = program.status().ok()?.code().unwrap_or(1);
    Some(ExitCode::from(u8::try_from(code).unwrap_or(1)))
}
