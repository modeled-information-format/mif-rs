//! Writing a file without losing the one that was there.

use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};

/// Told apart in the names of the files being written.
static NEXT: AtomicU64 = AtomicU64::new(0);

/// Writes `contents` to `path`, and keeps the file that was there if that
/// fails.
///
/// [`std::fs::write`] empties a file before it writes, so a full disk loses
/// the old text and the new. Here the text goes to a new file beside the old
/// one, which then takes its place and its permissions. A link is followed,
/// and what it leads to is replaced. A path with no file there, or with
/// something other than a file, such as a device, is written directly, and
/// so is a file in a folder where no other file may be made.
///
/// # Errors
///
/// Returns the error of the file system if `path` cannot be written.
///
/// # Examples
///
/// ```rust
/// # fn main() -> std::io::Result<()> {
/// let dir = tempfile::tempdir()?;
/// let path = dir.path().join("a.md");
/// mif_core::replace_file(&path, b"one")?;
/// mif_core::replace_file(&path, b"two")?;
/// assert_eq!(std::fs::read(&path)?, b"two");
/// # Ok(())
/// # }
/// ```
pub fn replace_file(path: &Path, contents: &[u8]) -> std::io::Result<()> {
    let Some((target, old)) = path
        .canonicalize()
        .ok()
        .and_then(|target| Some((target.clone(), target.metadata().ok()?)))
        .filter(|(_, old)| old.is_file())
    else {
        return std::fs::write(path, contents);
    };
    // A file that may not be written is refused, as a direct write would:
    // taking its place needs leave from the folder alone.
    drop(OpenOptions::new().write(true).open(&target)?);

    let mut name = std::ffi::OsString::from(".");
    name.push(target.file_name().unwrap_or_default());
    name.push(format!(
        ".{}-{}.tmp",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    let beside = target.with_file_name(name);
    let Ok(file) = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&beside)
    else {
        return std::fs::write(&target, contents);
    };
    let written =
        fill(file, contents, old.permissions()).and_then(|()| std::fs::rename(&beside, &target));
    if written.is_err() {
        // The first error is the one to report.
        let _ = std::fs::remove_file(&beside);
    }
    written
}

fn fill(mut file: File, contents: &[u8], permissions: std::fs::Permissions) -> std::io::Result<()> {
    file.write_all(contents)?;
    file.set_permissions(permissions)?;
    file.sync_all()
}

#[cfg(test)]
mod tests {
    use super::replace_file;

    fn names(dir: &std::path::Path) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(dir)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }

    #[test]
    fn a_file_is_replaced_and_nothing_is_left_beside_it() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.md");
        replace_file(&path, b"one").unwrap();
        replace_file(&path, b"two").unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), b"two");
        assert_eq!(names(dir.path()), ["a.md"]);
    }

    #[test]
    fn a_folder_is_not_replaced() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join("folder");
        std::fs::create_dir(&folder).unwrap();
        assert!(replace_file(&folder, b"one").is_err());
        assert!(folder.is_dir());
        assert_eq!(names(dir.path()), ["folder"]);
    }

    #[cfg(unix)]
    #[test]
    fn a_new_file_takes_the_place_of_the_old_one_and_not_of_a_link_to_it() {
        use std::os::unix::fs::{MetadataExt, PermissionsExt};

        let dir = tempfile::tempdir().unwrap();
        let (path, link) = (dir.path().join("a.md"), dir.path().join("link.md"));
        std::fs::write(&path, "one").unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o640)).unwrap();
        std::os::unix::fs::symlink(&path, &link).unwrap();
        let before = std::fs::metadata(&path).unwrap().ino();

        replace_file(&link, b"two").unwrap();
        assert!(link.is_symlink());
        assert_eq!(std::fs::read(&path).unwrap(), b"two");
        let after = std::fs::metadata(&path).unwrap();
        // Another file, so the old one was whole until the new one was.
        assert_ne!(after.ino(), before);
        assert_eq!(after.permissions().mode() & 0o777, 0o640);
    }

    #[cfg(unix)]
    #[test]
    fn a_file_that_may_not_be_written_is_refused() {
        use std::os::unix::fs::PermissionsExt;

        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.md");
        std::fs::write(&path, "one").unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o440)).unwrap();
        // The administrator may write it all the same.
        if std::fs::OpenOptions::new().write(true).open(&path).is_err() {
            assert!(replace_file(&path, b"two").is_err());
            assert_eq!(std::fs::read(&path).unwrap(), b"one");
        }
    }
}
