//! What an ontology allows for the relationships of a record (MIF
//! specification, sections 8 and 10.8.8).

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use jsonschema::Validator;
use serde_json::{Map, Value};

use crate::ResolvedOntology;
use crate::check::{CheckProblem, OntologyCheck, ProblemCode, attribute_validator, ontology_id};

/// The core relationship types (MIF specification, section 8.2), which every
/// record may use.
const CORE: [&str; 9] = [
    "relates-to",
    "derived-from",
    "supersedes",
    "conflicts-with",
    "part-of",
    "implements",
    "uses",
    "created",
    "mentioned-in",
];

/// The core types that hold in both directions, whatever an ontology says.
pub(crate) const SYMMETRIC_CORE: [&str; 2] = ["relates-to", "conflicts-with"];

/// The keys of `metadata` that say when a relationship holds. Every relationship
/// takes them, and what an ontology states for them changes nothing (MIF
/// specification, section 8.5).
const WINDOW: [&str; 2] = ["validFrom", "validUntil"];

/// What the check needs to know of the record at one end of a relationship.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct End {
    entity_type: Option<String>,
    ontology: Option<String>,
}

impl End {
    /// The end that is a record with this entity type, which names `ontology`.
    #[must_use]
    pub const fn new(entity_type: Option<String>, ontology: Option<String>) -> Self {
        Self {
            entity_type,
            ontology,
        }
    }

    /// The end with its entity type as `change` gives it, if it has one.
    #[must_use]
    pub fn map_type(self, change: impl FnOnce(String) -> String) -> Self {
        Self {
            entity_type: self.entity_type.map(change),
            ontology: self.ontology,
        }
    }

    /// The end that `record`, the JSON-LD form of a MIF document, is.
    #[must_use]
    pub fn of(record: &Value) -> Self {
        let entity_type = record.get("entity").and_then(|one| one.get("entity_type"));
        Self {
            entity_type: entity_type.and_then(Value::as_str).map(str::to_owned),
            ontology: ontology_id(record).map(str::to_owned),
        }
    }
}

/// What the target of a relationship leads to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    /// Nothing that can be found.
    Missing,
    /// Something that is no record, such as a web page. It is not judged.
    Other,
    /// A record.
    Record(End),
}

/// The `metadata` that a relationship takes, as its ontology declares it, ready
/// to be checked.
#[derive(Debug)]
pub enum MetadataBlock {
    /// The declaration is no mapping of keys, so nothing can be checked.
    NoMapping,
    Keys {
        /// A validator for each key.
        keys: BTreeMap<String, Validator>,
        /// The keys whose definition cannot be used, each with the reason.
        unusable: BTreeMap<String, String>,
    },
}

impl MetadataBlock {
    fn of(declared: &Value) -> Self {
        let Some(definitions) = declared.as_object() else {
            return Self::NoMapping;
        };
        let (mut keys, mut unusable) = (BTreeMap::new(), BTreeMap::new());
        let definitions = definitions.iter();
        for (key, definition) in definitions.filter(|(key, _)| !WINDOW.contains(&key.as_str())) {
            // Without a `type`, a misspelled keyword would allow any value.
            let validator = if definition.get("type").is_some() {
                attribute_validator(definition, "")
            } else {
                Err("it has no `type`".to_owned())
            };
            match validator {
                Ok(validator) => {
                    keys.insert(key.clone(), validator);
                },
                Err(reason) => {
                    unusable.insert(key.clone(), reason);
                },
            }
        }
        Self::Keys { keys, unusable }
    }

    /// What is not checked in a relationship of the type `kind`, each as a
    /// sentence without its end.
    fn unchecked(&self, kind: &str) -> Vec<String> {
        match self {
            Self::NoMapping => vec![format!(
                "the `metadata` of the relationship '{kind}' is not checked, because its \
                 declaration is not a mapping of keys"
            )],
            Self::Keys { unusable, .. } => {
                let of_each = unusable.iter().map(|(key, reason)| {
                    format!(
                        "the metadata key '{key}' of the relationship '{kind}' is not checked, \
                         because its definition cannot be used: {reason}"
                    )
                });
                of_each.collect()
            },
        }
    }

    /// What is wrong with the value of `key` in a relationship of the type
    /// `kind`, if anything is.
    fn problem(&self, kind: &str, key: &str, value: &Value) -> Option<(ProblemCode, String)> {
        let Self::Keys { keys, unusable } = self else {
            return None;
        };
        if WINDOW.contains(&key) {
            return None;
        }
        if let Some(validator) = keys.get(key) {
            let error = validator.iter_errors(value).next()?;
            return Some((ProblemCode::WrongValue, error.to_string()));
        }
        (!unusable.contains_key(key)).then(|| {
            let message = format!("the relationship '{kind}' does not declare '{key}'");
            (ProblemCode::UndeclaredMetadata, message)
        })
    }
}

/// A relationship of a record.
struct Entry<'a> {
    /// Its index in the list.
    index: usize,
    kind: String,
    target: &'a str,
    metadata: Option<&'a Map<String, Value>>,
}

/// The relationships of a record that have a type and a target.
fn relationships(record: &Value) -> impl Iterator<Item = Entry<'_>> {
    let entries = record.get("relationships").and_then(Value::as_array);
    let entries = entries.into_iter().flatten().enumerate();
    entries.filter_map(|(index, entry)| {
        Some(Entry {
            index,
            kind: mif_core::relationship_token(entry.get("type")?.as_str()?),
            target: entry.get("target")?.as_str()?,
            metadata: entry.get("metadata").and_then(Value::as_object),
        })
    })
}

impl OntologyCheck {
    /// The problems of `record` and of its relationships with the ontology
    /// that it names: those of [`Self::record`], and then those of each
    /// relationship. None if it names no ontology.
    ///
    /// `declared` holds the relationship types that the bundle of the record
    /// declares ([`mif_core::declared_relationship_types`]), or is `None` if
    /// they are not known, and then no type is reported as undeclared. `find`
    /// says what a target leads to.
    ///
    /// The `metadata` of a relationship is checked only where the ontology
    /// declares what that relationship takes. An empty declaration takes none.
    /// `validFrom` and `validUntil` are always allowed.
    pub fn record_and_relationships(
        &mut self,
        record: &Value,
        declared: Option<&BTreeSet<String>>,
        find: &mut dyn FnMut(&str) -> Target,
    ) -> Vec<CheckProblem> {
        let mut problems = self.record(record);
        let Some(id) = ontology_id(record) else {
            return problems;
        };
        let from = End::of(record);
        for entry in relationships(record) {
            let (kind, target) = (entry.kind, entry.target);
            let place = format!("relationships[{}]", entry.index);
            let to = find(target);
            if to == Target::Missing {
                problems.push(CheckProblem::new(
                    ProblemCode::MissingTarget,
                    place.as_str(),
                    format!("the target '{target}' cannot be found"),
                ));
            }
            // Nobody can tell what an ontology that is not there says of it.
            let Some(ontology) = self.ontologies().get(id) else {
                continue;
            };
            let to = match &to {
                Target::Record(end) => Some(end),
                Target::Missing | Target::Other => None,
            };
            let named = |id: &str| self.ontologies().get(id);
            let found = ontology.check_relationship(&kind, declared, &from, to, &named);
            problems.extend(found.into_iter().map(|problem| {
                let message = match &problem {
                    LinkProblem::ForbiddenTarget { .. } => format!("{problem} of {target}"),
                    _ => problem.to_string(),
                };
                CheckProblem::new(problem.code(), place.as_str(), message)
            }));
            if let Some(metadata) = entry.metadata {
                problems.extend(self.metadata_problems(id, &kind, metadata, &place));
            }
        }
        problems
    }

    /// The problems of the `metadata` of the relationship `kind` at `place`, by
    /// key. None if the ontology `id` does not declare what it takes, or states
    /// it in two ways.
    fn metadata_problems(
        &mut self,
        id: &str,
        kind: &str,
        metadata: &Map<String, Value>,
        place: &str,
    ) -> Vec<CheckProblem> {
        let Some(ontology) = self.ontologies().get(id) else {
            return Vec::new();
        };
        let stated = ontology.relationship(kind);
        let Some(stated) = stated.and_then(|one| one.get("metadata")) else {
            return Vec::new();
        };
        // An ontology that is not there may declare more.
        let is_whole = ontology.missing().is_empty();
        let name = (id.to_owned(), kind.to_owned());
        if !self.metadata.contains_key(&name) {
            let block = MetadataBlock::of(stated);
            self.metadata.insert(name.clone(), block);
        }
        let Some(block) = self.metadata.get(&name) else {
            return Vec::new();
        };
        // By name, so that the order in the document does not matter.
        let keys: BTreeMap<&String, &Value> = metadata.iter().collect();
        let problems = keys.into_iter().filter_map(|(key, value)| {
            let (code, message) = block.problem(kind, key, value)?;
            let place = format!("{place}.metadata.{key}");
            Some(CheckProblem::new(code, place, message))
        });
        problems
            .filter(|problem| is_whole || !problem.code.is_about_the_unknown())
            .collect()
    }

    /// The `metadata` keys that could not be judged, as [`Self::unusable`] gives
    /// them.
    pub(crate) fn unusable_metadata(&self, id: &str) -> impl Iterator<Item = String> {
        let of_id = self.metadata.iter().filter(|((of, _), _)| of == id);
        let mut of_id: Vec<_> = of_id.map(|((_, kind), block)| (kind, block)).collect();
        of_id.sort_by_key(|(kind, _)| *kind);
        of_id
            .into_iter()
            .flat_map(|(kind, block)| block.unchecked(kind))
    }
}

/// What an ontology does not allow of one relationship. It displays as a
/// sentence without its end.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LinkProblem {
    /// Nothing declares its type.
    Undeclared {
        /// The type.
        kind: String,
        /// The ontology with a relationship that no record can name, because it is
        /// not in lowercase with hyphens, and how it is written there.
        unusable: Option<(String, String)>,
    },
    /// It cannot start from the entity type at this end.
    ForbiddenSource {
        /// The type of the relationship.
        kind: String,
        /// The entity type.
        entity_type: String,
    },
    /// It cannot lead to the entity type at this end.
    ForbiddenTarget {
        /// The type of the relationship.
        kind: String,
        /// The entity type.
        entity_type: String,
    },
}

impl LinkProblem {
    /// Its code in a report.
    #[must_use]
    pub const fn code(&self) -> ProblemCode {
        match self {
            Self::Undeclared { .. } => ProblemCode::UndeclaredRelationship,
            Self::ForbiddenSource { .. } => ProblemCode::ForbiddenSource,
            Self::ForbiddenTarget { .. } => ProblemCode::ForbiddenTarget,
        }
    }
}

impl fmt::Display for LinkProblem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Undeclared { kind, unusable } => {
                write!(f, "nothing declares the relationship type '{kind}'")?;
                unusable.as_ref().map_or(Ok(()), |(ontology, name)| {
                    write!(
                        f,
                        ": the chain of '{ontology}' has '{name}', which no record can use. \
                         Write it in lowercase with hyphens where it is defined"
                    )
                })
            },
            Self::ForbiddenSource { kind, entity_type } => {
                write!(
                    f,
                    "'{kind}' cannot start from the entity type '{entity_type}'"
                )
            },
            Self::ForbiddenTarget { kind, entity_type } => {
                write!(f, "'{kind}' cannot lead to the entity type '{entity_type}'")
            },
        }
    }
}

impl ResolvedOntology {
    /// What this ontology, which the record at `from` names, does not allow of a
    /// relationship of the type `kind` (MIF specification, section 10.8.8).
    ///
    /// This is the one place for this rule. `declared` holds the relationship types
    /// that the bundle declares, or is `None` if they are not known, and then no type
    /// is undeclared. `to` is the end
    /// that the target is, if that is known. `named` gives an ontology by its id, for
    /// an end that names another one.
    pub fn check_relationship<'a>(
        &'a self,
        kind: &str,
        declared: Option<&BTreeSet<String>>,
        from: &End,
        to: Option<&End>,
        named: &dyn Fn(&str) -> Option<&'a Self>,
    ) -> Vec<LinkProblem> {
        let Some(stated) = self.relationship(kind) else {
            return self.undeclared(kind, declared).into_iter().collect();
        };
        let fits =
            |end: Option<&End>, field| end.is_none_or(|end| self.fits(stated, end, field, named));
        if self.is_symmetric(kind) && fits(Some(from), "to") && fits(to, "from") {
            return Vec::new();
        }
        let entity_type = |end: Option<&End>| {
            let name = end.and_then(|end| end.entity_type.clone());
            (kind.to_owned(), name.unwrap_or_default())
        };
        let mut problems = Vec::new();
        if !fits(Some(from), "from") {
            let (kind, entity_type) = entity_type(Some(from));
            problems.push(LinkProblem::ForbiddenSource { kind, entity_type });
        }
        if !fits(to, "to") {
            let (kind, entity_type) = entity_type(to);
            problems.push(LinkProblem::ForbiddenTarget { kind, entity_type });
        }
        problems
    }

    /// Whether `field`, `from` or `to`, of the relationship `stated` allows the
    /// record at `end`. One without an entity type is not judged, and neither
    /// is one whose type nobody can tell all about.
    fn fits<'a>(
        &'a self,
        stated: &Value,
        end: &End,
        field: &str,
        named: &dyn Fn(&str) -> Option<&'a Self>,
    ) -> bool {
        let allowed = stated.get(field).and_then(Value::as_array);
        let (Some(allowed), Some(name)) = (allowed, end.entity_type.as_deref()) else {
            return true;
        };
        let own = end.ontology.as_deref().map_or(Some(self), named);
        // A display name, `HarborPilot`, is another way to write `harbor-pilot`.
        let token = type_token(name);
        let mut both = std::iter::once(self).chain(own);
        let is_known = both.any(|one| one.entity_type(name).is_some());
        let name = if is_known { name } else { token.as_str() };
        // An empty list sets no limit, as an absent one does.
        if allowed.is_empty() || !can_judge(self, own, name) {
            return true;
        }
        let mut kinds = self.self_and_supertypes(name);
        kinds.extend(
            own.into_iter()
                .flat_map(|own| own.self_and_supertypes(name)),
        );
        let mut allowed = allowed.iter().filter_map(Value::as_str);
        allowed.any(|name| kinds.contains(name))
    }

    /// What is wrong with the relationship type `kind`, which this ontology does
    /// not define: nothing if it is a core type, or if the bundle of the record
    /// declares it.
    fn undeclared(&self, kind: &str, declared: Option<&BTreeSet<String>>) -> Option<LinkProblem> {
        if CORE.contains(&kind) || declared?.contains(kind) || !self.missing().is_empty() {
            return None;
        }
        let mut names = self.relationships().keys();
        let unusable = names.find(|name| mif_core::relationship_token(name) == kind);
        Some(LinkProblem::Undeclared {
            kind: kind.to_owned(),
            unusable: unusable.map(|name| (self.id().to_owned(), name.clone())),
        })
    }
}

/// Whether an ontology that is not there cannot change what the entity type
/// `name` is a subtype of. One chain that knows all about it is enough, unless
/// the other one says that it is a subtype of something unknown.
#[must_use]
fn can_judge(one: &ResolvedOntology, other: Option<&ResolvedOntology>, name: &str) -> bool {
    let knows_all = |ontology: &ResolvedOntology| {
        let mut kinds = ontology.self_and_supertypes(name).into_iter();
        kinds.all(|kind| ontology.entity_type(kind).is_some())
    };
    let is_whole = |ontology: &ResolvedOntology| ontology.missing().is_empty();
    let both = || std::iter::once(one).chain(other);
    if both().any(|o| o.entity_type(name).is_some() && !knows_all(o) && !is_whole(o)) {
        return false;
    }
    both().any(knows_all) || (other.is_some() && both().all(is_whole))
}

/// The form in which entity types are compared: `LearningPolicy`, the display
/// name of an entity record, is `learning-policy` in an ontology and in an
/// identifier (§7.1).
#[must_use]
pub fn type_token(name: &str) -> String {
    let chars: Vec<char> = name.chars().collect();
    let mut token = String::with_capacity(name.len() + 2);
    for (at, &ch) in chars.iter().enumerate() {
        if matches!(ch, '_' | ' ' | '-') {
            token.push('-');
            continue;
        }
        let before = at.checked_sub(1).map(|before| chars[before]);
        let after = chars.get(at + 1);
        let starts_word = ch.is_uppercase()
            && before.is_some_and(|before| {
                before.is_lowercase()
                    || before.is_ascii_digit()
                    || (before.is_uppercase() && after.is_some_and(|after| after.is_lowercase()))
            });
        if starts_word {
            token.push('-');
        }
        token.extend(ch.to_lowercase());
    }
    token
}
