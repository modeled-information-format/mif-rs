//! `mif-cli retrieval`: the commands of `mif-retrieval`, with the global options,
//! the errors, and the exit codes of this program.

use std::process::ExitCode;

use mif_problem::OutputFormat;
use mif_retrieval_commands::{Command, Options, quiet_panics, with_threads_set};

/// Runs `command`, prints its answer as it is, and returns the exit code.
/// `format` is how an error is written.
///
/// On Unix this may start the program again: see [`with_threads_set`].
pub fn run(command: Command, options: &Options, format: OutputFormat) -> ExitCode {
    if let Some(code) = with_threads_set() {
        return code;
    }
    quiet_panics();
    match command.run(options) {
        // `serve` answers nothing here: it has written to its client.
        Ok(answer) => crate::finish(crate::print(format_args!("{answer}")), format),
        Err(error) => crate::finish(Err(error), format),
    }
}
