//! Links from one bundle to another (MIF specification §5.3.1).
//!
//! A bundle may declare the bundles it links to, under `linked_bundles` in
//! its `.mif/config.yaml`. A `urn:mif:<uuid>` relationship target then names
//! the concept whose frontmatter `id` is that UUID: in the bundle that holds
//! the relationship first, then in each declared bundle, in the order
//! declared. The bundles a linked bundle declares are not followed.
//!
//! [`BundleLinks`] reads a bundle and its linked bundles once and answers
//! [`BundleLinks::resolve`] for each target. A target that does not resolve
//! is never an error: the specification keeps the concept valid.
//!
//! This crate does not parse frontmatter, so the caller says how to read the
//! `id` of a file (the binaries use `mif-frontmatter`).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use mif_problem::{Applicability, ProblemDetails, ProblemMeta, SuggestedFix, ToProblem};
use serde::Deserialize;

use crate::urn::{CONCEPT_URN_PREFIX, is_concept_urn};

/// The bundle configuration file, relative to the root of the bundle.
pub const BUNDLE_CONFIG: &str = ".mif/config.yaml";

/// The folder of a bundle's entity records (section 7.4), relative to the root
/// of the bundle.
pub const BUNDLE_ENTITIES: &str = ".mif/entities";

/// File names that are never a concept, in any folder of a bundle (MIF
/// specification §3.3: "Every `.md` file in the bundle other than the OKF
/// reserved filenames `index.md` and `log.md` is a concept"). The walks that
/// ingest and validate documents read such a file when it has frontmatter;
/// this one follows the specification's definition of a concept.
const RESERVED_FILES: [&str; 2] = ["index.md", "log.md"];

/// The sub-namespaces of `urn:mif:` that never name a concept (§6.1). MIF
/// 1.6.0 has all but `bundle`, which the specification reserved after it.
const RESERVED_URN_PREFIXES: [&str; 6] = [
    "urn:mif:entity:",
    "urn:mif:agent:",
    "urn:mif:activity:",
    "urn:mif:conversation:",
    "urn:mif:vector:",
    "urn:mif:bundle:",
];

/// Errors from reading the links of a bundle.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum BundleError {
    /// The bundle configuration cannot be used.
    #[error("cannot use the bundle configuration '{path}': {reason}")]
    Config {
        /// The file.
        path: String,
        /// What is wrong with it.
        reason: String,
    },
}

impl ToProblem for BundleError {
    fn to_problem(&self) -> ProblemDetails {
        ProblemMeta {
            slug: "bundle-config-invalid",
            version: "v1",
            title: "Invalid bundle configuration",
            status: 400,
            exit_code: 2,
        }
        .into_details(env!("CARGO_PKG_NAME"), self.to_string())
        .with_suggested_fix(SuggestedFix::new(
            "Correct `linked_bundles` in the file as the reason says: a list of entries, each \
             with a `name` (lower-case letters, digits and hyphens, used once) and a `location`.",
            Applicability::MaybeIncorrect,
        ))
    }
}

/// A bundle that another bundle declares in `linked_bundles`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinkedBundle {
    /// The name a tool reports the bundle by.
    pub name: String,
    /// The root of the bundle: a path, or an absolute URI. A relative path
    /// is relative to the root of the bundle that declares it.
    pub location: String,
}

/// An entry of `linked_bundles` as YAML gives it. A value written without
/// quotes may read as a number or a boolean (`name: 2024`), which the
/// configuration schema refuses; it is taken as it is here so that the
/// error can say what to do.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Entry {
    name: serde_norway::Value,
    location: serde_norway::Value,
}

impl Entry {
    /// The entry with both values as text, or what is wrong with it.
    fn into_bundle(self) -> Result<LinkedBundle, String> {
        let text = |key: &str, value: serde_norway::Value| match value {
            serde_norway::Value::String(text) => Ok(text),
            serde_norway::Value::Number(_) | serde_norway::Value::Bool(_) => Err(format!(
                "the `{key}` of a linked bundle must be text; write the value in quotes"
            )),
            _ => Err(format!("the `{key}` of a linked bundle must be text")),
        };
        Ok(LinkedBundle {
            name: text("name", self.name)?,
            location: text("location", self.location)?,
        })
    }
}

/// The part of `.mif/config.yaml` this module reads. The file holds other
/// keys (`relationship_types`, `namespaces`), which are not its concern.
#[derive(Debug, Default, Deserialize)]
struct Config {
    #[serde(default)]
    linked_bundles: Option<Vec<Entry>>,
}

/// The bundles that the bundle at `root` declares, in the order declared.
/// A bundle with no configuration file, or none of these, declares none.
///
/// # Errors
///
/// Returns [`BundleError::Config`] if the file is there and cannot be read,
/// is not valid YAML, has a malformed `linked_bundles`, or uses a name
/// twice.
pub fn linked_bundles(root: &Path) -> Result<Vec<LinkedBundle>, BundleError> {
    let path = root.join(BUNDLE_CONFIG);
    let invalid = |reason: String| BundleError::Config {
        path: path.display().to_string(),
        reason,
    };
    let text = match std::fs::read_to_string(&path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(invalid(error.to_string())),
    };
    let config: Option<Config> =
        serde_norway::from_str(&text).map_err(|error| invalid(error.to_string()))?;
    let declared = config
        .and_then(|config| config.linked_bundles)
        .unwrap_or_default()
        .into_iter()
        .map(Entry::into_bundle)
        .collect::<Result<Vec<_>, _>>()
        .map_err(invalid)?;
    let mut seen = Vec::new();
    for bundle in &declared {
        if !is_bundle_name(&bundle.name) {
            return Err(invalid(format!(
                "the linked bundle name '{}' is not lower-case letters, digits and hyphens",
                bundle.name
            )));
        }
        if bundle.location.is_empty() {
            return Err(invalid(format!(
                "the linked bundle '{}' has an empty location",
                bundle.name
            )));
        }
        if seen.contains(&bundle.name.as_str()) {
            return Err(invalid(format!(
                "the linked bundle name '{}' is declared more than once",
                bundle.name
            )));
        }
        seen.push(bundle.name.as_str());
    }
    Ok(declared)
}

/// Whether `name` has the form the configuration schema asks for:
/// `^[a-z0-9][a-z0-9-]*$`.
#[must_use]
fn is_bundle_name(name: &str) -> bool {
    let allowed = |ch: char| ch.is_ascii_lowercase() || ch.is_ascii_digit();
    name.chars().next().is_some_and(allowed) && name.chars().all(|ch| allowed(ch) || ch == '-')
}

/// The root of the bundle that holds `file`: the nearest folder above it
/// that has a bundle configuration ([`BUNDLE_CONFIG`]). `None` when no
/// folder above it has one.
///
/// A `.mif` folder alone does not mark a bundle: releases of these tools
/// before 0.16.0 kept a vector store at `.mif/vectors.db` in whatever folder
/// they were run from.
///
/// A file beneath a folder that the bundle found declares as a linked
/// bundle is a file of that linked bundle, which has no configuration of
/// its own: the answer is `None`, and [`bundle_of`] says which bundle
/// declares it.
#[must_use]
pub fn bundle_root(file: &Path) -> Option<PathBuf> {
    match bundle_of(file) {
        BundlePlace::Root(root) => Some(root),
        _ => None,
    }
}

/// Where a file stands among bundles.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum BundlePlace {
    /// The file is a file of the bundle with this root.
    Root(PathBuf),
    /// The file is beneath a folder that a bundle above it declares as a
    /// linked bundle, and that folder has no configuration of its own. Its
    /// own bundle's links cannot be read.
    InLinkedBundle {
        /// The root of the bundle that declares the linked bundle.
        declared_by: PathBuf,
        /// The declared name of the linked bundle.
        name: String,
    },
    /// No folder above the file has a bundle configuration, or the file
    /// cannot be found.
    NoBundle,
}

/// The nearest folder above `file` that has a bundle configuration.
///
/// The folder is resolved, and the configuration ([`BUNDLE_CONFIG`]) is not
/// read: a caller that may read only some folders checks this folder before
/// it calls [`bundle_of`] or [`linked_bundles`], which do read it.
#[must_use]
pub fn config_root(file: &Path) -> Option<PathBuf> {
    config_root_of_folder(std::fs::canonicalize(file).ok()?.parent()?)
}

/// [`config_root`] for what is in `folder`: that folder, or the nearest one
/// above it, that has a bundle configuration.
#[must_use]
pub fn config_root_of_folder(folder: &Path) -> Option<PathBuf> {
    let folder = std::fs::canonicalize(folder).ok()?;
    folder
        .ancestors()
        .find(|folder| folder.join(BUNDLE_CONFIG).is_file())
        .map(Path::to_path_buf)
}

/// Where `file` stands among bundles: see [`bundle_root`] for the rule.
#[must_use]
pub fn bundle_of(file: &Path) -> BundlePlace {
    std::fs::canonicalize(file)
        .ok()
        .and_then(|file| file.parent().map(bundle_of_folder))
        .unwrap_or(BundlePlace::NoBundle)
}

/// [`bundle_of`] for what is in `folder`. A file reached by a symbolic link
/// is also in the folder of the link, which `bundle_of` does not look at.
#[must_use]
pub fn bundle_of_folder(folder: &Path) -> BundlePlace {
    let Ok(folder) = std::fs::canonicalize(folder) else {
        return BundlePlace::NoBundle;
    };
    let Some(root) = config_root_of_folder(&folder) else {
        return BundlePlace::NoBundle;
    };
    let root = root.as_path();
    let holder = linked_bundles(root)
        .unwrap_or_default()
        .into_iter()
        .filter_map(|bundle| {
            let linked = linked_folder(root, &bundle.location).ok()?;
            let depth = linked.components().count();
            folder.starts_with(linked).then_some((depth, bundle))
        })
        // The innermost, and of two for one folder the first declared.
        .min_by_key(|(depth, _)| std::cmp::Reverse(*depth));
    match holder {
        Some((_, bundle)) => BundlePlace::InLinkedBundle {
            declared_by: root.to_path_buf(),
            name: bundle.name,
        },
        None => BundlePlace::Root(root.to_path_buf()),
    }
}

/// Whether `location` is a URI and not a path. A scheme has at least two
/// characters, so `C:\bundles` stays a path.
#[must_use]
fn is_uri(location: &str) -> bool {
    let Some((scheme, _)) = location.split_once(':') else {
        return false;
    };
    scheme.len() >= 2
        && scheme.starts_with(|ch: char| ch.is_ascii_alphabetic())
        && scheme
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '+' | '.' | '-'))
}

/// Whether two resolved folders are one. Path text first; then the file
/// system's own identifiers, which also recognize another spelling (other
/// letter case where the file system ignores case). A folder that cannot be
/// examined, or a file system that reports no identifiers, is no match.
#[must_use]
fn same_folder(a: &Path, b: &Path) -> bool {
    a == b || same_identifiers(a, b)
}

#[cfg(unix)]
#[must_use]
fn same_identifiers(a: &Path, b: &Path) -> bool {
    use std::os::unix::fs::MetadataExt;

    let (Ok(a), Ok(b)) = (std::fs::metadata(a), std::fs::metadata(b)) else {
        return false;
    };
    a.ino() != 0 && b.ino() != 0 && (a.dev(), a.ino()) == (b.dev(), b.ino())
}

#[cfg(not(unix))]
#[must_use]
fn same_identifiers(_a: &Path, _b: &Path) -> bool {
    false
}

/// The files beneath one folder that hold the records of a bundle.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BundleFiles {
    /// The `.md` files that may be a concept, in path order.
    pub documents: Vec<PathBuf>,
    /// The YAML files in [`BUNDLE_ENTITIES`], in path order. Each may be the
    /// record of an entity (section 7.4).
    pub entities: Vec<PathBuf>,
    /// How many files and folders could not be read.
    pub refused: usize,
}

impl BundleFiles {
    /// Finds the files beneath `root`. The folders in `apart` are not entered:
    /// they are the linked bundles that lie inside this one, whose records are
    /// theirs.
    #[must_use]
    fn find(root: &Path, apart: &[PathBuf]) -> Self {
        let mut found = Self::default();
        found.walk(root, &root.join(BUNDLE_ENTITIES), apart);
        // In path order, so that no answer depends on the order that a folder
        // is listed in.
        found.documents.sort();
        found.entities.sort();
        found
    }

    /// The entity records alone, beneath `root`, for a caller that finds the
    /// documents by rules of its own.
    ///
    /// ```
    /// let none = mif_core::BundleFiles::entities_of(std::path::Path::new("no-such-folder"));
    /// assert_eq!(none, mif_core::BundleFiles::default());
    /// ```
    #[must_use]
    pub fn entities_of(root: &Path) -> Self {
        let mut found = Self::default();
        let folder = root.join(BUNDLE_ENTITIES);
        // `.mif` and `entities` may themselves be links, which lead outside.
        let is_real = |path: &Path| std::fs::symlink_metadata(path).is_ok_and(|at| at.is_dir());
        if is_real(&root.join(".mif")) && is_real(&folder) {
            found.walk(&folder, &folder, &[]);
            found.documents.clear();
            found.entities.sort();
        }
        found
    }

    /// Collects the files beneath `folder`, without the reserved file names.
    /// Hidden folders and `node_modules` are not entered, as in the other walks
    /// of these tools, except `.mif`, which holds a bundle's entity
    /// definitions. No link is followed, to a folder or to a file: a link can
    /// lead outside the bundle, or to a file of another bundle inside it, and
    /// the file it leads to is read where it really is.
    fn walk(&mut self, folder: &Path, entities: &Path, apart: &[PathBuf]) {
        let Ok(entries) = std::fs::read_dir(folder) else {
            self.refused += 1;
            return;
        };
        for entry in entries {
            let Ok((path, kind)) = entry.and_then(|entry| Ok((entry.path(), entry.file_type()?)))
            else {
                self.refused += 1;
                continue;
            };
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            // A folder with a configuration of its own is another bundle,
            // whether or not this one declares it.
            let entered = kind.is_dir()
                && (name == ".mif" || !(name.starts_with('.') || name == "node_modules"))
                && !apart.iter().any(|other| same_folder(other, &path))
                && !path.join(BUNDLE_CONFIG).is_file();
            if entered {
                self.walk(&path, entities, apart);
            } else if kind.is_file() && is_concept_file(&path, &name) {
                self.documents.push(path);
            } else if kind.is_file() && path.starts_with(entities) && is_yaml(&path) {
                self.entities.push(path);
            }
        }
    }
}

/// Whether the file at `path` is YAML, by its name.
#[must_use]
fn is_yaml(path: &Path) -> bool {
    path.extension()
        .is_some_and(|ext| ext == "yaml" || ext == "yml")
}

/// Whether the file at `path`, named `name`, may be a concept.
#[must_use]
fn is_concept_file(path: &Path, name: &str) -> bool {
    path.extension().is_some_and(|ext| ext == "md") && !RESERVED_FILES.contains(&name)
}

/// Why a declared bundle was not read, or not read in full.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum LinkedBundleProblem {
    /// The location is a URI. These tools read folders only.
    Uri,
    /// The location is not a folder.
    NotAFolder,
    /// The location is the declaring bundle, or a folder that holds it.
    HoldsDeclaringBundle,
    /// The caller allows a linked bundle to be read from one folder only,
    /// and the location is not a folder inside it. This is the one answer
    /// for a folder outside it, a folder that is not there, a file, and
    /// every other outcome, so that nothing is told about a place outside
    /// the allowed folder.
    OutsideAllowedFolder,
    /// The location could not be examined.
    Unreadable(String),
    /// Some files or folders of the bundle could not be read. A link to a
    /// concept in one of them is reported as unresolved.
    PartlyRead(usize),
}

/// A declared bundle that was not read, or not read in full.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinkedBundleNote {
    /// The bundle's declared name.
    pub name: String,
    /// The bundle's declared location, as written.
    pub location: String,
    /// What happened.
    pub problem: LinkedBundleProblem,
}

impl LinkedBundleNote {
    /// The note that `problem` stands in the way of reading `bundle`.
    #[must_use]
    pub fn of(bundle: &LinkedBundle, problem: LinkedBundleProblem) -> Self {
        Self {
            name: bundle.name.clone(),
            location: bundle.location.clone(),
            problem,
        }
    }
}

impl std::fmt::Display for LinkedBundleNote {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let Self { name, location, .. } = self;
        write!(f, "linked bundle '{name}': location {location} ")?;
        match &self.problem {
            LinkedBundleProblem::Uri => write!(
                f,
                "is a URI, which this tool does not read; its concepts are not resolved"
            ),
            LinkedBundleProblem::NotAFolder => {
                write!(f, "is not a folder; its concepts are not resolved")
            },
            LinkedBundleProblem::HoldsDeclaringBundle => {
                write!(
                    f,
                    "is this bundle or a folder that holds it; it is not read"
                )
            },
            LinkedBundleProblem::OutsideAllowedFolder => write!(
                f,
                "is not a folder inside the folder this tool may read; its concepts are not \
                 resolved"
            ),
            LinkedBundleProblem::Unreadable(reason) => {
                write!(
                    f,
                    "cannot be read ({reason}); its concepts are not resolved"
                )
            },
            LinkedBundleProblem::PartlyRead(refused) => write!(
                f,
                "cannot be read in full ({refused} file(s) or folder(s) refused); a link to a \
                 concept in one of them is reported as unresolved"
            ),
        }
    }
}

/// A bundle that another one declares, and the folder it is in, or why it is
/// not read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinkedFolder {
    /// The declaration.
    pub bundle: LinkedBundle,
    /// The folder, resolved.
    pub folder: Result<PathBuf, LinkedBundleProblem>,
}

/// A bundle and the bundles it links to, as folders: which of them may be
/// read, and which files each one holds. It reads no document.
#[derive(Debug, Clone)]
pub struct BundleFolders {
    root: PathBuf,
    linked: Vec<LinkedFolder>,
    /// Every declared folder, whether or not it may be read.
    apart: Vec<PathBuf>,
}

impl BundleFolders {
    /// The bundle at `root` and the bundles in `declared`, which the caller has
    /// read from its configuration with [`linked_bundles`].
    ///
    /// With `within`, a linked bundle is read only when its location
    /// resolves to that folder or one beneath it; any other has one answer.
    /// The bundle at `root` itself is read whatever `within` is: the caller
    /// checks it. A server that reads a configuration it did not write uses
    /// this to stay inside the folder it works on.
    #[must_use]
    pub fn new(root: &Path, declared: Vec<LinkedBundle>, within: Option<&Path>) -> Self {
        let root = std::fs::canonicalize(root).unwrap_or_else(|_| root.to_path_buf());
        let folders: Vec<Result<PathBuf, LinkedBundleProblem>> = declared
            .iter()
            .map(|bundle| linked_folder(&root, &bundle.location))
            .collect();
        // A declared bundle may lie inside this one, or inside another
        // declared bundle. Its records are its own, whether or not it may
        // be read, so every walk leaves the other declared folders out.
        let apart = folders.iter().flatten().cloned().collect();
        // With a limit, a location is read only when it resolves to a folder
        // inside the limit, and every other outcome gets one answer: what
        // was found at a place outside the limit is not told.
        let allowed = |folder: Result<PathBuf, LinkedBundleProblem>| match (folder, within) {
            (Err(LinkedBundleProblem::Uri), _) => Err(LinkedBundleProblem::Uri),
            (Ok(folder), Some(within)) if !folder.starts_with(within) => {
                Err(LinkedBundleProblem::OutsideAllowedFolder)
            },
            (Err(_), Some(_)) => Err(LinkedBundleProblem::OutsideAllowedFolder),
            (folder, _) => folder,
        };
        let linked = declared.into_iter().zip(folders);
        let linked = linked.map(|(bundle, folder)| LinkedFolder {
            bundle,
            folder: allowed(folder),
        });
        Self {
            linked: linked.collect(),
            root,
            apart,
        }
    }

    /// The root of the bundle, resolved.
    #[must_use]
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// The bundles that it declares, in the order declared.
    #[must_use]
    pub fn linked(&self) -> &[LinkedFolder] {
        &self.linked
    }

    /// The files of the bundle itself.
    #[must_use]
    pub fn own_files(&self) -> BundleFiles {
        BundleFiles::find(&self.root, &self.apart)
    }

    /// The files of the linked bundle at `folder`.
    #[must_use]
    pub fn files_of(&self, folder: &Path) -> BundleFiles {
        let others = self.apart.iter();
        let others = others.filter(|other| !same_folder(other, folder)).cloned();
        BundleFiles::find(folder, &others.collect::<Vec<_>>())
    }
}

/// The concepts of one bundle: each frontmatter `id`, as a lower-case UUID,
/// with the file that has it.
#[derive(Debug, Default)]
struct Index {
    ids: BTreeMap<String, PathBuf>,
    /// Files and folders that could not be read.
    refused: usize,
}

impl Index {
    /// Reads the documents of `files`. The first file with an id keeps it.
    #[must_use]
    fn read(files: BundleFiles, id_of: &dyn Fn(&Path) -> std::io::Result<Option<String>>) -> Self {
        let mut index = Self {
            ids: BTreeMap::new(),
            refused: files.refused,
        };
        for file in files.documents {
            match id_of(&file) {
                Ok(Some(id)) => {
                    let uuid = id.strip_prefix(CONCEPT_URN_PREFIX).unwrap_or(&id);
                    index.ids.entry(uuid.to_ascii_lowercase()).or_insert(file);
                },
                Ok(None) => {},
                Err(_) => index.refused += 1,
            }
        }
        index
    }
}

/// What a relationship target names.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Resolution<'a> {
    /// The target is not a `urn:mif:` URN, or is in a reserved sub-namespace
    /// that never names a concept: the rule does not apply to it.
    NotAConcept,
    /// The target starts `urn:mif:` and is not `urn:mif:<uuid>`, so it names
    /// no concept.
    Malformed,
    /// A concept of the bundle that holds the relationship.
    Own(&'a Path),
    /// A concept of a linked bundle: the first, in the order declared, that
    /// holds it.
    Linked {
        /// The name of that bundle.
        bundle: &'a str,
        /// The concept's file.
        file: &'a Path,
        /// The later bundles that hold the same UUID.
        also_in: Vec<&'a str>,
    },
    /// No concept of the bundle or of its linked bundles.
    Unresolved,
}

/// A bundle and the bundles it links to, read once.
#[derive(Debug)]
pub struct BundleLinks {
    own: Index,
    linked: Vec<(String, Index)>,
    notes: Vec<LinkedBundleNote>,
}

impl BundleLinks {
    /// Reads the bundle at `root` and each bundle it declares. `id_of` gives
    /// the frontmatter `id` of a file: `Ok(None)` for a file with none, or
    /// one that is no MIF document, and an error for a file that cannot be
    /// read.
    ///
    /// A declared bundle that cannot be read holds nothing, and is in
    /// [`BundleLinks::notes`].
    ///
    /// # Errors
    ///
    /// Returns [`BundleError::Config`] if the bundle's configuration cannot
    /// be used (see [`linked_bundles`]).
    pub fn read(
        root: &Path,
        id_of: &dyn Fn(&Path) -> std::io::Result<Option<String>>,
    ) -> Result<Self, BundleError> {
        Ok(Self::with_declared(
            root,
            linked_bundles(root)?,
            None,
            id_of,
        ))
    }

    /// Reads the bundle at `root` and the bundles in `declared`, which the
    /// caller has read from its configuration with [`linked_bundles`].
    ///
    /// With `within`, a linked bundle is read only when its location
    /// resolves to that folder or one beneath it; any other is noted with
    /// one wording and holds nothing. The bundle
    /// at `root` itself is read whatever `within` is: the caller checks it. A server
    /// that reads a configuration it did not write uses this to stay inside
    /// the folder it works on.
    #[must_use]
    pub fn with_declared(
        root: &Path,
        declared: Vec<LinkedBundle>,
        within: Option<&Path>,
        id_of: &dyn Fn(&Path) -> std::io::Result<Option<String>>,
    ) -> Self {
        let folders = BundleFolders::new(root, declared, within);
        let own = Index::read(folders.own_files(), id_of);
        let mut linked = Vec::new();
        let mut notes = Vec::new();
        for LinkedFolder { bundle, folder } in folders.linked() {
            let (index, problem) = match folder {
                Ok(folder) => {
                    let index = Index::read(folders.files_of(folder), id_of);
                    let refused = index.refused;
                    let problem = (refused > 0).then_some(LinkedBundleProblem::PartlyRead(refused));
                    (index, problem)
                },
                Err(problem) => (Index::default(), Some(problem.clone())),
            };
            notes.extend(problem.map(|problem| LinkedBundleNote::of(bundle, problem)));
            linked.push((bundle.name.clone(), index));
        }
        Self { own, linked, notes }
    }

    /// The declared bundles that were not read, or not read in full.
    #[must_use]
    pub fn notes(&self) -> &[LinkedBundleNote] {
        &self.notes
    }

    /// How many files and folders of the bundle itself could not be read. A
    /// link to a concept in one of them is reported as unresolved.
    #[must_use]
    pub const fn unread(&self) -> usize {
        self.own.refused
    }

    /// How many bundles the bundle declares.
    #[must_use]
    pub const fn declared(&self) -> usize {
        self.linked.len()
    }

    /// What `target` names: the bundle's own concept first, then the first
    /// linked bundle, in the order declared, that holds it. UUIDs are
    /// compared without regard to letter case.
    #[must_use]
    pub fn resolve(&self, target: &str) -> Resolution<'_> {
        if !target.starts_with(CONCEPT_URN_PREFIX)
            || RESERVED_URN_PREFIXES
                .iter()
                .any(|prefix| target.starts_with(prefix))
        {
            return Resolution::NotAConcept;
        }
        if !is_concept_urn(target) {
            return Resolution::Malformed;
        }
        let uuid = target[CONCEPT_URN_PREFIX.len()..].to_ascii_lowercase();
        if let Some(file) = self.own.ids.get(&uuid) {
            return Resolution::Own(file);
        }
        let mut holders = self
            .linked
            .iter()
            .filter_map(|(name, index)| Some((name.as_str(), index.ids.get(&uuid)?)));
        match holders.next() {
            Some((bundle, file)) => Resolution::Linked {
                bundle,
                file,
                also_in: holders.map(|(name, _)| name).collect(),
            },
            None => Resolution::Unresolved,
        }
    }
}

/// The folder a declared `location` names, for the bundle at `root`
/// (already resolved), or why it is not read.
fn linked_folder(root: &Path, location: &str) -> Result<PathBuf, LinkedBundleProblem> {
    if is_uri(location) {
        return Err(LinkedBundleProblem::Uri);
    }
    // No "~" expansion: the specification defines a path or a URI only.
    let folder = root.join(location);
    let metadata = match std::fs::metadata(&folder) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Err(LinkedBundleProblem::NotAFolder);
        },
        Err(error) => return Err(LinkedBundleProblem::Unreadable(error.to_string())),
    };
    if !metadata.is_dir() {
        return Err(LinkedBundleProblem::NotAFolder);
    }
    let folder = std::fs::canonicalize(&folder)
        .map_err(|error| LinkedBundleProblem::Unreadable(error.to_string()))?;
    // A location that is this bundle, or a folder that holds it ("..", "/"),
    // is not another bundle. Reading it would walk this bundle's
    // surroundings, up to the whole disk.
    if root.ancestors().any(|above| same_folder(&folder, above)) {
        return Err(LinkedBundleProblem::HoldsDeclaringBundle);
    }
    Ok(folder)
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;

    use super::*;

    const HERE: &str = "aaaaaaaa-0000-4000-8000-000000000001";
    const THERE: &str = "aaaaaaaa-0000-4000-8000-000000000002";
    const BOTH: &str = "aaaaaaaa-0000-4000-8000-000000000003";
    const NOWHERE: &str = "aaaaaaaa-0000-4000-8000-000000000009";

    /// The `id:` line of a file, which is all these tests need of
    /// frontmatter.
    fn id_of(path: &Path) -> std::io::Result<Option<String>> {
        let text = fs::read_to_string(path)?;
        Ok(text
            .lines()
            .find_map(|line| line.strip_prefix("id: "))
            .map(str::to_owned))
    }

    fn concept(folder: &Path, name: &str, id: &str) {
        fs::create_dir_all(folder).unwrap();
        fs::write(folder.join(name), format!("---\nid: {id}\n---\n\nText.\n")).unwrap();
    }

    fn config(root: &Path, text: &str) {
        fs::create_dir_all(root.join(".mif")).unwrap();
        fs::write(root.join(BUNDLE_CONFIG), text).unwrap();
    }

    /// A story bundle that links to `universe` and then `second`.
    fn bundles() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        let story = dir.path().join("story");
        concept(&story.join("semantic"), "scene.md", HERE);
        config(
            &story,
            "linked_bundles:\n  - name: universe\n    location: ../universe\n  - name: second\n    \
             location: ../second\n",
        );
        concept(&dir.path().join("universe"), "harbor.md", THERE);
        concept(&dir.path().join("universe"), "shared.md", BOTH);
        concept(
            &dir.path().join("second"),
            "shared.md",
            &BOTH.to_uppercase(),
        );
        dir
    }

    fn urn(uuid: &str) -> String {
        format!("urn:mif:{uuid}")
    }

    #[test]
    fn a_target_resolves_in_the_bundle_then_in_the_linked_bundles_in_order() {
        let dir = bundles();
        let links = BundleLinks::read(&dir.path().join("story"), &id_of).unwrap();
        assert_eq!(links.declared(), 2);
        assert!(links.notes().is_empty(), "{:?}", links.notes());

        assert!(
            matches!(links.resolve(&urn(HERE)), Resolution::Own(file) if file.ends_with("scene.md"))
        );
        let harbor = fs::canonicalize(dir.path().join("universe").join("harbor.md")).unwrap();
        assert_eq!(
            links.resolve(&urn(THERE)),
            Resolution::Linked {
                bundle: "universe",
                file: &harbor,
                also_in: Vec::new(),
            }
        );
        // Held by both linked bundles: the first declared is the answer.
        let shared = fs::canonicalize(dir.path().join("universe").join("shared.md")).unwrap();
        assert_eq!(
            links.resolve(&urn(BOTH)),
            Resolution::Linked {
                bundle: "universe",
                file: &shared,
                also_in: vec!["second"],
            }
        );
        assert_eq!(links.resolve(&urn(NOWHERE)), Resolution::Unresolved);
    }

    #[test]
    fn uuids_are_compared_without_regard_to_letter_case() {
        let dir = bundles();
        let links = BundleLinks::read(&dir.path().join("story"), &id_of).unwrap();
        assert!(matches!(
            links.resolve(&urn(&THERE.to_uppercase())),
            Resolution::Linked {
                bundle: "universe",
                ..
            }
        ));
    }

    #[test]
    fn the_rule_does_not_apply_to_other_targets() {
        let dir = bundles();
        let links = BundleLinks::read(&dir.path().join("story"), &id_of).unwrap();
        for target in [
            "../universe/harbor.md",
            "https://example.org/a",
            "urn:isbn:0451450523",
            "urn:mif:entity:person:ada",
            "urn:mif:agent:writer",
            "urn:mif:activity:extraction:mem-001",
            "urn:mif:conversation:conv-456",
            "urn:mif:vector:550e8400-e29b-41d4-a716-446655440000",
            "urn:mif:bundle:ncp-requirements",
        ] {
            assert_eq!(links.resolve(target), Resolution::NotAConcept, "{target}");
        }
        for target in [
            "urn:mif:my-note",
            "urn:mif:aaaaaaaa-0000-4000-8000-00000000000",
        ] {
            assert_eq!(links.resolve(target), Resolution::Malformed, "{target}");
        }
    }

    #[test]
    fn the_bundles_of_a_linked_bundle_are_not_followed() {
        let dir = bundles();
        config(
            &dir.path().join("universe"),
            "linked_bundles:\n  - name: far\n    location: ../far\n",
        );
        concept(&dir.path().join("far"), "moon.md", NOWHERE);
        let links = BundleLinks::read(&dir.path().join("story"), &id_of).unwrap();
        assert_eq!(links.resolve(&urn(NOWHERE)), Resolution::Unresolved);
    }

    #[test]
    fn a_bundle_with_no_configuration_declares_none() {
        let dir = tempfile::tempdir().unwrap();
        concept(dir.path(), "a.md", HERE);
        let links = BundleLinks::read(dir.path(), &id_of).unwrap();
        assert_eq!(links.declared(), 0);
        assert!(matches!(links.resolve(&urn(HERE)), Resolution::Own(_)));
        assert_eq!(links.resolve(&urn(THERE)), Resolution::Unresolved);

        // A file with other keys only, and an empty file, declare none too.
        config(dir.path(), "relationship_types: []\n");
        assert!(linked_bundles(dir.path()).unwrap().is_empty());
        config(dir.path(), "");
        assert!(linked_bundles(dir.path()).unwrap().is_empty());
    }

    #[test]
    fn locations_that_are_not_read_are_noted_by_name() {
        let dir = bundles();
        let story = dir.path().join("story");
        fs::write(dir.path().join("a-file"), "text").unwrap();
        config(
            &story,
            "linked_bundles:\n  - name: remote\n    location: https://example.org/bundles/a/\n  - \
             name: missing\n    location: ../not-there\n  - name: a-file\n    location: \
             ../a-file\n  - name: itself\n    location: .\n  - name: parent\n    location: ..\n  - \
             name: root\n    location: /\n  - name: universe\n    location: ../universe\n",
        );
        let links = BundleLinks::read(&story, &id_of).unwrap();
        let noted: Vec<(&str, &LinkedBundleProblem)> = links
            .notes()
            .iter()
            .map(|note| (note.name.as_str(), &note.problem))
            .collect();
        assert_eq!(
            noted,
            [
                ("remote", &LinkedBundleProblem::Uri),
                ("missing", &LinkedBundleProblem::NotAFolder),
                ("a-file", &LinkedBundleProblem::NotAFolder),
                ("itself", &LinkedBundleProblem::HoldsDeclaringBundle),
                ("parent", &LinkedBundleProblem::HoldsDeclaringBundle),
                ("root", &LinkedBundleProblem::HoldsDeclaringBundle),
            ]
        );
        // A bundle that is not read holds nothing; the one after it is read.
        assert!(matches!(
            links.resolve(&urn(THERE)),
            Resolution::Linked {
                bundle: "universe",
                ..
            }
        ));
        let text = links.notes()[0].to_string();
        assert!(
            text.starts_with("linked bundle 'remote': location https://"),
            "{text}"
        );
    }

    #[cfg(unix)]
    #[test]
    fn another_spelling_of_a_holding_folder_is_not_read() {
        let dir = bundles();
        let story = dir.path().join("story");
        let link = dir.path().join("link-to-parent");
        std::os::unix::fs::symlink(dir.path(), &link).unwrap();
        config(
            &story,
            &format!(
                "linked_bundles:\n  - name: by-link\n    location: {}\n",
                link.display()
            ),
        );
        let links = BundleLinks::read(&story, &id_of).unwrap();
        assert_eq!(
            links.notes()[0].problem,
            LinkedBundleProblem::HoldsDeclaringBundle
        );
    }

    #[cfg(unix)]
    #[test]
    fn a_linked_bundle_that_cannot_be_read_in_full_is_noted() {
        use std::os::unix::fs::PermissionsExt;

        let dir = bundles();
        let closed = dir.path().join("universe").join("people");
        concept(&closed, "ada.md", NOWHERE);
        fs::set_permissions(&closed, fs::Permissions::from_mode(0o000)).unwrap();
        let listable = fs::read_dir(&closed).is_ok(); // true for a superuser
        let links = BundleLinks::read(&dir.path().join("story"), &id_of);
        fs::set_permissions(&closed, fs::Permissions::from_mode(0o700)).unwrap();
        let links = links.unwrap();
        if listable {
            return;
        }
        assert_eq!(links.notes().len(), 1, "{:?}", links.notes());
        assert_eq!(links.notes()[0].name, "universe");
        assert_eq!(links.notes()[0].problem, LinkedBundleProblem::PartlyRead(1));
        assert_eq!(links.resolve(&urn(NOWHERE)), Resolution::Unresolved);
    }

    #[test]
    fn reserved_files_and_hidden_folders_hold_no_concept() {
        let dir = tempfile::tempdir().unwrap();
        concept(dir.path(), "index.md", HERE);
        concept(&dir.path().join(".obsidian"), "a.md", THERE);
        concept(&dir.path().join("node_modules"), "a.md", THERE);
        concept(&dir.path().join(".mif").join("entities"), "ada.md", BOTH);
        let links = BundleLinks::read(dir.path(), &id_of).unwrap();
        assert_eq!(links.resolve(&urn(HERE)), Resolution::Unresolved);
        assert_eq!(links.resolve(&urn(THERE)), Resolution::Unresolved);
        assert!(matches!(links.resolve(&urn(BOTH)), Resolution::Own(_)));
    }

    #[test]
    fn a_malformed_configuration_is_an_error() {
        let dir = tempfile::tempdir().unwrap();
        for (text, reason) in [
            ("linked_bundles: [", "linked_bundles"),
            ("linked_bundles: universe\n", "invalid type"),
            ("linked_bundles:\n  - name: universe\n", "location"),
            (
                "linked_bundles:\n  - name: universe\n    location: ../u\n    extra: 1\n",
                "extra",
            ),
            (
                "linked_bundles:\n  - name: The Universe\n    location: ../u\n",
                "not lower-case",
            ),
            (
                "linked_bundles:\n  - name: universe\n    location: ''\n",
                "empty location",
            ),
            (
                "linked_bundles:\n  - name: universe\n    location: ../u\n  - name: universe\n    \
                 location: ../v\n",
                "more than once",
            ),
        ] {
            config(dir.path(), text);
            let error = BundleLinks::read(dir.path(), &id_of).unwrap_err();
            let message = error.to_string();
            assert!(
                message.contains(reason) || text.ends_with('['),
                "{text}: {message}"
            );
            assert!(message.contains("config.yaml"), "{message}");
            let problem = error.to_problem();
            assert!(problem.problem_type.contains("bundle-config-invalid/v1"));
            assert_eq!(problem.exit_code, Some(2));
        }
    }

    #[test]
    fn the_root_of_a_bundle_is_the_nearest_folder_with_a_configuration() {
        let dir = bundles();
        let story = dir.path().join("story");
        let file = story.join("semantic").join("scene.md");
        assert_eq!(bundle_root(&file), Some(fs::canonicalize(&story).unwrap()));
        // `universe` has no `.mif/config.yaml`, and no folder above it has one.
        let outside = dir.path().join("universe").join("harbor.md");
        assert_eq!(bundle_root(&outside), None);
        assert_eq!(bundle_root(&dir.path().join("no-such-file.md")), None);
    }

    #[test]
    fn a_mif_folder_without_a_configuration_marks_no_bundle() {
        let dir = bundles();
        // What releases before 0.16.0 left in the folder they were run from.
        fs::create_dir_all(dir.path().join("universe").join(".mif")).unwrap();
        fs::write(
            dir.path().join("universe").join(".mif").join("vectors.db"),
            "",
        )
        .unwrap();
        assert_eq!(
            bundle_root(&dir.path().join("universe").join("harbor.md")),
            None
        );
    }

    #[test]
    fn a_linked_bundle_inside_the_bundle_keeps_its_concepts() {
        let dir = tempfile::tempdir().unwrap();
        concept(dir.path(), "scene.md", HERE);
        concept(&dir.path().join("universe"), "harbor.md", THERE);
        config(
            dir.path(),
            "linked_bundles:\n  - name: universe\n    location: ./universe\n",
        );
        let links = BundleLinks::read(dir.path(), &id_of).unwrap();
        assert!(links.notes().is_empty(), "{:?}", links.notes());
        assert!(matches!(links.resolve(&urn(HERE)), Resolution::Own(_)));
        assert!(matches!(
            links.resolve(&urn(THERE)),
            Resolution::Linked {
                bundle: "universe",
                ..
            }
        ));
    }

    #[test]
    fn a_value_that_yaml_reads_as_a_number_says_to_quote_it() {
        let dir = tempfile::tempdir().unwrap();
        config(
            dir.path(),
            "linked_bundles:\n  - name: 2024\n    location: ../2024\n",
        );
        let message = linked_bundles(dir.path()).unwrap_err().to_string();
        assert!(
            message.contains("`name`") && message.contains("in quotes"),
            "{message}"
        );
        config(
            dir.path(),
            "linked_bundles:\n  - name: '2024'\n    location: ../2024\n",
        );
        assert_eq!(linked_bundles(dir.path()).unwrap()[0].name, "2024");
    }

    #[cfg(unix)]
    #[test]
    fn what_the_bundle_itself_could_not_read_is_counted() {
        use std::os::unix::fs::PermissionsExt;

        let dir = bundles();
        let closed = dir.path().join("story").join("private");
        concept(&closed, "secret.md", NOWHERE);
        fs::set_permissions(&closed, fs::Permissions::from_mode(0o000)).unwrap();
        let listable = fs::read_dir(&closed).is_ok(); // true for a superuser
        let links = BundleLinks::read(&dir.path().join("story"), &id_of);
        fs::set_permissions(&closed, fs::Permissions::from_mode(0o700)).unwrap();
        if !listable {
            assert_eq!(links.unwrap().unread(), 1);
        }
    }

    #[test]
    fn a_folder_with_a_configuration_of_its_own_is_another_bundle() {
        let dir = bundles();
        let story = dir.path().join("story");
        // Not declared by `story`, and a bundle all the same.
        concept(&story.join("drafts"), "x.md", NOWHERE);
        config(&story.join("drafts"), "");
        let links = BundleLinks::read(&story, &id_of).unwrap();
        assert_eq!(links.resolve(&urn(NOWHERE)), Resolution::Unresolved);
        // And a file in it has that folder as its bundle.
        assert_eq!(
            bundle_root(&story.join("drafts").join("x.md")),
            Some(fs::canonicalize(story.join("drafts")).unwrap())
        );
    }

    #[test]
    fn a_file_of_a_linked_bundle_inside_the_bundle_is_not_a_file_of_the_bundle() {
        let dir = tempfile::tempdir().unwrap();
        concept(dir.path(), "scene.md", HERE);
        concept(&dir.path().join("universe"), "harbor.md", THERE);
        config(
            dir.path(),
            "linked_bundles:\n  - name: universe\n    location: ./universe\n",
        );
        assert_eq!(
            bundle_root(&dir.path().join("universe").join("harbor.md")),
            None
        );
        assert_eq!(
            bundle_root(&dir.path().join("scene.md")),
            Some(fs::canonicalize(dir.path()).unwrap())
        );
    }

    #[test]
    fn a_linked_bundle_outside_the_allowed_folder_is_not_read() {
        let dir = bundles();
        let story = dir.path().join("story");
        let declared = linked_bundles(&story).unwrap();
        // Allowed: the folder that holds all three bundles.
        let allowed = fs::canonicalize(dir.path()).unwrap();
        let links = BundleLinks::with_declared(&story, declared.clone(), Some(&allowed), &id_of);
        assert!(links.notes().is_empty(), "{:?}", links.notes());
        // Allowed: the story bundle alone. Both linked bundles are outside.
        let allowed = fs::canonicalize(&story).unwrap();
        let links = BundleLinks::with_declared(&story, declared, Some(&allowed), &id_of);
        let problems: Vec<&LinkedBundleProblem> =
            links.notes().iter().map(|note| &note.problem).collect();
        assert_eq!(problems, [&LinkedBundleProblem::OutsideAllowedFolder; 2]);
        assert_eq!(links.resolve(&urn(THERE)), Resolution::Unresolved);
        assert!(
            links.notes()[0]
                .to_string()
                .contains("not a folder inside the folder")
        );
    }

    #[test]
    fn a_linked_bundle_inside_the_bundle_that_may_not_be_read_is_not_read_as_its_own() {
        let dir = tempfile::tempdir().unwrap();
        concept(&dir.path().join("set"), "scene.md", HERE);
        concept(&dir.path().join("universe"), "harbor.md", THERE);
        config(
            dir.path(),
            "linked_bundles:\n  - name: universe\n    location: ./universe\n",
        );
        let allowed = fs::canonicalize(dir.path().join("set")).unwrap();
        let declared = linked_bundles(dir.path()).unwrap();
        let links = BundleLinks::with_declared(dir.path(), declared, Some(&allowed), &id_of);
        assert_eq!(
            links.notes()[0].problem,
            LinkedBundleProblem::OutsideAllowedFolder
        );
        assert_eq!(links.resolve(&urn(THERE)), Resolution::Unresolved);
        assert!(matches!(links.resolve(&urn(HERE)), Resolution::Own(_)));
    }

    #[cfg(unix)]
    #[test]
    fn a_link_to_a_file_is_not_followed() {
        let dir = bundles();
        let story = dir.path().join("story");
        // To a file outside the bundle, and to a file of a linked bundle.
        concept(&dir.path().join("private"), "secret.md", NOWHERE);
        std::os::unix::fs::symlink(
            dir.path().join("private").join("secret.md"),
            story.join("leak.md"),
        )
        .unwrap();
        std::os::unix::fs::symlink(
            dir.path().join("universe").join("harbor.md"),
            story.join("alias.md"),
        )
        .unwrap();
        let links = BundleLinks::read(&story, &id_of).unwrap();
        assert_eq!(links.unread(), 0);
        assert_eq!(links.resolve(&urn(NOWHERE)), Resolution::Unresolved);
        // The concept of the linked bundle is still the linked bundle's.
        assert!(matches!(
            links.resolve(&urn(THERE)),
            Resolution::Linked {
                bundle: "universe",
                ..
            }
        ));
    }

    #[test]
    fn with_a_limit_every_refusal_has_one_answer() {
        let dir = bundles();
        let story = dir.path().join("story");
        fs::write(story.join("a-file"), "text").unwrap();
        let allowed = fs::canonicalize(&story).unwrap();
        let entry = |name: &str, location: &str| LinkedBundle {
            name: name.to_owned(),
            location: location.to_owned(),
        };
        let mut declared = vec![
            entry("there", "../universe"),
            entry("not-there", "/no/such/folder/anywhere"),
            entry("missing-inside", "./missing"),
            entry("a-file", "./a-file"),
            entry("holder", ".."),
        ];
        // A link inside the bundle that leads outside it.
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(dir.path().join("universe"), story.join("probe")).unwrap();
            declared.push(entry("by-link", "./probe"));
        }
        let count = declared.len();
        declared.push(entry("remote", "https://example.org/a/"));
        let links = BundleLinks::with_declared(&story, declared, Some(&allowed), &id_of);
        let problems: Vec<&LinkedBundleProblem> =
            links.notes().iter().map(|note| &note.problem).collect();
        assert_eq!(problems.len(), count + 1, "{problems:?}");
        assert!(
            problems[..count]
                .iter()
                .all(|problem| **problem == LinkedBundleProblem::OutsideAllowedFolder),
            "{problems:?}"
        );
        assert_eq!(problems[count], &LinkedBundleProblem::Uri);
        assert_eq!(links.resolve(&urn(THERE)), Resolution::Unresolved);
    }

    #[test]
    fn a_location_written_in_another_spelling_of_the_allowed_folder_is_read() {
        let dir = bundles();
        let story = dir.path().join("story");
        // The temporary folder's own spelling may differ from its resolved
        // one (`/tmp` and `/private/tmp`); the declaration uses the first.
        let written = dir.path().join("universe");
        let declared = vec![LinkedBundle {
            name: "universe".to_owned(),
            location: written.display().to_string(),
        }];
        let allowed = fs::canonicalize(dir.path()).unwrap();
        let links = BundleLinks::with_declared(&story, declared, Some(&allowed), &id_of);
        assert!(links.notes().is_empty(), "{:?}", links.notes());
        assert!(matches!(
            links.resolve(&urn(THERE)),
            Resolution::Linked { .. }
        ));
    }

    #[test]
    fn a_declared_bundle_inside_another_declared_bundle_keeps_its_concepts() {
        let dir = bundles();
        let story = dir.path().join("story");
        concept(
            &dir.path().join("universe").join("characters"),
            "ada.md",
            NOWHERE,
        );
        for order in [
            "  - name: chars\n    location: ../universe/characters\n  - name: universe\n    \
             location: ../universe\n",
            "  - name: universe\n    location: ../universe\n  - name: chars\n    location: \
             ../universe/characters\n",
        ] {
            config(&story, &format!("linked_bundles:\n{order}"));
            let links = BundleLinks::read(&story, &id_of).unwrap();
            assert_eq!(
                links.resolve(&urn(NOWHERE)),
                Resolution::Linked {
                    bundle: "chars",
                    file: &fs::canonicalize(
                        dir.path()
                            .join("universe")
                            .join("characters")
                            .join("ada.md")
                    )
                    .unwrap(),
                    also_in: Vec::new(),
                },
                "{order}"
            );
        }
    }

    #[test]
    fn a_file_of_a_nested_linked_bundle_names_the_bundle_that_declares_it() {
        let dir = tempfile::tempdir().unwrap();
        concept(&dir.path().join("universe"), "harbor.md", THERE);
        config(
            dir.path(),
            "linked_bundles:\n  - name: universe\n    location: ./universe\n",
        );
        assert_eq!(
            bundle_of(&dir.path().join("universe").join("harbor.md")),
            BundlePlace::InLinkedBundle {
                declared_by: fs::canonicalize(dir.path()).unwrap(),
                name: "universe".to_owned(),
            }
        );
        assert_eq!(
            bundle_of(&dir.path().join("missing.md")),
            BundlePlace::NoBundle
        );

        // Of a bundle within a bundle, the inner one holds the file.
        concept(&dir.path().join("universe/characters"), "ada.md", NOWHERE);
        config(
            dir.path(),
            "linked_bundles:\n  - name: universe\n    location: ./universe\n  \
             - name: chars\n    location: ./universe/characters\n",
        );
        assert_eq!(
            bundle_of(&dir.path().join("universe/characters/ada.md")),
            BundlePlace::InLinkedBundle {
                declared_by: fs::canonicalize(dir.path()).unwrap(),
                name: "chars".to_owned(),
            }
        );
    }

    #[test]
    fn the_folder_with_the_nearest_configuration_is_found_without_reading_it() {
        let dir = bundles();
        let story = dir.path().join("story");
        // Not valid YAML: finding the folder does not read the file.
        config(&story, "linked_bundles: [");
        assert_eq!(
            config_root(&story.join("semantic").join("scene.md")),
            Some(fs::canonicalize(&story).unwrap())
        );
        assert_eq!(
            config_root(&dir.path().join("universe").join("harbor.md")),
            None
        );
    }

    #[test]
    fn a_scheme_has_two_characters_or_more() {
        assert!(is_uri("https://example.org/a/"));
        assert!(is_uri("file:///bundles/a"));
        assert!(!is_uri("C:\\bundles\\a"));
        assert!(!is_uri("../universe"));
        assert!(!is_uri("a folder: with a colon"));
    }
}
