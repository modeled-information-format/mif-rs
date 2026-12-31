//! `mif-retrieval index`.

use std::collections::BTreeSet;
use std::fmt::Write;
use std::fs::File;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use clap::{Args, ValueEnum};
use globset::{GlobBuilder, GlobSet, GlobSetBuilder};
use mif_ontology::CalibrationConfig;
use mif_problem::ToProblem;
use mif_retrieval_core::{Event, EventId, Instant, Outcome, milliseconds};
use mif_retrieval_ingest::{
    Build, DEFAULT_SCOPES, Extractor, Indexer, NoticeKind, Ontologies, PersonalDataCheck, Reader,
    ScopeRules,
};
use mif_retrieval_store::Index;
use serde::{Deserialize, Serialize};

use crate::entities::{described, shown};
use crate::log::{Log, LogArgs};
use crate::options::Options;
use crate::settings::{CommandError, Config, Folders, as_json, bundle, models_of, must_exist};

#[derive(Debug, Args)]
pub struct IndexArgs {
    /// The folder of the bundle.
    root: PathBuf,
    /// The index file [default: one per bundle in the
    /// configuration file's `index_dir`, or else in
    /// $XDG_DATA_HOME/mif-retrieval].
    #[arg(long, value_name = "FILE")]
    index: Option<PathBuf>,
    /// The configuration file [default:
    /// $XDG_CONFIG_HOME/mif-retrieval/config.toml, if there is one].
    #[arg(long, value_name = "FILE")]
    config: Option<PathBuf>,
    /// The scope rules [default: $XDG_CONFIG_HOME/mif-retrieval/scopes.toml,
    /// if there is one].
    #[arg(long, value_name = "FILE")]
    scopes: Option<PathBuf>,
    /// The search models [default: the built-in ones].
    #[arg(long, value_name = "FILE")]
    models: Option<PathBuf>,
    /// Leave out the bundle paths that match, as well as those that the
    /// configuration file leaves out. May be repeated.
    #[arg(long, value_name = "GLOB")]
    ignore: Vec<String>,
    /// What to do about personal data [default: the
    /// configuration file's `pii.check`, or else off].
    #[arg(long, value_name = "WHAT")]
    pii_check: Option<PiiCheck>,
    /// Write the report as JSON.
    #[arg(long)]
    json: bool,
    #[command(flatten)]
    log: LogArgs,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum PiiCheck {
    /// Do not look for it.
    Off,
    /// List where it is, and index it.
    Report,
    /// List where it is, and leave out the documents that hold it.
    Block,
}

impl From<PiiCheck> for PersonalDataCheck {
    fn from(check: PiiCheck) -> Self {
        match check {
            PiiCheck::Off => Self::Off,
            PiiCheck::Report => Self::Report,
            PiiCheck::Block => Self::Block,
        }
    }
}

/// What an index is made from and how. The index holds it, so that `serve` can do the
/// same again. It has what the settings say and not where they are: a file that is
/// gone, or another environment, can then not let in what the user kept out. One with a
/// setting that this version does not know is refused for the same reason.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Recipe {
    /// The folder of the bundle, whole.
    pub root: PathBuf,
    /// The globs of paths to leave out.
    pub ignore: Vec<String>,
    /// What to do about personal data.
    pub pii_check: PersonalDataCheck,
    /// The scope rules.
    pub scopes: Rules,
    /// The text of the file of search models; none for the built-in ones.
    pub models: Option<String>,
    /// How sure entity linking must be.
    pub calibration: CalibrationConfig,
}

/// The text of a file with scope rules.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rules {
    /// The file, for messages.
    pub name: String,
    pub text: String,
}

impl Rules {
    /// Reads those in the file `named`, which must be there, or else those in
    /// `folders`, or else takes the built-in ones.
    fn read(named: Option<PathBuf>, folders: &Folders) -> Result<Self, CommandError> {
        let is_named = named.is_some();
        let file = named.map_or_else(|| Ok(folders.config.join("scopes.toml")), must_exist)?;
        let name = file.display().to_string();
        match std::fs::read_to_string(&file) {
            Ok(text) => Ok(Self { name, text }),
            Err(e) if !is_named && e.kind() == ErrorKind::NotFound => Ok(Self {
                name: "the default scope rules".to_string(),
                text: DEFAULT_SCOPES.to_string(),
            }),
            Err(e) => Err(CommandError::Settings(format!("'{name}': {e}"))),
        }
    }
}

impl Recipe {
    /// The globs of paths to leave out.
    pub fn ignored(&self) -> Result<GlobSet, CommandError> {
        ignored(&self.ignore)
    }

    /// Fails when the index `file` has vectors of another embedding model.
    pub fn same_model(&self, file: &Path) -> Result<(), CommandError> {
        let models = models_of(self.models.as_deref())?;
        let model = models.selected_embedder()?.id();
        let index = Index::open_read_only(file)?;
        // How many dimensions the model has is known only once it is loaded.
        let dims = index.index_meta()?.dims.unwrap_or_default();
        Ok(index.check_embedder(&model.repository, &model.revision, dims)?)
    }

    /// Brings the index `file` up to date. The caller holds [`turn`] on it, so
    /// that what is read here is not older than what another run wrote.
    pub fn build(&self, file: &Path) -> Result<Build, CommandError> {
        // Before anything is read: whoever compares takes the build to have what is older.
        let indexed_at = Instant::now();
        let extractor = Extractor {
            scopes: ScopeRules::parse(&self.scopes.text, &self.scopes.name)?,
            ontologies: Ontologies::of_bundle(&self.root)?,
            release: None,
            indexed_at,
        };
        let ignore = self.ignored()?;
        let embedder = models_of(self.models.as_deref())?.load_embedder()?;
        let indexer = Indexer {
            reader: Reader {
                personal_data: self.pii_check,
            },
            extractor,
            embedder: embedder.as_ref(),
            ignore,
            calibration: self.calibration.clone(),
            // A path that is not Unicode cannot be written; the index then says
            // nothing, and is updated by the command alone.
            made_by: serde_json::to_string(self).ok(),
        };
        Ok(indexer.run(&self.root, &mut Index::create(file)?)?)
    }
}

/// The file beside the index `file` that whoever updates it holds locked. The
/// lock ends with the process that has it, and the file stays.
pub fn turn(file: &Path) -> std::io::Result<File> {
    let mut name = file.as_os_str().to_owned();
    name.push(".lock");
    let mut options = File::options();
    options.write(true).create(true).truncate(false);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    options.open(PathBuf::from(name))
}

/// Waits for a server that updates the index `file`, and then keeps others from it
/// for as long as the answer is held. Where there is no folder for the index yet, or
/// files cannot be locked, there is none to wait for, and `SQLite` still keeps two
/// runs apart.
pub fn wait_for_turn(file: &Path) -> Option<File> {
    let turn = turn(file).ok()?;
    turn.lock().ok()?;
    Some(turn)
}

impl IndexArgs {
    pub fn run(mut self, options: &Options) -> Result<String, CommandError> {
        let (folders, mut config) = options.configuration(self.config.as_deref())?;
        let log = Log::open(
            std::mem::take(&mut self.log),
            std::mem::take(&mut config.log),
        )?;
        log.take_panics();
        let json = options.json(self.json);
        let (build, file) = logged(&log, || self.index(&config, &folders))?;
        if json {
            return as_json(&build);
        }
        Ok(describe(&build, &file))
    }

    /// Brings the index up to date, and returns where it is.
    fn index(self, config: &Config, folders: &Folders) -> Result<(Build, PathBuf), CommandError> {
        let root = bundle(&self.root)?;
        let file = config.index_file(self.index.clone(), folders, &root);
        let recipe = self.recipe(root, config, folders)?;
        let _turn = wait_for_turn(&file);
        let build = recipe.build(&file)?;
        Ok((build, file))
    }

    /// What the arguments and the settings say, for the bundle at `root`.
    fn recipe(
        self,
        root: PathBuf,
        config: &Config,
        folders: &Folders,
    ) -> Result<Recipe, CommandError> {
        let named = self.models.as_ref();
        let models = config.models_text(named)?;
        let read = models_of(models.as_deref())?;
        let embedder = &read.selected_embedder()?.id().repository;
        Ok(Recipe {
            root,
            calibration: config.calibration(named, folders, embedder)?,
            models,
            ignore: [config.ignore.clone(), self.ignore].concat(),
            pii_check: self.pii_check.map_or(config.pii.check, Into::into),
            scopes: Rules::read(self.scopes.or_else(|| config.scopes.clone()), folders)?,
        })
    }
}

/// Does what `run` does, and logs how that went. With the build it gives the
/// index file.
pub fn logged(
    log: &Log,
    run: impl FnOnce() -> Result<(Build, PathBuf), CommandError>,
) -> Result<(Build, PathBuf), CommandError> {
    let run_id = EventId::new();
    let started = std::time::Instant::now();
    let result = run();
    let none = Build::default();
    let (build, outcome) = match &result {
        Ok((build, _)) => (build, Outcome::Ok),
        Err(error) => (&none, Outcome::Failed((&error.to_problem()).into())),
    };
    // A document may be listed for more than one reason.
    let skipped: BTreeSet<&str> = build
        .report
        .skipped
        .iter()
        .map(|s| s.path.as_str())
        .collect();
    log.write(&Event::Index {
        run_id,
        outcome,
        added: build.added,
        changed: build.updated,
        removed: build.removed,
        skipped: skipped.len(),
        duration_ms: milliseconds(started.elapsed()),
        index_version: build.built_at,
    });
    result
}

fn ignored(globs: &[String]) -> Result<GlobSet, CommandError> {
    let mut set = GlobSetBuilder::new();
    let refuse = |e: globset::Error| CommandError::Settings(e.to_string());
    for glob in globs {
        let glob = GlobBuilder::new(glob).literal_separator(true).build();
        set.add(glob.map_err(refuse)?);
    }
    set.build().map_err(refuse)
}

/// What the run did, for a person.
fn describe(build: &Build, file: &Path) -> String {
    let mut out = format!(
        "{} documents in {}\n{} added, {} updated, {} unchanged, {} removed; {} passages embedded\n",
        build.documents,
        file.display(),
        build.added,
        build.updated,
        build.unchanged,
        build.removed,
        build.embedded,
    );
    let report = &build.report;
    let mut list = |title: &str, lines: Vec<String>| {
        if !lines.is_empty() {
            let _ = writeln!(out, "\n{title} ({}):", lines.len());
            for line in lines {
                let _ = writeln!(out, "  {line}");
            }
        }
    };
    let skipped = report.skipped.iter();
    list(
        "Not indexed as they are",
        skipped
            .map(|s| format!("{}: {}", s.path, shortened(&s.problem.detail)))
            .collect(),
    );
    let flagged = report.personal_data.iter().flat_map(|flagged| {
        let line =
            |f: &mif_retrieval_ingest::Finding| format!("{}:{}: {}", flagged.path, f.line, f.kind);
        flagged.findings.iter().map(line).collect::<Vec<_>>()
    });
    list("Personal data", flagged.collect());
    let cleaned = report.cleaned.iter();
    list(
        "Hidden text removed",
        cleaned
            .map(|c| format!("{}: {} bytes", c.path, c.removed_bytes))
            .collect(),
    );
    let notices = report.notices.iter();
    list(
        "Notices",
        notices
            .map(|notice| format!("{}: {}", notice.path, notice_text(&notice.kind)))
            .collect(),
    );
    let dangling = build.dangling.iter();
    list(
        "Relationships that lead to no document in the index",
        dangling
            .map(|d| format!("{}: {} {}", d.path, d.edge_type, d.target))
            .collect(),
    );
    let merges = build.merges.iter();
    list(
        "Entities that may be one; the command `entities accept` makes them so",
        merges
            .map(|m| described(m, &build.names).trim_end().to_string())
            .collect(),
    );
    let similar = build.similar.iter();
    list(
        "Entities that are alike, to look at",
        similar
            .map(|s| {
                let [a, b] = s.entities.each_ref().map(|urn| shown(urn, &build.names));
                format!("{a} and {b} ({:.2})", s.cosine)
            })
            .collect(),
    );
    out
}

/// The start of `text`: what the validator says holds the whole document.
fn shortened(text: &str) -> String {
    const MOST: usize = 240;
    text.char_indices()
        .nth(MOST)
        .map_or_else(|| text.to_string(), |(end, _)| format!("{}…", &text[..end]))
}

fn notice_text(kind: &NoticeKind) -> String {
    match kind {
        NoticeKind::UnusableValue { field } => format!("{field} cannot be read"),
        NoticeKind::OntologyVersion {
            id,
            declared,
            loaded,
        } => format!("declares {id} {declared}, but {loaded} was loaded"),
        NoticeKind::ScopeOfOtherSpelling { namespace, scope } => format!(
            "gets the scope {scope} by a rule for the other spelling of its namespace {namespace}"
        ),
        NoticeKind::OntologyNotLoaded { id } => {
            format!("the definition of its ontology {id} was not found")
        },
        NoticeKind::UnknownType {
            ontology,
            entity_type,
        } => format!("its ontology {ontology} does not define the entity type {entity_type}"),
        NoticeKind::UndeclaredRelationship { relationship } => {
            format!("nothing declares the relationship type {relationship}")
        },
        NoticeKind::OntologiesNotChecked { reason } => {
            format!(
                "unknown types are not reported, and an ontology that extends itself gives no \
                 inverses and no weights: {reason}"
            )
        },
    }
}

#[cfg(test)]
pub mod tests {
    use mif_retrieval_ingest::IngestError;
    use mif_retrieval_models::{Embedder, ModelError, ModelId};

    use super::*;
    use crate::log::{LogLevel, Memory};

    #[test]
    fn a_long_problem_is_shortened_between_characters() {
        assert_eq!(shortened("é"), "é");
        assert_eq!(shortened(&"é".repeat(500)).chars().count(), 241);
    }

    #[test]
    fn an_ignore_glob_matches_whole_paths() {
        let set = ignored(&["drafts/**".to_string(), "*.tmp.md".to_string()]).unwrap();
        assert!(set.is_match("drafts/a/b.md") && set.is_match("a.tmp.md"));
        assert!(!set.is_match("notes/drafts/a.md") && !set.is_match("notes/a.tmp.md"));
        ignored(&["[".to_string()]).unwrap_err();
    }

    #[derive(clap::Parser)]
    struct Program {
        #[command(flatten)]
        index: IndexArgs,
    }

    /// An update by a server needs none of the files again.
    #[test]
    fn a_recipe_has_what_the_settings_say() {
        use clap::Parser as _;
        let dir = tempfile::tempdir().unwrap();
        let folders = Folders {
            config: dir.path().to_path_buf(),
            data: dir.path().to_path_buf(),
        };
        let recipe = |arguments: &[&str]| {
            let all = [&["index", "kb"], arguments].concat();
            let args = Program::parse_from(all).index;
            let config = Config::load(None, &folders)?;
            args.recipe(PathBuf::from("kb"), &config, &folders)
        };
        let plain = recipe(&[]).unwrap();
        assert_eq!(plain.scopes.text, DEFAULT_SCOPES);
        assert_eq!(
            (plain.pii_check, plain.models),
            (PersonalDataCheck::Off, None)
        );

        let write = |name: &str, text: &str| std::fs::write(dir.path().join(name), text).unwrap();
        write("config.toml", "ignore = ['a/**']\n[pii]\ncheck = 'block'");
        write("scopes.toml", "default = 'a/b'");
        let full = recipe(&["--ignore", "b/**"]).unwrap();
        assert_eq!(full.ignore, ["a/**", "b/**"]);
        assert_eq!(full.pii_check, PersonalDataCheck::Block);
        assert_eq!(full.scopes.text, "default = 'a/b'");
        let text = serde_json::to_string(&full).unwrap();
        assert_eq!(serde_json::from_str::<Recipe>(&text).unwrap(), full);
        let newer = text.replacen('{', r#"{"exclude_types": ["a"], "#, 1);
        serde_json::from_str::<Recipe>(&newer).unwrap_err();

        let gone = dir.path().join("gone.toml");
        recipe(&["--scopes", gone.to_str().unwrap()]).unwrap_err();
    }

    /// The same vector for every text, or a failure that quotes the first.
    pub struct Fake(ModelId, bool);

    /// One that works, or one that is `broken`.
    pub fn fake(broken: bool) -> Fake {
        let id = ModelId {
            repository: "a/b".to_string(),
            revision: "c".to_string(),
        };
        Fake(id, broken)
    }

    impl Embedder for Fake {
        fn id(&self) -> &ModelId {
            &self.0
        }
        fn dims(&self) -> usize {
            1
        }
        fn count_tokens(&self, text: &str) -> usize {
            text.split_whitespace().count()
        }
        fn embed_passages(&self, texts: &[&str]) -> Result<Vec<Vec<f32>>, ModelError> {
            texts.iter().map(|text| self.embed_query(text)).collect()
        }
        fn embed_query(&self, text: &str) -> Result<Vec<f32>, ModelError> {
            if self.1 {
                return Err(ModelError::Config(format!("cannot read '{text}'")));
            }
            Ok(vec![1.0])
        }
    }

    /// Brings the index `file` up to date with the bundle at `root`.
    pub fn indexed(root: &Path, file: &Path, broken: bool) -> Result<Build, IngestError> {
        let embedder = fake(broken);
        let indexer = Indexer {
            reader: Reader {
                personal_data: PersonalDataCheck::Report,
            },
            extractor: Extractor {
                scopes: ScopeRules::load(&root.join("none.toml")).unwrap(),
                ontologies: Ontologies::of_bundle(root).unwrap(),
                release: None,
                indexed_at: Instant::now(),
            },
            embedder: &embedder,
            ignore: GlobSet::empty(),
            calibration: CalibrationConfig::default(),
            made_by: None,
        };
        indexer.run(root, &mut Index::open(file).unwrap())
    }

    #[test]
    fn a_message_shows_the_usual_form_of_a_path() {
        let folder = std::env::temp_dir().join(format!("mif-retrieval-none-{}", EventId::new()));
        std::fs::create_dir_all(&folder).unwrap();
        let root = bundle(&folder).unwrap();
        let file = folder.join("index.db");
        let refusal = indexed(&root, &file, false).unwrap_err().to_string();
        std::fs::remove_dir_all(&folder).unwrap();
        assert!(refusal.contains("has no Markdown documents"), "{refusal}");
        assert!(!refusal.contains(r"\\?\"), "{refusal}");
    }

    /// On Windows, `aux.md` is a device when its path is in the usual form.
    #[test]
    fn a_document_with_the_name_of_a_device_is_read() {
        let folder = std::env::temp_dir().join(format!("mif-retrieval-aux-{}", EventId::new()));
        std::fs::create_dir_all(folder.join("notes")).unwrap();
        let root = bundle(&folder).unwrap();
        assert_eq!(root, folder.canonicalize().unwrap());
        let text = "---\nid: 00000000-0000-4000-8000-000000000001\ntype: semantic\n\
                    created: 2026-01-01T00:00:00Z\ntitle: Aux\n---\n\n# Aux\n\nText.\n";
        std::fs::write(root.join("notes").join("aux.md"), text).unwrap();
        let build = indexed(&root, &root.join("index.db"), false).unwrap();
        std::fs::remove_dir_all(&root).unwrap();
        assert_eq!((build.added, build.report.skipped.len()), (1, 0));
    }

    /// The log says what the indexer did and nothing of what it read: not the
    /// text, a credential, personal data, the name of a document, or the
    /// detail of a problem that quotes them.
    #[test]
    fn nothing_that_was_read_is_in_the_log() {
        let folder = std::env::temp_dir().join(format!("mif-retrieval-log-{}", EventId::new()));
        let root = folder.join("canary-bundle");
        std::fs::create_dir_all(&root).unwrap();
        // Invented, and in two pieces: a scanner takes the whole for a real token.
        let secret = concat!(
            "canary ghp_",
            "canary0123456789canary0123456789abcd canary@example.com"
        );
        let valid = "id: 00000000-0000-4000-8000-000000000001\ntype: semantic\n\
                     created: 2026-01-01T00:00:00Z";
        for (name, frontmatter) in [("canary-valid", valid), ("canary-invalid", "type: canary")] {
            let text = format!("---\n{frontmatter}\ntitle: canary\n---\n\n# Canary\n\n{secret}\n");
            std::fs::write(root.join(format!("{name}.md")), text).unwrap();
        }
        let memory = Memory::default();
        let log = Log::to(LogLevel::Info, memory.clone());
        let run = |broken: bool| {
            let file = folder.join(format!("{broken}.db"));
            logged(&log, || {
                Ok((indexed(&root, &file, broken)?, PathBuf::new()))
            })
        };
        let (build, _) = run(false).unwrap();
        assert_eq!((build.added, build.report.skipped.len()), (1, 1));
        assert!(!build.report.personal_data.is_empty());
        let failure = run(true).unwrap_err().to_string();
        assert!(failure.contains("canary"), "{failure}");
        std::fs::remove_dir_all(&folder).unwrap();

        let text = memory.text().to_lowercase();
        assert!(!text.contains("canary"), "{text}");
        let lines: Vec<serde_json::Value> = text
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect();
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0]["outcome"], "ok");
        assert_eq!(
            (&lines[0]["added"], &lines[0]["skipped"]),
            (&1.into(), &1.into())
        );
        assert!(lines[0]["index_version"].is_string());
        assert_eq!(lines[1]["level"], "warn");
        assert!(
            lines[1]["outcome"]
                .as_str()
                .unwrap()
                .starts_with("https://")
        );
        assert!(lines[1]["index_version"].is_null());
    }
}
