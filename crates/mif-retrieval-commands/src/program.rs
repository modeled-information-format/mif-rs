//! What a program does around a command: how it starts, and how it ends.

use std::io::Write;
use std::process::{Command as Process, ExitCode};

use mif_problem::ToProblem;
use mif_retrieval_models::THREADS_VARIABLE;

/// Starts this program again with [`THREADS_VARIABLE`] set, unless it is, and
/// returns how that went. The search models are about twice as fast with it,
/// and a program cannot safely set a variable for itself.
///
/// Call it before anything is read or written: on Unix, the new program takes the
/// place of this one, with the same arguments. When this returns nothing, go on.
#[must_use]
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

/// Prints what a command returned, in the way of `mif-retrieval`: an answer as
/// it is, and an error as one line on standard error. Returns the exit code.
pub fn finish<E: ToProblem>(result: Result<String, E>) -> ExitCode {
    match result {
        Ok(answer) => {
            if write!(std::io::stdout(), "{answer}").is_ok() {
                ExitCode::SUCCESS
            } else {
                ExitCode::FAILURE
            }
        },
        Err(error) => {
            let _ = writeln!(std::io::stderr(), "Error: {error}");
            ExitCode::from(error.to_problem().exit_code.unwrap_or(1))
        },
    }
}
