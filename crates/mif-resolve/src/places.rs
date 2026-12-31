//! Where the documents of a set are, and what the target of a relationship in
//! one of them leads to.
//!
//! Nothing here depends on how a path was written, or on the order in which
//! paths were given: a document is where [`place_of`] says.

use std::cell::{OnceCell, RefCell};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};

use mif_core::{BundlePlace, DeclaredTypes};
use mif_ontology::{End, OntologyError, Target, record_id};
use serde_json::Value;

use crate::paths::{Allowed, PathTarget, follow_path, is_path, place_of, resolved, roots_around};
use crate::record_set::ReadRecord;
use crate::{
    BundleRecords, Identifier, Kind, Located, OWN_BUNDLE, Outcome, Record, Resolver, Role, Source,
    SourceError, named_ontology, stated_entity_type,
};

/// The name of the files that were given, as a source.
const GIVEN: &str = "given files";

/// What the configuration files above a document say of its bundle.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
enum Configured {
    /// This is its root.
    At(PathBuf),
    /// There is one in this folder, outside the limit, so it is not read.
    Outside(PathBuf),
    /// There is none.
    Nowhere,
}

/// A bundle with a configuration.
#[derive(Debug)]
struct Bundle {
    records: BundleRecords,
    /// The relationship types that it declares.
    declared: DeclaredTypes,
}

impl Bundle {
    /// Whether `place` is in a bundle that this one links to. A folder in it with a
    /// configuration of its own is another bundle.
    fn links_to(&self, place: &Path) -> bool {
        let nearest = place.parent().and_then(mif_core::config_root_of_folder);
        let is_apart = |folder: &PathBuf| {
            let nearest = nearest.as_ref();
            nearest.is_some_and(|root| root != folder && root.starts_with(folder))
        };
        let mut folders = self.records.linked_folders().iter();
        folders.any(|folder| place.starts_with(folder) && !is_apart(folder))
    }
}

/// What is known of a file: the record in it, `None` if it is no document, or why
/// it could not be read.
type Known = Result<Option<Held>, String>;

/// The record in a file.
#[derive(Debug, Clone)]
struct Held {
    id: Option<Identifier>,
    /// The entity that it defines (MIF specification, section 7.6).
    defines: Option<Identifier>,
    name: Option<String>,
    entity_type: Option<String>,
    ontology: Option<String>,
}

impl Held {
    fn of(record: &Value) -> Self {
        let text = |path: &str| record.pointer(path).and_then(Value::as_str);
        let entity_type = text("/entity/entity_type");
        let defines = text("/entity/entity_id");
        Self {
            id: record_id(record).and_then(Identifier::of_frontmatter_id),
            defines: defines.and_then(|id| Identifier::of_described(id, entity_type)),
            name: text("/title").map(str::to_owned),
            entity_type: stated_entity_type(record).map(str::to_owned),
            ontology: named_ontology(record).map(str::to_owned),
        }
    }
}

/// The place of each file under an identifier, and what it is under that.
type ByIdentifier = BTreeMap<Identifier, Vec<(PathBuf, Record)>>;

/// The documents that a check knows, and the bundles they are in.
pub struct Places<'r> {
    read: Box<ReadRecord<'r>>,
    /// The folder that may be read in, if there is a limit.
    limit: Option<PathBuf>,
    /// The folders that were given, resolved.
    folders: BTreeSet<PathBuf>,
    /// The place of each file that was given, with its path as it was given.
    files: BTreeMap<PathBuf, PathBuf>,
    /// The places of each file, by its resolved path.
    by_file: BTreeMap<PathBuf, BTreeSet<PathBuf>>,
    /// The records of each given folder without a configuration that may be read,
    /// with what is known of its bundle. Read when they are first needed.
    set: Option<Vec<(Configured, BundleRecords)>>,
    bundles: BTreeMap<PathBuf, Bundle>,
    /// What is known of a file, by each path that it was asked by.
    known: RefCell<HashMap<PathBuf, Known>>,
    /// What the configuration files say of each folder that was asked about.
    configured: RefCell<HashMap<PathBuf, Configured>>,
    /// The given files by the identifiers that lead to them.
    by_identifier: OnceCell<ByIdentifier>,
    /// See [`Self::roots`].
    roots: OnceCell<Vec<PathBuf>>,
    /// What limits the check.
    pub notes: BTreeSet<String>,
}

/// What a target in one document has to be looked for with.
#[derive(Debug)]
pub struct Position {
    /// Where the document is.
    place: PathBuf,
    /// What the configuration files say of its bundle.
    home: Configured,
    /// The relationship types that the bundle declares. `None` if there is a
    /// configuration that may not be read.
    pub declared: Option<DeclaredTypes>,
}

impl Position {
    /// The root of the bundle, if it has a configuration that may be read.
    pub(crate) fn root(&self) -> Option<&Path> {
        match &self.home {
            Configured::At(root) => Some(root),
            Configured::Outside(_) | Configured::Nowhere => None,
        }
    }
}

/// The given files that a link can lead to by an identifier, as a source.
struct Given<'a, 'r> {
    places: &'a Places<'r>,
    from: &'a Position,
}

impl Source for Given<'_, '_> {
    fn name(&self) -> &str {
        GIVEN
    }

    fn find(&self, id: &Identifier) -> Result<Vec<Located>, SourceError> {
        let mut found: Vec<Located> = Vec::new();
        let mut seen = BTreeSet::new();
        let by_identifier = self.places.by_identifier();
        for (place, record) in by_identifier.get(id).into_iter().flatten() {
            let record = *record;
            let Ok(Some(held)) = self.places.known(place) else {
                continue;
            };
            // A file and a link to it are one document.
            if !self.places.is_known_to(place, record, self.from) || !seen.insert(resolved(place)) {
                continue;
            }
            found.push(Located {
                source: GIVEN.to_owned(),
                record,
                id: held.id.unwrap_or_else(|| id.clone()),
                place: Some(place.clone()),
                name: held.name,
                entity_type: held.entity_type,
                ontology: held.ontology,
                // The first of several concepts with one id is the answer, and
                // several that define one entity are ambiguous.
                rank: if record == Record::Concept {
                    found.len()
                } else {
                    0
                },
            });
        }
        Ok(found)
    }
}

impl<'r> Places<'r> {
    pub(crate) fn new(read: Box<ReadRecord<'r>>) -> Self {
        Self {
            read,
            limit: None,
            folders: BTreeSet::new(),
            files: BTreeMap::new(),
            by_file: BTreeMap::new(),
            set: None,
            bundles: BTreeMap::new(),
            known: RefCell::new(HashMap::new()),
            configured: RefCell::new(HashMap::new()),
            by_identifier: OnceCell::new(),
            roots: OnceCell::new(),
            notes: BTreeSet::new(),
        }
    }

    pub(crate) fn set_limit(&mut self, folder: &Path) {
        self.limit = Some(resolved(folder));
    }

    pub(crate) const fn limit(&self) -> Option<&PathBuf> {
        self.limit.as_ref()
    }

    /// Adds files and folders to the set.
    pub(crate) fn give(&mut self, paths: &[PathBuf]) {
        self.set = None;
        self.by_identifier = OnceCell::new();
        self.roots = OnceCell::new();
        for path in paths {
            if path.is_dir() {
                self.folders.insert(resolved(path));
                continue;
            }
            let place = place_of(path);
            let places = self.by_file.entry(resolved(path)).or_default();
            places.insert(place.clone());
            // Of two spellings, the one that sorts first, whatever their order.
            let spelling = self.files.entry(place).or_insert_with(|| path.clone());
            if path < spelling {
                spelling.clone_from(path);
            }
        }
    }

    /// Every place of the document in `file`, with the path it was given by.
    pub(crate) fn all_of(&mut self, file: &Path) -> Vec<(PathBuf, PathBuf)> {
        if !self.files.contains_key(&place_of(file)) {
            self.give(&[file.to_path_buf()]);
        }
        let places = self.by_file.get(&resolved(file)).into_iter().flatten();
        let named = places.map(|place| {
            let spelling = self.files.get(place).unwrap_or(place);
            (place.clone(), spelling.clone())
        });
        named.collect()
    }

    /// Reads the bundle that the document at `place` is in, on first use.
    ///
    /// # Errors
    ///
    /// Returns [`OntologyError::Bundle`] if its configuration cannot be used.
    pub(crate) fn position(&mut self, place: &Path) -> Result<Position, OntologyError> {
        let home = self.configured(place);
        let declared = match &home {
            Configured::At(root) => Some(self.bundle(root)?.declared.clone()),
            Configured::Nowhere => Some(DeclaredTypes::default()),
            Configured::Outside(_) => {
                self.notes.insert(
                    "the configuration of a bundle is outside the folder that this check may \
                     read, so a relationship type that nothing declares is not reported, and a \
                     link to a record in another part of that bundle can be reported as missing"
                        .to_owned(),
                );
                None
            },
        };
        Ok(Position {
            place: place.to_path_buf(),
            home,
            declared,
        })
    }

    /// What `target`, of a relationship in the document at `from`, leads to.
    pub(crate) fn find(&mut self, target: &str, from: &Position) -> Target {
        if Identifier::parse(target).identifier != Ok(Identifier::NotAUrn) {
            return self.by_id(target, from);
        }
        if is_path(target) {
            self.by_path(target, from)
        } else {
            Target::Other
        }
    }

    /// The bundle of the document at `from`, if it has a configuration.
    fn bundle_of(&self, from: &Position) -> Option<&Bundle> {
        match &from.home {
            Configured::At(root) => self.bundles.get(root),
            Configured::Outside(_) | Configured::Nowhere => None,
        }
    }

    /// The record with the identifier `target`: in the bundle of the document, in
    /// the bundles that this one links to, and in the part of the set that belongs to
    /// the same bundle.
    fn by_id(&mut self, target: &str, from: &Position) -> Target {
        if self.bundle_of(from).is_none() {
            self.read_set();
        }
        let given = Given { places: self, from };
        let resolver = self.bundle_of(from).map_or_else(
            || {
                let folders = self.set.iter().flatten();
                let folders = folders.filter(|(home, _)| *home == from.home);
                folders.fold(Resolver::new(), |all, (_, one)| {
                    all.with(Role::Own, one.own())
                })
            },
            |bundle| bundle.records.resolver(),
        );
        let answer = resolver.with(Role::Own, given).resolve(target);
        let is_own = |one: &&Located| one.source == OWN_BUNDLE || one.source == GIVEN;
        let (target, note) = match &answer.outcome {
            Outcome::NotDereferenceable(kind) if *kind != Kind::NotAUrn => (Target::Other, None),
            Outcome::Found(found) => {
                let others = answer.also_in.iter().filter(is_own);
                let files = files_of(std::iter::once(found).chain(others));
                let is_doubled = is_own(&found) && files > 1;
                // Nobody can tell which one holds, as for `Ambiguous`.
                if is_doubled && matches!(found.record, Record::Entity | Record::ConceptOfEntity) {
                    return Target::Other;
                }
                let note = is_doubled.then(|| {
                    format!(
                        "{files} documents have the id '{target}'; a link to it is judged by {}",
                        place_in_words(found)
                    )
                });
                (Target::Record(found.end()), note)
            },
            // It is there, and nobody can tell which one holds. The report has a
            // problem for that.
            Outcome::Ambiguous(_) => (Target::Other, None),
            _ => (Target::Missing, None),
        };
        self.notes.extend(note);
        target
    }

    /// Each entity that more than one file of a bundle claims, with these files. A
    /// set without a configuration is one bundle.
    pub(crate) fn repeated_entities(&mut self) -> Vec<(Identifier, BTreeSet<PathBuf>)> {
        self.read_set();
        let mut groups: BTreeMap<Configured, Claims> = BTreeMap::new();
        for (root, bundle) in &self.bundles {
            let claims = groups.entry(Configured::At(root.clone())).or_default();
            add_claims(claims, &bundle.records);
        }
        for (home, records) in self.set.iter().flatten() {
            add_claims(groups.entry(home.clone()).or_default(), records);
        }
        let given = self.by_identifier().iter();
        let given = given.flat_map(|(id, places)| places.iter().map(move |one| (id, one)));
        for (id, (place, _)) in given.filter(|(_, one)| one.1 == Record::ConceptOfEntity) {
            let claims = groups.entry(self.configured(place)).or_default();
            let claims = claims.entry(id.clone()).or_default();
            claims.insert(resolved(place));
        }
        let claims = groups.into_values().flatten();
        claims.filter(|(_, files)| files.len() > 1).collect()
    }

    /// Whether a link from the document at `from` can lead to the given file at
    /// `place` by its id: to those of the same bundle, and of the bundles that it links
    /// to. All files without a configuration above them count as one bundle.
    /// An entity is looked for in the same bundle only (section 7.4).
    fn is_known_to(&self, place: &Path, record: Record, from: &Position) -> bool {
        let bundle = self.bundle_of(from);
        self.configured(place) == from.home
            || (record == Record::Concept && bundle.is_some_and(|bundle| bundle.links_to(place)))
    }

    /// The document at the path `target`, from the one at `from`.
    fn by_path(&mut self, target: &str, from: &Position) -> Target {
        let folder = from.place.parent().unwrap_or_else(|| Path::new(""));
        let bundle = self.bundle_of(from);
        let may_read = |place: &Path| self.may_read(place);
        let allowed = |place: &Path| {
            if may_read(place) {
                Allowed::Yes
            } else {
                Allowed::NotReadable
            }
        };
        let found = bundle.map_or_else(
            || follow_path(target, folder, self.roots(), &allowed),
            |bundle| bundle.records.follow_path(target, folder, &may_read),
        );
        match found {
            PathTarget::Found(file) => self.record_at(&file),
            PathTarget::Nothing => Target::Missing,
            PathTarget::Refused => {
                self.notes.insert(
                    "a path in a relationship leads out of the folder that this check may read; \
                     it is not followed, and is reported as missing"
                        .to_owned(),
                );
                Target::Missing
            },
        }
    }

    /// The folders that a path with a `/` in front can start at in a set without a
    /// configuration. What is in a bundle that has one is not part of that set.
    fn roots(&self) -> &[PathBuf] {
        self.roots.get_or_init(|| self.find_roots())
    }

    fn find_roots(&self) -> Vec<PathBuf> {
        let of_files = self.files.keys().filter_map(|file| file.parent());
        let folders = of_files.map(Path::to_path_buf).chain(self.folders.clone());
        let is_free = |folder: &PathBuf| {
            let place = folder.join("any.md");
            !matches!(self.configured(&place), Configured::At(_))
        };
        let roots = roots_around(&folders.filter(is_free).collect());
        // A folder above that may not be read is no reason for a note.
        let mut roots = roots.into_iter();
        let nearest = roots.next();
        nearest
            .into_iter()
            .chain(roots.filter(|root| self.may_read(root)))
            .collect()
    }

    /// The record in `file`. One that cannot be read is there, and is not
    /// judged. A file with a reserved name is no concept.
    fn record_at(&mut self, file: &Path) -> Target {
        if mif_core::is_reserved_file(file) {
            return Target::Other;
        }
        match self.known(file) {
            Ok(Some(held)) => Target::Record(End::new(held.entity_type, held.ontology)),
            Ok(None) => Target::Other,
            Err(_) if file.is_dir() => Target::Other,
            Err(reason) => {
                self.notes.insert(format!(
                    "{}: a relationship leads to this file, which could not be read ({reason}), \
                     so its entity type is not judged",
                    file.display()
                ));
                Target::Other
            },
        }
    }

    /// What is known of `file`, which is read once.
    fn known(&self, file: &Path) -> Known {
        let get = |file: &Path| self.known.borrow().get(file).cloned();
        if let Some(known) = get(file) {
            return known;
        }
        let real = resolved(file);
        let first_time = || match (self.read)(&real) {
            Ok(record) => Ok(record.as_ref().map(Held::of)),
            Err(error) => Err(error.to_string()),
        };
        let known = get(&real).unwrap_or_else(first_time);
        let mut all = self.known.borrow_mut();
        all.insert(real, known.clone());
        all.insert(file.to_path_buf(), known.clone());
        drop(all);
        known
    }

    /// The given files by their identifiers. One with a reserved name is no concept,
    /// so no identifier leads to it.
    fn by_identifier(&self) -> &ByIdentifier {
        self.by_identifier.get_or_init(|| {
            let concepts = self.files.keys();
            let concepts = concepts.filter(|place| !mif_core::is_reserved_file(place));
            let mut found = ByIdentifier::new();
            for (id, place, record) in concepts.flat_map(|place| self.identifiers_of(place)) {
                found.entry(id).or_default().push((place, record));
            }
            found
        })
    }

    /// The identifiers that lead to the document at `place`: its own, and that of the
    /// entity that it defines.
    fn identifiers_of(&self, place: &Path) -> Vec<(Identifier, PathBuf, Record)> {
        let Ok(Some(held)) = self.known(place) else {
            return Vec::new();
        };
        let id = held.id.map(|id| (id, Record::Concept));
        let defines = held.defines.map(|id| (id, Record::ConceptOfEntity));
        let both = id.into_iter().chain(defines);
        both.map(|(id, record)| (id, place.to_path_buf(), record))
            .collect()
    }

    /// Reads the records of the given folders, on first use. One in a bundle with a
    /// configuration that may be read is read as that bundle.
    fn read_set(&mut self) {
        if self.set.is_some() {
            return;
        }
        let unread = self.files.keys().filter(|file| self.known(file).is_err());
        let unread = unread.count();
        if unread > 0 {
            self.notes.insert(format!(
                "the files that were given: {unread} could not be read; a link to a record in \
                 one of them is reported as missing"
            ));
        }
        let mut set = Vec::new();
        for folder in self.folders.clone() {
            let home = self.configured(&folder.join("any.md"));
            if let Configured::At(root) = &home {
                let failed = self
                    .bundle(root)
                    .err()
                    .map(|error| bundle_unread(root, &error));
                self.notes.extend(failed);
                continue;
            }
            let records = BundleRecords::of_set(&folder);
            note_warnings(&mut self.notes, &records);
            set.push((home, records));
        }
        self.set = Some(set);
    }

    /// The bundle at `root`, which has a configuration.
    fn bundle(&mut self, root: &Path) -> Result<&Bundle, OntologyError> {
        if !self.bundles.contains_key(root) {
            let linked = mif_core::linked_bundles(root)?;
            let declared = mif_core::declared_relationship_types(root)?;
            let limit = self.limit.as_deref();
            let records = match mif_core::bundle_of_folder(root) {
                BundlePlace::InLinkedBundle { declared_by, .. } => {
                    let beside = mif_core::linked_bundles(&declared_by)?;
                    BundleRecords::of_linked(root, &declared_by, beside, limit)
                },
                _ => BundleRecords::with_declared(root, linked, limit, &|| false),
            };
            note_warnings(&mut self.notes, &records);
            let bundle = Bundle { records, declared };
            self.bundles.insert(root.to_path_buf(), bundle);
        }
        // It was put there just now, if it was not there.
        self.bundles
            .get(root)
            .ok_or_else(|| OntologyError::NotFound(root.display().to_string()))
    }

    /// The root of the bundle that the document at `place` is in by a
    /// configuration that may be read: the folder with it, or a linked bundle
    /// that it declares.
    fn configured(&self, place: &Path) -> Configured {
        let folder = place.parent().unwrap_or_else(|| Path::new("."));
        if let Some(known) = self.configured.borrow().get(folder) {
            return known.clone();
        }
        let found = self.find_configured(folder);
        let mut all = self.configured.borrow_mut();
        all.insert(folder.to_path_buf(), found.clone());
        found
    }

    fn find_configured(&self, folder: &Path) -> Configured {
        let Some(nearest) = mif_core::config_root_of_folder(folder) else {
            return Configured::Nowhere;
        };
        // The file can be a link that leads out of the folder.
        let file = resolved(&nearest.join(mif_core::BUNDLE_CONFIG));
        if !is_within(self.limit.as_deref(), &file) || !is_within(self.limit.as_deref(), &nearest) {
            return Configured::Outside(nearest);
        }
        let root = match mif_core::bundle_of_folder(folder) {
            BundlePlace::Root(root) => Some(root),
            BundlePlace::InLinkedBundle { declared_by, name } => linked_folder(&declared_by, &name),
            _ => None,
        };
        root.map_or(Configured::Nowhere, Configured::At)
    }

    /// Whether the document at `path` may be read: it is within the limit, or it was
    /// given, by itself or with its folder.
    fn may_read(&self, path: &Path) -> bool {
        is_within(self.limit.as_deref(), path)
            || self.by_file.contains_key(path)
            || self.files.contains_key(path)
            || self.folders.iter().any(|folder| path.starts_with(folder))
    }
}

/// The files that claim each entity.
type Claims = BTreeMap<Identifier, BTreeSet<PathBuf>>;

fn add_claims(claims: &mut Claims, records: &BundleRecords) {
    for (entity, found) in records.own().entities() {
        let files = found
            .iter()
            .filter_map(|one| one.place.as_deref().map(resolved));
        claims.entry(entity.clone()).or_default().extend(files);
    }
}

/// How many files hold `records`. A file and a link to it are one.
fn files_of<'a>(records: impl Iterator<Item = &'a Located>) -> usize {
    let files = records.filter_map(|one| one.place.as_deref().map(resolved));
    files.collect::<BTreeSet<_>>().len()
}

#[must_use]
fn place_in_words(found: &Located) -> String {
    let place = found.place.as_ref();
    place.map_or_else(|| found.source.clone(), |place| place.display().to_string())
}

#[must_use]
fn bundle_unread(root: &Path, error: &OntologyError) -> String {
    let root = root.display();
    format!("{root}: the records of this bundle are not read: {error}")
}

fn note_warnings(notes: &mut BTreeSet<String>, records: &BundleRecords) {
    let root = records.root().display();
    let warnings = records.warnings().into_iter();
    notes.extend(warnings.map(|warning| format!("{root}: {warning}")));
}

/// Whether `path` is in the folder `limit`, if there is one. The root of the
/// file system is no limit, since everything is in it, so with that nothing is.
#[must_use]
fn is_within(limit: Option<&Path>, path: &Path) -> bool {
    limit.is_none_or(|limit| limit.parent().is_some() && path.starts_with(limit))
}

/// The folder of the linked bundle `name` that the bundle at `root` declares.
#[must_use]
fn linked_folder(root: &Path, name: &str) -> Option<PathBuf> {
    let linked = mif_core::linked_bundles(root).ok()?;
    let linked = linked.into_iter().find(|bundle| bundle.name == name)?;
    std::fs::canonicalize(root.join(linked.location)).ok()
}
