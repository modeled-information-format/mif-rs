//! The audit log of writes a batch job makes to a vector store.
//!
//! One JSON line per write, appended to `audit.log` in the data folder
//! (`$XDG_DATA_HOME/mif` by default): the time, the client that asked, the
//! action, the document, the store, and the outcome.

use std::io::Write as _;
use std::path::{Path, PathBuf};

/// The file the audit log is kept in: `None` when the data folder is not
/// known.
///
/// # Errors
///
/// Returns the error of [`mif_core::Folders::load`]: the user's
/// configuration cannot be used.
fn path() -> Result<Option<PathBuf>, mif_core::FoldersError> {
    // The tests of this crate must not write to the log of whoever runs them.
    if cfg!(test) {
        let folder = format!("mif-mcp-tests-{}", std::process::id());
        return Ok(Some(std::env::temp_dir().join(folder).join("audit.log")));
    }
    let folders = mif_core::Folders::load()?;
    Ok(folders.data.map(|data| data.join("audit.log")))
}

/// An open audit log; a batch opens it once and appends each write to it.
#[derive(Debug)]
pub(crate) struct AuditLog {
    file: std::fs::File,
    client: String,
}

impl AuditLog {
    /// Opens the log for appending, creating it and its folder if absent.
    ///
    /// # Errors
    ///
    /// Returns an I/O error if the user's configuration cannot be used, the
    /// data folder is not known, or the folder or the file cannot be created
    /// or opened.
    pub(crate) fn open(client: &str) -> std::io::Result<Self> {
        let path = path().map_err(std::io::Error::other)?.ok_or_else(|| {
            std::io::Error::new(std::io::ErrorKind::NotFound, "the data folder is not known")
        })?;
        if let Some(parent) = path.parent() {
            mif_core::create_folder(parent, true)?;
        }
        let mut options = std::fs::OpenOptions::new();
        options.create(true).append(true);
        // For the user alone, also in a folder that others may read: it
        // names the documents of every project.
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
        let file = options.open(path)?;
        // One made by an earlier release may be open to others. Whoever does
        // not own the file cannot change that, and can still write to it.
        #[cfg(unix)]
        if let Ok(old) = file.metadata() {
            use std::os::unix::fs::PermissionsExt as _;
            // A link may lead to a device, which is not this program's.
            if old.is_file() && old.permissions().mode() & 0o077 != 0 {
                let _ = file.set_permissions(std::fs::Permissions::from_mode(0o600));
            }
        }
        Ok(Self {
            file,
            client: client.to_owned(),
        })
    }

    /// Appends one write of the document `target` to `store`. The log is one
    /// for every project, so both are written as absolute paths.
    ///
    /// # Errors
    ///
    /// Returns the I/O error if the line cannot be written.
    pub(crate) fn record(
        &mut self,
        action: &str,
        target: &Path,
        store: &Path,
        outcome: &str,
    ) -> std::io::Result<()> {
        let absolute = |path: &Path| {
            let path = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
            path.display().to_string()
        };
        let line = serde_json::json!({
            "time": chrono::Utc::now().to_rfc3339(),
            "client": self.client,
            "action": action,
            "target": absolute(target),
            "store": absolute(store),
            "outcome": outcome,
        });
        // In one write, since another server may be appending its own lines.
        self.file.write_all(format!("{line}\n").as_bytes())
    }
}
