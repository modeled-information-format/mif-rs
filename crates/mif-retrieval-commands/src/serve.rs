//! `mif-retrieval serve`.

use clap::Args;
use mif_retrieval_core::Instant;
use mif_retrieval_mcp::{Engine, Settings, UpdateState, Updates, serve_stdio};

use crate::log::{Log, LogArgs};
use crate::open::OpenArgs;
use crate::options::Options;
use crate::settings::CommandError;
use crate::update::{UpdateMode, Updater};

#[derive(Debug, Args)]
pub struct ServeArgs {
    #[command(flatten)]
    open: OpenArgs,
    /// Serve over standard input and output, for a client that starts this
    /// program itself.
    #[arg(long, required = true)]
    stdio: bool,
    /// When to update the index, in the way that the command `index` last did
    /// [default: the configuration file's `update`, or else start].
    #[arg(long, value_name = "WHEN")]
    update: Option<UpdateMode>,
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
        let (has_root, has_index) = self.open.names();
        let mode = match self.update {
            Some(mode) if !has_root && mode != UpdateMode::Off => {
                return Err(CommandError::Settings(
                    "--update needs the folder of the bundle; name it before the options"
                        .to_string(),
                ));
            },
            Some(mode) => mode,
            // An answer that is to come out the same needs the same index.
            None if self.now.is_some() => UpdateMode::Off,
            None => config.update.unwrap_or_default(),
        };
        let updates = Updates::default();
        let bundle = match mode {
            UpdateMode::Off => None,
            // The index answers without the folder, which may be on a drive that is away.
            _ if has_index => self.open.bundle().unwrap_or_else(|_| {
                // Stays until the server starts again: nothing looks for the folder.
                updates.set(Some(UpdateState::NotPossible), None);
                None
            }),
            _ => self.open.bundle()?,
        };
        let opened = self.open.open(&folders, &config)?;
        let keeper = bundle.map(|root| Updater {
            root,
            file: opened.file.clone(),
            options: options.clone(),
            log: log.clone(),
            updates: updates.clone(),
        });
        let engine = Engine::new(Settings {
            file: opened.file,
            who: opened.who,
            embedder: opened.embedder,
            reranking: opened.reranking,
            routing: opened.routing,
            calibration: opened.calibration,
            now: self.now,
            updates,
            log: Box::new(move |event| log.write(event)),
        })?;
        if let Some(keeper) = keeper {
            let failed = |e| CommandError::Settings(format!("no thread for updates: {e}"));
            keeper.start(mode).map_err(failed)?;
        }
        serve_stdio(engine)?;
        Ok(String::new())
    }
}
