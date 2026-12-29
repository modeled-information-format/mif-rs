//! `mif-retrieval entities`.

use std::collections::BTreeMap;
use std::fmt::Write;
use std::path::PathBuf;

use clap::{Args, Subcommand};
use mif_retrieval_core::{Evidence, Instant, Merge, MergeStatus};
use mif_retrieval_ingest::{Decision, called, decide};
use mif_retrieval_store::Index;

use crate::options::Options;
use crate::settings::{CommandError, must_be_indexed};

#[derive(Debug, Subcommand)]
pub enum EntitiesCommand {
    /// List the entities that may be one, and what was decided of them.
    Merges(Place),
    /// Accept a proposal: the two entities are one from now on.
    Accept(DecideArgs),
    /// Say that the two entities are two: take an accepted merge back, or turn
    /// a proposal down, which is then not made again.
    Unmerge(DecideArgs),
}

/// Which index.
#[derive(Debug, Args)]
pub struct Place {
    /// The folder of the bundle. It may be left out when `--index` names the
    /// index.
    #[arg(required_unless_present = "index")]
    root: Option<PathBuf>,
    /// The index file [default: the one that `index` writes].
    #[arg(long, value_name = "FILE")]
    index: Option<PathBuf>,
    /// The configuration file [default:
    /// $XDG_CONFIG_HOME/mif-retrieval/config.toml, if there is one].
    #[arg(long, value_name = "FILE")]
    config: Option<PathBuf>,
}

#[derive(Debug, Args)]
#[command(allow_missing_positional = true)]
pub struct DecideArgs {
    #[command(flatten)]
    place: Place,
    /// The merge, as `entities merges` lists it.
    merge_id: String,
}

impl Place {
    fn open(self, options: &Options) -> Result<Index, CommandError> {
        let (folders, config) = options.configuration(self.config.as_deref())?;
        let file = config.named_or_of(self.index, &folders, self.root.as_deref())?;
        must_be_indexed(&file)?;
        Ok(Index::open(&file)?)
    }
}

impl EntitiesCommand {
    pub fn run(self, options: &Options) -> Result<String, CommandError> {
        match self {
            Self::Merges(place) => {
                let mut index = place.open(options)?;
                let writer = index.writer()?;
                let (merges, names) = (writer.merges()?, called(&writer.entities()?));
                if merges.is_empty() {
                    return Ok("No two entities look like one.\n".to_string());
                }
                Ok(merges.iter().map(|m| described(m, &names)).collect())
            },
            Self::Accept(args) => args.decide(options, Decision::Accept),
            Self::Unmerge(args) => args.decide(options, Decision::Unmerge),
        }
    }
}

impl DecideArgs {
    fn decide(self, options: &Options, decision: Decision) -> Result<String, CommandError> {
        let mut index = self.place.open(options)?;
        let merge = decide(&mut index, &self.merge_id, decision, Instant::now())?;
        Ok(described(&merge, &called(&index.writer()?.entities()?)))
    }
}

/// One line for `merge`, with the names of the two.
pub fn described(merge: &Merge, names: &BTreeMap<String, String>) -> String {
    let status = match merge.status {
        MergeStatus::Proposed => "proposed",
        MergeStatus::Accepted => "accepted",
        MergeStatus::Reversed => "reversed",
    };
    let mut line = format!(
        "{} {status}: {} is {}",
        merge.merge_id,
        shown(&merge.merged, names),
        shown(&merge.kept, names)
    );
    let _ = match &merge.evidence {
        Evidence::Alias(name) => writeln!(line, " (both are called '{name}')"),
        Evidence::Similarity { cosine, .. } => writeln!(line, " (similarity {cosine:.2})"),
    };
    line
}

/// The entity `urn` with its name, if any document still names it.
pub fn shown(urn: &str, names: &BTreeMap<String, String>) -> String {
    names
        .get(urn)
        .map_or_else(|| urn.to_string(), |name| format!("'{name}' ({urn})"))
}
