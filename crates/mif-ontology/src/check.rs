//! What the ontology of a record allows (MIF specification, sections 4.3 and
//! 10.8.6 to 10.8.8).
//!
//! [`OntologyCheck`] checks one record, given as JSON-LD, against the ontology
//! that it names, and gives the problems of the ontologies themselves. The
//! codes, places, and severities are those of the shared cases in
//! `test/ontology-check/` of the MIF repository.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fmt;
use std::hash::BuildHasher;
use std::path::Path;
use std::sync::{Arc, Mutex};

use jsonschema::{Registry, Validator};
use mif_core::{CONCEPT_URN_PREFIX, OntologyReference};
use serde_json::Value;

use crate::relationships::MetadataBlock;
use crate::{
    EntityType, OntologyDefinition, OntologyError, ResolvedOntology, Strategy,
    load_definitions_from_dir,
};

/// Attributes that every entity may have, whatever its type (MIF
/// specification, section 7.6).
const COMMON_ATTRIBUTES: [&str; 3] = ["name", "entity_type", "entity_id"];

/// How bad a problem is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    /// The record or the ontology is wrong.
    Error,
    /// Something to look at. The record stays valid.
    Warning,
}

impl fmt::Display for Severity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Error => "error",
            Self::Warning => "warning",
        })
    }
}

/// A kind of problem. It displays, and serializes, as its code, such as
/// `wrong-value`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize)]
#[serde(rename_all = "kebab-case")]
#[non_exhaustive]
pub enum ProblemCode {
    /// The definition of an attribute, or of a `metadata` key of a relationship,
    /// does not allow its value.
    WrongValue,
    /// An attribute that the entity type requires, or a MIF field that one of
    /// its traits or a trait that those extend requires, is not there.
    MissingAttribute,
    /// Neither the entity type nor one of its traits defines an attribute.
    UndeclaredAttribute,
    /// No ontology of the chain defines the entity type.
    UnknownType,
    /// The type of the record is not the base of its entity type.
    WrongBaseType,
    /// No ontology of the chain declares the namespace of the record.
    UndeclaredNamespace,
    /// The record names another version of the ontology than the loaded one.
    VersionMismatch,
    /// Nothing declares the type of a relationship.
    UndeclaredRelationship,
    /// The relationship declares which `metadata` it takes, and a key is not in
    /// that.
    UndeclaredMetadata,
    /// A relationship cannot start from the entity type of the record.
    ForbiddenSource,
    /// A relationship cannot lead to the entity type of its target.
    ForbiddenTarget,
    /// The target of a relationship cannot be found.
    MissingTarget,
    /// An ontology that a record names, or that another one extends, is not
    /// there.
    OntologyNotFound,
    /// The traits of an entity type define one field differently.
    TraitConflict,
    /// Unrelated ontologies state one field of a relationship differently.
    RelationshipConflict,
    /// Unrelated ontologies state another `type_hint` for one namespace.
    NamespaceConflict,
    /// A phrase of a relationship is not used: it has only small words, or
    /// reads backward and the relationship is symmetric.
    UnusablePhrase,
    /// An ontology gives a relationship a name that no record can use.
    UnusableName,
    /// Another `symmetric` or `inverse` is stated for a core relationship type than
    /// the specification has. It is not used.
    FixedCoreType,
    /// Another `inverse` is stated for a symmetric relationship type, which is its
    /// own inverse. It is not used.
    InverseOfSymmetric,
    /// A discovery strategy starts from an entity type, or follows a relationship type,
    /// that nothing defines.
    UnknownInStrategy,
    /// Two discovery strategies of an ontology have one name, or one of them has a
    /// relationship type twice.
    RepeatedInStrategy,
    /// More than one record or concept of a bundle claims to be one entity.
    RepeatedEntity,
    /// There is no record to check.
    NoRecords,
    /// There is no ontology to check against.
    NoOntologies,
}

impl ProblemCode {
    /// The code, such as `wrong-value`.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::WrongValue => "wrong-value",
            Self::MissingAttribute => "missing-attribute",
            Self::UndeclaredAttribute => "undeclared-attribute",
            Self::UnknownType => "unknown-type",
            Self::WrongBaseType => "wrong-base-type",
            Self::UndeclaredNamespace => "undeclared-namespace",
            Self::VersionMismatch => "version-mismatch",
            Self::OntologyNotFound => "ontology-not-found",
            Self::TraitConflict => "trait-conflict",
            Self::RelationshipConflict => "relationship-conflict",
            Self::NamespaceConflict => "namespace-conflict",
            Self::UndeclaredRelationship => "undeclared-relationship",
            Self::UndeclaredMetadata => "undeclared-metadata",
            Self::ForbiddenSource => "forbidden-source",
            Self::ForbiddenTarget => "forbidden-target",
            Self::MissingTarget => "missing-target",
            Self::UnusablePhrase => "unusable-phrase",
            Self::UnusableName => "unusable-name",
            Self::FixedCoreType => "fixed-core-type",
            Self::InverseOfSymmetric => "inverse-of-symmetric",
            Self::UnknownInStrategy => "unknown-in-strategy",
            Self::RepeatedInStrategy => "repeated-in-strategy",
            Self::RepeatedEntity => "repeated-entity",
            Self::NoRecords => "no-records",
            Self::NoOntologies => "no-ontologies",
        }
    }

    /// How bad the problem is: by default, or with `strict`, in strict mode.
    #[must_use]
    pub const fn severity(self, strict: bool) -> Severity {
        match self {
            // The record stays valid (MIF specification, sections 5.3.1 and 7.4).
            Self::MissingTarget
            | Self::RepeatedEntity
            | Self::UnusablePhrase
            | Self::UnusableName
            | Self::FixedCoreType
            | Self::InverseOfSymmetric
            | Self::UnknownInStrategy
            | Self::RepeatedInStrategy => Severity::Warning,
            Self::UndeclaredAttribute | Self::UndeclaredMetadata | Self::UndeclaredNamespace
                if !strict =>
            {
                Severity::Warning
            },
            _ => Severity::Error,
        }
    }

    /// Whether the problem says that nothing defines a name. An ontology that
    /// is not there may define it.
    pub(crate) const fn is_about_the_unknown(self) -> bool {
        matches!(
            self,
            Self::UnknownType
                | Self::UndeclaredAttribute
                | Self::UndeclaredMetadata
                | Self::UndeclaredNamespace
        )
    }
}

impl fmt::Display for ProblemCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// One problem of a record or of an ontology.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckProblem {
    /// What kind of problem it is.
    pub code: ProblemCode,
    /// Where it is, as a path of keys, such as `entity.depth` or
    /// `relationships.moors-at.to`.
    pub place: String,
    /// What is wrong, in one sentence without a final period.
    pub message: String,
}

impl CheckProblem {
    pub(crate) fn new(code: ProblemCode, place: impl Into<String>, message: String) -> Self {
        Self {
            code,
            place: place.into(),
            message,
        }
    }
}

/// What an entity type asks of an entity, ready to be checked.
#[derive(Debug)]
struct Requirements {
    base: Option<String>,
    /// A validator for each attribute that the type or a trait defines.
    attributes: BTreeMap<String, Validator>,
    /// The attributes that have to be there.
    required: BTreeSet<String>,
    /// The attributes that the traits define differently. The ontology has
    /// that problem, and the record does not.
    in_conflict: BTreeSet<String>,
    /// The MIF fields that a trait asks for.
    fields: BTreeSet<String>,
    /// The attributes whose definition is no JSON Schema that this check can
    /// use, each with the reason.
    unusable: BTreeMap<String, String>,
}

/// The check of records against a set of ontologies.
///
/// # Examples
///
/// ```
/// use mif_ontology::{OntologyCheck, ProblemCode, parse_full_definition};
/// use serde_json::json;
///
/// let harbor = parse_full_definition(
///     "
/// ontology: {id: harbor, version: 1.0.0}
/// entity_types:
///   - name: berth
///     base: semantic
///     schema: {properties: {depth: {type: number}}}
/// ",
///     "harbor.yaml",
/// )?;
/// let mut check = OntologyCheck::new([(harbor.metadata.id.clone(), harbor)].into())?;
///
/// let problems = check.record(&json!({
///     "conceptType": "semantic",
///     "ontology": {"id": "harbor", "version": "1.0.0"},
///     "entity": {"name": "North Quay", "entity_type": "berth", "depth": "deep"},
/// }));
/// assert_eq!(problems.len(), 1);
/// assert_eq!(problems[0].code, ProblemCode::WrongValue);
/// assert_eq!(problems[0].place, "entity.depth");
/// assert_eq!(check.unusable("harbor").count(), 0);
/// # Ok::<(), mif_ontology::OntologyError>(())
/// ```
#[derive(Debug)]
pub struct OntologyCheck {
    ontologies: BTreeMap<String, ResolvedOntology>,
    /// What each ontology itself extends.
    parents: BTreeMap<String, Vec<String>>,
    /// The discovery strategies that each ontology itself states.
    strategies: BTreeMap<String, Vec<Strategy>>,
    /// The traits that each ontology itself names.
    named_traits: BTreeMap<String, BTreeSet<String>>,
    /// The parts of each ontology that this check does not look at.
    ignored: BTreeMap<String, BTreeSet<String>>,
    /// By ontology and entity type, worked out on first use.
    requirements: HashMap<(String, String), Requirements>,
    /// By ontology and relationship type, worked out on first use.
    pub(crate) metadata: HashMap<(String, String), MetadataBlock>,
}

/// The keywords in the schema of an entity type that limit no value, or that
/// this check uses.
const KNOWN_KEYWORDS: [&str; 17] = [
    "$anchor",
    "$comment",
    "$defs",
    "$dynamicAnchor",
    "$id",
    "$schema",
    "default",
    "definitions",
    "deprecated",
    "description",
    "examples",
    "properties",
    "readOnly",
    "required",
    "title",
    "type",
    "writeOnly",
];

/// What the schema of `entity_type` says beside its attributes, which this check
/// does not look at.
#[must_use]
fn ignored_keywords(entity_type: &crate::EntityType) -> Vec<String> {
    let schema = entity_type.schema.as_object().into_iter().flatten();
    let ignored = schema.filter(|(key, value)| {
        let allows_all = *value == &Value::Bool(true) || *value == &serde_json::json!({});
        let is_open = matches!(
            key.as_str(),
            "additionalProperties" | "unevaluatedProperties"
        ) && allows_all;
        !KNOWN_KEYWORDS.contains(&key.as_str()) && !key.starts_with("x-") && !is_open
    });
    ignored
        .map(|(key, _)| {
            format!(
                "the keyword '{key}' in the schema of the entity type '{}' is not checked",
                entity_type.name
            )
        })
        .collect()
}

impl OntologyCheck {
    /// Prepares the check against `definitions`, by ontology id. An ontology
    /// that extends one that is not among them is no error here: it is a
    /// problem that [`Self::ontology`] gives.
    ///
    /// # Errors
    ///
    /// Returns [`OntologyError::Cycle`] or [`OntologyError::TraitCycle`] if an
    /// ontology or a trait extends itself, directly or through another.
    pub fn new<S: BuildHasher>(
        definitions: HashMap<String, OntologyDefinition, S>,
    ) -> Result<Self, OntologyError> {
        let ids: BTreeSet<&String> = definitions.keys().collect();
        let mut ontologies = BTreeMap::new();
        for id in ids {
            let resolved = ResolvedOntology::resolve_known(id, &definitions)?;
            ontologies.insert(id.clone(), resolved);
        }
        if let Some(cycle) = trait_cycle(&ontologies, &definitions) {
            return Err(cycle);
        }
        let mut parents = BTreeMap::new();
        let mut strategies = BTreeMap::new();
        let mut named_traits = BTreeMap::new();
        let mut ignored = BTreeMap::new();
        for (id, definition) in definitions {
            let types = definition.entity_types.iter();
            ignored.insert(id.clone(), types.flat_map(ignored_keywords).collect());
            let of_types = definition.entity_types.into_iter().map(|one| one.traits);
            let of_traits = definition.traits.into_values().map(|one| one.extends);
            named_traits.insert(id.clone(), of_types.chain(of_traits).flatten().collect());
            strategies.insert(id.clone(), definition.discovery.strategies);
            parents.insert(id, definition.metadata.extends);
        }
        Ok(Self {
            ontologies,
            parents,
            strategies,
            named_traits,
            ignored,
            requirements: HashMap::new(),
            metadata: HashMap::new(),
        })
    }

    /// Prepares the check against the ontologies in `dir`, read as
    /// [`load_definitions_from_dir`] reads them.
    ///
    /// # Errors
    ///
    /// Returns any error of [`load_definitions_from_dir`] or [`Self::new`].
    pub fn load(dir: &Path) -> Result<Self, OntologyError> {
        Self::new(load_definitions_from_dir(dir)?)
    }

    /// Whether there is no ontology to check against.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.ontologies.is_empty()
    }

    pub(crate) const fn ontologies(&self) -> &BTreeMap<String, ResolvedOntology> {
        &self.ontologies
    }

    /// The parts of the ontology `id` itself that this check does not look at,
    /// each as a sentence without its end.
    pub fn ignored(&self, id: &str) -> impl Iterator<Item = &String> {
        self.ignored.get(id).into_iter().flatten()
    }

    /// The traits that the ontology `id` itself names and that its chain does
    /// not define, sorted. Empty if an ontology of the chain is not there: it
    /// may define them.
    pub fn undefined_traits(&self, id: &str) -> Vec<String> {
        let whole = self
            .ontologies
            .get(id)
            .filter(|one| one.missing().is_empty());
        let (Some(ontology), Some(named)) = (whole, self.named_traits.get(id)) else {
            return Vec::new();
        };
        let named = named.iter();
        named
            .filter(|name| !ontology.traits().contains_key(*name))
            .cloned()
            .collect()
    }

    /// The ids of the ontology `id` and of all it extends, base first. Empty
    /// if it is not there.
    #[must_use]
    pub fn chain(&self, id: &str) -> Vec<String> {
        let ontology = self.ontologies.get(id).into_iter();
        ontology
            .flat_map(|ontology| ontology.chain().iter().map(|(id, _)| id.clone()))
            .collect()
    }

    /// The problems of the ontology `id` itself: each ontology that it extends
    /// and that is not there, each conflict that arises in it, and each statement
    /// about a relationship, or in a discovery strategy, that does not hold. One that
    /// an ontology it extends has already is that ontology's.
    #[must_use]
    pub fn ontology(&self, id: &str) -> Vec<CheckProblem> {
        let Some(ontology) = self.ontologies.get(id) else {
            return Vec::new();
        };
        let parents = self.parents.get(id).map_or(&[][..], Vec::as_slice);
        let absent = parents
            .iter()
            .enumerate()
            .filter(|(_, parent)| !self.ontologies.contains_key(*parent))
            .map(|(index, parent)| {
                CheckProblem::new(
                    ProblemCode::OntologyNotFound,
                    format!("ontology.extends[{index}]"),
                    format!("the ontology '{parent}' is not there"),
                )
            });
        // By place: while a parent has a conflict there, one that this ontology adds is
        // not reported. It appears once the first is settled.
        let inherited: BTreeSet<String> = parents
            .iter()
            .filter_map(|parent| self.ontologies.get(parent))
            .flat_map(ResolvedOntology::conflicts)
            .map(ToString::to_string)
            .collect();
        let arises_here = |conflict: &&crate::Conflict| !inherited.contains(&conflict.to_string());
        let own = ontology.conflicts().iter();
        let conflicts = own.filter(arises_here).map(|conflict| {
            let definitions = conflict.definitions.iter();
            let definitions: Vec<String> = definitions
                .map(|(name, definition)| format!("'{name}' has {definition}"))
                .collect();
            let definitions = definitions.join(", ");
            let (code, message) = match conflict.kind {
                crate::ConflictKind::Trait => (
                    ProblemCode::TraitConflict,
                    format!(
                        "the traits of '{}' define '{}' differently: {definitions}. Define it \
                             in the entity type",
                        conflict.name, conflict.field
                    ),
                ),
                crate::ConflictKind::Relationship => (
                    ProblemCode::RelationshipConflict,
                    format!(
                        "ontologies that '{id}' extends state '{}' of '{}' differently: \
                             {definitions}. State it in '{id}'",
                        conflict.field, conflict.name
                    ),
                ),
                crate::ConflictKind::Namespace => (
                    ProblemCode::NamespaceConflict,
                    format!(
                        "ontologies that '{id}' extends state '{}' of the namespace '{}' \
                             differently: {definitions}. State it in '{id}'",
                        conflict.field, conflict.name
                    ),
                ),
            };
            CheckProblem::new(code, conflict.to_string(), message)
        });
        let phrases = ontology.relationships().keys().flat_map(|name| {
            let unused = ontology.unused_phrases(name).into_iter();
            // One that this ontology only inherits is the parent's.
            let is_the_parents = |place: &String| {
                let mut parents = parents.iter().filter_map(|one| self.ontologies.get(one));
                !ontology.states_phrases(name)
                    && parents.any(|one| one.unused_phrases(name).contains_key(place))
            };
            unused
                .filter(move |(place, _)| !is_the_parents(place))
                .map(move |(place, reason)| {
                    let place = format!("relationships.{name}.phrases.{place}");
                    CheckProblem::new(ProblemCode::UnusablePhrase, place, reason)
                })
        });
        let known: Vec<&ResolvedOntology> = parents
            .iter()
            .filter_map(|parent| self.ontologies.get(parent))
            .collect();
        let strategies = self.strategies.get(id).map_or(&[][..], Vec::as_slice);
        let statements = ontology.statement_problems(&known);
        absent
            .chain(conflicts)
            .chain(statements)
            .chain(phrases)
            .chain(ontology.strategy_problems(strategies))
            .collect()
    }

    /// The problems of `record`, the JSON-LD form of a MIF document, with the
    /// ontology that it names. None if it names no ontology.
    ///
    /// Where an ontology of the chain is not there, nobody can tell what is
    /// undefined or undeclared, and nothing is reported as that.
    ///
    /// A value whose definition cannot be used is not judged: see
    /// [`Self::unusable`].
    pub fn record(&mut self, record: &Value) -> Vec<CheckProblem> {
        let Some(id) = ontology_id(record) else {
            return Vec::new();
        };
        let Some(ontology) = self.ontologies.get(id) else {
            return vec![CheckProblem::new(
                ProblemCode::OntologyNotFound,
                "ontology.id",
                format!("the ontology '{id}' is not there"),
            )];
        };
        let mut problems = Vec::new();
        problems.extend(version_problem(record, ontology));
        problems.extend(namespace_problem(record, ontology));
        problems.extend(self.entity_problems(id, record));
        let is_whole = self
            .ontologies
            .get(id)
            .is_some_and(|ontology| ontology.missing().is_empty());
        problems.retain(|problem| is_whole || !problem.code.is_about_the_unknown());
        problems
    }

    /// The attributes that could not be judged, because their definition in
    /// the chain of the ontology `id` is no JSON Schema that this check can
    /// use, each as a sentence with the reason. The same for each `metadata` key
    /// of a relationship. Only those of the entity types and the relationships
    /// that a record checked so far has.
    pub fn unusable(&self, id: &str) -> impl Iterator<Item = String> {
        let mut of_id: Vec<(&String, &Requirements)> = self
            .requirements
            .iter()
            .filter(|((ontology, _), _)| ontology == id)
            .map(|((_, name), asked)| (name, asked))
            .collect();
        of_id.sort_by_key(|(name, _)| *name);
        let attributes = of_id.into_iter().flat_map(|(name, asked)| {
            asked.unusable.iter().map(move |(key, reason)| {
                format!(
                    "the attribute '{key}' of the entity type '{name}' is not checked, because \
                     its definition cannot be used: {reason}"
                )
            })
        });
        attributes.chain(self.unusable_metadata(id))
    }

    fn entity_problems(&mut self, id: &str, record: &Value) -> Vec<CheckProblem> {
        let Some(entity) = record.get("entity").and_then(Value::as_object) else {
            return Vec::new();
        };
        let Some(name) = entity.get("entity_type").and_then(Value::as_str) else {
            return Vec::new();
        };
        let Some(asked) = self.requirements(id, name) else {
            return vec![CheckProblem::new(
                ProblemCode::UnknownType,
                "entity.entity_type",
                format!("'{id}' does not define the entity type '{name}'"),
            )];
        };
        let mut problems = Vec::new();
        if let (Some(base), Some(of_record)) = (&asked.base, concept_type(record))
            && base != of_record
        {
            problems.push(CheckProblem::new(
                ProblemCode::WrongBaseType,
                "type",
                format!("the entity type '{name}' is {base}, not {of_record}"),
            ));
        }
        let absent = asked
            .required
            .iter()
            .filter(|key| !entity.contains_key(*key));
        problems.extend(absent.map(|key| {
            CheckProblem::new(
                ProblemCode::MissingAttribute,
                format!("entity.{key}"),
                format!("the entity type '{name}' requires '{key}'"),
            )
        }));
        let absent = asked
            .fields
            .iter()
            .filter(|field| !has_field(record, field));
        problems.extend(absent.map(|field| {
            CheckProblem::new(
                ProblemCode::MissingAttribute,
                field,
                format!("a trait of the entity type '{name}' requires the MIF field '{field}'"),
            )
        }));
        // By name, so that the order in the document does not matter.
        let attributes: BTreeMap<&String, &Value> = entity.iter().collect();
        let of_each = attributes.into_iter();
        problems.extend(of_each.filter_map(|(key, value)| asked.attribute(name, key, value)));
        problems
    }

    /// What the entity type `name` of the ontology `id` asks for, or `None` if
    /// its chain does not define that type.
    fn requirements(&mut self, id: &str, name: &str) -> Option<&Requirements> {
        let key = (id.to_owned(), name.to_owned());
        if !self.requirements.contains_key(&key) {
            let ontology = self.ontologies.get(id)?;
            let requirements = Requirements::of(ontology, ontology.entity_type(name)?);
            self.requirements.insert(key.clone(), requirements);
        }
        self.requirements.get(&key)
    }
}

impl Requirements {
    /// The problem of the attribute `key` of an entity of the type `name`, if
    /// it has one.
    fn attribute(&self, name: &str, key: &str, value: &Value) -> Option<CheckProblem> {
        let (code, message) = if let Some(validator) = self.attributes.get(key) {
            let error = validator.iter_errors(value).next()?;
            (ProblemCode::WrongValue, error.to_string())
        } else if COMMON_ATTRIBUTES.contains(&key)
            || self.in_conflict.contains(key)
            || self.required.contains(key)
            || self.unusable.contains_key(key)
        {
            return None;
        } else {
            (
                ProblemCode::UndeclaredAttribute,
                format!("neither the entity type '{name}' nor one of its traits defines '{key}'"),
            )
        };
        Some(CheckProblem::new(code, format!("entity.{key}"), message))
    }

    fn of(ontology: &ResolvedOntology, entity_type: &EntityType) -> Self {
        let name = entity_type.name.as_str();
        let schema = &entity_type.schema;
        let mut attributes = BTreeMap::new();
        let mut unusable = BTreeMap::new();
        let mut add = |key: &String, schema: &Value, pointer: &str| match attribute_validator(
            schema, pointer,
        ) {
            Ok(validator) => {
                attributes.insert(key.clone(), validator);
            },
            Err(reason) => {
                unusable.insert(key.clone(), reason);
            },
        };
        for key in entity_type
            .properties()
            .into_iter()
            .flat_map(|own| own.keys())
        {
            let pointer = format!("/properties/{}", key.replace('~', "~0").replace('/', "~1"));
            add(key, schema, &pointer);
        }
        let of_traits = ontology.trait_fields(name);
        for (key, schema) in &of_traits.definitions {
            add(key, schema, "");
        }
        let required = schema.get("required").and_then(Value::as_array);
        let fields = ontology.required_fields(name).into_iter();
        Self {
            base: entity_type.base.clone(),
            attributes,
            required: required
                .into_iter()
                .flatten()
                .filter_map(|key| key.as_str().map(str::to_owned))
                .collect(),
            in_conflict: of_traits.conflicts.into_keys().collect(),
            fields: fields.map(str::to_owned).collect(),
            unusable,
        }
    }
}

/// Stands in for what a `$ref` names outside an ontology, which is not fetched,
/// and keeps the addresses. What it gives is no JSON Schema, so that only a
/// definition that leads to it is unusable.
#[derive(Debug, Clone, Default)]
struct NotFetched(Arc<Mutex<BTreeSet<String>>>);

impl jsonschema::Retrieve for NotFetched {
    fn retrieve(
        &self,
        uri: &jsonschema::Uri<String>,
    ) -> Result<Value, Box<dyn std::error::Error + Send + Sync>> {
        if let Ok(mut addresses) = self.0.lock() {
            addresses.insert(uri.to_string());
        }
        Ok(serde_json::json!({"type": "not fetched"}))
    }
}

impl NotFetched {
    /// Why a definition cannot be used: `error`, and what was not fetched.
    fn reason(&self, error: &dyn fmt::Display) -> String {
        let addresses = self.0.lock().map_or_else(
            |_| String::new(),
            |addresses| addresses.iter().cloned().collect::<Vec<_>>().join(", "),
        );
        if addresses.is_empty() {
            return error.to_string();
        }
        format!("{error} (nothing is fetched, and the schema names {addresses})")
    }
}

/// The validator for an attribute whose definition is at `pointer` in `schema`,
/// or why there is none. A `$ref` can lead to any part of `schema`. One that
/// leads out of it makes the definition unusable: nothing is fetched.
pub(crate) fn attribute_validator(schema: &Value, pointer: &str) -> Result<Validator, String> {
    validator_at(schema, pointer).or_else(|reason| {
        // One `$ref` or `$id` that is no address spoils the whole schema. It may
        // be that of another attribute, so this one is tried without the others.
        let key = pointer.strip_prefix("/properties/").ok_or(reason)?;
        let key = key.replace("~1", "/").replace("~0", "~");
        let mut alone = schema.clone();
        if let Some(properties) = alone.get_mut("properties").and_then(Value::as_object_mut) {
            properties.retain(|name, _| *name == key);
        }
        validator_at(&alone, pointer)
    })
}

/// [`attribute_validator`], where every address in `schema` has to be one.
fn validator_at(schema: &Value, pointer: &str) -> Result<Validator, String> {
    // With a path, so that a relative `$id` in `schema` has a meaning.
    const HERE: &str = "https://mif-spec.dev/ontology/attribute";
    let outside = NotFetched::default();
    let registry = Registry::new()
        .retriever(outside.clone())
        .add(HERE, schema)
        .and_then(jsonschema::RegistryBuilder::prepare)
        .map_err(|error| outside.reason(&error))?;
    jsonschema::options()
        .with_registry(&registry)
        .with_format("date-time", mif_schema::is_date_time)
        .should_validate_formats(true)
        .build_at(HERE, pointer)
        .map_err(|error| outside.reason(&error))
}

/// The first trait that extends itself, with the ontology where that begins:
/// one that extends no ontology with the same cycle.
fn trait_cycle<S: BuildHasher>(
    ontologies: &BTreeMap<String, ResolvedOntology>,
    definitions: &HashMap<String, OntologyDefinition, S>,
) -> Option<OntologyError> {
    ontologies.iter().find_map(|(id, resolved)| {
        let parents = definitions.get(id)?.metadata.extends.iter();
        let inherited: BTreeSet<&str> = parents
            .filter_map(|parent| ontologies.get(parent))
            .flat_map(ResolvedOntology::trait_cycles)
            .collect();
        let mut cycles = resolved.trait_cycles().into_iter();
        let name = cycles.find(|name| !inherited.contains(name))?;
        Some(OntologyError::TraitCycle {
            ontology: id.clone(),
            name: name.to_owned(),
        })
    })
}

/// The problem of the namespace of `record`, if it has one that no ontology of
/// the chain declares.
fn namespace_problem(record: &Value, ontology: &ResolvedOntology) -> Option<CheckProblem> {
    let namespace = record.get("namespace").filter(|value| !value.is_null())?;
    let message = match namespace.as_str() {
        Some(path) if ontology.declares_namespace(path) => return None,
        Some(path) => format!(
            "'{}' does not declare the namespace '{path}'",
            ontology.id()
        ),
        None => format!("the namespace is not text: {namespace}"),
    };
    let code = ProblemCode::UndeclaredNamespace;
    Some(CheckProblem::new(code, "namespace", message))
}

fn version_problem(record: &Value, ontology: &ResolvedOntology) -> Option<CheckProblem> {
    let named = record.get("ontology")?.get("version")?.as_str()?;
    let loaded = ontology.version();
    if named == loaded || named == OntologyReference::LATEST {
        return None;
    }
    Some(CheckProblem::new(
        ProblemCode::VersionMismatch,
        "ontology.version",
        format!(
            "the record names version {named} of '{}', and version {loaded} is there",
            ontology.id()
        ),
    ))
}

/// The id of the ontology that `record`, the JSON-LD form of a MIF document,
/// names.
#[must_use]
pub fn ontology_id(record: &Value) -> Option<&str> {
    let id = record.get("ontology")?.get("id")?.as_str()?;
    Some(id).filter(|id| !id.is_empty())
}

/// The id of `record`, as its frontmatter has it: a UUID, without the
/// `urn:mif:` that JSON-LD puts before it.
#[must_use]
pub fn record_id(record: &Value) -> Option<&str> {
    let id = text_at(record, "@id")?;
    Some(id.strip_prefix(CONCEPT_URN_PREFIX).unwrap_or(id))
}

#[must_use]
fn concept_type(record: &Value) -> Option<&str> {
    // `memoryType` is the deprecated name of `conceptType`.
    text_at(record, "conceptType").or_else(|| text_at(record, "memoryType"))
}

/// Whether `record` has the MIF field `name`, given as frontmatter names it. In
/// JSON-LD, a `summary` also gives `description`, and `modified` or `created` gives
/// `timestamp`, so a document that has one of those has these too.
#[must_use]
fn has_field(record: &Value, name: &str) -> bool {
    match name {
        "id" => record_id(record).is_some(),
        "type" => concept_type(record).is_some(),
        // JSON-LD always has it, also for a document without a body.
        "content" => text_at(record, "content").is_some_and(|text| !text.trim().is_empty()),
        _ => record.get(name).is_some_and(|value| !value.is_null()),
    }
}

fn text_at<'a>(record: &'a Value, key: &str) -> Option<&'a str> {
    record.get(key).and_then(Value::as_str)
}
