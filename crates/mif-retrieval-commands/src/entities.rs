//! `mif-retrieval entities`.

use std::collections::BTreeMap;
use std::fmt::Write;
use std::fs::File;
use std::path::PathBuf;

use clap::{Args, Subcommand};
use mif_retrieval_core::{Evidence, Instant, Merge, MergeStatus};
use mif_retrieval_ingest::{Decision, called, decide};
use mif_retrieval_store::Index;
use serde::Serialize;

use crate::index::wait_for_turn;
use crate::options::Options;
use crate::settings::{CommandError, as_json, must_be_indexed};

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
    /// Write the answer as JSON: the merges with their identifiers, both
    /// entities of each, and why they may be one.
    #[arg(long)]
    json: bool,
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
    /// The index, and the turn to change it, which a server may have to finish first.
    fn open(self, options: &Options) -> Result<(Index, Option<File>), CommandError> {
        let (folders, config) = options.configuration(self.config.as_deref())?;
        let file = config.named_or_of(self.index, &folders, self.root.as_deref())?;
        must_be_indexed(&file)?;
        let turn = wait_for_turn(&file);
        Ok((Index::open(&file)?, turn))
    }
}

impl EntitiesCommand {
    pub fn run(self, options: &Options) -> Result<String, CommandError> {
        match self {
            Self::Merges(place) => {
                let json = options.json(place.json);
                let (mut index, _turn) = place.open(options)?;
                let writer = index.writer()?;
                let (merges, names) = (writer.merges()?, called(&writer.entities()?));
                if json {
                    let merges = merges.iter().map(|m| MergeAnswer::of(m, &names));
                    return as_json(&MergesAnswer {
                        merges: merges.collect(),
                    });
                }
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
        let json = options.json(self.place.json);
        let (mut index, _turn) = self.place.open(options)?;
        let merge = decide(&mut index, &self.merge_id, decision, Instant::now())?;
        let names = called(&index.writer()?.entities()?);
        if json {
            return as_json(&MergeAnswer::of(&merge, &names));
        }
        Ok(described(&merge, &names))
    }
}

/// What `entities merges` answers in JSON.
#[derive(Debug, Serialize)]
struct MergesAnswer<'a> {
    merges: Vec<MergeAnswer<'a>>,
}

/// A merge in JSON.
#[derive(Debug, Serialize)]
struct MergeAnswer<'a> {
    merge_id: &'a str,
    status: MergeStatus,
    /// The entity that stands for both when the merge is accepted.
    kept: EntityAnswer<'a>,
    /// The other.
    merged: EntityAnswer<'a>,
    evidence: &'a Evidence,
}

#[derive(Debug, Serialize)]
struct EntityAnswer<'a> {
    urn: &'a str,
    /// Null when no document names it any more.
    name: Option<&'a str>,
}

impl<'a> MergeAnswer<'a> {
    fn of(merge: &'a Merge, names: &'a BTreeMap<String, String>) -> Self {
        let entity = |urn: &'a str| EntityAnswer {
            urn,
            name: names.get(urn).map(String::as_str),
        };
        Self {
            merge_id: &merge.merge_id,
            status: merge.status,
            kept: entity(&merge.kept),
            merged: entity(&merge.merged),
            evidence: &merge.evidence,
        }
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

#[cfg(test)]
mod tests {
    use clap::Parser;
    use mif_problem::OutputFormat;
    use serde_json::{Value, json};

    use super::*;
    use crate::index::tests::indexed;

    #[derive(Parser)]
    struct Program {
        #[command(subcommand)]
        command: EntitiesCommand,
    }

    /// A server that updates the index holds it for longer than `SQLite` waits.
    #[test]
    fn a_command_waits_for_an_update_that_is_running() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("kb.db");
        drop(Index::open(&file).unwrap());
        let held = wait_for_turn(&file).unwrap();
        let named = file.to_str().unwrap().to_string();
        let command = std::thread::spawn(move || {
            let arguments = ["entities", "merges", "--index", &named];
            let command = Program::parse_from(arguments).command;
            command.run(&Options::default()).unwrap()
        });
        std::thread::sleep(std::time::Duration::from_millis(300));
        assert!(!command.is_finished());
        drop(held);
        assert_eq!(command.join().unwrap(), "No two entities look like one.\n");
    }

    #[test]
    fn a_merge_is_answered_in_json_too() {
        let folder = std::env::temp_dir().join(format!("mif-merges-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        let (root, file) = (folder.join("kb"), folder.join("kb.db"));
        std::fs::create_dir_all(&root).unwrap();
        let write = |n: u8| {
            let text = format!(
                "---\nid: 00000000-0000-4000-8000-00000000000{n}\ntype: semantic\n\
                 created: 2026-01-01T00:00:00Z\ntitle: Tape\nentity:\n  name: Tape\n  \
                 entity_type: tool\n---\n\n# Tape\n\nIt is number {n}.\n"
            );
            std::fs::write(root.join(format!("{n}.md")), text).unwrap();
        };
        let run = |options: &Options, arguments: &[&str]| {
            let place = ["--index", file.to_str().unwrap()];
            let all = [&["entities"], arguments, &place].concat();
            Program::parse_from(all).command.run(options).unwrap()
        };
        let read = |text: String| serde_json::from_str::<Value>(&text).unwrap();
        let (plain, json) = (
            Options::default(),
            Options {
                format: Some(OutputFormat::Json),
                ..Options::default()
            },
        );

        write(1);
        indexed(&root, &file, false).unwrap();
        let none = json!({"merges": []});
        assert_eq!(read(run(&json, &["merges"])), none);
        assert_eq!(read(run(&plain, &["merges", "--json"])), none);

        write(2);
        indexed(&root, &file, false).unwrap();
        let list = read(run(&json, &["merges"]));
        let merge = &list["merges"][0];
        let id = merge["merge_id"].as_str().unwrap();
        let tape = |n: u8| {
            let urn = format!("urn:mif:00000000-0000-4000-8000-00000000000{n}");
            json!({"urn": urn, "name": "Tape"})
        };
        let of = |status: &str| {
            json!({"merge_id": id, "status": status, "kept": tape(1), "merged": tape(2),
                   "evidence": {"alias": "tape"}})
        };
        assert_eq!(list, json!({"merges": [of("proposed")]}));
        assert_eq!(read(run(&json, &["accept", id])), of("accepted"));
        assert_eq!(
            read(run(&plain, &["unmerge", id, "--json"])),
            of("reversed")
        );
        let line = run(&plain, &["merges"]);
        std::fs::remove_dir_all(&folder).unwrap();
        assert!(line.contains(" reversed: 'Tape' (urn:mif:"), "{line}");
    }
}
