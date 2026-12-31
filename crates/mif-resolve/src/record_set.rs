//! The check of a set of records: it finds what each relationship leads to, and
//! puts all problems in one report.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::path::{Path, PathBuf};

use mif_core::DeclaredTypes;
use mif_ontology::{
    CheckProblem, OntologyCheck, OntologyError, ProblemCode, Severity, ontology_id, record_id,
};
use serde_json::Value;

use crate::places::{Places, Position};

/// Reads the document in a file as JSON-LD: `Ok(None)` for a file that is no
/// MIF document, and an error for one that cannot be read, also because of a
/// mistake in its frontmatter.
pub type ReadRecord<'r> = dyn Fn(&Path) -> std::io::Result<Option<Value>> + 'r;

/// One problem in a report, with whose it is.
///
/// It displays as one line, such as
/// `quay.md: error: wrong-value at entity.depth: "deep" is not of type "number"`.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct CheckFinding {
    /// What kind of problem it is.
    pub code: ProblemCode,
    /// How bad it is.
    pub severity: Severity,
    /// The file that has the problem: that of the record, or the configuration of a
    /// bundle.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub file: Option<String>,
    /// The id of that record, if it has one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub record: Option<String>,
    /// The id of the ontology that has the problem.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ontology: Option<String>,
    /// Where the problem is, as a path of keys, such as `entity.depth`.
    pub place: String,
    /// What is wrong.
    pub message: String,
}

impl CheckFinding {
    /// Whether `other` says the same, of whatever file.
    #[must_use]
    fn is_same_as(&self, other: &Self) -> bool {
        (self.code, &self.place, &self.message) == (other.code, &other.place, &other.message)
    }
}

impl fmt::Display for CheckFinding {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(file) = &self.file {
            write!(f, "{file}: ")?;
        } else if let Some(ontology) = &self.ontology {
            write!(f, "ontology '{ontology}': ")?;
        }
        write!(
            f,
            "{}: {} at {}: {}",
            self.severity, self.code, self.place, self.message
        )
    }
}

/// What the check of a set of records found.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize)]
pub struct CheckReport {
    /// How many records there are.
    pub records: usize,
    /// How many of them name no ontology, so that there was nothing to check.
    pub without_ontology: usize,
    /// How many problems are errors.
    pub errors: usize,
    /// How many are warnings.
    pub warnings: usize,
    /// The problems of the records, by file, then those of the configurations of
    /// their bundles, then those of the ontologies that they use, by id, and then each
    /// entity that is claimed more than once.
    pub problems: Vec<CheckFinding>,
    /// What limits the check, such as a linked bundle that was not read.
    pub notes: Vec<String>,
}

/// How the place of a problem of a bundle's configuration starts.
const CONFIG_PLACE: &str = "relationship_types[";

/// The check of a set of records against a set of ontologies.
///
/// Give it the files and folders of the set ([`Self::give`]), then each record
/// ([`Self::record`]), in any order, and take the report ([`Self::finish`]).
///
/// The target of a relationship is looked for in the bundle of the record, which
/// is the nearest folder above it with a `.mif/config.yaml`, and in the bundles
/// which that one links to. Without a configuration it is looked for by id in the
/// whole set, and by path wherever the path leads.
///
/// A record that can be reached at two places, as with a symbolic link, is
/// checked at both, because its links start where it is. It counts as one.
pub struct RecordSetCheck<'r> {
    check: OntologyCheck,
    strict: bool,
    places: Places<'r>,
    /// What was found, by the place of the record.
    by_place: BTreeMap<PathBuf, Vec<CheckFinding>>,
    /// The first place of each record that was checked.
    records: BTreeSet<PathBuf>,
    used: BTreeSet<String>,
    without_ontology: BTreeSet<PathBuf>,
    /// What is known of each bundle with a record that names an ontology, by its root.
    bundles: BTreeMap<PathBuf, Declares>,
}

/// The relationship types that a bundle declares, and the ontologies that its records
/// name.
#[derive(Debug, Default)]
struct Declares {
    /// The configuration file, as whoever gave the records would write its path.
    file: PathBuf,
    types: DeclaredTypes,
    named: BTreeSet<String>,
    /// The problems that were given with a record already.
    told: Vec<CheckFinding>,
}

/// The path of the configuration of the bundle at `root`, written as `spelling` is, the
/// path that the record at `place` was given by. If that does not show where the root is,
/// it is the resolved path.
fn config_file(root: &Path, place: &Path, spelling: &Path) -> PathBuf {
    let below = place.strip_prefix(root).ok();
    let below = below.filter(|below| spelling.ends_with(below));
    let spelled = below.and_then(|below| spelling.ancestors().nth(below.components().count()));
    spelled.unwrap_or(root).join(mif_core::BUNDLE_CONFIG)
}

impl fmt::Debug for RecordSetCheck<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RecordSetCheck")
            .field("check", &self.check)
            .field("strict", &self.strict)
            .field("within", &self.places.limit())
            .finish_non_exhaustive()
    }
}

impl<'r> RecordSetCheck<'r> {
    /// Prepares the check of a set of records with `check`. With `strict`,
    /// what is undeclared is an error and not a warning. `read` reads the
    /// records that relationships lead to.
    pub fn new(
        check: OntologyCheck,
        strict: bool,
        read: impl Fn(&Path) -> std::io::Result<Option<Value>> + 'r,
    ) -> Self {
        Self {
            check,
            strict,
            places: Places::new(Box::new(read)),
            by_place: BTreeMap::new(),
            records: BTreeSet::new(),
            used: BTreeSet::new(),
            without_ontology: BTreeSet::new(),
            bundles: BTreeMap::new(),
        }
    }

    /// Reads no bundle configuration, linked bundle, or target outside
    /// `folder`. For a server that works on files that its caller did not
    /// write. The one exception is what the caller names with [`Self::give`]:
    /// the documents in it are read, wherever it is, but no configuration.
    #[must_use]
    pub fn within(mut self, folder: &Path) -> Self {
        self.places.set_limit(folder);
        self
    }

    /// Names the files and folders of the set, before the first record. Name a
    /// file that is reached at two places by both.
    pub fn give(&mut self, paths: &[PathBuf]) {
        self.places.give(paths);
    }

    /// The problem that there is no ontology to check against, if that is so.
    /// Then no record is checked.
    #[must_use]
    pub fn without_ontologies(&self) -> Option<CheckFinding> {
        self.check.is_empty().then(|| {
            let message = "there is no ontology to check against";
            empty_folder(ProblemCode::NoOntologies, "ontologies", message)
        })
    }

    /// Checks `record`, the JSON-LD form of the document in `file`, and gives
    /// its problems and those of the ontologies that it uses. What the configuration of
    /// its bundle states against such an ontology, or against a core type, is among them,
    /// unless it was given with an earlier record.
    ///
    /// # Errors
    ///
    /// Returns [`OntologyError::Bundle`] if the configuration of the record's
    /// bundle cannot be used.
    pub fn record(
        &mut self,
        file: &Path,
        record: &Value,
    ) -> Result<Vec<CheckFinding>, OntologyError> {
        let places = self.places.all_of(file);
        let first = places.first().map(|(place, _)| place.clone());
        let mut findings: Vec<CheckFinding> = Vec::new();
        let mut of_bundles: Vec<CheckFinding> = Vec::new();
        let id = ontology_id(record);
        for (place, spelling) in places {
            let (mut here, mut around) = (Vec::new(), Vec::new());
            if id.is_some() && !self.check.is_empty() {
                (here, around) = self.at_place(&place, &spelling, record)?;
                // What does not depend on the place is one problem.
                here.retain(|one| !findings.iter().any(|other| one.is_same_as(other)));
            }
            findings.extend(here.iter().cloned());
            of_bundles.append(&mut around);
            self.by_place.insert(place, here);
        }
        findings.append(&mut of_bundles);
        self.records.extend(first.clone());
        match id.filter(|_| !self.check.is_empty()) {
            Some(id) => {
                let chain = self.check.chain(id);
                self.used.extend(chain.iter().cloned());
                findings.extend(chain.iter().flat_map(|id| self.of_ontology(id)));
            },
            None if id.is_none() => self.without_ontology.extend(first),
            None => {},
        }
        Ok(findings)
    }

    /// The problems of the configuration of the bundle at `position`, together with the
    /// ontology that `record` names, which were not given before. The bundle is noted for
    /// the report.
    fn of_bundle_at(
        &mut self,
        position: &Position,
        file: PathBuf,
        record: &Value,
    ) -> Vec<CheckFinding> {
        let (Some(root), Some(types)) = (position.root(), &position.declared) else {
            return Vec::new();
        };
        let id = ontology_id(record).map(str::to_owned);
        if types.iter().next().is_none() || id.is_none() {
            return Vec::new();
        }
        let known = self.bundles.entry(root.to_path_buf());
        let known = known.or_insert_with(|| Declares {
            file,
            types: types.clone(),
            named: BTreeSet::new(),
            told: Vec::new(),
        });
        known.named.extend(id.clone());
        let file = known.file.clone();
        let mut found = self.of_bundle(&file, types, &id.into_iter().collect());
        if let Some(known) = self.bundles.get_mut(root) {
            found.retain(|one| !known.told.contains(one));
            known.told.extend(found.iter().cloned());
        }
        found
    }

    /// The problems of the configuration in `file`, which declares `types`, together with
    /// the ontologies `named`.
    fn of_bundle(
        &self,
        file: &Path,
        types: &DeclaredTypes,
        named: &BTreeSet<String>,
    ) -> Vec<CheckFinding> {
        let problems = self.check.declared_types(types, named).into_iter();
        let file = file.display().to_string();
        let of_file = problems.map(|problem| CheckFinding {
            file: Some(file.clone()),
            ..self.finding(problem)
        });
        of_file.collect()
    }

    /// The problems of `record` as the document at `place`, and those of the
    /// configuration of its bundle.
    fn at_place(
        &mut self,
        place: &Path,
        spelling: &Path,
        record: &Value,
    ) -> Result<(Vec<CheckFinding>, Vec<CheckFinding>), OntologyError> {
        let position = self.places.position(place)?;
        let config = position
            .root()
            .map(|root| config_file(root, place, spelling));
        let of_bundle = self.of_bundle_at(&position, config.unwrap_or_default(), record);
        let places = &mut self.places;
        let mut find = |target: &str| places.find(target, &position);
        let declared = position.declared.as_ref();
        let problems = self
            .check
            .record_and_relationships(record, declared, &mut find);
        let named = problems.into_iter().map(|problem| CheckFinding {
            file: Some(spelling.display().to_string()),
            record: record_id(record).map(str::to_owned),
            ..self.finding(problem)
        });
        let named: Vec<CheckFinding> = named.collect();
        Ok((named, of_bundle))
    }

    /// The report on every record that was checked. Without a record, or
    /// without an ontology, that is its only problem, and it is an error.
    #[must_use]
    pub fn finish(mut self) -> CheckReport {
        let records = self.records.len();
        let mut problems: Vec<CheckFinding> = self.without_ontologies().into_iter().collect();
        if problems.is_empty() && records == 0 {
            let message = "there is no record to check";
            problems.push(empty_folder(ProblemCode::NoRecords, "records", message));
        }
        problems.extend(std::mem::take(&mut self.by_place).into_values().flatten());
        let bundles = self.bundles.values();
        problems.extend(bundles.flat_map(|one| self.of_bundle(&one.file, &one.types, &one.named)));
        problems.extend(self.used.iter().flat_map(|id| self.of_ontology(id)));
        if records > 0 && !self.check.is_empty() {
            problems.extend(self.repeated_entities());
        }
        let undefined = self.used.iter().flat_map(|id| {
            let names = self.check.undefined_traits(id).into_iter();
            names.map(move |name| {
                format!("no ontology of the chain of '{id}' defines the trait '{name}'")
            })
        });
        self.places.notes.extend(undefined);
        let ignored = self.used.iter().flat_map(|id| {
            let parts = self.check.ignored(id).cloned();
            let parts = parts.chain(self.check.unusable(id));
            parts.map(move |part| format!("{part}, in the ontology '{id}'"))
        });
        self.places.notes.extend(ignored);
        let errors = problems
            .iter()
            .filter(|one| one.severity == Severity::Error);
        let errors = errors.count();
        CheckReport {
            records,
            without_ontology: self.without_ontology.len(),
            errors,
            warnings: problems.len() - errors,
            problems,
            notes: self.places.notes.into_iter().collect(),
        }
    }

    fn repeated_entities(&mut self) -> Vec<CheckFinding> {
        let repeated = self.places.repeated_entities().into_iter();
        let named = repeated.map(|(entity, files)| {
            let files = files.iter().map(|file| file.display().to_string());
            let files: Vec<String> = files.collect();
            CheckFinding {
                code: ProblemCode::RepeatedEntity,
                severity: ProblemCode::RepeatedEntity.severity(self.strict),
                file: None,
                record: None,
                ontology: None,
                place: entity.urn().unwrap_or_default(),
                message: format!(
                    "more than one file claims this entity, so a link to it is not judged: {}",
                    files.join(", ")
                ),
            }
        });
        named.collect()
    }

    fn finding(&self, problem: CheckProblem) -> CheckFinding {
        CheckFinding {
            code: problem.code,
            severity: problem.code.severity(self.strict),
            file: None,
            record: None,
            ontology: None,
            place: problem.place,
            message: problem.message,
        }
    }

    fn of_ontology(&self, id: &str) -> Vec<CheckFinding> {
        let problems = self.check.ontology(id).into_iter();
        let named = problems.map(|problem| CheckFinding {
            ontology: Some(id.to_owned()),
            ..self.finding(problem)
        });
        named.collect()
    }
}

#[must_use]
fn empty_folder(code: ProblemCode, place: &str, message: &str) -> CheckFinding {
    CheckFinding {
        code,
        severity: Severity::Error,
        file: None,
        record: None,
        ontology: None,
        place: place.to_owned(),
        message: message.to_owned(),
    }
}

/// The error for a check that found an error among `findings`, or `Ok` if all
/// of them are warnings. It names each error, and then each warning.
///
/// # Errors
///
/// Returns [`OntologyError::CheckFailed`] if one of `findings` is an error.
pub fn refuse_errors(findings: &[CheckFinding]) -> Result<(), OntologyError> {
    let (errors, warnings): (Vec<_>, Vec<_>) = findings
        .iter()
        .partition(|one| one.severity == Severity::Error);
    if errors.is_empty() {
        return Ok(());
    }
    let name = |one: &CheckFinding| {
        let whose = match (&one.ontology, &one.record, &one.file) {
            (Some(id), _, _) => format!("ontology '{id}': "),
            // The configuration of a bundle. The code is about no record then.
            (None, None, Some(file)) if one.place.starts_with(CONFIG_PLACE) => format!("{file}: "),
            _ => String::new(),
        };
        format!("{whose}{} at {}: {}", one.code, one.place, one.message)
    };
    let of_errors = errors.iter().map(|one| name(one));
    let of_warnings = warnings.iter().map(|one| format!("warning: {}", name(one)));
    Err(OntologyError::CheckFailed {
        errors: errors.len(),
        problems: of_errors.chain(of_warnings).collect(),
    })
}
