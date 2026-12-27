//! The project folder: the one folder the server works on.
//!
//! A client starts the server wherever it likes, so the folder the process
//! was started in is not a dependable answer to "which project is this".
//! The folder is named with `--project`, or else with `MIF_PROJECT_DIR`, and
//! only then is it the folder the server was started in. Once settled it is
//! the process's working directory, so a relative path a tool is given, and
//! the store chosen for the project, both follow from it.

use std::path::{Component, Path, PathBuf};
use std::sync::OnceLock;

/// The environment variable that names the project folder.
pub const VARIABLE: &str = "MIF_PROJECT_DIR";

/// Where the project folder was learned from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    /// The `--project` argument.
    Argument,
    /// The `MIF_PROJECT_DIR` variable.
    Variable,
    /// The folder the server was started in.
    WorkingDirectory,
}

impl Source {
    /// How to name this source to a reader.
    #[must_use]
    pub const fn describe(self) -> &'static str {
        match self {
            Self::Argument => "--project",
            Self::Variable => VARIABLE,
            Self::WorkingDirectory => "the folder the server was started in",
        }
    }
}

/// The settled project folder and where it came from.
#[derive(Debug, Clone)]
pub struct Project {
    /// The folder, with links resolved.
    pub folder: PathBuf,
    /// Where it was learned from.
    pub source: Source,
}

impl Project {
    /// Whether the folder is the root of a file system. A desktop often
    /// starts a program there; every path is inside it.
    #[must_use]
    pub fn is_root(&self) -> bool {
        self.folder.parent().is_none()
    }
}

static PROJECT: OnceLock<Project> = OnceLock::new();

/// Chooses between the argument, the variable and the working directory.
/// An empty variable counts as unset, so a client that fills it from a
/// value it does not have falls back to the working directory.
#[must_use]
fn choose(
    argument: Option<PathBuf>,
    variable: Option<std::ffi::OsString>,
) -> Option<(PathBuf, Source)> {
    if let Some(folder) = argument {
        return Some((folder, Source::Argument));
    }
    variable
        .filter(|value| !value.is_empty())
        .map(|value| (PathBuf::from(value), Source::Variable))
}

/// Settles the project folder for the life of the process and makes it the
/// working directory.
///
/// # Errors
///
/// Returns an error if a named folder is not a folder that can be entered,
/// or if no folder was named and the working directory cannot be read.
pub fn settle(argument: Option<PathBuf>) -> anyhow::Result<&'static Project> {
    let project = if let Some((named, source)) = choose(argument, std::env::var_os(VARIABLE)) {
        let folder = named.canonicalize().map_err(|error| {
            anyhow::anyhow!(
                "the project folder {} named by {} cannot be used: {error}",
                named.display(),
                source.describe()
            )
        })?;
        std::env::set_current_dir(&folder).map_err(|error| {
            anyhow::anyhow!(
                "the project folder {} named by {} cannot be entered: {error}",
                folder.display(),
                source.describe()
            )
        })?;
        Project { folder, source }
    } else {
        let here = std::env::current_dir()?;
        Project {
            folder: here.canonicalize().unwrap_or(here),
            source: Source::WorkingDirectory,
        }
    };
    Ok(PROJECT.get_or_init(|| project))
}

/// The settled project, or `None` before [`settle`] has run, as in a unit
/// test that calls a tool's function directly.
#[must_use]
pub fn current() -> Option<&'static Project> {
    PROJECT.get()
}

/// `path` with its links resolved as far as it exists, so a file that is
/// about to be written can still be placed. `None` if it cannot be placed:
/// what does not exist yet climbs with `..`, or is a link whose target is
/// not there, which a write would follow to wherever it points.
#[must_use]
fn resolved(path: &Path, base: &Path) -> Option<PathBuf> {
    let absolute = if path.is_absolute() {
        path.to_path_buf()
    } else {
        base.join(path)
    };
    let mut existing = absolute.as_path();
    let mut rest = Vec::new();
    loop {
        if let Ok(real) = existing.canonicalize() {
            let mut placed = real;
            for part in rest.iter().rev() {
                placed.push(part);
            }
            return Some(placed);
        }
        if existing.symlink_metadata().is_ok() {
            // It is there, yet has no real path: a link to nothing.
            return None;
        }
        match existing.components().next_back()? {
            Component::Normal(name) => rest.push(name.to_os_string()),
            _ => return None,
        }
        existing = existing.parent()?;
    }
}

/// The link to nothing that `path` is, or leads through, and why it cannot be
/// followed. A relative path starts at `base`.
#[must_use]
pub fn broken_link(path: &Path, base: &Path) -> Option<(PathBuf, std::io::Error)> {
    base.join(path)
        .ancestors()
        .filter(|part| part.is_symlink())
        .find_map(|link| Some((link.to_path_buf(), std::fs::metadata(link).err()?)))
}

/// Whether `path` is inside `project`, which must have its links resolved.
#[must_use]
fn inside(path: &Path, project: &Path) -> bool {
    resolved(path, project).is_some_and(|placed| placed.starts_with(project))
}

/// Says whether a tool may write to, or ingest, `path`: only inside the
/// project folder. Always allowed before [`settle`] has run.
///
/// # Errors
///
/// Returns the project folder when `path` is outside it.
pub fn allows(path: &Path) -> Result<(), &'static Path> {
    match current() {
        Some(project) if !inside(path, &project.folder) => Err(&project.folder),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::{Source, choose, inside};

    #[test]
    fn the_argument_wins_over_the_variable() {
        let chosen = choose(Some(PathBuf::from("/a")), Some("/b".into()));
        assert_eq!(chosen, Some((PathBuf::from("/a"), Source::Argument)));
    }

    #[test]
    fn the_variable_is_used_when_no_argument_is_given() {
        let chosen = choose(None, Some("/b".into()));
        assert_eq!(chosen, Some((PathBuf::from("/b"), Source::Variable)));
    }

    #[test]
    fn an_empty_variable_counts_as_unset() {
        assert_eq!(choose(None, Some("".into())), None);
        assert_eq!(choose(None, None), None);
    }

    #[test]
    fn a_file_not_yet_written_is_placed_by_its_folder() {
        let dir = tempfile::tempdir().unwrap();
        let project = dir.path().canonicalize().unwrap();
        std::fs::create_dir(project.join("docs")).unwrap();
        assert!(inside(&project.join("docs/new.json"), &project));
        assert!(inside(
            std::path::Path::new("docs/deeper/new.json"),
            &project
        ));
    }

    #[test]
    fn a_path_that_leaves_the_project_is_outside_it() {
        let dir = tempfile::tempdir().unwrap();
        let project = dir.path().canonicalize().unwrap();
        let other = tempfile::tempdir().unwrap();
        assert!(!inside(&other.path().join("new.json"), &project));
        assert!(!inside(std::path::Path::new("../new.json"), &project));
        assert!(!inside(
            std::path::Path::new("missing/../../new.json"),
            &project
        ));
    }

    #[cfg(unix)]
    #[test]
    fn a_link_to_a_file_that_is_not_there_yet_is_outside_it() {
        let dir = tempfile::tempdir().unwrap();
        let project = dir.path().canonicalize().unwrap();
        let other = tempfile::tempdir().unwrap();
        std::os::unix::fs::symlink(other.path().join("absent.json"), project.join("link.json"))
            .unwrap();
        assert!(!inside(&project.join("link.json"), &project));
        assert!(!inside(std::path::Path::new("link.json"), &project));
    }

    #[cfg(unix)]
    #[test]
    fn the_link_that_leads_nowhere_is_named() {
        let dir = tempfile::tempdir().unwrap();
        let link = dir.path().join("link");
        std::os::unix::fs::symlink("absent", &link).unwrap();
        for path in ["link", "link/new.json"] {
            let (named, _) = super::broken_link(std::path::Path::new(path), dir.path()).unwrap();
            assert_eq!(named, link, "{path}");
        }
        assert!(super::broken_link(std::path::Path::new("../new.json"), dir.path()).is_none());
    }

    #[cfg(unix)]
    #[test]
    fn a_link_out_of_the_project_is_outside_it() {
        let dir = tempfile::tempdir().unwrap();
        let project = dir.path().canonicalize().unwrap();
        let other = tempfile::tempdir().unwrap();
        std::os::unix::fs::symlink(other.path(), project.join("link")).unwrap();
        assert!(!inside(&project.join("link/new.json"), &project));
    }
}
