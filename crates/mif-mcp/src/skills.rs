//! The mif-docs skills this server delivers over the MCP skills extension
//! (`io.modelcontextprotocol/skills`, SEP-2640).
//!
//! The skills of one `mif-docs-plugin` release are vendored under `skills/`
//! and embedded at build time; `skills/VENDOR.json` pins the release and
//! every file's sha256. `--skills-dir` serves a directory instead, and
//! `--no-skills` serves none.

use std::path::{Path, PathBuf};

use rmcp::handler::server::skill_catalog::{
    SKILL_BYTE_LIMIT, SKILL_FILE_LIMIT, SkillCatalog, SkillCatalogError,
};

/// Every embedded skill file: its path below the skills root, and its bytes.
pub(crate) static EMBEDDED: &[(&str, &[u8])] =
    include!(concat!(env!("OUT_DIR"), "/embedded_skills.rs"));

/// The `mif-docs-plugin` release the embedded skills come from.
pub(crate) const PLUGIN_VERSION: &str = env!("MIF_DOCS_SKILLS_VERSION");

/// Where the served skills come from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum SkillSource {
    /// The skills embedded in this binary.
    Embedded,
    /// Every skill below a directory.
    Dir(PathBuf),
    /// No skills: the extension is not declared.
    Off,
}

/// The skills could not be made ready to serve.
#[derive(Debug, thiserror::Error)]
pub(crate) enum SkillsError {
    /// The embedded skills could not be written out to be loaded.
    #[error("cannot unpack the embedded skills to {path}: {source}")]
    Unpack {
        /// The file or folder that could not be written.
        path: String,
        /// The underlying I/O error.
        #[source]
        source: std::io::Error,
    },
    /// The skills directory could not be read.
    #[error(transparent)]
    Load(#[from] SkillCatalogError),
}

/// Loads the skills `source` names: `None` when it is [`SkillSource::Off`].
///
/// The catalog holds every file's bytes, so the embedded skills are written
/// to a temporary folder only for as long as loading takes.
///
/// # Errors
///
/// Returns [`SkillsError`] if the embedded skills cannot be unpacked, or the
/// directory cannot be read.
pub(crate) fn load(source: &SkillSource) -> Result<Option<SkillCatalog>, SkillsError> {
    match source {
        SkillSource::Off => Ok(None),
        SkillSource::Dir(dir) => Ok(Some(SkillCatalog::from_dir(dir.clone())?)),
        SkillSource::Embedded => {
            let unpacked = tempfile::tempdir().map_err(|source| SkillsError::Unpack {
                path: std::env::temp_dir().display().to_string(),
                source,
            })?;
            for (relative, bytes) in EMBEDDED {
                write(&unpacked.path().join(relative), bytes)?;
            }
            Ok(Some(SkillCatalog::from_dir(unpacked.path())?))
        },
    }
}

/// The most folders [`left_out`] names.
const LEFT_OUT_LIMIT: usize = 10;

/// What to say about the folders beneath `dir` that hold a `SKILL.md` and
/// are not in `catalog`: the catalog passes over a skill it cannot serve and
/// tells only a log that nobody reads. A folder that cannot be opened may
/// hold one, and is named too. When there is no skill at all, that is what is
/// said. `None` when all is well.
#[must_use]
pub(crate) fn left_out(dir: &Path, catalog: &SkillCatalog) -> Option<String> {
    let served: Vec<String> = catalog.skills().into_iter().map(|s| s.uri).collect();
    let mut missing = Vec::new();
    find_skills(dir, "", false, &mut |folder| {
        if !served.contains(&skill_uri(folder)) {
            missing.push(if folder.is_empty() {
                "the folder itself".to_owned()
            } else {
                folder.to_owned()
            });
        }
    });
    if missing.is_empty() {
        if served.is_empty() {
            return Some(format!(
                "The skills folder {} holds no skill: each needs a folder of its own beneath it, \
                 with a SKILL.md.",
                dir.display()
            ));
        }
        return None;
    }
    let more = missing.len().saturating_sub(LEFT_OUT_LIMIT);
    missing.truncate(LEFT_OUT_LIMIT);
    let more = if more > 0 {
        format!(", and {more} more")
    } else {
        String::new()
    };
    Some(format!(
        "Some skills in {} are not being served: {}{more}. Each skill needs a folder of its own \
         beneath that one, with a valid SKILL.md, no symbolic links, only files that can be read, \
         and at most {SKILL_FILE_LIMIT} files and {} MiB.",
        dir.display(),
        missing.join(", "),
        SKILL_BYTE_LIMIT / (1024 * 1024)
    ))
}

/// Calls `found` with the path below the skills folder of each folder that
/// holds a `SKILL.md` or cannot be opened. As in the catalog, hidden folders are not entered; a
/// linked folder is looked at, since the catalog leaves it out. `inside` a
/// skill, what is wrong is a fault of that skill, which is named already.
fn find_skills(dir: &Path, relative: &str, inside: bool, found: &mut dyn FnMut(&str)) {
    let is_skill = dir.join("SKILL.md").symlink_metadata().is_ok();
    if is_skill {
        found(relative);
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        if !is_skill && !inside {
            found(relative);
        }
        return;
    };
    // The folder itself is none that the catalog serves, so nothing is inside it.
    let inside = inside || (is_skill && !relative.is_empty());
    let mut entries: Vec<_> = entries.flatten().collect();
    entries.sort_by_key(std::fs::DirEntry::file_name);
    for entry in entries {
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') {
            continue;
        }
        let below = if relative.is_empty() {
            name
        } else {
            format!("{relative}/{name}")
        };
        match entry.file_type() {
            Ok(kind) if kind.is_dir() => find_skills(&entry.path(), &below, inside, found),
            Ok(kind) if kind.is_symlink() && !inside && hides_skill(&entry.path()) => {
                found(&below);
            },
            _ => {},
        }
    }
}

/// Whether the link at `path` leads nowhere, or to a folder that holds a
/// skill. Links beneath that folder are not followed, and only a few levels
/// and folders are looked at: it may be any folder of the disk, and the
/// client waits for the server to start.
#[must_use]
fn hides_skill(path: &Path) -> bool {
    fn holds_skill(dir: &Path, levels: usize, folders: &mut usize) -> bool {
        if *folders == 0 {
            return false;
        }
        *folders -= 1;
        if dir.join("SKILL.md").exists() {
            return true;
        }
        let beneath = std::fs::read_dir(dir).into_iter().flatten().flatten();
        levels > 0
            && beneath
                .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()))
                .filter(|entry| !entry.file_name().to_string_lossy().starts_with('.'))
                .any(|entry| holds_skill(&entry.path(), levels - 1, folders))
    }
    !path.exists() || holds_skill(path, 3, &mut 1000)
}

/// The address the catalog serves the skill in `folder` at.
#[must_use]
fn skill_uri(folder: &str) -> String {
    use std::fmt::Write as _;

    let mut uri = "skill://".to_owned();
    for byte in folder.bytes() {
        if byte.is_ascii_alphanumeric() || b"-._~/".contains(&byte) {
            uri.push(char::from(byte));
        } else {
            let _ = write!(uri, "%{byte:02X}");
        }
    }
    uri.push_str("/SKILL.md");
    uri
}

fn write(path: &Path, bytes: &[u8]) -> Result<(), SkillsError> {
    let unpack = |source| SkillsError::Unpack {
        path: path.display().to_string(),
        source,
    };
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(unpack)?;
    }
    std::fs::write(path, bytes).map_err(unpack)
}

#[cfg(test)]
mod tests {
    use std::fmt::Write as _;

    use sha2::{Digest, Sha256};

    use super::{EMBEDDED, PLUGIN_VERSION, SkillSource, left_out, load};

    fn lock() -> serde_json::Value {
        serde_json::from_str(include_str!("../skills/VENDOR.json")).unwrap()
    }

    #[cfg(unix)]
    #[test]
    fn a_linked_group_of_skills_and_a_broken_link_are_named() {
        let base = tempfile::tempdir().unwrap();
        let shared = base.path().join("shared");
        let skills = base.path().join("skills");
        std::fs::create_dir_all(shared.join("a")).unwrap();
        std::fs::create_dir_all(base.path().join("plain")).unwrap();
        std::fs::create_dir(&skills).unwrap();
        std::fs::write(shared.join("a").join("SKILL.md"), "").unwrap();
        for (name, to) in [("team", "shared"), ("gone", "nowhere"), ("other", "plain")] {
            std::os::unix::fs::symlink(base.path().join(to), skills.join(name)).unwrap();
        }
        // A `SKILL.md` in the folder itself hides nothing beneath it.
        std::fs::write(skills.join("SKILL.md"), "").unwrap();
        // A link deep inside a skill is not one more skill.
        let own = skills.join("own").join("docs");
        std::fs::create_dir_all(&own).unwrap();
        std::fs::write(skills.join("own").join("SKILL.md"), "").unwrap();
        std::os::unix::fs::symlink("nowhere", own.join("old")).unwrap();
        let mut named = Vec::new();
        super::find_skills(&skills, "", false, &mut |folder| {
            named.push(folder.to_owned());
        });
        assert_eq!(named, ["", "gone", "own", "team"]);
    }

    #[test]
    fn vendored_skills_match_the_digests_their_lock_file_pins() {
        let lock = lock();
        let files = lock["files"].as_object().unwrap();
        assert_eq!(files.len(), EMBEDDED.len());
        for (relative, bytes) in EMBEDDED {
            let digest = Sha256::digest(bytes)
                .iter()
                .fold(String::new(), |mut hex, byte| {
                    let _ = write!(hex, "{byte:02x}");
                    hex
                });
            assert_eq!(files[*relative], digest.as_str(), "{relative} drifted");
        }
        assert_eq!(lock["pluginVersion"], PLUGIN_VERSION);
    }

    #[test]
    fn vendored_skills_leave_out_what_the_lock_file_excludes() {
        let lock = lock();
        for name in lock["excluded"].as_object().unwrap().keys() {
            let prefix = format!("{name}/");
            assert!(
                !EMBEDDED.iter().any(|(path, _)| path.starts_with(&prefix)),
                "{name} is excluded and embedded"
            );
        }
        for part in lock["omitted"].as_array().unwrap() {
            let part = format!("/{}/", part.as_str().unwrap());
            assert!(!EMBEDDED.iter().any(|(path, _)| path.contains(&part)));
        }
    }

    #[test]
    fn vendored_skills_all_load_as_one_skill_per_folder() {
        let catalog = load(&SkillSource::Embedded).unwrap().unwrap();
        let skills = catalog.skills();
        let manifests = EMBEDDED
            .iter()
            .filter(|(path, _)| path.ends_with("/SKILL.md"))
            .count();
        assert_eq!(skills.len(), manifests, "a vendored skill was skipped");
        assert!(
            skills
                .iter()
                .any(|skill| skill.uri == "skill://adr/SKILL.md")
        );
        assert!(
            catalog
                .read_resource("skill://doc-set-planner/recipes/kiro.json")
                .is_some()
        );
    }

    #[test]
    fn no_skills_are_loaded_when_they_are_turned_off() {
        assert!(load(&SkillSource::Off).unwrap().is_none());
    }

    #[test]
    fn a_named_directory_is_served_in_place_of_the_embedded_skills() {
        let dir = tempfile::tempdir().unwrap();
        let skill = dir.path().join("only");
        std::fs::create_dir(&skill).unwrap();
        std::fs::write(
            skill.join("SKILL.md"),
            "---\nname: only\ndescription: The one skill here.\n---\n# Only\n",
        )
        .unwrap();
        let catalog = load(&SkillSource::Dir(dir.path().to_path_buf()))
            .unwrap()
            .unwrap();
        let uris: Vec<String> = catalog.skills().into_iter().map(|s| s.uri).collect();
        assert_eq!(uris, ["skill://only/SKILL.md"]);
        assert_eq!(left_out(dir.path(), &catalog), None);

        // The skill's own folder in place of the one that holds it.
        let catalog = load(&SkillSource::Dir(skill.clone())).unwrap().unwrap();
        let said = left_out(&skill, &catalog).unwrap();
        assert!(said.contains("the folder itself"), "{said}");

        std::fs::create_dir(dir.path().join("broken one")).unwrap();
        std::fs::write(dir.path().join("broken one").join("SKILL.md"), "# No\n").unwrap();
        let source = SkillSource::Dir(dir.path().to_path_buf());
        let catalog = load(&source).unwrap().unwrap();
        let said = left_out(dir.path(), &catalog).unwrap();
        assert!(said.contains("served: broken one."), "{said}");
    }

    #[test]
    fn a_skills_folder_with_no_skill_in_it_is_said_to_be_empty() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("a.md"), "# No skill\n").unwrap();
        let source = SkillSource::Dir(dir.path().to_path_buf());
        let catalog = load(&source).unwrap().unwrap();
        let said = left_out(dir.path(), &catalog).unwrap();
        assert!(said.contains("holds no skill"), "{said}");
    }

    #[cfg(unix)]
    #[test]
    fn a_folder_that_cannot_be_opened_is_named() {
        use std::os::unix::fs::PermissionsExt;

        let dir = tempfile::tempdir().unwrap();
        for name in ["good", "private"] {
            let skill = dir.path().join(name);
            std::fs::create_dir(&skill).unwrap();
            let text = format!("---\nname: {name}\ndescription: A skill.\n---\n# It\n");
            std::fs::write(skill.join("SKILL.md"), text).unwrap();
        }
        let private = dir.path().join("private");
        std::fs::set_permissions(&private, std::fs::Permissions::from_mode(0o000)).unwrap();
        // The administrator may open it all the same.
        let refused = std::fs::read_dir(&private).is_err();
        let source = SkillSource::Dir(dir.path().to_path_buf());
        let said = load(&source).map(|catalog| left_out(dir.path(), &catalog.unwrap()));
        std::fs::set_permissions(&private, std::fs::Permissions::from_mode(0o700)).unwrap();
        if refused {
            let said = said.unwrap().unwrap();
            assert!(said.contains("served: private."), "{said}");
        }
    }
}
