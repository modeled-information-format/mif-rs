//! The `mif-retrieval` binary.

mod acceptance;
mod calibrate;
mod entities;
mod eval;
mod graph;
mod index;
mod log;
mod open;
mod run;
mod search;
mod serve;
mod settings;

use std::io::Write;
use std::process::{Command as Process, ExitCode};

use clap::{Parser, Subcommand};
use mif_problem::ToProblem;
use mif_retrieval_models::THREADS_VARIABLE;

/// Hybrid and graph retrieval over MIF documents.
#[derive(Debug, Parser)]
#[command(name = "mif-retrieval", version, about)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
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
    /// Evaluation: gold sets, arms, and gates.
    #[command(subcommand)]
    Eval(eval::EvalCommand),
}

/// Starts this program again with [`THREADS_VARIABLE`] set, unless it is, and
/// returns how that went. The search models are about twice as fast with it,
/// and a program cannot safely set a variable for itself.
fn with_threads_set() -> Option<ExitCode> {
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

fn main() -> ExitCode {
    if let Some(code) = with_threads_set() {
        return code;
    }
    log::quiet_panics();
    let result = match Cli::parse().command {
        Command::Index(args) => args.run().map_err(|e| (e.to_string(), e.to_problem())),
        Command::Search(args) => args.run().map_err(|e| (e.to_string(), e.to_problem())),
        Command::Impact(args) => args.run().map_err(|e| (e.to_string(), e.to_problem())),
        Command::Connect(args) => args.run().map_err(|e| (e.to_string(), e.to_problem())),
        Command::Changes(args) => args.run().map_err(|e| (e.to_string(), e.to_problem())),
        Command::Gaps(args) => args.run().map_err(|e| (e.to_string(), e.to_problem())),
        Command::Serve(args) => args.run().map_err(|e| (e.to_string(), e.to_problem())),
        Command::Entities(command) => command.run().map_err(|e| (e.to_string(), e.to_problem())),
        Command::Eval(command) => command.run().map_err(|e| (e.to_string(), e.to_problem())),
    };
    match result {
        Ok(report) => {
            if write!(std::io::stdout(), "{report}").is_ok() {
                ExitCode::SUCCESS
            } else {
                ExitCode::FAILURE
            }
        },
        Err((error, problem)) => {
            let code = problem.exit_code.unwrap_or(1);
            let _ = writeln!(std::io::stderr(), "Error: {error}");
            ExitCode::from(code)
        },
    }
}
