//! `mif-retrieval eval acceptance`.

use std::path::{Path, PathBuf};
use std::process::Command;

use clap::Args;
use mif_retrieval_core::Instant;
use mif_retrieval_eval::{
    Acceptance, EvalError, GoldLock, RunReport, Served, Split, UseCase, read_gold, serve_and_ask,
    write_file,
};
use mif_retrieval_ingest::source_commit;

use crate::eval::gold_file;

#[derive(Debug, Args)]
pub struct AcceptanceArgs {
    /// An index to serve and ask, with the name of its corpus in the lock. May
    /// be repeated.
    #[arg(long, required = true, value_name = "NAME=INDEX", value_parser = named)]
    served: Vec<(String, PathBuf)>,
    /// What `eval run --report` wrote, to take into the report. May be repeated.
    #[arg(long, value_name = "FILE")]
    run: Vec<PathBuf>,
    /// Write the report here, as JSON and, beside it, as Markdown.
    #[arg(long, value_name = "FILE")]
    report: PathBuf,
    /// The folder holding `gold.lock` and `gold/`.
    #[arg(long, default_value = "eval")]
    eval_dir: PathBuf,
}

fn named(text: &str) -> Result<(String, PathBuf), String> {
    let (name, file) = text.split_once('=').ok_or("write it as NAME=INDEX")?;
    Ok((name.to_string(), file.into()))
}

impl AcceptanceArgs {
    /// Writes the report, and fails when a gate did.
    pub fn run(self) -> Result<String, EvalError> {
        let lock = GoldLock::load(&self.eval_dir.join("gold.lock"))?;
        let serve = |(name, index): &(String, PathBuf)| self.ask(&lock, name, index);
        let served = self.served.iter().map(serve).collect::<Result<_, _>>()?;
        let acceptance = Acceptance {
            date: Instant::now().to_string().chars().take(10).collect(),
            commit: commit(),
            machine: format!("{} {}", std::env::consts::OS, std::env::consts::ARCH),
            served,
            runs: self
                .run
                .iter()
                .map(|file| read(file))
                .collect::<Result<_, _>>()?,
        };
        let json = serde_json::to_vec_pretty(&acceptance);
        let json = json.map_err(|e| EvalError::Config(e.to_string()))?;
        let text = acceptance.to_markdown();
        write_file(&self.report, &json)?;
        write_file(&self.report.with_extension("md"), text.as_bytes())?;
        let failed = acceptance.failed();
        if failed.is_empty() {
            return Ok(text);
        }
        Err(EvalError::Gate(failed.join("; ")))
    }

    fn ask(&self, lock: &GoldLock, name: &str, index: &Path) -> Result<Served, EvalError> {
        let locked = lock.corpus(name)?;
        let mut items = read_gold(&gold_file(&self.eval_dir, name, locked))?;
        items.retain(|item| item.split == Split::HeldOut);
        let program = std::env::current_exe().map_err(|source| EvalError::Io {
            path: "this program".to_string(),
            source,
        })?;
        serve_and_ask(&UseCase {
            name,
            program: &program,
            index,
            items: &items,
            now: locked.now,
        })
    }
}

fn read(file: &Path) -> Result<RunReport, EvalError> {
    let path = || file.display().to_string();
    let text = std::fs::read(file).map_err(|source| EvalError::Io {
        path: path(),
        source,
    })?;
    serde_json::from_slice(&text).map_err(|e| EvalError::Config(format!("'{}': {e}", path())))
}

/// The commit of this folder, when it is a checkout, and whether files differ
/// from it.
fn commit() -> Option<String> {
    let commit = source_commit(Path::new("."))?;
    let status = Command::new("git").args(["status", "--porcelain"]).output();
    let clean = status.is_ok_and(|out| out.status.success() && out.stdout.is_empty());
    Some(if clean {
        commit
    } else {
        format!("{commit} and changes")
    })
}
