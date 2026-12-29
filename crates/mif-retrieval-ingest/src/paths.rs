//! The two forms of a whole path on Windows.

use std::path::Path;

/// The usual form of `path`, to show it or to hand it to another program.
///
/// On Windows, a path that was made whole is `\\?\C:\folder`. It is the one to
/// read files with, because it takes every name. But no user writes it, and not
/// every program that is handed one, such as Git, takes it. This is
/// `C:\folder`, or `path` itself when only the long form names the same thing.
/// On other systems it is `path`.
#[must_use]
pub fn usual_form(path: &Path) -> &Path {
    let plain = path.to_str().filter(|_| cfg!(windows));
    plain.and_then(plain_windows_path).map_or(path, Path::new)
}

/// The usual form of a whole Windows path in its long form. `None` when only
/// that one names the folder: Windows drops a dot or a space at the end of a
/// name from the usual one, and reads the name of a device, such as `NUL` or
/// `con.txt`, as that device.
fn plain_windows_path(path: &str) -> Option<&str> {
    let plain = path.strip_prefix(r"\\?\")?;
    let on_a_drive = plain.as_bytes().get(1) == Some(&b':');
    let kept = |name: &str| !name.ends_with(['.', ' ']) && !is_windows_device(name);
    (on_a_drive && plain.split('\\').all(kept)).then_some(plain)
}

/// Whether Windows reads the file name `name` as a device, whatever its
/// extension. The number of a port can also be a superscript one.
fn is_windows_device(name: &str) -> bool {
    let stem = name.split('.').next().unwrap_or_default();
    let stem = stem.trim_end().to_ascii_uppercase();
    if let Some(port) = stem
        .strip_prefix("COM")
        .or_else(|| stem.strip_prefix("LPT"))
    {
        let mut port = port.chars();
        let number = matches!(port.next(), Some('1'..='9' | '¹' | '²' | '³'));
        return number && port.next().is_none();
    }
    matches!(
        stem.as_str(),
        "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_whole_windows_path_gets_its_usual_form() {
        assert_eq!(plain_windows_path(r"\\?\C:\a\kb"), Some(r"C:\a\kb"));
        for kept in [r"C:\a", r"\\?\UNC\server\kb", r"\\?\C:\a.\kb", "/a/kb"] {
            assert_eq!(plain_windows_path(kept), None, "{kept}");
        }
    }

    #[test]
    fn only_windows_has_two_forms() {
        let long = Path::new(r"\\?\C:\a\kb");
        let usual = if cfg!(windows) {
            Path::new(r"C:\a\kb")
        } else {
            long
        };
        assert_eq!(usual_form(long), usual);
        assert_eq!(usual_form(Path::new("/a/kb")), Path::new("/a/kb"));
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
            "com¹",
            "COM².md",
            "Lpt³.txt",
            "conin$",
            "CONOUT$.log",
        ] {
            let path = format!(r"\\?\C:\{name}\kb");
            assert_eq!(plain_windows_path(&path), None, "{name}");
        }
        for name in [
            "console", "COM", "COM0", "com10", "com¹²", "COM⁴", "lpt", "my.con", "nullable",
            "conin", "con$",
        ] {
            let path = format!(r"\\?\C:\{name}\kb");
            assert_eq!(plain_windows_path(&path), Some(&path[4..]), "{name}");
        }
    }
}
