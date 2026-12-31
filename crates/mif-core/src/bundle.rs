//! Links from one bundle to another (MIF specification §5.3.1).
//!
//! A bundle may declare the bundles it links to, under `linked_bundles` in
//! its `.mif/config.yaml`. A `urn:mif:<uuid>` relationship target then names
//! the concept whose frontmatter `id` is that UUID: in the bundle that holds
//! the relationship first, then in each declared bundle, in the order
//! declared. The bundles a linked bundle declares are not followed.
//!
//! [`BundleFolders`] says which folders these are, and [`BundleFiles`] which
//! files each of them holds. The crate `mif-resolve` finds what a target names
//! in them. This crate reads no frontmatter.

use std::path::{Path, PathBuf};

use mif_problem::{Applicability, ProblemDetails, ProblemMeta, SuggestedFix, ToProblem};
use serde::Deserialize;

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
            "Correct the file as the reason says. `linked_bundles` is a list of entries, each \
             with a `name` (lower-case letters, digits and hyphens, used once) and a `location`; \
             `relationship_types` is a list of entries that each have a `name`; `symmetric` is \
             `true` or `false`, and `weight` a number from 0 to 1.",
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

/// The part of `.mif/config.yaml` that says which bundles are linked. The file
/// holds other keys, which are not the concern of whoever reads this one.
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
    let config: Option<Config> = read_config(root)?;
    let invalid = |reason: String| invalid_config(root, reason);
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

/// The configuration of the bundle at `root`, or `None` if there is none.
fn read_config<T: serde::de::DeserializeOwned>(root: &Path) -> Result<Option<T>, BundleError> {
    let text = match std::fs::read_to_string(root.join(BUNDLE_CONFIG)) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(invalid_config(root, error.to_string())),
    };
    serde_norway::from_str(&text).map_err(|error| invalid_config(root, error.to_string()))
}

fn invalid_config(root: &Path, reason: String) -> BundleError {
    BundleError::Config {
        path: root.join(BUNDLE_CONFIG).display().to_string(),
        reason,
    }
}

/// The part of `.mif/config.yaml` that declares relationship types.
#[derive(Debug, Default, Deserialize)]
struct RelationshipConfig {
    #[serde(default)]
    relationship_types: Option<Vec<Declaration>>,
}

/// An entry of `relationship_types` as it is written. Other keys of it are not
/// read here.
#[derive(Debug, Deserialize)]
struct Declaration {
    name: String,
    namespace: Option<String>,
    symmetric: Option<bool>,
    inverse: Option<String>,
    weight: Option<f64>,
}

impl Declaration {
    /// The type that a document writes for `name`, which is in the namespace of this
    /// entry unless it has a prefix already.
    fn token(&self, name: &str) -> String {
        let token = relationship_token(name);
        match &self.namespace {
            Some(namespace) if !token.contains(':') => {
                format!("{}:{token}", relationship_token(namespace))
            },
            _ => token,
        }
    }
}

/// A relationship type that a bundle declares, with what the declaration states. A
/// field that it does not state is `None`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct DeclaredType {
    /// The type, as a document writes it, such as `farm:breeds-with`.
    pub name: String,
    /// Whether it reads the same both ways.
    pub symmetric: Option<bool>,
    /// What it is called when it is read the other way, as `name` is written.
    pub inverse: Option<String>,
    /// How much following it is worth, against other types.
    pub weight: Option<f64>,
}

/// The relationship types that a bundle declares, in the order of its
/// configuration. See [`declared_relationship_types`].
///
/// # Examples
///
/// ```
/// use mif_core::{DeclaredType, DeclaredTypes};
///
/// let declared: DeclaredTypes = [DeclaredType {
///     name: "moors-at".to_owned(),
///     inverse: Some("holds".to_owned()),
///     ..DeclaredType::default()
/// }]
/// .into_iter()
/// .collect();
/// assert!(declared.contains("moors-at") && declared.contains("holds"));
/// assert_eq!(declared.stated("moors-at").symmetric, None);
/// ```
#[derive(Debug, Clone, Default, PartialEq)]
pub struct DeclaredTypes(Vec<DeclaredType>);

impl DeclaredTypes {
    /// Whether the bundle declares `kind`, by itself or as the inverse of another
    /// type.
    ///
    /// # Examples
    ///
    /// ```
    /// let declared = mif_core::DeclaredTypes::default();
    /// assert!(!declared.contains("moors-at"));
    /// ```
    #[must_use]
    pub fn contains(&self, kind: &str) -> bool {
        let mut types = self.0.iter();
        types.any(|one| one.name == kind || one.inverse.as_deref() == Some(kind))
    }

    /// What is stated for `kind`. If several entries declare it, each field is that
    /// of the last one that states it.
    ///
    /// # Examples
    ///
    /// ```
    /// use mif_core::{DeclaredType, DeclaredTypes};
    ///
    /// let entry = |weight, symmetric| DeclaredType {
    ///     name: "moors-at".to_owned(),
    ///     weight,
    ///     symmetric,
    ///     ..DeclaredType::default()
    /// };
    /// let declared: DeclaredTypes =
    ///     [entry(Some(0.5), None), entry(None, Some(true))].into_iter().collect();
    /// let stated = declared.stated("moors-at");
    /// assert_eq!((stated.weight, stated.symmetric), (Some(0.5), Some(true)));
    /// ```
    #[must_use]
    pub fn stated(&self, kind: &str) -> DeclaredType {
        let nothing = DeclaredType {
            name: kind.to_owned(),
            ..DeclaredType::default()
        };
        let of_kind = self.0.iter().filter(|one| one.name == kind);
        of_kind.fold(nothing, |before, one| DeclaredType {
            name: before.name,
            symmetric: one.symmetric.or(before.symmetric),
            inverse: one.inverse.clone().or(before.inverse),
            weight: one.weight.or(before.weight),
        })
    }

    /// Each entry, in the order of the configuration.
    pub fn iter(&self) -> std::slice::Iter<'_, DeclaredType> {
        self.0.iter()
    }
}

impl<'a> IntoIterator for &'a DeclaredTypes {
    type Item = &'a DeclaredType;
    type IntoIter = std::slice::Iter<'a, DeclaredType>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

impl FromIterator<DeclaredType> for DeclaredTypes {
    fn from_iter<I: IntoIterator<Item = DeclaredType>>(types: I) -> Self {
        Self(types.into_iter().collect())
    }
}

/// The relationship types that the bundle at `root` declares, and the inverse
/// of each, as a document writes them, with what each declaration states.
///
/// They are under `relationship_types` in its configuration (MIF
/// specification, section 8.3): `BreedsWith` in the namespace `farm` is
/// `farm:breeds-with`. A name that has a prefix already keeps it.
/// A bundle with no configuration file, or none of these, declares none.
///
/// # Errors
///
/// Returns [`BundleError::Config`] if the file is there and cannot be read, is
/// not valid YAML, or has a malformed `relationship_types`, such as one with a `weight`
/// that is not from 0 to 1.
pub fn declared_relationship_types(root: &Path) -> Result<DeclaredTypes, BundleError> {
    let config: Option<RelationshipConfig> = read_config(root)?;
    let declared = config.and_then(|config| config.relationship_types);
    let declared = declared.unwrap_or_default();
    let mut weights = declared.iter().filter_map(|entry| entry.weight);
    if let Some(weight) = weights.find(|weight| !(0.0..=1.0).contains(weight)) {
        let reason = format!("a weight is {weight}, and must be from 0 to 1");
        return Err(invalid_config(root, reason));
    }
    let types = declared.into_iter().map(|entry| DeclaredType {
        name: entry.token(&entry.name),
        symmetric: entry.symmetric,
        inverse: entry.inverse.as_deref().map(|name| entry.token(name)),
        weight: entry.weight,
    });
    Ok(types.collect())
}

/// `name`, a relationship type in any spelling, as a document writes it (MIF
/// specification, section 8.1.1).
///
/// # Examples
///
/// ```
/// assert_eq!(mif_core::relationship_token("DerivedFrom"), "derived-from");
/// assert_eq!(mif_core::relationship_token("farm:BreedsWith"), "farm:breeds-with");
/// assert_eq!(mif_core::relationship_token("moors_at"), "moors-at");
/// ```
#[must_use]
pub fn relationship_token(name: &str) -> String {
    let mut token = String::with_capacity(name.len() + 4);
    for ch in name.chars() {
        let is_gap = ch.is_whitespace() || ch == '_';
        let starts_word = ch.is_ascii_uppercase() && !token.is_empty() && !token.ends_with(':');
        if (is_gap || starts_word) && !token.ends_with('-') {
            token.push('-');
        }
        if !is_gap {
            token.extend(ch.to_lowercase());
        }
    }
    token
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
pub fn is_uri(location: &str) -> bool {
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
        let entities = root.join(BUNDLE_ENTITIES);
        Self::sorted(root, &|file| file.starts_with(&entities), apart)
    }

    /// The files beneath `root`, a folder of a set of documents that no
    /// configuration describes. Nothing says where the root of the bundle is, so
    /// the entity records of every `.mif/entities` beneath it are taken. A folder
    /// beneath it with a configuration is another bundle, and is not entered.
    ///
    /// ```
    /// let none = mif_core::BundleFiles::of_set(std::path::Path::new("no-such-folder"));
    /// assert!(none.documents.is_empty());
    /// ```
    #[must_use]
    pub fn of_set(root: &Path) -> Self {
        let is_record = |file: &Path| {
            let mut above = file.ancestors();
            above.any(|folder| folder.ends_with(BUNDLE_ENTITIES))
        };
        Self::sorted(root, &is_record, &[])
    }

    #[must_use]
    fn sorted(root: &Path, is_record: &dyn Fn(&Path) -> bool, apart: &[PathBuf]) -> Self {
        let mut found = Self::default();
        found.walk(root, is_record, apart);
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
            found.walk(&folder, &|_| true, &[]);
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
    fn walk(&mut self, folder: &Path, is_record: &dyn Fn(&Path) -> bool, apart: &[PathBuf]) {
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
                self.walk(&path, is_record, apart);
            } else if kind.is_file() && is_concept_file(&path, &name) {
                self.documents.push(path);
            } else if kind.is_file() && is_yaml(&path) && is_record(&path) {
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

/// Whether `file` has one of the names that no concept has, in any folder of a
/// bundle: `index.md` and `log.md` (MIF specification, section 3.3).
///
/// ```
/// use std::path::Path;
///
/// assert!(mif_core::is_reserved_file(Path::new("semantic/index.md")));
/// assert!(!mif_core::is_reserved_file(Path::new("semantic/harbor.md")));
/// ```
#[must_use]
pub fn is_reserved_file(file: &Path) -> bool {
    file.file_name()
        .is_some_and(|name| RESERVED_FILES.iter().any(|reserved| name == *reserved))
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

    #[test]
    fn declared_relationship_types_are_read_as_documents_write_them() {
        let dir = tempfile::tempdir().unwrap();
        let none = declared_relationship_types(dir.path()).unwrap();
        assert_eq!(none, DeclaredTypes::default());
        config(
            dir.path(),
            "namespaces: {}\nrelationship_types:\n  - {name: MoorsAt, inverse: berth_of, \
             icon: 2}\n  - {name: Breeds, namespace: farm, inverse: 'farm:BredBy'}\n",
        );
        let types = declared_relationship_types(dir.path()).unwrap();
        for name in ["berth-of", "farm:bred-by", "farm:breeds", "moors-at"] {
            assert!(types.contains(name), "{name}");
        }
        assert!(!types.contains("breeds"));
        assert_eq!(types.iter().count(), 2);
    }

    #[test]
    fn a_type_is_written_as_the_specification_says() {
        for (name, token) in [
            ("ConflictsWith", "conflicts-with"),
            ("Uses", "uses"),
            ("HTTPProxy", "h-t-t-p-proxy"),
            ("farm:breeds-with", "farm:breeds-with"),
            ("relates_to", "relates-to"),
            ("Relates To", "relates-to"),
            ("a \t_ b", "a-b"),
        ] {
            assert_eq!(relationship_token(name), token, "{name}");
        }
    }

    #[test]
    fn the_last_declaration_that_states_a_field_of_a_type_holds() {
        let dir = tempfile::tempdir().unwrap();
        config(
            dir.path(),
            "relationship_types:\n  - {name: MoorsAt, symmetric: true, inverse: Holds}\n  \
             - {name: MoorsAt, inverse: Keeps, weight: 0.5}\n",
        );
        let types = declared_relationship_types(dir.path()).unwrap();
        let expected = DeclaredType {
            name: "moors-at".to_owned(),
            symmetric: Some(true),
            inverse: Some("keeps".to_owned()),
            weight: Some(0.5),
        };
        assert_eq!(types.stated("moors-at"), expected);
        assert_eq!(types.stated("uses").symmetric, None);
    }

    #[test]
    fn a_malformed_declaration_of_types_is_an_error_and_not_an_empty_list() {
        let dir = tempfile::tempdir().unwrap();
        for text in [
            "relationship_types: 5",
            "relationship_types: [{inverse: x}]",
            "relationship_types: [{name: X, symmetric: maybe}]",
            "relationship_types: [{name: X, weight: 1.5}]",
            "relationship_types: [{name: X, weight: .nan}]",
            "a: [",
        ] {
            config(dir.path(), text);
            let error = declared_relationship_types(dir.path()).unwrap_err();
            assert!(matches!(error, BundleError::Config { .. }), "{text}");
        }
    }
}
