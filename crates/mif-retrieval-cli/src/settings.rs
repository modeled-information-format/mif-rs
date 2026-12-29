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
use serde::Deserialize;

use crate::log::LogSettings;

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
    Pipeline(#[from] PipelineError),
    /// The server failed.
    #[error(transparent)]
    Tool(#[from] ToolError),
    /// A tool refused a call, or failed.
    #[error("{}", .0.detail)]
    Refused(Box<ProblemDetails>),
    /// The server stopped.
    #[error(transparent)]
    Serve(#[from] ServeError),
    /// The embedding model failed.
    #[error(transparent)]
    Model(#[from] ModelError),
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
            Self::Settings(_) => ProblemMeta {
                slug: "mif-retrieval-cli-invalid-config",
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
    /// home folder.
    pub fn of_environment() -> Result<Self, CommandError> {
        Self::of(
            |name| std::env::var_os(name).map(PathBuf::from),
            std::env::home_dir().as_deref(),
        )
    }

    fn of(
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
            data: base("XDG_DATA_HOME", ".local/share")?,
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
        let Some(file) = named.or(self.models.as_ref()) else {
            return Ok(Models::built_in()?);
        };
        let text = std::fs::read_to_string(file)
            .map_err(|e| CommandError::Settings(format!("'{}': {e}", file.display())))?;
        Ok(Models::parse(&text)?)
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

/// The whole path of the bundle at `root`.
pub fn bundle(root: &Path) -> Result<PathBuf, CommandError> {
    let whole = root
        .canonicalize()
        .map_err(|e| CommandError::Settings(format!("the bundle '{}': {e}", root.display())))?;
    if cfg!(windows)
        && let Some(plain) = whole.to_str().and_then(plain_windows_path)
    {
        return Ok(PathBuf::from(plain));
    }
    Ok(whole)
}

/// The usual form, `C:\folder`, of a whole Windows path that is given as
/// `\\?\C:\folder`. Not every program that is handed a path, such as Git, takes
/// that one, and no user writes it. `None` when only that form names the folder:
/// Windows drops a dot or a space at the end of a name from the usual one, and
/// reads the name of a device, such as `NUL` or `con.txt`, as that device.
fn plain_windows_path(path: &str) -> Option<&str> {
    let plain = path.strip_prefix(r"\\?\")?;
    let on_a_drive = plain.as_bytes().get(1) == Some(&b':');
    let kept = |name: &str| !name.ends_with(['.', ' ']) && !is_windows_device(name);
    (on_a_drive && plain.split('\\').all(kept)).then_some(plain)
}

/// Whether Windows reads the file name `name` as a device, whatever its
/// extension.
fn is_windows_device(name: &str) -> bool {
    let stem = name.split('.').next().unwrap_or_default();
    let stem = stem.trim_end().to_ascii_uppercase();
    if let Some(port) = stem
        .strip_prefix("COM")
        .or_else(|| stem.strip_prefix("LPT"))
    {
        return matches!(port.as_bytes(), [b'1'..=b'9']);
    }
    matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
}

/// The name of the index of the bundle at `root`: its folder's name, and what
/// tells it from another folder of that name.
fn file_name(root: &Path) -> String {
    let name = root.file_name().unwrap_or_default().to_string_lossy();
    let digest = content_hash(&root.to_string_lossy());
    format!("{name}-{}.db", &digest[..12])
}

/// Fails unless there is an index `file`.
pub fn must_be_indexed(file: &Path) -> Result<(), CommandError> {
    if file.is_file() {
        return Ok(());
    }
    Err(CommandError::Settings(format!(
        "there is no index '{}'; make it with `mif-retrieval index`",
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

    #[test]
    fn a_whole_windows_path_gets_its_usual_form() {
        assert_eq!(plain_windows_path(r"\\?\C:\a\kb"), Some(r"C:\a\kb"));
        for kept in [r"C:\a", r"\\?\UNC\server\kb", r"\\?\C:\a.\kb", "/a/kb"] {
            assert_eq!(plain_windows_path(kept), None, "{kept}");
        }
    }

    #[test]
    fn a_path_through_the_name_of_a_device_keeps_its_long_form() {
        for name in [
            "CON",
            "prn",
            "Aux",
            "nul.txt",
            "COM1",
            "lpt9.tar.gz",
            "con .md",
        ] {
            let path = format!(r"\\?\C:\{name}\kb");
            assert_eq!(plain_windows_path(&path), None, "{name}");
        }
        for name in [
            "console", "COM", "COM0", "com10", "lpt", "my.con", "nullable",
        ] {
            let path = format!(r"\\?\C:\{name}\kb");
            assert_eq!(plain_windows_path(&path), Some(&path[4..]), "{name}");
        }
    }

    #[test]
    fn folders_follow_the_xdg_specification() {
        let home = Some(Path::new("/home/a"));
        let defaults = Folders::of(|_| None, home).unwrap();
        assert_eq!(defaults.config, Path::new("/home/a/.config/mif-retrieval"));
        assert_eq!(
            defaults.data,
            Path::new("/home/a/.local/share/mif-retrieval")
        );

        // A whole path on every system, which `/x` is not on Windows.
        let base = std::env::temp_dir();
        let set = Folders::of(|name| Some(base.join(name)), None).unwrap();
        assert_eq!(set.config, base.join("XDG_CONFIG_HOME/mif-retrieval"));
        assert_eq!(set.data, base.join("XDG_DATA_HOME/mif-retrieval"));

        let relative = Folders::of(|_| Some(PathBuf::from("x")), home).unwrap();
        assert_eq!(relative.data, defaults.data);
        Folders::of(|_| None, None).unwrap_err();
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
