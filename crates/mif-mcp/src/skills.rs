//! The mif-docs skills this server delivers over the MCP skills extension
//! (`io.modelcontextprotocol/skills`, SEP-2640).
//!
//! The skills of one `mif-docs-plugin` release are vendored under `skills/`
//! and embedded at build time; `skills/VENDOR.json` pins the release and
//! every file's sha256. `--skills-dir` serves a directory instead, and
//! `--no-skills` serves none.

use std::path::{Path, PathBuf};

use rmcp::handler::server::skill_catalog::{SkillCatalog, SkillCatalogError};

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

    use super::{EMBEDDED, PLUGIN_VERSION, SkillSource, load};

    fn lock() -> serde_json::Value {
        serde_json::from_str(include_str!("../skills/VENDOR.json")).unwrap()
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
    }
}
