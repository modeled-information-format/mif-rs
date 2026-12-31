//! Ontology resolution and classification-confidence capabilities for the
//! MIF (Modeled Information Format) ecosystem.
//!
//! Resolves the ontology inheritance chain driven by each ontology
//! definition's own `extends` list, such as `mif-base` -> `shared-traits` ->
//! a domain ontology (see `schema/ontology/ontology.schema.json`). A chain
//! may be any depth: MIF 1.6.0, section 10.8.7, and ADR-004 as amended, which
//! no longer limits it to three tiers. Ontology content itself is
//! not vendored here — it is loaded from a corpus of ontology definition
//! YAML files supplied by the caller (e.g. the `ontologies/` folder of a local
//! checkout of the `ontologies` repository), matching the convention already used by the
//! `MIF` repository's own `validate-ontologies.py --path`.
//!
//! Beyond chain resolution, this crate carries the MIF-level *model* for
//! embedding-based entity-type classification (MIF ADR-020,
//! "Confidence-Tiered Entity-Type Classification"): the full
//! [`EntityType`] shape including its v1.1 classification fields and the
//! positive embedding-document composition rule
//! ([`EntityType::embedding_doc`]), plus the two-threshold, three-tier
//! confidence policy ([`confidence`]). All of it is pure model code — no
//! embedding inference and no persistence live here; consumers supply vectors and
//! storage.
//!
//! # What an ontology defines, and checking an entity against it
//!
//! [`parse_full_definition`] and [`load_definitions_from_dir`] return each
//! definition as an [`OntologyDefinition`]: its metadata, its namespaces, its
//! entity types, its traits, and its relationships. [`ResolvedOntology::resolve`]
//! walks one ontology's `extends` chain and collects what the chain defines. A
//! later entity type or trait replaces an earlier one of the same name, and the
//! fields of a relationship are combined one by one. A single definition that
//! declares two entity types of the same name is refused
//! ([`OntologyError::DuplicateEntityType`]), and so is a directory in which
//! two files declare the same ontology id
//! ([`OntologyError::DuplicateOntologyId`]).
//! [`ResolvedOntology::check_entity`] (or [`EntityType::check_entity`] for a
//! type already in hand) checks an entity block against its type's schema
//! and returns every [`EntityViolation`].
//!
//! [`OntologyCheck`] checks a whole record against the ontology that it names:
//! its type, namespace, and ontology version, the values of its entity, and what
//! the traits of its entity type ask for. It gives each problem a code, a place,
//! and a severity.
//!
//! ```
//! use std::collections::HashMap;
//!
//! use mif_ontology::{ResolvedOntology, parse_full_definition};
//! use serde_json::json;
//!
//! let base = parse_full_definition(
//!     "
//! ontology:
//!   id: garden-base
//!   version: 1.0.0
//! entity_types:
//!   - name: plant
//!     base: semantic
//!     schema:
//!       required: [name]
//!       properties:
//!         name: {type: string}
//!         height_cm: {type: number}
//! ",
//!     "garden-base.yaml",
//! )?;
//! let mut definitions = HashMap::new();
//! definitions.insert(base.metadata.id.clone(), base);
//!
//! let ontology = ResolvedOntology::resolve("garden-base", &definitions)?;
//! let violations = ontology.check_entity("plant", &json!({"name": "fern", "height_cm": "tall"}))?;
//! assert_eq!(violations.len(), 1);
//! assert_eq!(violations[0].attribute.as_deref(), Some("height_cm"));
//! # Ok::<(), mif_ontology::OntologyError>(())
//! ```

mod check;
pub mod confidence;
mod definition;
mod discovery;
pub mod entity_type;
mod phrases;
mod relationships;
pub mod resolved;
mod type_fields;

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::hash::BuildHasher;
use std::path::{Path, PathBuf};

use mif_problem::{
    Applicability, CodeAction, ProblemDetails, ProblemMeta, SuggestedFix, ToProblem,
};
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::Value;

pub use check::{CheckProblem, OntologyCheck, ProblemCode, Severity, ontology_id, record_id};
pub use confidence::{
    CalibrationConfig, ConfidenceTier, ExpansionConfig, SimilarityBand, assign_tier,
    assign_tier_with_negatives, band_by_score, cluster_by_mutual_similarity, negative_demotes,
};
pub use definition::{NamespaceDefinition, TraitDefinition};
pub use discovery::{Direction, Discovery, Route, Step, Strategy};
pub use entity_type::{EntityType, EntityViolation};
pub use mif_core::comparable_namespace;
pub use phrases::Phrases;
pub use relationships::{End, LinkProblem, Target, type_token};
pub use resolved::{Conflict, ConflictKind, ResolvedOntology, TraitFields};
pub use type_fields::TypeFields;

/// Metadata for one ontology definition: identifier, version, and the
/// `extends` list used for chain resolution.
///
/// This deliberately covers only `ontology.schema.json`'s `ontology` block
/// (id/version/description/extends) — not the richer namespace/trait/
/// relationship/discovery content an ontology definition may also carry,
/// which the order of a chain does not need. [`OntologyDefinition`] is the
/// fuller parse: this metadata plus the definition's namespaces, entity types
/// ([`EntityType`] models `$defs/entityType` in full, including the v1.1
/// classification fields), traits, and relationships.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct OntologyMetadata {
    /// Unique identifier for the ontology (`^[a-z][a-z0-9-]*$`).
    pub id: String,
    /// Semantic version string.
    pub version: String,
    /// Human-readable description.
    #[serde(default)]
    pub description: Option<String>,
    /// List of ontology IDs this ontology extends (inherits namespaces, entity
    /// types, traits, and relationships from). Empty for a base ontology.
    #[serde(default)]
    pub extends: Vec<String>,
}

#[derive(Debug, Deserialize)]
struct OntologyDefinitionFile {
    ontology: OntologyMetadata,
}

/// One ontology definition document: its metadata, and the namespaces, entity
/// types, traits, and relationships it declares.
///
/// Covers every section of `ontology.schema.json`, but of `discovery` only the
/// `strategies`. This is what one definition declares by itself;
/// [`ResolvedOntology`] is the view across its `extends` chain.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct OntologyDefinition {
    /// The definition's `ontology` block.
    #[serde(rename = "ontology")]
    pub metadata: OntologyMetadata,
    /// The top-level namespaces the definition declares, by name, each with
    /// the ones beneath it. Empty when the document has no `namespaces`
    /// section.
    #[serde(default)]
    pub namespaces: BTreeMap<String, NamespaceDefinition>,
    /// The entity types the definition declares, in document order. Empty
    /// when the document has no `entity_types` section.
    #[serde(default)]
    pub entity_types: Vec<EntityType>,
    /// The traits the definition declares, by name. Empty when the document
    /// has no `traits` section.
    #[serde(default)]
    pub traits: BTreeMap<String, TraitDefinition>,
    /// The relationships the definition declares, by name, each as the
    /// document holds it (`$defs/relationship`). Ordered by name. Empty when
    /// the document has no `relationships` section.
    #[serde(default)]
    pub relationships: BTreeMap<String, Value>,
    /// The routes through the relationships that the definition names. Empty when
    /// the document has no `discovery` section.
    #[serde(default)]
    pub discovery: Discovery,
}

/// Errors from loading or resolving ontology definitions.
#[derive(Debug, thiserror::Error)]
pub enum OntologyError {
    /// Failed to read an ontology definition file.
    #[error("failed to read {path}: {source}")]
    Io {
        /// The path that failed to read.
        path: String,
        /// The underlying I/O error.
        #[source]
        source: std::io::Error,
    },
    /// The ontology definition file was not valid YAML.
    #[error("failed to parse {path} as YAML: {source}")]
    Yaml {
        /// The path that failed to parse.
        path: String,
        /// The underlying parse error.
        #[source]
        source: serde_norway::Error,
    },
    /// The ontology definition failed schema validation.
    #[error("{path} failed ontology schema validation: {source}")]
    Invalid {
        /// The path that failed validation.
        path: String,
        /// The underlying schema validation error.
        #[source]
        source: mif_schema::MifSchemaError,
    },
    /// The ontology definition passed schema validation but did not match
    /// the expected metadata shape. Indicates a bug in this crate or a gap
    /// between `ontology.schema.json` and [`OntologyMetadata`].
    #[error("failed to extract ontology metadata from {path}: {source}")]
    Deserialize {
        /// The path that failed extraction.
        path: String,
        /// The underlying deserialization error.
        #[source]
        source: serde_json::Error,
    },
    /// A strategy in the `discovery` of the ontology definition lacks a `name`, a
    /// `start`, or a `follow`, or has one that cannot be used.
    #[error("{path} has a discovery strategy that cannot be used: {source}")]
    InvalidStrategy {
        /// The path of the definition.
        path: String,
        /// What is wrong with it.
        #[source]
        source: serde_json::Error,
    },
    /// The requested ontology ID was not found in the supplied corpus.
    #[error("ontology '{0}' not found in the supplied corpus")]
    NotFound(String),
    /// The `extends` graph contains a cycle.
    #[error("ontology '{0}' is part of an extends cycle")]
    Cycle(String),
    /// A trait extends itself, directly or through another trait. See
    /// [`OntologyCheck::new`].
    #[error("trait '{name}' of ontology '{ontology}' is part of an extends cycle")]
    TraitCycle {
        /// The ontology whose chain defines the trait.
        ontology: String,
        /// The name of the trait.
        name: String,
    },
    /// The configuration of the bundle that a record is in cannot be used.
    #[error(transparent)]
    Bundle(#[from] mif_core::BundleError),
    /// Records, or the ontologies that they use, have problems that are errors.
    #[error("{}", check_failed(*errors, problems))]
    CheckFailed {
        /// How many errors there are.
        errors: usize,
        /// Each of them, and then each warning. Empty where they were
        /// reported before.
        problems: Vec<String>,
    },
    /// A confidence-calibration artifact exists but is unusable: unreadable,
    /// malformed JSON, or carrying non-finite/mis-ordered threshold values.
    /// A *missing* artifact is not an error — see
    /// [`CalibrationConfig::load_or_default`].
    #[error("calibration artifact at {path} is invalid: {detail}")]
    CalibrationInvalid {
        /// The artifact path that failed to load.
        path: String,
        /// What was wrong with it.
        detail: String,
    },
    /// The resolved ontology's `extends` chain defines no entity type of the
    /// requested name. See [`ResolvedOntology::check_entity`].
    #[error("ontology '{ontology}' defines no entity type '{entity_type}'")]
    UnknownEntityType {
        /// The resolved ontology that was asked.
        ontology: String,
        /// The entity type name it does not define.
        entity_type: String,
    },
    /// An entity type's `schema` does not make a usable JSON Schema, so no
    /// entity can be checked against it. See [`EntityType::check_entity`].
    #[error("the schema of entity type '{entity_type}' is not usable: {detail}")]
    EntityTypeSchemaUnusable {
        /// The entity type whose schema is unusable.
        entity_type: String,
        /// The JSON Schema engine's reason.
        detail: String,
    },
    /// One ontology definition declares two entity types of the same name.
    /// See [`parse_full_definition`]. A type that replaces one of the same
    /// name from an ontology earlier in the `extends` chain is not this
    /// error.
    #[error("{path}: ontology '{ontology}' declares entity type '{entity_type}' more than once")]
    DuplicateEntityType {
        /// The path of the definition (as given to the parser).
        path: String,
        /// The id of the ontology the definition declares.
        ontology: String,
        /// The entity type name declared more than once.
        entity_type: String,
    },
    /// Two files in one directory declare the same ontology id. See
    /// [`load_corpus_from_dir`] and [`load_definitions_from_dir`].
    #[error("ontology id '{id}' is declared by both {first_path} and {second_path}")]
    DuplicateOntologyId {
        /// The ontology id both files declare.
        id: String,
        /// The path of one of the two files: the one that sorts first.
        first_path: String,
        /// The path of the other file: the one that sorts second.
        second_path: String,
    },
}

/// What [`OntologyError::CheckFailed`] says.
fn check_failed(errors: usize, problems: &[String]) -> String {
    let count = match errors {
        1 => "1 error".to_owned(),
        _ => format!("{errors} errors"),
    };
    let found = format!("the check against the ontology found {count}");
    if problems.is_empty() {
        found
    } else {
        format!("{found}: {}", problems.join("; "))
    }
}

impl OntologyError {
    const fn meta(&self) -> ProblemMeta {
        match self {
            Self::Io { .. } => ProblemMeta {
                slug: "mif-ontology-io",
                version: "v1",
                title: "Failed to read an ontology definition file",
                status: 500,
                exit_code: 1,
            },
            Self::Yaml { .. } => ProblemMeta {
                slug: "invalid-yaml",
                version: "v1",
                title: "Malformed ontology definition YAML",
                status: 422,
                exit_code: 2,
            },
            Self::Invalid { .. } | Self::InvalidStrategy { .. } => ProblemMeta {
                slug: "invalid-ontology-definition",
                version: "v1",
                title: "Ontology definition failed schema validation",
                status: 422,
                exit_code: 2,
            },
            Self::Deserialize { .. } => ProblemMeta {
                slug: "ontology-metadata-mismatch",
                version: "v1",
                title: "Internal error extracting ontology metadata",
                status: 500,
                exit_code: 1,
            },
            Self::NotFound(_) => ProblemMeta {
                slug: "ontology-not-found",
                version: "v1",
                title: "Ontology not found in the supplied corpus",
                status: 404,
                exit_code: 3,
            },
            Self::Cycle(_) => ProblemMeta {
                slug: "ontology-extends-cycle",
                version: "v1",
                title: "Ontology extends graph contains a cycle",
                status: 422,
                exit_code: 4,
            },
            Self::TraitCycle { .. } => ProblemMeta {
                slug: "trait-extends-cycle",
                version: "v1",
                title: "A trait extends itself",
                status: 422,
                exit_code: 4,
            },
            Self::CheckFailed { .. } => ProblemMeta {
                slug: "ontology-check-failed",
                version: "v1",
                title: "Records do not fit their ontology",
                status: 422,
                exit_code: 2,
            },
            // `to_problem` hands this one to the wrapped error.
            Self::Bundle(_) => ProblemMeta {
                slug: "delegated",
                version: "v1",
                title: "Delegated error",
                status: 400,
                exit_code: 2,
            },
            Self::CalibrationInvalid { .. } => ProblemMeta {
                slug: "calibration-invalid",
                version: "v1",
                title: "Confidence-calibration artifact is invalid",
                status: 422,
                exit_code: 2,
            },
            Self::UnknownEntityType { .. } => ProblemMeta {
                slug: "unknown-entity-type",
                version: "v1",
                title: "Ontology defines no entity type of that name",
                status: 404,
                exit_code: 3,
            },
            Self::EntityTypeSchemaUnusable { .. } => ProblemMeta {
                slug: "entity-type-schema-unusable",
                version: "v1",
                title: "Entity type schema is not a usable JSON Schema",
                status: 422,
                exit_code: 2,
            },
            Self::DuplicateEntityType { .. } => ProblemMeta {
                slug: "duplicate-entity-type",
                version: "v1",
                title: "Ontology definition declares an entity type more than once",
                status: 422,
                exit_code: 2,
            },
            Self::DuplicateOntologyId { .. } => ProblemMeta {
                slug: "duplicate-ontology-id",
                version: "v1",
                title: "Two files in one directory declare the same ontology id",
                status: 422,
                exit_code: 2,
            },
        }
    }
}

impl ToProblem for OntologyError {
    fn to_problem(&self) -> ProblemDetails {
        if let Self::Bundle(inner) = self {
            return inner.to_problem();
        }
        let mut problem = self
            .meta()
            .into_details(env!("CARGO_PKG_NAME"), self.to_string());
        let (fix, action) = match self {
            Self::Io { source, .. } => {
                let (status, fix, action) = mif_problem::classify_io_error(source);
                problem.status = status;
                (fix, action)
            },
            Self::Yaml { .. } => maybe_incorrect(
                "Fix the YAML syntax error in the ontology definition file, then retry.",
                "Fix the malformed YAML",
            ),
            Self::InvalidStrategy { .. } => maybe_incorrect(
                "Give each strategy a `name`, a `start`, and a `follow` with at least one \
                 relationship type. A `direction` is `outgoing`, `incoming`, or `either`.",
                "Correct the discovery strategy",
            ),
            Self::Invalid { .. } => maybe_incorrect(
                "Correct the ontology definition so it conforms to ontology.schema.json, then retry.",
                "Fix the reported schema violations",
            ),
            Self::Deserialize { .. } => (
                SuggestedFix::new(
                    "This indicates a bug in mif-ontology (a gap between ontology.schema.json \
                     and OntologyMetadata). Report it upstream.",
                    Applicability::Unspecified,
                ),
                CodeAction::new(
                    "File a bug against mif-ontology",
                    "quickfix",
                    Applicability::Unspecified,
                ),
            ),
            Self::NotFound(_) => maybe_incorrect(
                "Add the missing ontology definition to the supplied corpus directory, or \
                     correct the requested ontology ID, then retry.",
                "Supply the missing ontology definition",
            ),
            Self::Cycle(_) => maybe_incorrect(
                "Break the extends cycle by removing or redirecting one of the offending \
                     ontology definitions' extends entries.",
                "Remove the cyclic extends reference",
            ),
            Self::TraitCycle { .. } => maybe_incorrect(
                "Remove one of the `extends` entries that lead from the trait back to itself, \
                 then retry.",
                "Remove the cyclic extends entry of the trait",
            ),
            Self::CheckFailed { .. } => maybe_incorrect(
                "Correct each record or ontology at the place that its problem names. The page of \
                 this error says what each code means.",
                "Correct the reported problems",
            ),
            Self::Bundle(_) => maybe_incorrect(
                "Correct the configuration of the bundle, then retry.",
                "Correct the bundle configuration",
            ),
            Self::CalibrationInvalid { .. } => maybe_incorrect(
                "Delete the corrupt calibration artifact and re-run the consumer's \
                 calibration step, or restore a valid artifact, then retry.",
                "Regenerate the calibration artifact",
            ),
            Self::UnknownEntityType { .. } => maybe_incorrect(
                "Correct the entity type name, or declare the entity type in the ontology or \
                 one it extends, then retry.",
                "Use an entity type the ontology defines",
            ),
            Self::EntityTypeSchemaUnusable { .. } => maybe_incorrect(
                "Correct the entity type's `schema` in its ontology definition so that its \
                 `required` and `properties` form a valid JSON Schema, then retry.",
                "Fix the entity type's schema",
            ),
            Self::DuplicateEntityType { .. } => maybe_incorrect(
                "Remove or rename one of the two entity types of that name in the ontology \
                 definition, then retry.",
                "Remove the duplicate entity type",
            ),
            Self::DuplicateOntologyId { .. } => maybe_incorrect(
                "Remove one of the two files from the directory, or give one of the two \
                 ontologies a different id, then retry.",
                "Remove the duplicate ontology definition",
            ),
        };
        problem.with_suggested_fix(fix).with_code_action(action)
    }
}

/// A suggested fix and its quick-fix code action, both
/// [`Applicability::MaybeIncorrect`].
fn maybe_incorrect(fix: &str, action: &str) -> (SuggestedFix, CodeAction) {
    (
        SuggestedFix::new(fix, Applicability::MaybeIncorrect),
        CodeAction::new(action, "quickfix", Applicability::MaybeIncorrect),
    )
}

/// Parses `yaml`, validates it against `ontology.schema.json`, and
/// deserializes it as `T`. The one implementation behind
/// [`parse_definition`] and [`parse_full_definition`].
fn parse_validated<T: DeserializeOwned>(yaml: &str, path: &str) -> Result<T, OntologyError> {
    let value = validated(yaml, path)?;
    serde_json::from_value(value).map_err(|source| OntologyError::Deserialize {
        path: path.to_string(),
        source,
    })
}

/// The definition in `yaml`, which conforms to `ontology.schema.json`. The schema says
/// nothing about discovery strategies, so they are read here to tell what is wrong.
fn validated(yaml: &str, path: &str) -> Result<Value, OntologyError> {
    let refused = |source| OntologyError::Yaml {
        path: path.to_string(),
        source,
    };
    // YAML allows a key once in a mapping. `serde_json` keeps the last of two,
    // and this type refuses the second.
    let _: serde_norway::Value = serde_norway::from_str(yaml).map_err(refused)?;
    let value: Value = serde_norway::from_str(yaml).map_err(refused)?;
    mif_schema::validate_ontology_definition(&value).map_err(|source| OntologyError::Invalid {
        path: path.to_string(),
        source,
    })?;
    if let Some(discovery) = value.get("discovery") {
        Discovery::deserialize(discovery).map_err(|source| OntologyError::InvalidStrategy {
            path: path.to_string(),
            source,
        })?;
    }
    Ok(value)
}

/// Parses and validates one ontology definition document (already-loaded
/// YAML text) against `ontology.schema.json`, returning its metadata.
///
/// Reads the `ontology` block only. It does not read the definition's entity
/// types, so it does not report [`OntologyError::DuplicateEntityType`];
/// [`parse_full_definition`] does.
///
/// # Errors
///
/// Returns [`OntologyError::Yaml`] if `yaml` is not valid YAML,
/// [`OntologyError::Invalid`] if it does not conform to the ontology schema,
/// or [`OntologyError::Deserialize`] if it conforms but has no `ontology`
/// block.
pub fn parse_definition(yaml: &str, path: &str) -> Result<OntologyMetadata, OntologyError> {
    let definition: OntologyDefinitionFile = parse_validated(yaml, path)?;
    Ok(definition.ontology)
}

/// Parses and validates one ontology definition document (already-loaded
/// YAML text) against `ontology.schema.json`, returning its metadata,
/// namespaces, entity types, traits, and relationships.
///
/// Applies the same schema validation as [`parse_definition`], and also
/// refuses a definition that declares two entity types of the same name
/// (the schema does not). `path` only labels errors.
///
/// # Errors
///
/// Returns [`OntologyError::Yaml`] if `yaml` is not valid YAML,
/// [`OntologyError::Invalid`] if it does not conform to the ontology schema,
/// [`OntologyError::Deserialize`] if it conforms but has no `ontology`
/// block, or [`OntologyError::DuplicateEntityType`] if two of its entity
/// types have the same name.
///
/// # Examples
///
/// ```
/// let definition = mif_ontology::parse_full_definition(
///     "
/// ontology:
///   id: garden-base
///   version: 1.0.0
/// entity_types:
///   - name: plant
///     base: semantic
/// relationships:
///   grows_in:
///     from: [plant]
///     to: [bed]
/// ",
///     "garden-base.yaml",
/// )?;
/// assert_eq!(definition.metadata.id, "garden-base");
/// assert_eq!(definition.entity_types[0].name, "plant");
/// assert!(definition.relationships.contains_key("grows_in"));
/// # Ok::<(), mif_ontology::OntologyError>(())
/// ```
pub fn parse_full_definition(yaml: &str, path: &str) -> Result<OntologyDefinition, OntologyError> {
    let definition: OntologyDefinition = parse_validated(yaml, path)?;
    let mut names = HashSet::new();
    for entity_type in &definition.entity_types {
        if !names.insert(entity_type.name.as_str()) {
            return Err(OntologyError::DuplicateEntityType {
                path: path.to_string(),
                ontology: definition.metadata.id.clone(),
                entity_type: entity_type.name.clone(),
            });
        }
    }
    Ok(definition)
}

/// Reads every `*.yaml`/`*.yml` file directly under `dir` (non-recursive),
/// parses each with `parse`, and keys the results by `id`. The one
/// implementation behind [`load_corpus_from_dir`] and
/// [`load_definitions_from_dir`].
///
/// Files are read in path order, not directory-listing order, so the error
/// reported for a directory does not depend on the file system. Two files
/// that declare the same id are an [`OntologyError::DuplicateOntologyId`].
fn load_dir<T>(
    dir: &Path,
    parse: fn(&str, &str) -> Result<T, OntologyError>,
    id: fn(&T) -> &str,
) -> Result<HashMap<String, T>, OntologyError> {
    let entries = fs::read_dir(dir).map_err(|source| OntologyError::Io {
        path: dir.display().to_string(),
        source,
    })?;
    let mut paths = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|source| OntologyError::Io {
            path: dir.display().to_string(),
            source,
        })?;
        let path = entry.path();
        let is_yaml = path
            .extension()
            .and_then(|ext| ext.to_str())
            .is_some_and(|ext| ext == "yaml" || ext == "yml");
        if is_yaml {
            paths.push(path);
        }
    }
    load_files(paths, parse, id)
}

/// The definitions in the files at `paths`, for [`load_dir`] and
/// [`load_definitions_from_files`].
fn load_files<T>(
    mut paths: Vec<PathBuf>,
    parse: fn(&str, &str) -> Result<T, OntologyError>,
    id: fn(&T) -> &str,
) -> Result<HashMap<String, T>, OntologyError> {
    paths.sort();

    let mut loaded = HashMap::new();
    let mut declared_by: HashMap<String, String> = HashMap::new();
    for path in paths {
        let path_display = path.display().to_string();
        let contents = fs::read_to_string(&path).map_err(|source| OntologyError::Io {
            path: path_display.clone(),
            source,
        })?;
        let item = parse(&contents, &path_display)?;
        let item_id = id(&item).to_string();
        if let Some(first_path) = declared_by.get(&item_id) {
            return Err(OntologyError::DuplicateOntologyId {
                id: item_id,
                first_path: first_path.clone(),
                second_path: path_display,
            });
        }
        declared_by.insert(item_id.clone(), path_display);
        loaded.insert(item_id, item);
    }
    Ok(loaded)
}

/// Loads every `*.yaml`/`*.yml` ontology definition file directly under
/// `dir` (non-recursive) into a corpus keyed by ontology ID, suitable for
/// passing to [`resolve_chain`].
///
/// # Errors
///
/// Returns [`OntologyError::Io`] if `dir` cannot be read, any error from
/// [`parse_definition`] for a malformed file within it, or
/// [`OntologyError::DuplicateOntologyId`] if two files within it declare the
/// same ontology id. The error names the id and both files, the path that
/// sorts first being `first_path`. Files are read in path order, so which
/// error a directory with several faults reports does not depend on
/// directory-listing order.
pub fn load_corpus_from_dir(
    dir: &Path,
) -> Result<HashMap<String, OntologyMetadata>, OntologyError> {
    load_dir(dir, parse_definition, |metadata| metadata.id.as_str())
}

/// Loads every `*.yaml`/`*.yml` ontology definition file directly under
/// `dir` (non-recursive) as a full [`OntologyDefinition`], keyed by ontology
/// ID, suitable for passing to [`ResolvedOntology::resolve`].
///
/// Selects the same files as [`load_corpus_from_dir`].
///
/// # Errors
///
/// Returns [`OntologyError::Io`] if `dir` cannot be read, any error from
/// [`parse_full_definition`] for a malformed file within it (which includes
/// [`OntologyError::DuplicateEntityType`]), or
/// [`OntologyError::DuplicateOntologyId`] if two files within it declare the
/// same ontology id. The error names the id and both files, the path that
/// sorts first being `first_path`. Files are read in path order, as
/// [`load_corpus_from_dir`] reads them.
pub fn load_definitions_from_dir(
    dir: &Path,
) -> Result<HashMap<String, OntologyDefinition>, OntologyError> {
    load_dir(dir, parse_full_definition, |definition| {
        definition.metadata.id.as_str()
    })
}

/// Loads the ontology definition files at `paths`, for a caller that finds
/// them by rules of its own, as [`load_definitions_from_dir`] loads those of
/// one folder.
///
/// # Errors
///
/// Returns what [`load_definitions_from_dir`] returns for a file that it
/// cannot use.
pub fn load_definitions_from_files(
    paths: Vec<PathBuf>,
) -> Result<HashMap<String, OntologyDefinition>, OntologyError> {
    load_files(paths, parse_full_definition, |definition| {
        definition.metadata.id.as_str()
    })
}

/// Resolves the `extends` chain for `id` against `corpus`, whatever its
/// depth.
///
/// Returns the ontologies in base-to-specific order: an ontology with no
/// `extends` appears first, and `id`'s own metadata appears last.
///
/// # Errors
///
/// Returns [`OntologyError::NotFound`] if `id` or any ontology it
/// (transitively) extends is missing from `corpus`, or
/// [`OntologyError::Cycle`] if the `extends` graph is cyclic.
pub fn resolve_chain<S: BuildHasher>(
    id: &str,
    corpus: &HashMap<String, OntologyMetadata, S>,
) -> Result<Vec<OntologyMetadata>, OntologyError> {
    let chain = resolve_chain_of(id, corpus, |metadata| metadata)?;
    Ok(chain.into_iter().cloned().collect())
}

/// [`resolve_chain`] over a corpus of any item that carries an
/// [`OntologyMetadata`], returning the items themselves, base first.
pub(crate) fn resolve_chain_of<'a, T, S: BuildHasher>(
    id: &str,
    corpus: &'a HashMap<String, T, S>,
    metadata: fn(&T) -> &OntologyMetadata,
) -> Result<Vec<&'a T>, OntologyError> {
    let (chain, missing) = resolve_known_chain_of(id, corpus, metadata)?;
    let first = missing.into_iter().next();
    first.map_or(Ok(chain), |parent| Err(OntologyError::NotFound(parent)))
}

/// [`resolve_chain_of`] with each parent that is not in `corpus` left out, and
/// their ids, in the order they were come to.
///
/// # Errors
///
/// Returns [`OntologyError::NotFound`] if `id` itself is not in `corpus`, or
/// [`OntologyError::Cycle`].
pub(crate) fn resolve_known_chain_of<'a, T, S: BuildHasher>(
    id: &str,
    corpus: &'a HashMap<String, T, S>,
    metadata: fn(&T) -> &OntologyMetadata,
) -> Result<(Vec<&'a T>, Vec<String>), OntologyError> {
    if !corpus.contains_key(id) {
        return Err(OntologyError::NotFound(id.to_string()));
    }
    let mut chain = Vec::new();
    let mut missing = Vec::new();
    let mut visiting = HashSet::new();
    resolve_into(
        id,
        corpus,
        metadata,
        &mut visiting,
        &mut chain,
        &mut missing,
    )?;
    Ok((chain, missing))
}

fn resolve_into<'a, T, S: BuildHasher>(
    id: &str,
    corpus: &'a HashMap<String, T, S>,
    metadata: fn(&T) -> &OntologyMetadata,
    visiting: &mut HashSet<String>,
    chain: &mut Vec<&'a T>,
    missing: &mut Vec<String>,
) -> Result<(), OntologyError> {
    if chain.iter().any(|resolved| metadata(resolved).id == id) {
        return Ok(());
    }
    if !visiting.insert(id.to_string()) {
        return Err(OntologyError::Cycle(id.to_string()));
    }
    if let Some(item) = corpus.get(id) {
        for parent in &metadata(item).extends {
            resolve_into(parent, corpus, metadata, visiting, chain, missing)?;
        }
        chain.push(item);
    } else if !missing.iter().any(|known| known == id) {
        missing.push(id.to_string());
    }
    visiting.remove(id);
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicU64, Ordering};

    use mif_problem::ToProblem;

    use super::{
        OntologyError, OntologyMetadata, ResolvedOntology, load_corpus_from_dir,
        load_definitions_from_dir, parse_definition, parse_full_definition, resolve_chain,
    };

    const GARDEN: &str = "
ontology:
  id: garden-base
  version: 1.0.0
  description: Invented fixture
entity_types:
  - name: plant
    base: semantic
    description: Any plant
    aliases: [herb]
    schema:
      required: [name]
      properties:
        name: {type: string}
  - name: bed
    base: semantic
relationships:
  grows_in:
    description: A plant grows in a bed
    from: [plant]
    to: [bed]
";

    #[test]
    fn parses_full_definition_with_entity_types_and_relationships() {
        let definition = parse_full_definition(GARDEN, "garden-base.yaml").unwrap();
        assert_eq!(
            definition.metadata,
            parse_definition(GARDEN, "garden-base.yaml").unwrap()
        );
        assert_eq!(definition.metadata.id, "garden-base");

        let names: Vec<&str> = definition
            .entity_types
            .iter()
            .map(|t| t.name.as_str())
            .collect();
        assert_eq!(names, ["plant", "bed"]);
        let plant = &definition.entity_types[0];
        assert_eq!(plant.base.as_deref(), Some("semantic"));
        assert_eq!(plant.aliases, ["herb"]);
        assert_eq!(plant.schema["required"], serde_json::json!(["name"]));
        assert!(definition.entity_types[1].schema.is_null());

        assert_eq!(definition.relationships.len(), 1);
        assert_eq!(
            definition.relationships["grows_in"],
            serde_json::json!({
                "description": "A plant grows in a bed",
                "from": ["plant"],
                "to": ["bed"],
            })
        );
    }

    #[test]
    fn full_definition_without_the_optional_sections_has_them_empty() {
        let yaml = "ontology:\n  id: mif-base\n  version: 1.0.0\n";
        let definition = parse_full_definition(yaml, "mif-base.yaml").unwrap();
        assert!(definition.entity_types.is_empty());
        assert!(definition.relationships.is_empty());
    }

    #[test]
    fn full_definition_reports_the_same_errors_as_parse_definition() {
        assert!(matches!(
            parse_full_definition("{", "broken.yaml"),
            Err(OntologyError::Yaml { .. })
        ));
        assert!(matches!(
            parse_full_definition("ontology:\n  id: Not_Valid\n  version: 1.0.0\n", "bad.yaml"),
            Err(OntologyError::Invalid { .. })
        ));
        assert!(matches!(
            parse_full_definition("{}\n", "empty.yaml"),
            Err(OntologyError::Deserialize { .. })
        ));
        // A mistake in a strategy is the author's, and no fault of this crate.
        for strategy in [
            "{name: ships, start: berth}",
            "{name: ships, start: berth, follow: [{type: holds, direction: both}]}",
        ] {
            let yaml = format!(
                "ontology: {{id: a, version: 1.0.0}}\ndiscovery:\n  strategies: [{strategy}]\n"
            );
            let error = parse_full_definition(&yaml, "strategy.yaml").unwrap_err();
            assert!(matches!(error, OntologyError::InvalidStrategy { .. }));
            let problem = error.to_problem();
            assert_eq!((problem.status, problem.exit_code), (422, Some(2)));
        }
        // An entity type the schema rejects (no `base`) fails validation
        // rather than being parsed leniently.
        assert!(matches!(
            parse_full_definition(
                "ontology:\n  id: a\n  version: 1.0.0\nentity_types:\n  - name: plant\n",
                "no-base.yaml"
            ),
            Err(OntologyError::Invalid { .. })
        ));
    }

    #[test]
    fn load_definitions_from_dir_selects_the_same_files_as_load_corpus_from_dir() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("readme.txt"), b"not an ontology file").unwrap();
        fs::write(dir.path().join("garden-base.yaml"), GARDEN).unwrap();
        fs::write(
            dir.path().join("orchard.yml"),
            b"ontology:\n  id: orchard\n  version: 2.1.0\n  extends: [garden-base]\n",
        )
        .unwrap();
        fs::create_dir(dir.path().join("nested")).unwrap();
        fs::write(
            dir.path().join("nested").join("pond.yaml"),
            b"ontology:\n  id: pond\n  version: 0.3.0\n",
        )
        .unwrap();

        let definitions = load_definitions_from_dir(dir.path()).unwrap();
        let corpus = load_corpus_from_dir(dir.path()).unwrap();

        let mut ids: Vec<&str> = definitions.keys().map(String::as_str).collect();
        ids.sort_unstable();
        assert_eq!(ids, ["garden-base", "orchard"]);
        for (id, definition) in &definitions {
            assert_eq!(&definition.metadata, &corpus[id]);
        }
        assert_eq!(corpus.len(), definitions.len());
        assert_eq!(definitions["garden-base"].entity_types.len(), 2);
        assert_eq!(definitions["orchard"].metadata.extends, ["garden-base"]);
    }

    #[test]
    fn load_definitions_from_dir_reports_io_and_parse_errors() {
        assert!(matches!(
            load_definitions_from_dir(&unique_temp_dir("missing-definitions-dir")),
            Err(OntologyError::Io { .. })
        ));

        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("broken.yaml"), b"{").unwrap();
        assert!(matches!(
            load_definitions_from_dir(dir.path()),
            Err(OntologyError::Yaml { .. })
        ));
    }

    const TWO_PLANTS: &str = "
ontology:
  id: garden-base
  version: 1.0.0
entity_types:
  - name: plant
    base: semantic
    description: The first plant
  - name: bed
    base: semantic
  - name: plant
    base: episodic
    description: The second plant
";

    #[test]
    fn full_definition_refuses_two_entity_types_of_the_same_name() {
        let error = parse_full_definition(TWO_PLANTS, "garden-base.yaml").unwrap_err();
        assert!(matches!(
            &error,
            OntologyError::DuplicateEntityType { path, ontology, entity_type }
                if path == "garden-base.yaml" && ontology == "garden-base" && entity_type == "plant"
        ));
        assert_eq!(
            error.to_string(),
            "garden-base.yaml: ontology 'garden-base' declares entity type 'plant' more than once"
        );
    }

    #[test]
    fn parse_definition_reads_metadata_only_and_ignores_duplicate_entity_types() {
        let metadata = parse_definition(TWO_PLANTS, "garden-base.yaml").unwrap();
        assert_eq!(metadata.id, "garden-base");
    }

    #[test]
    fn load_definitions_from_dir_refuses_a_file_with_a_duplicate_entity_type() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("garden-base.yaml"), TWO_PLANTS).unwrap();

        assert!(matches!(
            load_definitions_from_dir(dir.path()),
            Err(OntologyError::DuplicateEntityType { entity_type, .. }) if entity_type == "plant"
        ));
        // The metadata-only loader does not read entity types.
        assert_eq!(load_corpus_from_dir(dir.path()).unwrap().len(), 1);
    }

    #[test]
    fn duplicate_entity_type_maps_to_its_own_problem_type() {
        let problem = parse_full_definition(TWO_PLANTS, "garden-base.yaml")
            .unwrap_err()
            .to_problem();

        assert_eq!(
            problem.problem_type,
            "https://modeled-information-format.github.io/mif-rs/references/errors/duplicate-entity-type/v1"
        );
        assert_eq!(problem.status, 422);
        assert_eq!(problem.exit_code, Some(2));
        assert_eq!(
            problem.suggested_fix.unwrap().applicability,
            mif_problem::Applicability::MaybeIncorrect
        );
    }

    #[test]
    fn a_type_of_the_same_name_in_two_files_of_one_chain_still_loads_and_overrides() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("garden-base.yaml"), GARDEN).unwrap();
        fs::write(
            dir.path().join("orchard.yaml"),
            "
ontology:
  id: orchard
  version: 2.1.0
  extends: [garden-base]
entity_types:
  - name: plant
    base: semantic
    description: A fruit tree
",
        )
        .unwrap();

        let definitions = load_definitions_from_dir(dir.path()).unwrap();
        assert_eq!(definitions.len(), 2);
        let orchard = ResolvedOntology::resolve("orchard", &definitions).unwrap();
        let plant = orchard.entity_type("plant").unwrap();
        assert_eq!(plant.description.as_deref(), Some("A fruit tree"));
        let base = ResolvedOntology::resolve("garden-base", &definitions).unwrap();
        let base_plant = base.entity_type("plant").unwrap();
        assert_eq!(base_plant.description.as_deref(), Some("Any plant"));
    }

    /// A directory in which `a-pond.yaml` and `b-pond.yml` both declare the
    /// ontology id `pond`, beside one file with an id of its own.
    fn dir_with_two_ponds() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("garden-base.yaml"), GARDEN).unwrap();
        // The file that sorts second is written first: the error must not
        // follow the order of creation.
        fs::write(
            dir.path().join("b-pond.yml"),
            b"ontology:\n  id: pond\n  version: 0.4.0\n",
        )
        .unwrap();
        fs::write(
            dir.path().join("a-pond.yaml"),
            b"ontology:\n  id: pond\n  version: 0.3.0\n",
        )
        .unwrap();
        dir
    }

    fn assert_duplicate_pond(error: &OntologyError, dir: &Path) {
        let first = dir.join("a-pond.yaml").display().to_string();
        let second = dir.join("b-pond.yml").display().to_string();
        assert!(
            matches!(
                error,
                OntologyError::DuplicateOntologyId { id, first_path, second_path }
                    if id == "pond" && *first_path == first && *second_path == second
            ),
            "unexpected error: {error:?}"
        );
        assert_eq!(
            error.to_string(),
            format!("ontology id 'pond' is declared by both {first} and {second}")
        );
    }

    #[test]
    fn load_definitions_from_dir_refuses_two_files_with_the_same_ontology_id() {
        let dir = dir_with_two_ponds();
        let error = load_definitions_from_dir(dir.path()).unwrap_err();
        assert_duplicate_pond(&error, dir.path());
    }

    #[test]
    fn load_corpus_from_dir_refuses_two_files_with_the_same_ontology_id() {
        let dir = dir_with_two_ponds();
        let error = load_corpus_from_dir(dir.path()).unwrap_err();
        assert_duplicate_pond(&error, dir.path());
    }

    #[test]
    fn a_duplicate_id_in_a_nested_directory_or_a_non_yaml_file_is_not_read() {
        let dir = tempfile::tempdir().unwrap();
        let pond = b"ontology:\n  id: pond\n  version: 0.3.0\n";
        fs::write(dir.path().join("pond.yaml"), pond).unwrap();
        fs::write(dir.path().join("pond.txt"), pond).unwrap();
        fs::create_dir(dir.path().join("nested")).unwrap();
        fs::write(dir.path().join("nested").join("pond.yaml"), pond).unwrap();

        assert_eq!(load_corpus_from_dir(dir.path()).unwrap().len(), 1);
        assert_eq!(load_definitions_from_dir(dir.path()).unwrap().len(), 1);
    }

    #[test]
    fn duplicate_ontology_id_maps_to_its_own_problem_type() {
        let problem = OntologyError::DuplicateOntologyId {
            id: "pond".to_string(),
            first_path: "ontologies/a-pond.yaml".to_string(),
            second_path: "ontologies/b-pond.yml".to_string(),
        }
        .to_problem();

        assert_eq!(
            problem.problem_type,
            "https://modeled-information-format.github.io/mif-rs/references/errors/duplicate-ontology-id/v1"
        );
        assert_eq!(problem.status, 422);
        assert_eq!(problem.exit_code, Some(2));
        assert_eq!(
            problem.detail,
            "ontology id 'pond' is declared by both ontologies/a-pond.yaml and \
             ontologies/b-pond.yml"
        );
        assert_eq!(
            problem.suggested_fix.unwrap().applicability,
            mif_problem::Applicability::MaybeIncorrect
        );
    }

    /// Builds a fresh, non-colliding scratch directory path under the OS temp
    /// dir for a single test's filesystem fixtures. Does not create it.
    fn unique_temp_dir(label: &str) -> PathBuf {
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let id = COUNTER.fetch_add(1, Ordering::Relaxed);
        std::env::temp_dir().join(format!(
            "mif-ontology-test-{}-{label}-{id}",
            std::process::id()
        ))
    }

    fn metadata(id: &str, extends: &[&str]) -> OntologyMetadata {
        OntologyMetadata {
            id: id.to_string(),
            version: "1.0.0".to_string(),
            description: None,
            extends: extends.iter().map(|s| (*s).to_string()).collect(),
        }
    }

    #[test]
    fn parses_valid_definition() {
        let yaml = "ontology:\n  id: mif-base\n  version: 1.0.0\n";
        let parsed = parse_definition(yaml, "mif-base.yaml").unwrap();
        assert_eq!(parsed.id, "mif-base");
        assert!(parsed.extends.is_empty());
    }

    #[test]
    fn rejects_invalid_id_pattern() {
        let yaml = "ontology:\n  id: Not_Valid\n  version: 1.0.0\n";
        assert!(matches!(
            parse_definition(yaml, "bad.yaml"),
            Err(OntologyError::Invalid { .. })
        ));
    }

    #[test]
    fn resolves_three_tier_chain_base_to_specific() {
        let mut corpus = HashMap::new();
        corpus.insert("mif-base".to_string(), metadata("mif-base", &[]));
        corpus.insert(
            "shared-traits".to_string(),
            metadata("shared-traits", &["mif-base"]),
        );
        corpus.insert(
            "grazing-plan".to_string(),
            metadata("grazing-plan", &["shared-traits"]),
        );

        let chain = resolve_chain("grazing-plan", &corpus).unwrap();
        let ids: Vec<&str> = chain.iter().map(|o| o.id.as_str()).collect();
        assert_eq!(ids, ["mif-base", "shared-traits", "grazing-plan"]);
    }

    #[test]
    fn resolves_a_chain_deeper_than_three() {
        // MIF 1.6.0, section 10.8.7: a chain of `extends` may be any depth.
        let mut corpus = HashMap::new();
        let ids = ["mif-base", "shared-traits", "land", "farm", "grazing-plan"];
        corpus.insert(ids[0].to_string(), metadata(ids[0], &[]));
        for pair in ids.windows(2) {
            corpus.insert(pair[1].to_string(), metadata(pair[1], &[pair[0]]));
        }

        let chain = resolve_chain("grazing-plan", &corpus).unwrap();
        let resolved: Vec<&str> = chain.iter().map(|o| o.id.as_str()).collect();
        assert_eq!(resolved, ids);
    }

    #[test]
    fn deduplicates_diamond_extends() {
        let mut corpus = HashMap::new();
        corpus.insert("mif-base".to_string(), metadata("mif-base", &[]));
        corpus.insert("a".to_string(), metadata("a", &["mif-base"]));
        corpus.insert("b".to_string(), metadata("b", &["mif-base"]));
        corpus.insert("domain".to_string(), metadata("domain", &["a", "b"]));

        let chain = resolve_chain("domain", &corpus).unwrap();
        let ids: Vec<&str> = chain.iter().map(|o| o.id.as_str()).collect();
        assert_eq!(ids, ["mif-base", "a", "b", "domain"]);
    }

    #[test]
    fn reports_missing_ontology() {
        let corpus = HashMap::new();
        assert!(matches!(
            resolve_chain("missing", &corpus),
            Err(OntologyError::NotFound(id)) if id == "missing"
        ));
    }

    #[test]
    fn detects_extends_cycle() {
        let mut corpus = HashMap::new();
        corpus.insert("a".to_string(), metadata("a", &["b"]));
        corpus.insert("b".to_string(), metadata("b", &["a"]));

        assert!(matches!(
            resolve_chain("a", &corpus),
            Err(OntologyError::Cycle(_))
        ));
    }

    #[test]
    fn not_found_and_cycle_map_to_distinct_problem_types() {
        let not_found = OntologyError::NotFound("missing".to_string()).to_problem();
        let cycle = OntologyError::Cycle("a".to_string()).to_problem();

        assert_eq!(
            not_found.problem_type,
            "https://modeled-information-format.github.io/mif-rs/references/errors/ontology-not-found/v1"
        );
        assert_eq!(not_found.status, 404);
        assert_eq!(not_found.exit_code, Some(3));

        assert_eq!(
            cycle.problem_type,
            "https://modeled-information-format.github.io/mif-rs/references/errors/ontology-extends-cycle/v1"
        );
        assert_eq!(cycle.status, 422);
        assert_eq!(cycle.exit_code, Some(4));
        assert_ne!(not_found.problem_type, cycle.problem_type);
        assert!(not_found.suggested_fix.is_some());
        assert!(cycle.suggested_fix.is_some());
    }

    #[test]
    fn calibration_invalid_maps_to_its_own_problem_type() {
        let problem = OntologyError::CalibrationInvalid {
            path: "reports/_meta/confidence-calibration.json".to_string(),
            detail: "tier2_floor (0.95) must not exceed tier1_floor (0.85)".to_string(),
        }
        .to_problem();

        assert_eq!(
            problem.problem_type,
            "https://modeled-information-format.github.io/mif-rs/references/errors/calibration-invalid/v1"
        );
        assert_eq!(problem.status, 422);
        assert_eq!(problem.exit_code, Some(2));
        assert!(problem.suggested_fix.is_some());
    }

    #[test]
    fn io_error_status_is_classified_by_the_underlying_error_kind() {
        let not_found = OntologyError::Io {
            path: "/nonexistent/ontologies".to_string(),
            source: std::io::Error::from(std::io::ErrorKind::NotFound),
        }
        .to_problem();
        assert_eq!(not_found.status, 404);
        assert_eq!(
            not_found.suggested_fix.unwrap().applicability,
            mif_problem::Applicability::MaybeIncorrect
        );

        let generic_fault = OntologyError::Io {
            path: "/ontologies".to_string(),
            source: std::io::Error::from(std::io::ErrorKind::Other),
        }
        .to_problem();
        assert_eq!(generic_fault.status, 500);
        assert_eq!(
            generic_fault.suggested_fix.unwrap().applicability,
            mif_problem::Applicability::Unspecified
        );
    }

    #[test]
    fn malformed_yaml_syntax_returns_yaml_error_that_maps_to_422_problem() {
        let error = parse_definition("{", "broken.yaml").unwrap_err();
        assert!(matches!(error, OntologyError::Yaml { .. }));

        let problem = error.to_problem();
        assert_eq!(problem.status, 422);
        assert_eq!(
            problem.problem_type,
            "https://modeled-information-format.github.io/mif-rs/references/errors/invalid-yaml/v1"
        );
        assert_eq!(
            problem.suggested_fix.unwrap().applicability,
            mif_problem::Applicability::MaybeIncorrect
        );
    }

    #[test]
    fn invalid_definition_error_to_problem_reports_422_and_maybe_incorrect_fix() {
        let yaml = "ontology:\n  id: Not_Valid\n  version: 1.0.0\n";
        let error = parse_definition(yaml, "bad.yaml").unwrap_err();
        assert!(matches!(error, OntologyError::Invalid { .. }));

        let problem = error.to_problem();
        assert_eq!(problem.status, 422);
        assert_eq!(
            problem.problem_type,
            "https://modeled-information-format.github.io/mif-rs/references/errors/invalid-ontology-definition/v1"
        );
        assert_eq!(
            problem.suggested_fix.unwrap().applicability,
            mif_problem::Applicability::MaybeIncorrect
        );
    }

    #[test]
    fn definition_missing_ontology_key_returns_deserialize_error_that_maps_to_500_problem() {
        // The ontology schema does not mark the top-level `ontology` key as
        // required, so this document passes schema validation but then fails
        // to deserialize into `OntologyDefinitionFile`, exercising the
        // "schema/struct gap" defensive branch.
        let error = parse_definition("{}\n", "empty.yaml").unwrap_err();
        assert!(matches!(error, OntologyError::Deserialize { .. }));

        let problem = error.to_problem();
        assert_eq!(problem.status, 500);
        assert_eq!(
            problem.problem_type,
            "https://modeled-information-format.github.io/mif-rs/references/errors/ontology-metadata-mismatch/v1"
        );
        assert_eq!(
            problem.suggested_fix.unwrap().applicability,
            mif_problem::Applicability::Unspecified
        );
    }

    #[test]
    fn load_corpus_from_dir_reports_io_error_for_missing_directory() {
        let missing = unique_temp_dir("missing-dir");
        assert!(matches!(
            load_corpus_from_dir(&missing),
            Err(OntologyError::Io { .. })
        ));
    }

    #[test]
    fn load_corpus_from_dir_skips_non_yaml_files_and_loads_yaml_files() {
        let dir = unique_temp_dir("skip-non-yaml");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("readme.txt"), b"not an ontology file").unwrap();
        fs::write(
            dir.join("mif-base.yaml"),
            b"ontology:\n  id: mif-base\n  version: 1.0.0\n",
        )
        .unwrap();

        let corpus = load_corpus_from_dir(&dir).unwrap();
        assert_eq!(corpus.len(), 1);
        assert!(corpus.contains_key("mif-base"));

        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn load_corpus_from_dir_reports_io_error_when_yaml_entry_is_unreadable() {
        let dir = unique_temp_dir("unreadable-yaml");
        fs::create_dir_all(&dir).unwrap();
        // A directory whose name ends in .yaml passes the extension filter
        // but cannot be read as file contents, exercising the
        // fs::read_to_string IO-error path (distinct from the read_dir
        // IO-error path already covered above).
        fs::create_dir_all(dir.join("looks-like-a-file.yaml")).unwrap();

        assert!(matches!(
            load_corpus_from_dir(&dir),
            Err(OntologyError::Io { .. })
        ));

        fs::remove_dir_all(&dir).unwrap();
    }
}
