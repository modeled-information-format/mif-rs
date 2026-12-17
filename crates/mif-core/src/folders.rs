//! Where the MIF tools keep files that belong to a user and not to a project.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use mif_problem::{Applicability, ProblemDetails, ProblemMeta, SuggestedFix, ToProblem};
use serde::Deserialize;
use uuid::Uuid;

/// The folder of the MIF tools in each base folder.
const FOLDER: &str = "mif";

/// What the command line says, which comes before everything else.
static ARGUMENTS: OnceLock<FolderSettings> = OnceLock::new();

/// Errors from finding the folders.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum FoldersError {
    /// There is no home folder to hold a folder that is not set.
    #[error("no home folder is known; set {variable}")]
    NoHome {
        /// The variable that would name the folder.
        variable: &'static str,
    },
    /// The configuration file cannot be used.
    #[error("cannot use the configuration file '{path}': {reason}")]
    Config {
        /// The file.
        path: String,
        /// What is wrong with it.
        reason: String,
    },
    /// The current directory, whose store was asked for, is not available.
    #[error("the current directory is not available: {0}")]
    CurrentDir(#[source] std::io::Error),
    /// Nothing is stored for the project yet, except by an earlier release.
    #[error(
        "nothing is stored in '{store}' yet, and '{earlier}', where releases before 0.16.0 stored \
         the documents, is used only when it is named"
    )]
    EarlierStore {
        /// The store of the earlier release.
        earlier: String,
        /// The store used now.
        store: String,
    },
}

impl ToProblem for FoldersError {
    fn to_problem(&self) -> ProblemDetails {
        let (slug, title, status, exit_code) = match self {
            Self::NoHome { .. } => ("no-home-folder", "No home folder is known", 500, 1),
            Self::Config { .. } => ("user-config-invalid", "Invalid configuration file", 400, 2),
            Self::CurrentDir(_) => (
                "current-dir-unavailable",
                "The current directory is not available",
                500,
                1,
            ),
            Self::EarlierStore { .. } => (
                "earlier-store-unused",
                "The documents are in the store of an earlier release",
                400,
                2,
            ),
        };
        let problem = ProblemMeta {
            slug,
            version: "v1",
            title,
            status,
            exit_code,
        }
        .into_details(env!("CARGO_PKG_NAME"), self.to_string());
        let Self::EarlierStore { earlier, .. } = self else {
            return problem;
        };
        problem.with_suggested_fix(SuggestedFix::new(
            format!(
                "Ingest the documents again, or name the earlier store: `--db-path {earlier}` for \
                 mif-cli, `db_path` for mif-mcp."
            ),
            Applicability::MaybeIncorrect,
        ))
    }
}

/// The folders as the configuration file or the command line sets them.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FolderSettings {
    /// The folder for vector stores.
    pub data_dir: Option<PathBuf>,
    /// The folder for downloaded models.
    pub cache_dir: Option<PathBuf>,
}

/// The folders of the MIF tools.
///
/// The defaults follow the [XDG Base Directory
/// Specification](https://specifications.freedesktop.org/basedir-spec/latest/)
/// on every platform, macOS and Windows included. The file
/// `$XDG_CONFIG_HOME/mif/config.toml` overrides them, and the command line
/// (see [`set_folder_arguments`]) overrides both.
///
/// # Examples
///
/// ```rust
/// use std::path::Path;
///
/// use mif_core::Folders;
///
/// let folders = Folders {
///     data: "/data/mif".into(),
///     cache: "/cache/mif".into(),
/// };
/// assert_eq!(folders.models(), Path::new("/cache/mif/models"));
/// assert!(folders.store(Path::new("/work/notes")).starts_with("/data/mif/stores"));
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Folders {
    /// For what cannot be downloaded again: `$XDG_DATA_HOME/mif`.
    pub data: PathBuf,
    /// For what can: `$XDG_CACHE_HOME/mif`.
    pub cache: PathBuf,
}

/// Has every later [`Folders::load`] of this process prefer `arguments`.
///
/// Meant for the start of `main`. Returns whether they were taken: only the
/// first call counts.
pub fn set_folder_arguments(arguments: FolderSettings) -> bool {
    ARGUMENTS.set(arguments).is_ok()
}

impl Folders {
    /// The folders as the environment, the configuration file, and the
    /// command line set them.
    ///
    /// # Errors
    ///
    /// Returns [`FoldersError`] if a folder is not set and there is no home
    /// folder, or if the configuration file is there but cannot be used.
    pub fn load() -> Result<Self, FoldersError> {
        let arguments = ARGUMENTS.get().cloned().unwrap_or_default();
        let variable = |name: &str| std::env::var_os(name).map(PathBuf::from);
        Self::of(&variable, std::env::home_dir().as_deref(), arguments)
    }

    fn of(
        variable: &dyn Fn(&str) -> Option<PathBuf>,
        home: Option<&Path>,
        arguments: FolderSettings,
    ) -> Result<Self, FoldersError> {
        let base = |name: &'static str, default: &str| {
            variable(name)
                // The specification has a relative path ignored.
                .filter(|path| path.is_absolute())
                .or_else(|| Some(home?.join(default)))
                .map(|base| base.join(FOLDER))
                .ok_or(FoldersError::NoHome { variable: name })
        };
        // With no home folder there is no file, and the arguments may do.
        let config = base("XDG_CONFIG_HOME", ".config").map_or_else(
            |_| Ok(FolderSettings::default()),
            |folder| read(&folder, home),
        )?;
        let data = arguments.data_dir.or(config.data_dir);
        let cache = arguments.cache_dir.or(config.cache_dir);
        Ok(Self {
            data: data.map_or_else(|| base("XDG_DATA_HOME", ".local/share"), Ok)?,
            cache: cache.map_or_else(|| base("XDG_CACHE_HOME", ".cache"), Ok)?,
        })
    }

    /// The folder for downloaded models.
    #[must_use]
    pub fn models(&self) -> PathBuf {
        self.cache.join("models")
    }

    /// The vector store of the project in the folder `project`.
    ///
    /// Its folder is named after the project's, with a part that tells it
    /// from another project of that name.
    #[must_use]
    pub fn store(&self, project: &Path) -> PathBuf {
        let project = project
            .canonicalize()
            .unwrap_or_else(|_| project.to_path_buf());
        let name = project.file_name().unwrap_or_default().to_string_lossy();
        // Short enough for a file system that allows 255 bytes.
        let name: String = name.chars().take(50).collect();
        let path = project.as_os_str().as_encoded_bytes();
        let digest = Uuid::new_v5(&Uuid::NAMESPACE_URL, path)
            .simple()
            .to_string();
        let folder = format!("{name}-{}", &digest[..12]);
        self.data.join("stores").join(folder).join("vectors.db")
    }

    /// The vector store of the project in the current directory.
    ///
    /// # Errors
    ///
    /// Returns [`FoldersError::CurrentDir`] if there is no such directory.
    pub fn store_here(&self) -> Result<PathBuf, FoldersError> {
        let here = std::env::current_dir().map_err(FoldersError::CurrentDir)?;
        Ok(self.store(&here))
    }

    /// [`Self::store_here`] for a command that needs what is stored already.
    ///
    /// # Errors
    ///
    /// Returns [`FoldersError::EarlierStore`] if only an earlier release
    /// stored anything (see [`earlier_store`]), and the errors of
    /// [`Self::store_here`].
    pub fn filled_store_here(&self) -> Result<PathBuf, FoldersError> {
        let store = self.store_here()?;
        match earlier_store(&store) {
            Some(earlier) => Err(FoldersError::EarlierStore {
                earlier: earlier.display().to_string(),
                store: store.display().to_string(),
            }),
            None => Ok(store),
        }
    }

    /// [`Self::filled_store_here`], followed by the stores `extra` names.
    ///
    /// The store of an earlier release may be one of them. It then stands in
    /// for the one used now, which is left out because it is not there.
    ///
    /// # Errors
    ///
    /// Returns the errors of [`Self::filled_store_here`].
    pub fn filled_stores_here(&self, extra: &[PathBuf]) -> Result<Vec<PathBuf>, FoldersError> {
        let mut stores = match self.filled_store_here() {
            Ok(store) => vec![store],
            Err(FoldersError::EarlierStore { earlier, .. }) if names(extra, &earlier) => Vec::new(),
            Err(error) => return Err(error),
        };
        stores.extend_from_slice(extra);
        Ok(stores)
    }
}

/// Whether one of `paths` is the file `file`.
fn names(paths: &[PathBuf], file: &str) -> bool {
    let file = Path::new(file).canonicalize().ok();
    file.is_some() && paths.iter().any(|path| path.canonicalize().ok() == file)
}

/// The store that releases before 0.16.0 used for the project in the current
/// directory, if `store`, which is used now, is not there yet and that one is.
#[must_use]
pub fn earlier_store(store: &Path) -> Option<PathBuf> {
    let earlier = Path::new(".mif").join("vectors.db");
    (!store.exists() && earlier.is_file()).then_some(earlier)
}

/// Creates `folder`, and what it is in, unless it is there.
///
/// With `private`, for the user alone: a store holds the text of the
/// documents.
///
/// # Errors
///
/// Returns the error of the file system if it cannot be created.
pub fn create_folder(folder: &Path, private: bool) -> std::io::Result<()> {
    let mut builder = std::fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    if private {
        std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
    }
    #[cfg(not(unix))]
    let _ = private;
    builder.create(folder)
}

/// The settings in the configuration file in `folder`, if there is one. A
/// relative path in it is relative to `folder`, and one that starts with `~`
/// to `home`.
fn read(folder: &Path, home: Option<&Path>) -> Result<FolderSettings, FoldersError> {
    let file = folder.join("config.toml");
    let refuse = |reason: String| FoldersError::Config {
        path: file.display().to_string(),
        reason,
    };
    let text = match std::fs::read_to_string(&file) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(FolderSettings::default()),
        Err(e) => return Err(refuse(e.to_string())),
    };
    let settings: FolderSettings = toml::from_str(&text).map_err(|e| refuse(e.to_string()))?;
    let absolute = |path: PathBuf| match (path.strip_prefix("~"), home) {
        (Ok(rest), Some(home)) => Ok(home.join(rest)),
        (Ok(_), None) => Err(refuse(format!(
            "'{}' needs a home folder, and none is known",
            path.display()
        ))),
        (Err(_), _) => Ok(folder.join(path)),
    };
    Ok(FolderSettings {
        data_dir: settings.data_dir.map(absolute).transpose()?,
        cache_dir: settings.cache_dir.map(absolute).transpose()?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn none(_: &str) -> Option<PathBuf> {
        None
    }

    #[test]
    fn defaults_follow_the_specification() {
        let home = tempfile::tempdir().unwrap();
        let folders = Folders::of(&none, Some(home.path()), FolderSettings::default()).unwrap();
        assert_eq!(folders.data, home.path().join(".local/share/mif"));
        assert_eq!(folders.cache, home.path().join(".cache/mif"));

        let relative = |_: &str| Some(PathBuf::from("relative"));
        let same = Folders::of(&relative, Some(home.path()), FolderSettings::default()).unwrap();
        assert_eq!(same, folders);

        let base = home.path().join("x");
        let set = |name: &str| Some(base.join(name));
        let folders = Folders::of(&set, None, FolderSettings::default()).unwrap();
        assert_eq!(folders.data, base.join("XDG_DATA_HOME/mif"));
        assert_eq!(folders.cache, base.join("XDG_CACHE_HOME/mif"));
    }

    #[test]
    fn the_file_overrides_the_defaults_and_arguments_override_the_file() {
        let home = tempfile::tempdir().unwrap();
        let folder = home.path().join(".config/mif");
        std::fs::create_dir_all(&folder).unwrap();
        let write = |text: &str| std::fs::write(folder.join("config.toml"), text).unwrap();
        write("data_dir = 'mine'\ncache_dir = 'models'");
        let arguments = FolderSettings {
            data_dir: None,
            cache_dir: Some("given".into()),
        };
        let folders = Folders::of(&none, Some(home.path()), arguments.clone()).unwrap();
        assert_eq!(folders.data, folder.join("mine"));
        assert_eq!(folders.cache, Path::new("given"));

        write("data_dir = '~/mine'");
        let folders = Folders::of(&none, Some(home.path()), arguments.clone()).unwrap();
        assert_eq!(folders.data, home.path().join("mine"));
        let error = read(&folder, None).unwrap_err();
        assert!(matches!(error, FoldersError::Config { .. }));

        write("datadir = 'mistyped'");
        let error = Folders::of(&none, Some(home.path()), arguments).unwrap_err();
        assert!(matches!(error, FoldersError::Config { .. }));
        assert_eq!(error.to_problem().exit_code, Some(2));
    }

    #[test]
    fn without_a_home_folder_the_arguments_are_enough() {
        let error = Folders::of(&none, None, FolderSettings::default()).unwrap_err();
        assert!(matches!(error, FoldersError::NoHome { .. }));
        let arguments = FolderSettings {
            data_dir: Some("d".into()),
            cache_dir: Some("c".into()),
        };
        Folders::of(&none, None, arguments).unwrap();
    }

    #[test]
    fn projects_of_one_name_have_their_own_store() {
        let folders = Folders {
            data: "/d".into(),
            cache: "/c".into(),
        };
        let (one, other) = (
            folders.store(Path::new("/a/notes")),
            folders.store(Path::new("/b/notes")),
        );
        assert_ne!(one, other);
        assert_eq!(one, folders.store(Path::new("/a/notes")));
        assert!(one.to_string_lossy().contains("notes-"));

        let long = folders.store(&Path::new("/a").join("\u{1f4d3}".repeat(60)));
        let folder = long.parent().unwrap().file_name().unwrap();
        assert!(folder.len() <= 255, "{}", folder.len());
    }
}
