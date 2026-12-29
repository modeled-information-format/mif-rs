//! Writing the log: one JSON object per line, to standard error or a file.

use std::fs::File;
use std::io::Write;
use std::panic::PanicHookInfo;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

use clap::{Args, ValueEnum};
use mif_retrieval_core::{Event, Instant, Level};
use serde::Deserialize;

use crate::settings::CommandError;

/// What to log, as an argument or in the configuration file.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, ValueEnum, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LogLevel {
    /// Nothing.
    Off,
    /// Only that the program failed.
    Error,
    /// Also what failed or was left out.
    Warn,
    /// Also what was done.
    #[default]
    Info,
}

impl LogLevel {
    const fn holds(self, level: Level) -> bool {
        match self {
            Self::Off => false,
            Self::Error => matches!(level, Level::Error),
            Self::Warn => matches!(level, Level::Error | Level::Warn),
            Self::Info => true,
        }
    }
}

/// The arguments of a command that logs.
#[derive(Debug, Default, Args)]
pub struct LogArgs {
    /// Write the log to this file, after what is in it [default: the
    /// configuration file's `log.file`, or else standard error].
    #[arg(long, value_name = "FILE")]
    log_file: Option<PathBuf>,
    /// What to log [default: the configuration file's `log.level`, or else
    /// info].
    #[arg(long, value_name = "LEVEL")]
    log_level: Option<LogLevel>,
}

/// The `[log]` table.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LogSettings {
    /// The file to write to.
    pub file: Option<PathBuf>,
    /// What to log.
    pub level: Option<LogLevel>,
}

/// Where events go.
#[derive(Clone)]
pub struct Log {
    level: LogLevel,
    out: Arc<Mutex<Box<dyn Write + Send>>>,
}

impl Log {
    /// The log that the arguments, or else the settings, ask for.
    pub fn open(args: LogArgs, settings: LogSettings) -> Result<Self, CommandError> {
        let out: Box<dyn Write + Send> = match args.log_file.or(settings.file) {
            Some(path) => Box::new(append(&path)?),
            None => Box::new(std::io::stderr()),
        };
        let level = args.log_level.or(settings.level).unwrap_or_default();
        Ok(Self::to(level, out))
    }

    /// A log that is written to `out`.
    pub fn to(level: LogLevel, out: impl Write + Send + 'static) -> Self {
        Self {
            level,
            out: Arc::new(Mutex::new(Box::new(out))),
        }
    }

    /// Writes `event`, when it is of a level that is logged. A log that cannot
    /// be written to stops nothing.
    pub fn write(&self, event: &Event) {
        if !self.level.holds(event.level()) {
            return;
        }
        if let Ok(line) = event.line(Instant::now()) {
            let mut out = self.out.lock().unwrap_or_else(PoisonError::into_inner);
            // In one piece, so that lines of two programs do not mix.
            let _ = out.write_all(format!("{line}\n").as_bytes());
            let _ = out.flush();
        }
    }

    /// Logs a panic from now on, when panics are logged.
    pub fn take_panics(&self) {
        if self.level.holds(Level::Error) {
            let log = self.clone();
            std::panic::set_hook(Box::new(move |panic| log.write(&event_of(panic))));
        }
    }
}

/// Prints only where a panic happens from now on: its message may quote a
/// question or a document.
pub fn quiet_panics() {
    std::panic::set_hook(Box::new(|panic| {
        let (file, line) = place(panic);
        let text = format!("Error: a defect in this program, at {file}:{line}\n");
        let _ = std::io::stderr().write_all(text.as_bytes());
    }));
}

fn append(path: &Path) -> Result<File, CommandError> {
    let mut options = File::options();
    options.append(true).create(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    options
        .open(path)
        .map_err(|e| CommandError::Settings(format!("the log '{}': {e}", path.display())))
}

fn event_of(panic: &PanicHookInfo<'_>) -> Event {
    let (file, line) = place(panic);
    Event::Panic { file, line }
}

fn place(panic: &PanicHookInfo<'_>) -> (String, u32) {
    panic
        .location()
        .map_or_else(Default::default, |at| (in_crate(at.file()), at.line()))
}

/// `file` without the folder that a dependency was built in, which names the
/// user: `serde-1.0.0/src/lib.rs`.
fn in_crate(file: &str) -> String {
    let file = file.replace('\\', "/");
    // Read from the text: a program can hold a path of the system it was built
    // on, and Windows calls one without a drive relative.
    if !file.starts_with('/') && !file.contains(':') {
        return file;
    }
    let crates = file.split_once("/registry/src/").map(|(_, rest)| rest);
    let inside = crates.and_then(|rest| rest.split_once('/'));
    let name = || file.rsplit('/').next().unwrap_or_default();
    inside.map_or_else(name, |(_, inside)| inside).to_string()
}

/// A log that a test can read.
#[cfg(test)]
#[derive(Clone, Default)]
pub struct Memory(Arc<Mutex<Vec<u8>>>);

#[cfg(test)]
impl Memory {
    pub fn text(&self) -> String {
        String::from_utf8(self.0.lock().unwrap().clone()).unwrap()
    }
}

#[cfg(test)]
impl Write for Memory {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().write(bytes)
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use mif_retrieval_core::Scope;

    use super::*;

    #[test]
    fn the_place_of_a_panic_does_not_name_the_user() {
        for (file, logged) in [
            ("crates/a/src/b.rs", "crates/a/src/b.rs"),
            ("crates\\a\\src\\b.rs", "crates/a/src/b.rs"),
            (
                "/home/ann/.cargo/registry/src/index-1/x-1.0/src/y.rs",
                "x-1.0/src/y.rs",
            ),
            (
                "C:\\Users\\ann\\.cargo\\registry\\src\\index-1\\x-1.0\\y.rs",
                "x-1.0/y.rs",
            ),
            ("/home/ann/work/z.rs", "z.rs"),
            ("/rustc/0a1b2c/library/core/src/option.rs", "option.rs"),
            ("\\\\server\\ann\\work\\z.rs", "z.rs"),
        ] {
            assert_eq!(in_crate(file), logged);
        }
    }

    #[test]
    fn a_level_holds_what_is_as_serious() {
        let held = |level: LogLevel| {
            [Level::Error, Level::Warn, Level::Info].map(|event| level.holds(event))
        };
        assert_eq!(held(LogLevel::Off), [false; 3]);
        assert_eq!(held(LogLevel::Error), [true, false, false]);
        assert_eq!(held(LogLevel::Warn), [true, true, false]);
        assert_eq!(held(LogLevel::default()), [true; 3]);
    }

    #[test]
    fn a_panic_is_logged_without_its_message() {
        let memory = Memory::default();
        let before = std::panic::take_hook();
        Log::to(LogLevel::Error, memory.clone()).take_panics();
        let panicked = std::thread::spawn(|| "canary /".parse::<Scope>().unwrap()).join();
        std::panic::set_hook(before);
        assert!(panicked.is_err());
        let log = memory.text();
        assert!(log.contains("\"event\":\"panic\""), "{log}");
        assert!(
            log.contains("src/log.rs") && !log.contains("canary"),
            "{log}"
        );
    }
}
