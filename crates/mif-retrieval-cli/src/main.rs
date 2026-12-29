//! The `mif-retrieval` binary.

mod acceptance;
mod calibrate;
mod eval;
mod run;

use std::process::ExitCode;

use clap::{Parser, Subcommand};
use mif_retrieval_commands::{Options, finish, quiet_panics, with_threads_set};

/// Hybrid and graph retrieval over MIF documents.
#[derive(Debug, Parser)]
#[command(name = "mif-retrieval", version, about)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    // Those that other programs may offer too.
    #[command(flatten)]
    Shared(mif_retrieval_commands::Command),
    /// Evaluation: gold sets, arms, and gates.
    ///
    /// For those who work on mif-retrieval itself. These commands read the data of
    /// the evaluation, which is in the folder `eval` of the repository of mif-rs and
    /// not in the installed program: run them at the root of a clone, or name the
    /// folder with `--eval-dir`.
    #[command(subcommand)]
    Eval(eval::EvalCommand),
}

fn main() -> ExitCode {
    if let Some(code) = with_threads_set() {
        return code;
    }
    quiet_panics();
    match Cli::parse().command {
        Command::Shared(command) => finish(command.run(&Options::default())),
        Command::Eval(command) => finish(command.run()),
    }
}
