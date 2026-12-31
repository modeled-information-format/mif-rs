//! Where things are and how to index: the defaults, which follow the XDG Base
//! Directory Specification, then the configuration file, then the arguments.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::str::FromStr;

use mif_ontology::CalibrationConfig;
use mif_problem::{ProblemDetails, ProblemMeta, ToProblem};
use mif_retrieval_core::{Principal, Scope};
use mif_retrieval_ingest::{IngestError, PersonalDataCheck, content_hash};
use mif_retrieval_mcp::{ServeError, ToolError};
use mif_retrieval_models::{ModelError, Models};
use mif_retrieval_pipeline::{PipelineError, Routing};
use mif_retrieval_store::StoreError;
use serde::{Deserialize, Serialize};

use crate::log::LogSettings;
use crate::update::UpdateMode;

/// The folder of this program in each base folder.
const FOLDER: &str = "mif-retrieval";

/// The calibration of entity linking, beside the file of search models.
const CALIBRATION: &str = "calibration.json";

/// Why a command failed.
#[derive(Debug, thiserror::Error)]
pub enum CommandError {
    /// The settings cannot be used.
    #[error("invalid configuration: {0}")]
    Settings(String),
    /// Indexing failed.
    #[error(transparent)]
    Ingest(#[from] IngestError),
    /// The index failed.
    #[error(transparent)]
    Store(#[from] StoreError),
    /// Searching failed.
    #[error(transparent)]
    Pipeline(Box<PipelineError>),
    /// The server failed.
    #[error(transparent)]
    Tool(Box<ToolError>),
    /// A tool refused a call, or failed.
    #[error("{}", .0.detail)]
    Refused(Box<ProblemDetails>),
    /// The server stopped.
    #[error(transparent)]
    Serve(#[from] ServeError),
    /// The embedding model failed.
    #[error(transparent)]
    Model(#[from] ModelError),
    /// The folder for models is not known.
    #[error(transparent)]
    Folders(#[from] mif_core::FoldersError),
}

// The two largest are boxed, so that a program can hold this error in its own.
impl From<PipelineError> for CommandError {
    fn from(error: PipelineError) -> Self {
        Self::Pipeline(Box::new(error))
    }
}

impl From<ToolError> for CommandError {
    fn from(error: ToolError) -> Self {
        Self::Tool(Box::new(error))
    }
}

impl ToProblem for CommandError {
    fn to_problem(&self) -> ProblemDetails {
        match self {
            Self::Ingest(error) => error.to_problem(),
            Self::Store(error) => error.to_problem(),
            Self::Pipeline(error) => error.to_problem(),
            Self::Model(error) => error.to_problem(),
            Self::Tool(error) => error.to_problem(),
            Self::Refused(problem) => problem.as_ref().clone(),
            Self::Serve(error) => error.to_problem(),
            Self::Folders(error) => error.to_problem(),
            Self::Settings(_) => ProblemMeta {
                slug: "mif-retrieval-commands-invalid-config",
                version: "v1",
                title: "Invalid configuration",
                status: 400,
                exit_code: 2,
            }
            .into_details(env!("CARGO_PKG_NAME"), self.to_string()),
        }
    }
}

/// The XDG base folders.
#[derive(Debug, Clone)]
pub struct Folders {
    /// Holds the configuration file and the scope rules.
    pub config: PathBuf,
    /// Holds the indexes.
    pub data: PathBuf,
}

impl Folders {
    /// The folders that the environment names, or their defaults under the
    /// home folder; the indexes are in `data` when it is given.
    pub fn of_environment(data: Option<PathBuf>) -> Result<Self, CommandError> {
        Self::of(
            data,
            |name| std::env::var_os(name).map(PathBuf::from),
            std::env::home_dir().as_deref(),
        )
    }

    fn of(
        data: Option<PathBuf>,
        variable: impl Fn(&str) -> Option<PathBuf>,
        home: Option<&Path>,
    ) -> Result<Self, CommandError> {
        let base = |name: &str, default: &str| {
            variable(name)
                // The specification has a relative path ignored.
                .filter(|path| path.is_absolute())
                .or_else(|| Some(home?.join(default)))
                .map(|base| base.join(FOLDER))
                .ok_or_else(|| {
                    CommandError::Settings(format!("there is no home folder; set {name}"))
                })
        };
        Ok(Self {
            config: base("XDG_CONFIG_HOME", ".config")?,
            data: data.map_or_else(|| base("XDG_DATA_HOME", ".local/share"), Ok)?,
        })
    }
}

/// The contents of a configuration file. Every setting may be left out, and a
/// relative path is relative to the folder of the file, and one that starts with
/// `~` to the home folder.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    /// The folder that holds the index of each bundle.
    pub index_dir: Option<PathBuf>,
    /// The scope rules.
    pub scopes: Option<PathBuf>,
    /// The search models.
    pub models: Option<PathBuf>,
    /// What each kind of question is searched for with.
    pub routing: Option<PathBuf>,
    /// Globs of bundle paths to leave out.
    #[serde(default)]
    pub ignore: Vec<String>,
    /// Personal data.
    #[serde(default)]
    pub pii: Pii,
    /// How many of the best documents are reranked: 0, 10 or 20.
    #[serde(default)]
    pub rerank_candidates: RerankCandidates,
    /// The name of the reranker, among the search models.
    pub reranker: Option<String>,
    /// What is logged, and where.
    #[serde(default)]
    pub log: LogSettings,
    /// When a server updates its index.
    pub update: Option<UpdateMode>,
    /// Who searches.
    #[serde(default)]
    pub principal: PrincipalSettings,
}

/// How many of the best documents are reranked; none by default.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(try_from = "usize")]
pub struct RerankCandidates(pub usize);

impl TryFrom<usize> for RerankCandidates {
    type Error = &'static str;

    fn try_from(candidates: usize) -> Result<Self, Self::Error> {
        match candidates {
            0 | 10 | 20 => Ok(Self(candidates)),
            _ => Err("the number of documents to rerank must be 0, 10 or 20"),
        }
    }
}

impl FromStr for RerankCandidates {
    type Err = &'static str;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        // What is no number is refused like a wrong one.
        text.parse().unwrap_or(usize::MAX).try_into()
    }
}

/// The `[principal]` table.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PrincipalSettings {
    /// The scopes that a search may read.
    pub scopes: Option<BTreeSet<Scope>>,
}

impl PrincipalSettings {
    /// Who searches: the local user, with the scopes that are `named`, or else
    /// the configured ones, or else the implicit ones.
    pub fn with(&self, named: Vec<Scope>) -> Principal {
        let mut who = Principal::implicit_local();
        if !named.is_empty() {
            who.scopes = named.into_iter().collect();
        } else if let Some(scopes) = &self.scopes {
            who.scopes.clone_from(scopes);
        }
        who
    }
}

/// The `[pii]` table.
#[derive(Debug, Clone, Copy, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pii {
    /// What to do about personal data.
    #[serde(default)]
    pub check: PersonalDataCheck,
}

impl Config {
    /// Reads `file`, or else the one in the configuration folder if there is
    /// one.
    pub fn load(file: Option<&Path>, folders: &Folders) -> Result<Self, CommandError> {
        let default = folders.config.join("config.toml");
        let path = file.unwrap_or(&default);
        let refuse =
            |reason: String| CommandError::Settings(format!("'{}': {reason}", path.display()));
        let text = match std::fs::read_to_string(path) {
            Ok(text) => text,
            Err(e) if file.is_none() && e.kind() == std::io::ErrorKind::NotFound => {
                return Ok(Self::default());
            },
            Err(e) => return Err(refuse(e.to_string())),
        };
        let mut config: Self = toml::from_str(&text).map_err(|e| refuse(e.to_string()))?;
        let folder = path.parent().unwrap_or_else(|| Path::new(""));
        for path in [
            &mut config.index_dir,
            &mut config.scopes,
            &mut config.models,
            &mut config.routing,
            &mut config.log.file,
        ] {
            let home = std::env::home_dir();
            *path = path
                .take()
                .map(|path| match (path.strip_prefix("~"), home) {
                    (Ok(rest), Some(home)) => home.join(rest),
                    _ => folder.join(path),
                });
        }
        Ok(config)
    }

    /// The index file: the one `named`, or else that of the bundle at `root`.
    /// An index that was loaded from a release has no bundle.
    pub fn named_or_of(
        &self,
        named: Option<PathBuf>,
        folders: &Folders,
        root: Option<&Path>,
    ) -> Result<PathBuf, CommandError> {
        match (named, root) {
            (Some(file), _) => Ok(file),
            (None, Some(root)) => Ok(self.index_file(None, folders, &bundle(root)?)),
            (None, None) => Err(CommandError::Settings(
                "name the folder of a bundle, or an index with --index".to_string(),
            )),
        }
    }

    /// The index of the bundle at `root`: the file `named`, or else one in the
    /// folder for indexes.
    pub fn index_file(&self, named: Option<PathBuf>, folders: &Folders, root: &Path) -> PathBuf {
        named.unwrap_or_else(|| {
            let folder = self.index_dir.as_ref().unwrap_or(&folders.data);
            folder.join(file_name(root))
        })
    }

    /// The search models: those in the file `named`, or else in the one that
    /// the configuration file names, or else the built-in ones.
    pub fn search_models(&self, named: Option<&PathBuf>) -> Result<Models, CommandError> {
        models_of(self.models_text(named)?.as_deref())
    }

    /// The text of the file with those search models; none for the built-in ones.
    pub fn models_text(&self, named: Option<&PathBuf>) -> Result<Option<String>, CommandError> {
        let read = |file: &PathBuf| {
            std::fs::read_to_string(file)
                .map_err(|e| CommandError::Settings(format!("'{}': {e}", file.display())))
        };
        named.or(self.models.as_ref()).map(read).transpose()
    }

    /// What each kind of question is searched for with: what the file `named`
    /// says, or else the one that the configuration file names, or else the
    /// built-in one.
    pub fn routing(&self, named: Option<&PathBuf>) -> Result<Routing, CommandError> {
        let Some(file) = named.or(self.routing.as_ref()) else {
            return Ok(Routing::built_in()?);
        };
        let text = std::fs::read_to_string(file)
            .map_err(|e| CommandError::Settings(format!("'{}': {e}", file.display())))?;
        Ok(Routing::parse(&text)?)
    }

    /// How sure entity linking must be: what `calibration.json` beside the file
    /// of search models says, or else the built-in one, when it is for the
    /// embedding model `embedder`.
    pub fn calibration(
        &self,
        models: Option<&PathBuf>,
        folders: &Folders,
        embedder: &str,
    ) -> Result<CalibrationConfig, CommandError> {
        let refuse = |reason: String| CommandError::Settings(reason);
        let models = models.or(self.models.as_ref()).and_then(|f| f.parent());
        let file = models.unwrap_or(&folders.config).join(CALIBRATION);
        let calibration: CalibrationConfig = if file.exists() {
            CalibrationConfig::load_or_default(&file).map_err(|e| refuse(e.to_string()))?
        } else {
            serde_json::from_str(Models::BUILT_IN_CALIBRATION).map_err(|e| refuse(e.to_string()))?
        };
        Ok(if calibration.governs(embedder) {
            calibration
        } else {
            CalibrationConfig::default()
        })
    }
}

/// The search models that `text` lists, or else the built-in ones.
pub fn models_of(text: Option<&str>) -> Result<Models, CommandError> {
    Ok(text.map_or_else(Models::built_in, Models::parse)?)
}

/// The whole path of the bundle at `root`. On Windows it is the long form, with
/// which every file can be read, one with the name of a device too. The name of
/// the index comes from it: `usual_form` of
/// `mif-retrieval-ingest` is only for showing it.
pub fn bundle(root: &Path) -> Result<PathBuf, CommandError> {
    root.canonicalize()
        .map_err(|e| CommandError::Settings(format!("the bundle '{}': {e}", root.display())))
}

/// The name of the index of the bundle at `root`: its folder's name, and what
/// tells it from another folder of that name.
fn file_name(root: &Path) -> String {
    let name = root.file_name().unwrap_or_default().to_string_lossy();
    let digest = content_hash(&root.to_string_lossy());
    format!("{name}-{}.db", &digest[..12])
}

/// `answer` as JSON, for a program to read.
pub fn as_json(answer: &impl Serialize) -> Result<String, CommandError> {
    serde_json::to_string_pretty(answer)
        .map(|text| text + "\n")
        .map_err(|e| CommandError::Settings(e.to_string()))
}

/// The line that tells a person when the index was built, and how many
/// `seconds` ago.
pub fn built(built_at: &str, seconds: u64) -> String {
    let (count, unit) = match seconds {
        0..60 => (seconds, "second"),
        60..3_600 => (seconds / 60, "minute"),
        3_600..86_400 => (seconds / 3_600, "hour"),
        _ => (seconds / 86_400, "day"),
    };
    let plural = if count == 1 { "" } else { "s" };
    format!("\nThe index was built at {built_at}, {count} {unit}{plural} ago\n")
}

/// Fails unless there is an index `file`.
pub fn must_be_indexed(file: &Path) -> Result<(), CommandError> {
    if file.is_file() {
        return Ok(());
    }
    Err(CommandError::Settings(format!(
        "there is no index '{}'; make it with the command `index`",
        file.display()
    )))
}

/// Fails unless the file `path`, which the user named, is there: one that is
/// mistyped must not count as one that was left out.
pub fn must_exist(path: PathBuf) -> Result<PathBuf, CommandError> {
    if path.is_file() {
        return Ok(path);
    }
    let reason = format!("there is no file '{}'", path.display());
    Err(CommandError::Settings(reason))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folders_of_one_name_have_their_own_index() {
        let (one, other) = (file_name(Path::new("/a/kb")), file_name(Path::new("/b/kb")));
        assert!(one.starts_with("kb-"), "{one}");
        assert_ne!(one, other);
    }

    /// An index that an earlier build made on Windows has the digest of the long
    /// form in its name, so it is found only when that form is used.
    #[test]
    fn an_index_is_named_after_the_whole_path() {
        let long = r"\\?\C:\a\kb";
        let end = format!("-{}.db", &content_hash(long)[..12]);
        let name = file_name(Path::new(long));
        assert!(name.ends_with(&end), "{name}");

        let root = std::env::temp_dir();
        let folders = Folders {
            config: PathBuf::from("config"),
            data: PathBuf::from("data"),
        };
        let file = Config::default().named_or_of(None, &folders, Some(&root));
        let whole = root.canonicalize().unwrap();
        assert_eq!(file.unwrap(), folders.data.join(file_name(&whole)));
    }

    #[test]
    fn folders_follow_the_xdg_specification() {
        let home = Some(Path::new("/home/a"));
        let defaults = Folders::of(None, |_| None, home).unwrap();
        assert_eq!(defaults.config, Path::new("/home/a/.config/mif-retrieval"));
        assert_eq!(
            defaults.data,
            Path::new("/home/a/.local/share/mif-retrieval")
        );

        // A folder that is given needs neither its variable nor a home.
        let config = |name: &str| (name == "XDG_CONFIG_HOME").then(std::env::temp_dir);
        Folders::of(None, config, None).unwrap_err();
        let given = Folders::of(Some("here".into()), config, None).unwrap();
        assert_eq!(given.data, Path::new("here"));

        // A whole path on every system, which `/x` is not on Windows.
        let base = std::env::temp_dir();
        let set = Folders::of(None, |name| Some(base.join(name)), None).unwrap();
        assert_eq!(set.config, base.join("XDG_CONFIG_HOME/mif-retrieval"));
        assert_eq!(set.data, base.join("XDG_DATA_HOME/mif-retrieval"));

        let relative = Folders::of(None, |_| Some(PathBuf::from("x")), home).unwrap();
        assert_eq!(relative.data, defaults.data);
        Folders::of(None, |_| None, None).unwrap_err();
    }

    #[test]
    fn a_configuration_file_is_read_from_its_own_folder() {
        let folder = std::env::temp_dir().join(format!("mif-retrieval-{}", std::process::id()));
        let folders = Folders {
            config: folder.clone(),
            data: folder.clone(),
        };
        std::fs::create_dir_all(&folder).unwrap();
        assert!(Config::load(None, &folders).unwrap().index_dir.is_none());
        let file = folder.join("config.toml");
        Config::load(Some(&file), &folders).unwrap_err();

        let text = "index_dir = 'here'\nscopes = '~/there'\n[pii]\ncheck = 'block'\n\
                    [principal]\nscopes = ['a/b']";
        std::fs::write(&file, text).unwrap();
        let config = Config::load(None, &folders).unwrap();
        assert_eq!(config.index_dir, Some(folder.join("here")));
        assert_eq!(
            config.scopes,
            Some(std::env::home_dir().unwrap().join("there"))
        );
        let scope = |text: &str| -> Scope { text.parse().unwrap() };
        let who = |settings: &PrincipalSettings, named| settings.with(named).scopes;
        let implicit = Principal::implicit_local().scopes;
        assert_eq!(who(&PrincipalSettings::default(), Vec::new()), implicit);
        assert_eq!(who(&config.principal, Vec::new()), [scope("a/b")].into());
        let named = who(&config.principal, vec![scope("c/d")]);
        assert_eq!(named, [scope("c/d")].into());
        assert_eq!(config.pii.check, PersonalDataCheck::Block);

        std::fs::write(&file, "scope = 'mistyped'").unwrap();
        Config::load(None, &folders).unwrap_err();
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn the_age_of_the_index_is_in_its_largest_whole_unit() {
        for (seconds, expected) in [
            (0, "0 seconds"),
            (59, "59 seconds"),
            (60, "1 minute"),
            (7_199, "1 hour"),
            (86_399, "23 hours"),
            (604_800, "7 days"),
        ] {
            let line = built("2026-03-01T06:00:00Z", seconds);
            let line_expected =
                format!("\nThe index was built at 2026-03-01T06:00:00Z, {expected} ago\n");
            assert_eq!(line, line_expected);
        }
    }

    #[test]
    fn only_the_measured_numbers_of_candidates_are_accepted() {
        let read = |text: &str| toml::from_str::<Config>(text).map(|c| c.rerank_candidates.0);
        assert_eq!(read("").unwrap(), 0);
        assert_eq!(read("rerank_candidates = 20").unwrap(), 20);
        let error = read("rerank_candidates = 50").unwrap_err().to_string();
        assert!(error.contains("0, 10 or 20"), "{error}");
        assert_eq!("10".parse(), Ok(RerankCandidates(10)));
        "-1".parse::<RerankCandidates>().unwrap_err();
    }
}
