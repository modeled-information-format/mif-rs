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
    /// The current directory is the root of a file system. Programs started by
    /// a desktop are often started there, so its store would mix projects.
    #[error("the current directory, '{path}', is no project; name the store")]
    NoProject {
        /// The directory.
        path: String,
    },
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
    /// Nothing is stored for the project in the current directory yet.
    #[error("nothing is stored for the project '{project}' yet: there is no '{store}'")]
    NothingStored {
        /// The current directory.
        project: String,
        /// Its store.
        store: String,
    },
}

impl ToProblem for FoldersError {
    fn to_problem(&self) -> ProblemDetails {
        let meta = match self {
            Self::NoHome { .. } => ProblemMeta {
                slug: "no-home-folder",
                version: "v1",
                title: "No home folder is known",
                status: 500,
                exit_code: 1,
            },
            Self::Config { .. } => ProblemMeta {
                slug: "user-config-invalid",
                version: "v1",
                title: "Invalid configuration file",
                status: 400,
                exit_code: 2,
            },
            Self::CurrentDir(_) => ProblemMeta {
                slug: "current-dir-unavailable",
                version: "v1",
                title: "The current directory is not available",
                status: 500,
                exit_code: 1,
            },
            Self::NoProject { .. } => ProblemMeta {
                slug: "no-project-folder",
                version: "v1",
                title: "The current directory is no project",
                status: 400,
                exit_code: 2,
            },
            Self::EarlierStore { .. } => ProblemMeta {
                slug: "earlier-store-unused",
                version: "v1",
                title: "The documents are in the store of an earlier release",
                status: 400,
                exit_code: 2,
            },
            Self::NothingStored { .. } => ProblemMeta {
                slug: "nothing-stored",
                version: "v1",
                title: "Nothing is stored for this project yet",
                status: 400,
                exit_code: 2,
            },
        };
        let problem = meta.into_details(env!("CARGO_PKG_NAME"), self.to_string());
        let fix = match self {
            Self::EarlierStore { earlier, .. } => format!(
                "Ingest the documents again, or name the earlier store: `--db-path {earlier}` for \
                 mif-cli, `db_path` for mif-mcp."
            ),
            Self::NothingStored { .. } => "Ingest the documents, or work from the folder they \
                 were ingested from: each has its own store. `--db-path` for mif-cli, or `db_path` \
                 for mif-mcp, names another."
                .to_owned(),
            _ => return problem,
        };
        problem.with_suggested_fix(SuggestedFix::new(fix, Applicability::MaybeIncorrect))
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
///     data: Some("/data/mif".into()),
///     cache: Some("/cache/mif".into()),
/// };
/// assert_eq!(folders.models()?, Path::new("/cache/mif/models"));
/// assert!(folders.store(Path::new("/work/notes"))?.starts_with("/data/mif/stores"));
/// # Ok::<(), mif_core::FoldersError>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Folders {
    /// For what cannot be downloaded again: `$XDG_DATA_HOME/mif`. `None` when
    /// it is not set and there is no home folder, which matters only to what
    /// needs it.
    pub data: Option<PathBuf>,
    /// For what can: `$XDG_CACHE_HOME/mif`.
    pub cache: Option<PathBuf>,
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
    /// Returns [`FoldersError::Config`] if the configuration file is there but
    /// cannot be used.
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
        let base = |name: &str, default: &str| {
            variable(name)
                // The specification has a relative path ignored.
                .filter(|path| path.is_absolute())
                .or_else(|| Some(home?.join(default)))
                .map(|base| base.join(FOLDER))
        };
        // With no home folder there is no file, and the arguments may do.
        let config = base("XDG_CONFIG_HOME", ".config").map_or_else(
            || Ok(FolderSettings::default()),
            |folder| read(&folder, home),
        )?;
        let data = arguments.data_dir.or(config.data_dir);
        let cache = arguments.cache_dir.or(config.cache_dir);
        Ok(Self {
            data: data.or_else(|| base("XDG_DATA_HOME", ".local/share")),
            cache: cache.or_else(|| base("XDG_CACHE_HOME", ".cache")),
        })
    }

    /// The folder for downloaded models.
    ///
    /// # Errors
    ///
    /// Returns [`FoldersError::NoHome`] if the folder for it is not known.
    pub fn models(&self) -> Result<PathBuf, FoldersError> {
        let variable = "XDG_CACHE_HOME";
        let cache = self.cache.as_ref();
        Ok(cache
            .ok_or(FoldersError::NoHome { variable })?
            .join("models"))
    }

    /// The vector store of the project in the folder `project`.
    ///
    /// Its folder is named after the project's, with a part that tells it
    /// from another project of that name.
    ///
    /// # Errors
    ///
    /// Returns [`FoldersError::NoHome`] if the folder for it is not known.
    pub fn store(&self, project: &Path) -> Result<PathBuf, FoldersError> {
        let variable = "XDG_DATA_HOME";
        let data = self.data.as_ref();
        let data = data.ok_or(FoldersError::NoHome { variable })?;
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
        Ok(data.join("stores").join(folder).join("vectors.db"))
    }

    /// The vector store of the project in the current directory.
    ///
    /// # Errors
    ///
    /// Returns [`FoldersError::CurrentDir`] if there is no such directory,
    /// [`FoldersError::NoProject`] if it is the root of a file system, and
    /// the errors of [`Self::store`].
    pub fn store_here(&self) -> Result<PathBuf, FoldersError> {
        let here = std::env::current_dir().map_err(FoldersError::CurrentDir)?;
        if here.file_name().is_none() {
            let path = here.display().to_string();
            return Err(FoldersError::NoProject { path });
        }
        self.store(&here)
    }

    /// [`Self::store_here`] for a command that needs what is stored already.
    ///
    /// # Errors
    ///
    /// Returns [`FoldersError::EarlierStore`] if only an earlier release
    /// stored anything (see [`unused_earlier_store`]),
    /// [`FoldersError::NothingStored`] if nothing did, and the errors of
    /// [`Self::store_here`].
    pub fn filled_store_here(&self) -> Result<PathBuf, FoldersError> {
        let store = self.store_here()?;
        // One that may not be looked at is there: opening it says why not.
        if !matches!(store.try_exists(), Ok(false)) {
            return Ok(store);
        }
        let store = store.display().to_string();
        Err(match unused_earlier_store(&[]) {
            Some(earlier) => FoldersError::EarlierStore {
                earlier: earlier.display().to_string(),
                store,
            },
            None => FoldersError::NothingStored {
                project: std::env::current_dir()
                    .map_err(FoldersError::CurrentDir)?
                    .display()
                    .to_string(),
                store,
            },
        })
    }

    /// [`Self::filled_store_here`], followed by the stores `extra` names.
    ///
    /// The store of an earlier release may be one of them. It then stands in
    /// for the one used now, which is left out because it is not there. So is
    /// that of a project with nothing stored, if a store of `extra` is there:
    /// a new project can read a store it shares with others. One in which only
    /// an earlier release stored documents cannot, unless that store is named:
    /// its own documents would be missing from the answer.
    ///
    /// A store named twice is given once (see [`distinct_files`]).
    ///
    /// # Errors
    ///
    /// Returns the errors of [`Self::filled_store_here`].
    pub fn filled_stores_here(&self, extra: &[PathBuf]) -> Result<Vec<PathBuf>, FoldersError> {
        let mut stores = match self.filled_store_here() {
            Ok(store) => vec![store],
            Err(FoldersError::EarlierStore { earlier, .. })
                if names(extra, Path::new(&earlier)) =>
            {
                Vec::new()
            },
            Err(FoldersError::NothingStored { .. })
                if extra
                    .iter()
                    .any(|path| !matches!(path.try_exists(), Ok(false))) =>
            {
                Vec::new()
            },
            Err(error) => return Err(error),
        };
        stores.extend_from_slice(extra);
        Ok(distinct_files(stores))
    }
}

/// `paths` without those that lead to the same file as an earlier one. A store
/// that is read twice gives each of its documents twice.
///
/// # Examples
///
/// ```rust
/// # fn main() -> std::io::Result<()> {
/// let dir = tempfile::tempdir()?;
/// let store = dir.path().join("vectors.db");
/// std::fs::write(&store, "")?;
/// let again = dir.path().join(".").join("vectors.db");
/// assert_eq!(mif_core::distinct_files(vec![store.clone(), again]), [store]);
/// # Ok(())
/// # }
/// ```
#[must_use]
pub fn distinct_files(paths: Vec<PathBuf>) -> Vec<PathBuf> {
    let mut seen = std::collections::HashSet::new();
    paths
        .into_iter()
        .filter(|path| seen.insert(path.canonicalize().unwrap_or_else(|_| path.clone())))
        .collect()
}

/// Whether one of `paths` is the file `file`.
#[must_use]
fn names(paths: &[PathBuf], file: &Path) -> bool {
    let file = file.canonicalize().ok();
    file.is_some() && paths.iter().any(|path| path.canonicalize().ok() == file)
}

/// The store that releases before 0.16.0 used for the project in the current
/// directory, if it is there and none of `named` is it.
#[must_use]
pub fn unused_earlier_store(named: &[PathBuf]) -> Option<PathBuf> {
    let earlier = Path::new(".mif").join("vectors.db");
    (earlier.is_file() && !names(named, &earlier)).then_some(earlier)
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

    #[cfg(unix)]
    #[test]
    fn a_store_that_may_not_be_looked_at_is_not_left_out() {
        use std::os::unix::fs::PermissionsExt;

        let home = tempfile::tempdir().unwrap();
        let folders = Folders::of(&none, Some(home.path()), FolderSettings::default()).unwrap();
        let shared = home.path().join("shared.db");
        std::fs::write(&shared, "").unwrap();
        let extra = [shared];
        assert_eq!(folders.filled_stores_here(&extra).unwrap(), extra);

        let data = home.path().join(".local/share/mif");
        std::fs::create_dir_all(&data).unwrap();
        let allow = |mode| {
            std::fs::set_permissions(&data, std::fs::Permissions::from_mode(mode)).unwrap();
        };
        allow(0o000);
        // The administrator may look at it all the same.
        let refused = std::fs::read_dir(&data).is_err();
        let stores = folders.filled_stores_here(&extra).unwrap();
        allow(0o700);
        assert_eq!(stores.len() == 2, refused);
    }

    #[test]
    fn defaults_follow_the_specification() {
        let home = tempfile::tempdir().unwrap();
        let folders = Folders::of(&none, Some(home.path()), FolderSettings::default()).unwrap();
        assert_eq!(folders.data, Some(home.path().join(".local/share/mif")));
        assert_eq!(folders.cache, Some(home.path().join(".cache/mif")));

        let relative = |_: &str| Some(PathBuf::from("relative"));
        let same = Folders::of(&relative, Some(home.path()), FolderSettings::default()).unwrap();
        assert_eq!(same, folders);

        let base = home.path().join("x");
        let set = |name: &str| Some(base.join(name));
        let folders = Folders::of(&set, None, FolderSettings::default()).unwrap();
        assert_eq!(folders.data, Some(base.join("XDG_DATA_HOME/mif")));
        assert_eq!(folders.cache, Some(base.join("XDG_CACHE_HOME/mif")));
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
        assert_eq!(folders.data, Some(folder.join("mine")));
        assert_eq!(folders.cache, Some("given".into()));

        write("data_dir = '~/mine'");
        let folders = Folders::of(&none, Some(home.path()), arguments.clone()).unwrap();
        assert_eq!(folders.data, Some(home.path().join("mine")));
        let error = read(&folder, None).unwrap_err();
        assert!(matches!(error, FoldersError::Config { .. }));

        write("datadir = 'mistyped'");
        let error = Folders::of(&none, Some(home.path()), arguments).unwrap_err();
        assert!(matches!(error, FoldersError::Config { .. }));
        assert_eq!(error.to_problem().exit_code, Some(2));
    }

    #[test]
    fn without_a_home_folder_only_the_folder_that_is_needed_must_be_given() {
        let arguments = FolderSettings {
            data_dir: None,
            cache_dir: Some("c".into()),
        };
        let folders = Folders::of(&none, None, arguments).unwrap();
        assert_eq!(folders.models().unwrap(), Path::new("c").join("models"));
        let error = folders.store(Path::new("/a/notes")).unwrap_err();
        assert!(matches!(error, FoldersError::NoHome { .. }));
    }

    #[test]
    fn projects_of_one_name_have_their_own_store() {
        let folders = Folders {
            data: Some("/d".into()),
            cache: None,
        };
        let (one, other) = (
            folders.store(Path::new("/a/notes")).unwrap(),
            folders.store(Path::new("/b/notes")).unwrap(),
        );
        assert_ne!(one, other);
        assert_eq!(one, folders.store(Path::new("/a/notes")).unwrap());
        assert!(one.to_string_lossy().contains("notes-"));

        let long = Path::new("/a").join("\u{1f4d3}".repeat(60));
        let long = folders.store(&long).unwrap();
        let folder = long.parent().unwrap().file_name().unwrap();
        assert!(folder.len() <= 255, "{}", folder.len());
    }
}
