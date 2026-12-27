//! Writing a file without losing the one that was there.

use std::path::{Path, PathBuf};

/// Writes `contents` to `path`, and puts back the text that was there if that
/// fails.
///
/// [`std::fs::write`] empties a file before it writes, so a full disk loses
/// the old text and the new. Here the old text is kept in memory and written
/// back, into the room it had. The file stays the same one, with its owner,
/// its permissions, and every link to it. If the program is killed while it
/// writes, the file may be cut short, as with [`std::fs::write`].
///
/// Where there was no file, one that cannot be written in full is removed. A
/// file that may not be read, and something other than a file, such as a
/// device, is written directly.
///
/// # Errors
///
/// Returns the error of the file system if `path` cannot be written. It says
/// so if the old text could not be put back either.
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
    write_or_restore(path, || std::fs::write(path, contents))
}

/// Whether a file can be created at `path`, along with the folders it is to be
/// in. Nothing is left behind.
///
/// # Errors
///
/// Returns the error of the file system if not.
pub fn can_create(path: &Path) -> std::io::Result<()> {
    if path.as_os_str().is_empty() {
        let empty = "the path is empty";
        return Err(std::io::Error::new(std::io::ErrorKind::InvalidInput, empty));
    }
    // A file is made where a link leads, and the folder has to be there.
    let end = end_of(path);
    if end != path {
        std::fs::metadata(
            end.parent()
                .filter(|folder| *folder != Path::new(""))
                .unwrap_or_else(|| Path::new(".")),
        )?;
    }
    let there = end
        .ancestors()
        .skip(1)
        .find(|folder| std::fs::symlink_metadata(folder).is_ok());
    let there = there.unwrap_or_else(|| Path::new("."));
    // It may be a link that leads nowhere.
    std::fs::metadata(there)?;
    let probe = there.join(format!(".mif-{}.tmp", std::process::id()));
    let created = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&probe);
    match created {
        Ok(_) => std::fs::remove_file(&probe),
        // Another thread is asking the same.
        Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => Ok(()),
        Err(error) => Err(error),
    }
}

/// Where a file written to `path` ends up: `path`, or what it links to, there
/// or not.
fn end_of(path: &Path) -> PathBuf {
    let mut end = path.to_path_buf();
    // As many links as a system follows. The rest is for it to refuse.
    for _ in 0..40 {
        let Ok(target) = std::fs::read_link(&end) else {
            break;
        };
        end = end.parent().unwrap_or(&end).join(target);
    }
    end
}

/// Runs `write`, which writes to `path`, and restores the file if it fails.
fn write_or_restore(
    path: &Path,
    write: impl FnOnce() -> std::io::Result<()>,
) -> std::io::Result<()> {
    // Reading a device could take forever.
    let old = if path.is_file() {
        std::fs::read(path).ok()
    } else {
        None
    };
    // A link is to stay, and what is made at its end is not.
    let end = end_of(path);
    let new = std::fs::symlink_metadata(&end)
        .is_err_and(|error| error.kind() == std::io::ErrorKind::NotFound);
    let Err(error) = write() else {
        return Ok(());
    };
    let Some(old) = old else {
        if new {
            // The first error is the one to report.
            let _ = std::fs::remove_file(&end);
        }
        return Err(error);
    };
    // One that could not be opened still has its text.
    if std::fs::read(path).is_ok_and(|now| now == old) || std::fs::write(path, old).is_ok() {
        return Err(error);
    }
    let lost = format!("{error}, and the text that was there could not be put back");
    Err(std::io::Error::new(error.kind(), lost))
}

#[cfg(test)]
mod tests {
    use super::{can_create, replace_file, write_or_restore};

    #[cfg(unix)]
    #[test]
    fn nothing_can_be_created_through_a_link_that_leads_nowhere() {
        let dir = tempfile::tempdir().unwrap();
        let link = dir.path().join("link");
        std::os::unix::fs::symlink(dir.path().join("gone"), &link).unwrap();
        assert!(can_create(&link.join("a.db")).is_err());
        assert!(can_create(&link.join("b/a.db")).is_err());
        // The path itself is the link.
        assert!(can_create(&link).is_ok());
        let lost = dir.path().join("lost.db");
        std::os::unix::fs::symlink("gone/x.db", &lost).unwrap();
        assert!(can_create(&lost).is_err());
    }

    #[cfg(unix)]
    #[test]
    fn a_file_is_created_where_a_chain_of_links_ends() {
        use std::os::unix::fs::{PermissionsExt, symlink};

        let dir = tempfile::tempdir().unwrap();
        let [links, data] = ["links", "data"].map(|name| dir.path().join(name));
        std::fs::create_dir(&links).unwrap();
        std::fs::create_dir(&data).unwrap();
        symlink("second.db", links.join("first.db")).unwrap();
        symlink("../data/real.db", links.join("second.db")).unwrap();
        let first = links.join("first.db");
        assert_eq!(super::end_of(&first), links.join("../data/real.db"));
        let lock = |folder: &std::path::Path, mode| {
            std::fs::set_permissions(folder, std::fs::Permissions::from_mode(mode)).unwrap();
        };
        // The folder of the links may be one that is only read.
        lock(&links, 0o500);
        let made = can_create(&first);
        lock(&links, 0o700);
        made.unwrap();
        lock(&data, 0o500);
        // The administrator may write there all the same.
        let refused = std::fs::write(data.join("try"), "").is_err();
        let made = can_create(&first);
        lock(&data, 0o700);
        assert_eq!(made.is_err(), refused);
        // What is cut short there does not stay, and the links do.
        let cut = write_or_restore(&first, || {
            std::fs::write(&first, "par")?;
            Err(std::io::ErrorKind::StorageFull.into())
        });
        assert!(cut.is_err());
        assert!(!data.join("real.db").exists());
        assert!(first.is_symlink());
        // A bare name links to one beside it.
        assert_eq!(
            super::end_of(std::path::Path::new("a.db")),
            std::path::Path::new("a.db")
        );
    }

    #[test]
    fn a_file_can_be_created_in_folders_that_are_still_to_be_made() {
        let dir = tempfile::tempdir().unwrap();
        can_create(&dir.path().join("b/a.db")).unwrap();
        can_create(std::path::Path::new("a.db")).unwrap();
        assert!(can_create(std::path::Path::new("")).is_err());
    }

    #[test]
    fn a_write_that_fails_halfway_leaves_the_old_text() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.md");
        replace_file(&path, b"the old text").unwrap();
        let full = write_or_restore(&path, || {
            std::fs::write(&path, "the n")?;
            Err(std::io::ErrorKind::StorageFull.into())
        });
        assert_eq!(full.unwrap_err().kind(), std::io::ErrorKind::StorageFull);
        assert_eq!(std::fs::read(&path).unwrap(), b"the old text");

        // Now nothing can be written there any more.
        let lost = write_or_restore(&path, || {
            std::fs::remove_file(&path)?;
            std::fs::create_dir(&path)?;
            Err(std::io::ErrorKind::StorageFull.into())
        });
        let lost = lost.unwrap_err();
        assert_eq!(lost.kind(), std::io::ErrorKind::StorageFull);
        assert!(lost.to_string().contains("could not be put back"), "{lost}");
    }

    #[test]
    fn a_new_file_that_is_cut_short_is_removed() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("new.md");
        let full = write_or_restore(&path, || {
            std::fs::write(&path, "the n")?;
            Err(std::io::ErrorKind::StorageFull.into())
        });
        assert!(full.is_err());
        assert!(!path.exists());
    }

    #[test]
    fn a_folder_is_not_replaced() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join("folder");
        std::fs::create_dir(&folder).unwrap();
        assert!(replace_file(&folder, b"one").is_err());
        assert!(folder.is_dir());
    }

    #[cfg(unix)]
    #[test]
    fn a_file_stays_the_same_one_with_its_links_and_permissions() {
        use std::os::unix::fs::{MetadataExt, PermissionsExt};

        let dir = tempfile::tempdir().unwrap();
        let at = |name: &str| dir.path().join(name);
        let (path, link, twin) = (at("a.md"), at("link.md"), at("twin.md"));
        std::fs::write(&path, "one").unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o640)).unwrap();
        std::os::unix::fs::symlink(&path, &link).unwrap();
        std::fs::hard_link(&path, &twin).unwrap();
        let before = std::fs::metadata(&path).unwrap();

        replace_file(&link, b"two").unwrap();
        assert!(link.is_symlink());
        assert_eq!(std::fs::read(&twin).unwrap(), b"two");
        let after = std::fs::metadata(&path).unwrap();
        assert_eq!(after.ino(), before.ino());
        assert_eq!(after.mode(), before.mode());
        assert_eq!((after.uid(), after.gid()), (before.uid(), before.gid()));
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 3);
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
