//! `mif-retrieval serve`.

use clap::Args;
use mif_retrieval_core::Instant;
use mif_retrieval_mcp::{Engine, Settings, serve_stdio};

use crate::log::{Log, LogArgs};
use crate::open::OpenArgs;
use crate::options::Options;
use crate::settings::CommandError;

#[derive(Debug, Args)]
pub struct ServeArgs {
    #[command(flatten)]
    open: OpenArgs,
    /// Serve over standard input and output, for a client that starts this
    /// program itself.
    #[arg(long, required = true)]
    stdio: bool,
    /// Answer as if it were this instant, so that a run can be repeated.
    #[arg(long, hide = true, value_name = "INSTANT")]
    now: Option<Instant>,
    #[command(flatten)]
    log: LogArgs,
}

impl ServeArgs {
    /// Serves until the client leaves.
    pub fn run(self, options: &Options) -> Result<String, CommandError> {
        let (folders, mut config) = self.open.configuration(options)?;
        let log = Log::open(self.log, std::mem::take(&mut config.log))?;
        log.take_panics();
        let opened = self.open.open(&folders, &config)?;
        let engine = Engine::new(Settings {
            file: opened.file,
            who: opened.who,
            embedder: opened.embedder,
            reranking: opened.reranking,
            routing: opened.routing,
            calibration: opened.calibration,
            now: self.now,
            log: Box::new(move |event| log.write(event)),
        })?;
        serve_stdio(engine)?;
        Ok(String::new())
    }
}
