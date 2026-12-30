//! The files of a bundle, and of the bundles it links to, as sources.

use std::collections::BTreeMap;
use std::io;
use std::path::{Path, PathBuf};

use mif_core::{
    BundleError, BundleFiles, BundleFolders, LinkedBundle, LinkedBundleNote, LinkedBundleProblem,
    linked_bundles,
};
use mif_frontmatter::FrontmatterError;
use serde_norway::{Mapping, Value};

use crate::{
    EntityRecord, Identifier, Located, Record, Resolution, Resolver, Role, Source, SourceError,
    named_ontology,
};

/// The name of a bundle's own files as a source.
pub const OWN_BUNDLE: &str = "own bundle";

/// The files of one bundle, read once.
#[derive(Debug, Default)]
pub struct FolderSource {
    name: String,
    held: BTreeMap<Identifier, Vec<Located>>,
    unread: usize,
    unusable: Vec<PathBuf>,
    /// The documents whose frontmatter cannot be read.
    unparsed: Vec<PathBuf>,
    refused: Option<SourceError>,
}

impl FolderSource {
    /// Reads `files`, and calls them `name`. Once `stop` says so, the rest is
    /// left out.
    fn read(name: &str, files: BundleFiles, stop: &dyn Fn() -> bool) -> Self {
        let mut source = Self {
            name: name.to_owned(),
            unread: files.refused,
            ..Self::default()
        };
        for file in files.documents {
            if stop() {
                return source;
            }
            source.concept(&file);
        }
        for file in files.entities {
            if stop() {
                return source;
            }
            source.entity(file);
        }
        // Which of an entity's file and a concept comes first, the
        // specification does not say. They rank the same, and are listed in
        // the order of their paths.
        for held in source.held.values_mut() {
            held.sort_by(|a, b| (a.rank, &a.place).cmp(&(b.rank, &b.place)));
        }
        source
    }

    /// A bundle that is not read: it holds nothing, and says why.
    fn refused(name: &str, error: SourceError) -> Self {
        Self {
            name: name.to_owned(),
            refused: Some(error),
            ..Self::default()
        }
    }

    /// How many files and folders could not be read.
    #[must_use]
    pub const fn unread(&self) -> usize {
        self.unread
    }

    /// The files in `.mif/entities/` that have no `id` or no `type`, or are
    /// not YAML.
    #[must_use]
    pub fn unusable(&self) -> &[PathBuf] {
        &self.unusable
    }

    /// The documents whose frontmatter is not a YAML mapping, so that nothing
    /// is known of them.
    #[must_use]
    pub fn unparsed(&self) -> &[PathBuf] {
        &self.unparsed
    }

    /// Each entity here, with every record and concept that claims to be it. With
    /// more than one, the specification does not say which holds (section 7.4).
    pub fn entities(&self) -> impl Iterator<Item = (&Identifier, &[Located])> {
        let all = self.held.iter();
        let all = all.filter(|(id, _)| matches!(id, Identifier::Entity { .. }));
        all.map(|(id, claims)| (id, claims.as_slice()))
    }

    /// A sentence for each entity that is claimed more than once.
    pub fn repeated_entities(&self) -> impl Iterator<Item = (&Identifier, String)> {
        let repeated = self.entities().filter(|(_, claims)| claims.len() > 1);
        repeated.map(|(id, claims)| {
            let files = claims.iter().filter_map(|one| one.place.as_deref());
            let files: Vec<String> = files.map(|file| file.display().to_string()).collect();
            let urn = id.urn().unwrap_or_default();
            (
                id,
                format!("{urn} is claimed more than once: {}", files.join(", ")),
            )
        })
    }

    /// The concept in `file`, a resolved path.
    #[must_use]
    pub fn at(&self, file: &Path) -> Option<&Located> {
        let concepts = self.held.values().flatten();
        let mut concepts = concepts.filter(|one| one.record == Record::Concept);
        concepts.find(|one| one.place.as_deref() == Some(file))
    }

    /// What a caller should be told of these files, in words: how many could not
    /// be read, each document with a mistake in its frontmatter, and each file in
    /// `.mif/entities/` that cannot be used.
    fn warnings(&self) -> impl Iterator<Item = String> + '_ {
        let unread = (self.unread > 0).then(|| {
            format!(
                "{} file(s) or folder(s) of this bundle could not be read; a record in one of \
                 them is reported as unresolved",
                self.unread
            )
        });
        let unusable = self.unusable.iter().map(|file| {
            format!(
                "{} is not used: the record of an entity is YAML with an `id` and a `type`",
                file.display()
            )
        });
        let unparsed = self.unparsed.iter().map(|file| {
            format!(
                "{} is not used: its frontmatter is not valid YAML; a link to its id is reported \
                 as unresolved",
                file.display()
            )
        });
        unread.into_iter().chain(unparsed).chain(unusable)
    }

    fn text(&mut self, file: &Path) -> Option<String> {
        match std::fs::read_to_string(file) {
            Ok(text) => Some(text),
            // Not text, so no document, and not a file that was refused.
            Err(error) if error.kind() == io::ErrorKind::InvalidData => None,
            Err(_) => {
                self.unread += 1;
                None
            },
        }
    }

    fn concept(&mut self, file: &Path) {
        let Some(text) = self.text(file) else {
            return;
        };
        let frontmatter = match mif_frontmatter::parse_markdown(&text) {
            Ok((frontmatter, _)) => frontmatter,
            // A page without frontmatter is no document.
            Err(FrontmatterError::MissingFrontmatter) => return,
            Err(_) => {
                self.unparsed.push(file.to_path_buf());
                return;
            },
        };
        let id = ["@id", "id"].iter().find_map(|key| frontmatter.get(*key));
        let id = id.and_then(|id| Identifier::of_frontmatter_id(id.as_str()?));
        let record = |record, id: &Identifier| Located {
            source: self.name.clone(),
            record,
            id: id.clone(),
            place: Some(file.to_path_buf()),
            name: text_at(&frontmatter, &["title"]),
            entity_type: text_at(&frontmatter, &["entity", "entity_type"]),
            ontology: text_at(&frontmatter, &["ontology", "id"]),
            rank: 0,
        };
        let claimed = text_at(&frontmatter, &["entity", "entity_id"]);
        let kind = text_at(&frontmatter, &["entity", "entity_type"]);
        let entity = claimed.and_then(|id| Identifier::of_described(&id, kind.as_deref()));
        if let Some(entity) = entity {
            // It claims the entity also without an id of its own.
            let of_entity = record(Record::ConceptOfEntity, id.as_ref().unwrap_or(&entity));
            self.held.entry(entity).or_default().push(of_entity);
        }
        let Some(id) = id else {
            return;
        };
        let mut concept = record(Record::Concept, &id);
        // The first file, in the order of their paths, that has an id keeps it.
        let held = self.held.entry(id).or_default();
        concept.rank = held.len();
        held.push(concept);
    }

    fn entity(&mut self, file: PathBuf) {
        let Some(text) = self.text(&file) else {
            return;
        };
        let Some(entity) = EntityRecord::parse(&text) else {
            self.unusable.push(file);
            return;
        };
        self.held
            .entry(entity.id.clone())
            .or_default()
            .push(Located {
                source: self.name.clone(),
                record: Record::Entity,
                id: entity.id,
                place: Some(file),
                name: entity.name,
                entity_type: Some(entity.entity_type),
                ontology: None,
                rank: 0,
            });
    }
}

/// The record that the file at the end of a path is, wherever it is: a markdown
/// file with frontmatter, or a JSON-LD document. `None` for a file that is neither,
/// that cannot be read, or that has a name which no concept has.
fn record_in(file: &Path, source: &str) -> Option<Located> {
    if mif_core::is_reserved_file(file) {
        return None;
    }
    let text = std::fs::read_to_string(file).ok()?;
    let markdown = mif_frontmatter::parse_markdown(&text).ok();
    let markdown = markdown.and_then(|(frontmatter, _)| serde_json::to_value(frontmatter).ok());
    let is_markdown = markdown.is_some();
    let record: serde_json::Value = markdown.or_else(|| serde_json::from_str(&text).ok())?;
    let text_at = |path: &str| record.pointer(path).and_then(serde_json::Value::as_str);
    let id = text_at("/@id").or_else(|| text_at("/id"));
    let id = id.and_then(Identifier::of_frontmatter_id);
    // Any other JSON is data, and no document.
    if id.is_none() && !is_markdown {
        return None;
    }
    Some(Located {
        source: source.to_owned(),
        record: Record::Concept,
        id: id.unwrap_or(Identifier::NotAUrn),
        place: Some(file.to_path_buf()),
        name: text_at("/title").map(str::to_owned),
        entity_type: text_at("/entity/entity_type").map(str::to_owned),
        ontology: text_at("/ontology/id")
            .or_else(|| named_ontology(&record))
            .map(str::to_owned),
        rank: 0,
    })
}

/// The text at `path` in `frontmatter`.
fn text_at(frontmatter: &Mapping, path: &[&str]) -> Option<String> {
    let (first, rest) = path.split_first()?;
    let start = frontmatter.get(*first)?;
    let value = rest.iter().try_fold(start, |at: &Value, key| at.get(*key));
    value?.as_str().map(str::to_owned)
}

impl Source for FolderSource {
    fn name(&self) -> &str {
        &self.name
    }

    fn find(&self, id: &Identifier) -> Result<Vec<Located>, SourceError> {
        self.refused
            .map_or_else(|| Ok(self.held.get(id).cloned().unwrap_or_default()), Err)
    }
}

/// The records of a bundle and of the bundles it links to, one level deep
/// (section 5.3.1), read once.
#[derive(Debug)]
pub struct BundleRecords {
    root: PathBuf,
    own: FolderSource,
    linked: Vec<FolderSource>,
    /// The folder of each linked bundle that is read, resolved.
    linked_folders: Vec<PathBuf>,
    notes: Vec<LinkedBundleNote>,
}

impl BundleRecords {
    /// Reads the bundle at `root` and those in its `linked_bundles`. The folder
    /// needs no configuration: then it links to none.
    ///
    /// # Errors
    ///
    /// Returns [`BundleError`] if the configuration is there and cannot be used.
    ///
    /// # Examples
    ///
    /// ```
    /// use mif_resolve::{BundleRecords, Outcome};
    ///
    /// let folder = std::env::temp_dir().join(format!("mif-resolve-doc-{}", std::process::id()));
    /// let people = folder.join(".mif/entities/person");
    /// std::fs::create_dir_all(&people)?;
    /// std::fs::write(people.join("ada.yaml"), "id: ada\ntype: Person\n")?;
    ///
    /// let records = BundleRecords::read(&folder)?;
    /// let ada = records.resolve("urn:mif:entity:person:ada");
    /// assert!(ada.found().is_some());
    /// let bo = records.resolve("urn:mif:entity:person:bo");
    /// assert_eq!(bo.outcome, Outcome::Unresolved);
    /// # std::fs::remove_dir_all(&folder)?;
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    pub fn read(root: &Path) -> Result<Self, BundleError> {
        Ok(Self::with_declared(
            root,
            linked_bundles(root)?,
            None,
            &|| false,
        ))
    }

    /// Reads the bundle at `root` and the bundles in `declared`, which the
    /// caller has read from its configuration. Each of these is read only if it
    /// lies in `within`, where that is given ([`BundleFolders::new`]).
    ///
    /// `stop` is asked before each file. Once it says yes, the rest is left
    /// out, and the caller drops what was read.
    #[must_use]
    pub fn with_declared(
        root: &Path,
        declared: Vec<LinkedBundle>,
        within: Option<&Path>,
        stop: &dyn Fn() -> bool,
    ) -> Self {
        let folders = BundleFolders::new(root, declared, within);
        let own = FolderSource::read(OWN_BUNDLE, folders.own_files(), stop);
        Self::of_folders(own, &folders, stop)
    }

    /// Reads the folder `root`, resolved, of a set of documents that no
    /// configuration describes ([`BundleFiles::of_set`]).
    pub(crate) fn of_set(root: &Path) -> Self {
        Self::alone(root, BundleFiles::of_set(root))
    }

    /// Reads the bundle at `root`, resolved, that has no configuration of its own:
    /// the one at `by` declares it, with `declared`. Another of those can lie in it,
    /// and its files are not read here.
    pub(crate) fn of_linked(
        root: &Path,
        by: &Path,
        declared: Vec<LinkedBundle>,
        within: Option<&Path>,
    ) -> Self {
        let folders = BundleFolders::new(by, declared, within);
        Self::alone(root, folders.files_of(root))
    }

    /// The bundle at `root`, which holds `files` and links to no other.
    fn alone(root: &Path, files: BundleFiles) -> Self {
        Self {
            root: root.to_path_buf(),
            own: FolderSource::read(OWN_BUNDLE, files, &|| false),
            linked: Vec::new(),
            linked_folders: Vec::new(),
            notes: Vec::new(),
        }
    }

    fn of_folders(own: FolderSource, folders: &BundleFolders, stop: &dyn Fn() -> bool) -> Self {
        let linked_folders = folders.linked().iter();
        let linked_folders = linked_folders.filter_map(|other| other.folder.clone().ok());
        let linked_folders = linked_folders.collect();
        let mut linked = Vec::new();
        let mut notes = Vec::new();
        for other in folders.linked() {
            let name = &other.bundle.name;
            let (source, problem) = match &other.folder {
                Ok(folder) => {
                    let source = FolderSource::read(name, folders.files_of(folder), stop);
                    let unread = source.unread;
                    let problem = (unread > 0).then_some(LinkedBundleProblem::PartlyRead(unread));
                    (source, problem)
                },
                Err(problem) => {
                    let error = match problem {
                        LinkedBundleProblem::Unreadable(_) => SourceError::Unreadable,
                        _ => SourceError::NotRead,
                    };
                    (FolderSource::refused(name, error), Some(problem.clone()))
                },
            };
            notes.extend(problem.map(|problem| LinkedBundleNote::of(&other.bundle, problem)));
            linked.push(source);
        }
        Self {
            root: folders.root().to_path_buf(),
            own,
            linked,
            linked_folders,
            notes,
        }
    }

    /// The root of the bundle, resolved.
    #[must_use]
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// The files of the bundle itself.
    #[must_use]
    pub const fn own(&self) -> &FolderSource {
        &self.own
    }

    /// The folder of each linked bundle that is read, resolved.
    #[must_use]
    pub fn linked_folders(&self) -> &[PathBuf] {
        &self.linked_folders
    }

    /// The concept in `file`, a resolved path, of the bundle or of one that it
    /// links to.
    #[must_use]
    pub fn at(&self, file: &Path) -> Option<&Located> {
        let mut all = std::iter::once(&self.own).chain(&self.linked);
        all.find_map(|source| source.at(file))
    }

    /// The record that the file at the end of a path is: [`Self::at`], or what is in
    /// the file, if it is a document that is no part of these bundles, such as one in
    /// another bundle that lies in this.
    pub(crate) fn record_at(&self, file: &Path) -> Option<Located> {
        let read = || {
            let folders = self.linked.iter().filter(|one| one.refused.is_none());
            let mut folders = folders.zip(&self.linked_folders);
            let linked = folders.find(|(_, folder)| file.starts_with(folder));
            record_in(file, linked.map_or(OWN_BUNDLE, |(source, _)| source.name()))
        };
        self.at(file).cloned().or_else(read)
    }

    /// How many bundles the bundle declares.
    #[must_use]
    pub const fn declared(&self) -> usize {
        self.linked.len()
    }

    /// The declared bundles that were not read, or not read in full.
    #[must_use]
    pub fn notes(&self) -> &[LinkedBundleNote] {
        &self.notes
    }

    /// What a caller should be told beside an answer, in words: the notes, and
    /// what of the bundle itself could not be read or used.
    #[must_use]
    pub fn warnings(&self) -> Vec<String> {
        let notes = self.notes.iter().map(ToString::to_string);
        notes.chain(self.own.warnings()).collect()
    }

    /// A resolver that asks the bundle, then each linked bundle in the order
    /// declared.
    #[must_use]
    pub fn resolver(&self) -> Resolver<'_> {
        let own = Resolver::new().with(Role::Own, &self.own);
        let linked = self.linked.iter();
        linked.fold(own, |resolver, other| resolver.with(Role::Linked, other))
    }

    /// What `asked` comes to in the bundle and in those it links to.
    #[must_use]
    pub fn resolve(&self, asked: &str) -> Resolution {
        self.resolver().resolve(asked)
    }
}
