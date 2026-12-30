//! What a relationship target that is a path leads to.
//!
//! This is the one rule for it (MIF specification, section 5.3): a path with a `/`
//! in front starts at the root of the bundle, and any other at the folder of the
//! document.

use std::collections::BTreeSet;
use std::path::{Component, Path, PathBuf};

use crate::{BundleRecords, Identifier, Outcome, Resolution};

/// What a path leads to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PathTarget {
    /// This file or folder, resolved.
    Found(PathBuf),
    /// Nothing that is there, or that is part of the bundle.
    Nothing,
    /// A place that may not be read. Whether anything is there is not told.
    Refused,
}

/// Whether a path target may lead to a place.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Allowed {
    /// It may.
    Yes,
    /// It is not part of the bundle, nor of one that this links to.
    NotInBundle,
    /// It may not be read.
    NotReadable,
}

/// Follows `target`, a path in a document in `folder`, a resolved folder.
///
/// `roots` are the folders that a path with a `/` in front can start at, the first
/// that holds the path before the others: the root of the bundle, or [`roots_around`]
/// the documents where nothing says what the root is. `allowed` says whether the
/// target may lead to a file; it is asked for the place, which is the resolved folder
/// with the name of the file in it, and for the file that a symbolic link there
/// leads to.
///
/// A `%20` stands for a space, and what follows a `#` is left out, as in a link of
/// Markdown. The spelling has to be exact, also where the file system does not ask
/// for that: the link is broken on another computer otherwise. For the same reason,
/// only a `/` separates steps, and a path that Windows alone understands, such as
/// `sub\b.md` or `C:\b.md`, leads nowhere there either.
#[must_use]
pub fn follow_path(
    target: &str,
    folder: &Path,
    roots: &[PathBuf],
    allowed: &dyn Fn(&Path) -> Allowed,
) -> PathTarget {
    let path = percent_decoded(target.split('#').next().unwrap_or_default());
    let own = [folder.to_path_buf()];
    let (starts, steps) = if path.starts_with('/') {
        (roots, path.trim_start_matches('/'))
    } else {
        (&own[..], path.as_str())
    };
    if !steps.split('/').all(is_one_step) {
        return PathTarget::Nothing;
    }
    let mut outcome = PathTarget::Nothing;
    for start in starts {
        let named = start.join(steps);
        let Ok(file) = named.canonicalize() else {
            if allowed(&without_steps_back(&named)) == Allowed::NotReadable {
                outcome = PathTarget::Refused;
            }
            continue;
        };
        let place = if named.file_name().is_some() {
            place_of(&named)
        } else {
            file.clone()
        };
        // A link may lead out of the bundle, as long as it may be read.
        match (allowed(&place), allowed(&file)) {
            (Allowed::NotInBundle, _) => {},
            (Allowed::NotReadable, _) | (_, Allowed::NotReadable) => {
                outcome = PathTarget::Refused;
            },
            _ if is_spelled_so(start, steps, &file) => return PathTarget::Found(file),
            _ => {},
        }
    }
    outcome
}

impl BundleRecords {
    /// Follows `target`, a path in a document of this bundle that is in `folder`,
    /// a resolved folder. It can lead to a place in the bundle, or in one that this
    /// links to. `may_read` says whether a place may be read.
    #[must_use]
    pub fn follow_path(
        &self,
        target: &str,
        folder: &Path,
        may_read: &dyn Fn(&Path) -> bool,
    ) -> PathTarget {
        let linked = self.linked_folders();
        let allowed = |place: &Path| {
            let is_linked = linked.iter().any(|folder| place.starts_with(folder));
            // First, because a link in the bundle may lead out of it, and never
            // to what may not be read.
            if !may_read(place) {
                Allowed::NotReadable
            } else if place.starts_with(self.root()) || is_linked {
                Allowed::Yes
            } else {
                Allowed::NotInBundle
            }
        };
        follow_path(target, folder, &[self.root().to_path_buf()], &allowed)
    }

    /// What the target of a relationship comes to: [`Self::resolve`], and for a
    /// path what [`Self::follow_path`] finds. A path that leads nowhere is
    /// [`Outcome::Unresolved`]. A web page, and a file that is no concept, stay
    /// [`Outcome::NotDereferenceable`]: they are not missing, and have no record.
    #[must_use]
    pub fn resolve_link(
        &self,
        target: &str,
        folder: &Path,
        may_read: &dyn Fn(&Path) -> bool,
    ) -> Resolution {
        let mut answer = self.resolve(target);
        if !is_path(target) {
            return answer;
        }
        match self.follow_path(target, folder, may_read) {
            PathTarget::Found(file) => {
                if let Some(found) = self.record_at(&file) {
                    answer.outcome = Outcome::Found(found);
                }
            },
            PathTarget::Nothing | PathTarget::Refused => answer.outcome = Outcome::Unresolved,
        }
        answer
    }
}

/// Whether the target of a relationship is a path to a file: no identifier, no web
/// page, and no part of the document itself.
#[must_use]
pub fn is_path(target: &str) -> bool {
    Identifier::parse(target).identifier == Ok(Identifier::NotAUrn)
        && !mif_core::is_uri(target)
        && !target.is_empty()
        && !target.starts_with('#')
}

/// The folders that a path with a `/` in front can start at without a bundle
/// configuration, for documents in `folders`, which have to be resolved.
///
/// They are the folder that holds all of these, and then each one above it but the
/// root of the file system. It is never one inside: `guide/index.md` is not
/// `/index.md`.
#[must_use]
pub fn roots_around(folders: &BTreeSet<PathBuf>) -> Vec<PathBuf> {
    let mut folders = folders.iter();
    let Some(first) = folders.next() else {
        return Vec::new();
    };
    let holds_all = folders.fold(first.clone(), |common, folder| {
        let shared = common.components().zip(folder.components());
        shared
            .take_while(|(one, other)| one == other)
            .map(|(one, _)| one)
            .collect()
    });
    let above = holds_all.ancestors();
    above
        .filter(|folder| folder.parent().is_some())
        .map(Path::to_path_buf)
        .collect()
}

/// `path`, resolved, or as it is if it is not there.
#[must_use]
pub fn resolved(path: &Path) -> PathBuf {
    std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
}

/// The folder that the links in the file `path` start at: the resolved folder that
/// it is in. For a symbolic link, that is the folder of the link.
#[must_use]
pub fn folder_of(path: &Path) -> PathBuf {
    let place = place_of(path);
    place.parent().map_or_else(PathBuf::new, Path::to_path_buf)
}

/// Where the file `path` is: its resolved folder, and its name there. A symbolic
/// link has a place of its own, and the links in the document start there.
#[must_use]
pub fn place_of(path: &Path) -> PathBuf {
    let Some(name) = path.file_name() else {
        return resolved(path);
    };
    let folder = path
        .parent()
        .filter(|folder| !folder.as_os_str().is_empty());
    resolved(folder.unwrap_or_else(|| Path::new("."))).join(name)
}

/// `path` with each `..` taking back the step before it, without a look at the
/// file system.
#[must_use]
fn without_steps_back(path: &Path) -> PathBuf {
    let mut plain = PathBuf::new();
    for step in path.components() {
        match step {
            Component::CurDir => {},
            Component::ParentDir => {
                plain.pop();
            },
            other => plain.push(other),
        }
    }
    plain
}

/// Whether `step`, a part of a path between two `/`, is one step on this computer
/// too. On Windows, `sub\b.md` is two, and `C:` starts again from a disk: joined to a
/// folder, it would replace it.
#[must_use]
fn is_one_step(step: &str) -> bool {
    let mut parts = Path::new(step).components();
    let is_plain = parts.next().is_none_or(|part| {
        !matches!(part, Component::Prefix(_) | Component::RootDir) && part.as_os_str() == step
    });
    is_plain && parts.next().is_none()
}

/// Whether `steps`, which leads from `start` to `resolved`, has each name in the
/// letters of the file system. One that ignores case finds others too, and they
/// lead nowhere on another computer. A folder that cannot be listed is given the
/// benefit of the doubt.
#[must_use]
fn is_spelled_so(start: &Path, steps: &str, resolved: &Path) -> bool {
    let steps = Path::new(steps);
    if steps
        .components()
        .all(|step| matches!(step, Component::Normal(_)))
        && resolved.ends_with(steps)
    {
        return true;
    }
    let mut folder = start.to_path_buf();
    steps.components().all(|step| {
        let is_there = match step {
            Component::Normal(name) => {
                std::fs::read_dir(Path::new(".").join(&folder)).map_or(true, |mut entries| {
                    entries.any(|entry| entry.is_ok_and(|entry| entry.file_name() == name))
                })
            },
            _ => true,
        };
        folder.push(step);
        is_there
    })
}

/// `text` with each `%20` and the like as the character it stands for.
#[must_use]
fn percent_decoded(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut at = 0;
    while let Some(byte) = bytes.get(at) {
        let digits = bytes.get(at + 1..at + 3).filter(|_| *byte == b'%');
        let digits = digits.and_then(|digits| std::str::from_utf8(digits).ok());
        let digits = digits.filter(|digits| digits.bytes().all(|b| b.is_ascii_hexdigit()));
        if let Some(value) = digits.and_then(|digits| u8::from_str_radix(digits, 16).ok()) {
            decoded.push(value);
            at += 3;
        } else {
            decoded.push(*byte);
            at += 1;
        }
    }
    String::from_utf8_lossy(&decoded).into_owned()
}
