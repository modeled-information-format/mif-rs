//! The `mif-retrieval` binary.

mod acceptance;
mod calibrate;
mod eval;
mod run;

use std::io::Write;
use std::process::ExitCode;

use clap::{Parser, Subcommand};
use mif_problem::ToProblem;
use mif_retrieval_commands::{quiet_panics, with_threads_set};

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
    #[command(subcommand)]
    Eval(eval::EvalCommand),
}

fn main() -> ExitCode {
    if let Some(code) = with_threads_set() {
        return code;
    }
    quiet_panics();
    let result = match Cli::parse().command {
        Command::Shared(command) => command.run().map_err(|e| (e.to_string(), e.to_problem())),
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
