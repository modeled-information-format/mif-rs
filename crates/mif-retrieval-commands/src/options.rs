//! What the program that offers the commands says for all of them.

use std::path::{Path, PathBuf};

use mif_core::{FolderSettings, set_folder_arguments};
use mif_problem::OutputFormat;

use crate::settings::{CommandError, Config, Folders};

/// What the calling program says for every command, in place of the
/// environment and the configuration file. By default it says nothing.
///
/// # Examples
///
/// ```rust
/// use mif_problem::OutputFormat;
/// use mif_retrieval_commands::Options;
///
/// let options = Options {
///     data_dir: Some("indexes".into()),
///     format: Some(OutputFormat::Json),
///     ..Options::default()
/// };
/// assert!(options.cache_dir.is_none());
/// ```
#[derive(Debug, Clone, Default)]
pub struct Options {
    /// The folder that holds the indexes, in place of
    /// `$XDG_DATA_HOME/mif-retrieval` and of the configuration file's
    /// `index_dir`. An index that a command names itself is used where it is.
    pub data_dir: Option<PathBuf>,
    /// The folder for downloaded models, in place of the one that
    /// [`mif_core::Folders`] finds. It holds for the whole process: see
    /// [`mif_core::set_folder_arguments`], which only the first call sets. A
    /// program that also sets the data folder of `mif_core` therefore calls that
    /// itself, with both folders, before it runs a command.
    pub cache_dir: Option<PathBuf>,
    /// How to write an answer. `Json` is the same as the `--json` of a command
    /// that has one. Give only what the user asked for, and not what
    /// [`OutputFormat::select`] finds for errors: `None` leaves it to the
    /// command.
    pub format: Option<OutputFormat>,
}

impl Options {
    /// Whether to answer in JSON, for a command that was given `--json` or not.
    pub(crate) fn json(&self, asked: bool) -> bool {
        asked || self.format == Some(OutputFormat::Json)
    }

    /// The folders, and the configuration file: `named`, or else the default.
    pub(crate) fn configuration(
        &self,
        named: Option<&Path>,
    ) -> Result<(Folders, Config), CommandError> {
        self.configuration_in(Folders::of_environment(self.data_dir.clone())?, named)
    }

    /// The same, with the default in `folders`.
    pub(crate) fn configuration_in(
        &self,
        folders: Folders,
        named: Option<&Path>,
    ) -> Result<(Folders, Config), CommandError> {
        let mut config = Config::load(named, &folders)?;
        if self.data_dir.is_some() {
            config.index_dir = None;
        }
        Ok((folders, config))
    }

    /// Has the models kept in the folder that was given for them, and fails when
    /// this process already keeps them in another.
    pub(crate) fn use_cache_dir(&self) -> Result<(), CommandError> {
        let Some(folder) = &self.cache_dir else {
            return Ok(());
        };
        set_folder_arguments(FolderSettings {
            data_dir: None,
            cache_dir: Some(folder.clone()),
        });
        let used = mif_core::Folders::load()?.cache;
        if used.as_ref() == Some(folder) {
            return Ok(());
        }
        let used = used.unwrap_or_default();
        Err(CommandError::Settings(format!(
            "the folders of this process are already set: its models are kept in '{}', not in '{}'",
            used.display(),
            folder.display()
        )))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_is_written_when_either_asks_for_it() {
        let of = |format| Options {
            format,
            ..Options::default()
        };
        assert!(of(None).json(true) && !of(None).json(false));
        assert!(of(Some(OutputFormat::Json)).json(false));
        let pretty = of(Some(OutputFormat::Pretty));
        assert!(pretty.json(true) && !pretty.json(false));
    }
}
