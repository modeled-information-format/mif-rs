//! The full `entity_type` model from `ontology.schema.json`.
//!
//! Models `$defs/entityType` including the v1.1 classification fields
//! (`aliases`/`exemplars`/`negative_examples`) and the positive
//! embedding-document composition rule they exist for.
//!
//! Parsing is deliberately tolerant (only `name` is required, unknown keys
//! are ignored): consumers like `mif-rh` load real-world ontology pack YAML
//! without schema-validating first, and a lenient model keeps that path
//! working. Schema-strict validation stays where it already lives —
//! [`crate::parse_definition`] validates a whole definition document against
//! the vendored schema before extracting metadata.

use serde::Deserialize;
use serde_json::{Map, Value, json};

use crate::OntologyError;

/// One way an entity block fails the schema of its entity type.
///
/// Returned by [`EntityType::check_entity`] and
/// [`crate::ResolvedOntology::check_entity`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EntityViolation {
    /// The top-level attribute of the entity block the violation lies at or
    /// beneath: the first segment of the violation's JSON Pointer into the
    /// block, with the pointer's escapes undone, so it is the attribute's
    /// name as the block holds it. `None` when the violation is about the block
    /// as a whole, which includes a missing required attribute and a block
    /// that is not an object: the message names what is wrong.
    pub attribute: Option<String>,
    /// The JSON Schema engine's description of the violation.
    pub message: String,
}

/// One entity type an ontology declares (`$defs/entityType` in
/// `ontology.schema.json`).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct EntityType {
    /// The entity type's name (`^[a-z][a-z0-9-]*$`).
    pub name: String,
    /// Human-readable description — the primary positive embedding signal.
    #[serde(default)]
    pub description: Option<String>,
    /// Base memory type (`semantic`/`episodic`/`procedural`). Optional here
    /// (tolerant parse); the schema requires it for a conformant document.
    #[serde(default)]
    pub base: Option<String>,
    /// Traits this entity type includes.
    #[serde(default)]
    pub traits: Vec<String>,
    /// Parent entity types this type specializes (subsumption).
    #[serde(default)]
    pub subtype_of: Vec<String>,
    /// Synonyms and label variations (`skos:altLabel` analog), distinct
    /// from `description`. Part of the positive embedding document.
    #[serde(default)]
    pub aliases: Vec<String>,
    /// Curated canonical example phrases or instances (`skos:example`
    /// analog; 2-5 recommended). Part of the positive embedding document.
    #[serde(default)]
    pub exemplars: Vec<String>,
    /// Curated near-misses from the ontology's most confusable type pairs:
    /// texts that resemble this type but do NOT denote it. Never part of
    /// the positive embedding document (see [`EntityType::embedding_doc`]);
    /// consumed by the negative-demotion-v1 gate
    /// ([`crate::confidence::negative_demotes`]): a candidate whose query
    /// sits at least as close to one of these as to the type's positive
    /// document is barred from auto-classify eligibility. Types carrying
    /// none score exactly as before the gate existed.
    #[serde(default)]
    pub negative_examples: Vec<String>,
    /// The `{required, properties}` shape a finding's `entity` payload is
    /// validated against.
    #[serde(default)]
    pub schema: Value,
}

impl EntityType {
    /// Composes the positive embedding document for this entity type:
    /// `description`, then each alias, then each exemplar, newline-joined
    /// in that deterministic order, skipping empty strings.
    ///
    /// Returns `None` when no non-empty signal exists — callers skip such
    /// types rather than embedding an empty document (generalizing the
    /// previous skip-when-no-description behavior).
    ///
    /// `negative_examples` is deliberately excluded: it asserts what this
    /// type is *not*, and concatenating it into the positive document would
    /// poison the type's own embedding.
    #[must_use]
    pub fn embedding_doc(&self) -> Option<String> {
        let mut lines: Vec<&str> = Vec::new();
        if let Some(description) = &self.description
            && !description.is_empty()
        {
            lines.push(description);
        }
        lines.extend(
            self.aliases
                .iter()
                .map(String::as_str)
                .filter(|a| !a.is_empty()),
        );
        lines.extend(
            self.exemplars
                .iter()
                .map(String::as_str)
                .filter(|e| !e.is_empty()),
        );
        if lines.is_empty() {
            return None;
        }
        Some(lines.join("\n"))
    }

    /// The attributes this entity type declares: the `properties` object of
    /// its `schema`, each attribute name mapped to its own schema. `None`
    /// when the type declares none (or `properties` is not an object).
    #[must_use]
    pub fn properties(&self) -> Option<&Map<String, Value>> {
        self.schema.get("properties").and_then(Value::as_object)
    }

    /// Builds the JSON Schema an entity block of this type is checked
    /// against: an object schema carrying this type's `required` list
    /// (default `[]`) and `properties` (default `{}`), with additional
    /// properties allowed.
    ///
    /// An entity type's `schema` holds only `{required, properties}`; this
    /// is the full, additive schema those two imply. Attributes the type
    /// does not declare are accepted.
    ///
    /// Any other keyword a type's `schema` carries is not applied: a `$defs`
    /// beside `properties` is left out, so a `$ref` into it does not resolve
    /// and the schema is reported as unusable.
    ///
    /// # Examples
    ///
    /// ```
    /// use mif_ontology::EntityType;
    /// use serde_json::json;
    ///
    /// let plant: EntityType = serde_json::from_value(json!({
    ///     "name": "plant",
    ///     "schema": {"required": ["name"]},
    /// }))?;
    /// assert_eq!(
    ///     plant.entity_schema(),
    ///     json!({
    ///         "type": "object",
    ///         "additionalProperties": true,
    ///         "required": ["name"],
    ///         "properties": {},
    ///     })
    /// );
    /// # Ok::<(), serde_json::Error>(())
    /// ```
    #[must_use]
    pub fn entity_schema(&self) -> Value {
        let required = self
            .schema
            .get("required")
            .cloned()
            .unwrap_or_else(|| json!([]));
        let properties = self
            .schema
            .get("properties")
            .cloned()
            .unwrap_or_else(|| json!({}));
        json!({
            "type": "object",
            "additionalProperties": true,
            "required": required,
            "properties": properties,
        })
    }

    /// Checks an entity block against this type's schema
    /// ([`EntityType::entity_schema`]) and returns every violation, in the
    /// order the JSON Schema engine reports them. An empty list means the
    /// block conforms.
    ///
    /// The schema is compiled on each call.
    ///
    /// # Errors
    ///
    /// Returns [`OntologyError::EntityTypeSchemaUnusable`] if this type's
    /// `required` and `properties` do not form a valid JSON Schema.
    ///
    /// # Examples
    ///
    /// ```
    /// use mif_ontology::EntityType;
    /// use serde_json::json;
    ///
    /// let plant: EntityType = serde_json::from_value(json!({
    ///     "name": "plant",
    ///     "schema": {
    ///         "required": ["name"],
    ///         "properties": {"height_cm": {"type": "number"}},
    ///     },
    /// }))?;
    ///
    /// assert!(plant.check_entity(&json!({"name": "fern"}))?.is_empty());
    ///
    /// let violations = plant.check_entity(&json!({"name": "fern", "height_cm": "tall"}))?;
    /// assert_eq!(violations[0].attribute.as_deref(), Some("height_cm"));
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    pub fn check_entity(&self, entity: &Value) -> Result<Vec<EntityViolation>, OntologyError> {
        let schema = self.entity_schema();
        let validator = jsonschema::options().build(&schema).map_err(|source| {
            OntologyError::EntityTypeSchemaUnusable {
                entity_type: self.name.clone(),
                detail: source.to_string(),
            }
        })?;
        Ok(validator
            .iter_errors(entity)
            .map(|error| {
                let pointer = error.instance_path().to_string();
                let attribute = pointer
                    .trim_start_matches('/')
                    .split('/')
                    .next()
                    .filter(|segment| !segment.is_empty())
                    // A JSON Pointer writes `/` as `~1` and `~` as `~0`.
                    .map(|segment| segment.replace("~1", "/").replace("~0", "~"));
                EntityViolation {
                    attribute,
                    message: error.to_string(),
                }
            })
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use mif_problem::ToProblem;
    use serde_json::json;

    use super::EntityType;
    use crate::OntologyError;

    fn plant() -> EntityType {
        parse(
            "
name: plant
base: semantic
schema:
  required: [name]
  properties:
    name: {type: string}
    height_cm: {type: number}
    soil:
      type: object
      properties:
        ph: {type: number}
",
        )
    }

    #[test]
    fn entity_schema_is_additive_object_schema_with_defaults() {
        assert_eq!(
            parse("name: plant").entity_schema(),
            json!({
                "type": "object",
                "additionalProperties": true,
                "required": [],
                "properties": {},
            })
        );
        let schema = plant().entity_schema();
        assert_eq!(schema["required"], json!(["name"]));
        assert_eq!(schema["properties"]["height_cm"], json!({"type": "number"}));
        assert_eq!(schema["additionalProperties"], json!(true));
    }

    #[test]
    fn properties_returns_the_declared_attributes_or_none() {
        let plant = plant();
        let names: Vec<&str> = plant
            .properties()
            .unwrap()
            .keys()
            .map(String::as_str)
            .collect();
        assert_eq!(names, ["name", "height_cm", "soil"]);
        assert!(parse("name: plant").properties().is_none());
    }

    #[test]
    fn a_conforming_entity_has_no_violations() {
        let violations = plant()
            .check_entity(&json!({"name": "fern", "height_cm": 40}))
            .unwrap();
        assert!(violations.is_empty());
    }

    #[test]
    fn undeclared_attributes_are_allowed() {
        let violations = plant()
            .check_entity(&json!({"name": "fern", "colour": "green", "tags": [1, 2]}))
            .unwrap();
        assert!(violations.is_empty());
    }

    #[test]
    fn a_missing_required_attribute_is_a_block_level_violation_naming_it() {
        let violations = plant().check_entity(&json!({"height_cm": 40})).unwrap();
        assert_eq!(violations.len(), 1);
        assert_eq!(violations[0].attribute, None);
        assert!(violations[0].message.contains("name"));
    }

    #[test]
    fn a_wrong_typed_attribute_is_named_by_its_violation() {
        let violations = plant()
            .check_entity(&json!({"name": "fern", "height_cm": "tall"}))
            .unwrap();
        assert_eq!(violations.len(), 1);
        assert_eq!(violations[0].attribute.as_deref(), Some("height_cm"));
        assert!(violations[0].message.contains("number"));
    }

    #[test]
    fn an_attribute_name_with_a_slash_or_tilde_is_returned_unescaped() {
        let entity_type: EntityType = serde_json::from_value(json!({
            "name": "plant",
            "schema": {"properties": {"a/b": {"type": "integer"}, "c~d": {"type": "integer"}}},
        }))
        .unwrap();
        let violations = entity_type
            .check_entity(&json!({"a/b": "x", "c~d": "y"}))
            .unwrap();
        let mut names: Vec<_> = violations
            .iter()
            .filter_map(|v| v.attribute.clone())
            .collect();
        names.sort();
        assert_eq!(names, ["a/b", "c~d"]);
    }

    #[test]
    fn a_nested_violation_names_the_top_level_attribute() {
        let violations = plant()
            .check_entity(&json!({"name": "fern", "soil": {"ph": "acid"}}))
            .unwrap();
        assert_eq!(violations.len(), 1);
        assert_eq!(violations[0].attribute.as_deref(), Some("soil"));
    }

    #[test]
    fn every_violation_is_returned() {
        let violations = plant()
            .check_entity(&json!({"name": 7, "height_cm": "tall"}))
            .unwrap();
        let mut attributes: Vec<Option<&str>> =
            violations.iter().map(|v| v.attribute.as_deref()).collect();
        attributes.sort_unstable();
        assert_eq!(attributes, [Some("height_cm"), Some("name")]);
    }

    #[test]
    fn a_block_that_is_not_an_object_is_a_block_level_violation() {
        let violations = plant().check_entity(&json!("fern")).unwrap();
        assert_eq!(violations.len(), 1);
        assert_eq!(violations[0].attribute, None);
    }

    #[test]
    fn an_unusable_schema_is_its_own_error_and_problem_type() {
        let broken: EntityType = serde_json::from_value(json!({
            "name": "plant",
            "schema": {"properties": {"height_cm": {"type": "no-such-type"}}},
        }))
        .unwrap();
        let error = broken.check_entity(&json!({"name": "fern"})).unwrap_err();
        assert!(matches!(
            &error,
            OntologyError::EntityTypeSchemaUnusable { entity_type, detail }
                if entity_type == "plant" && !detail.is_empty()
        ));

        let problem = error.to_problem();
        assert_eq!(
            problem.problem_type,
            "https://modeled-information-format.github.io/mif-rs/references/errors/entity-type-schema-unusable/v1"
        );
        assert_eq!(problem.status, 422);
        assert_eq!(problem.exit_code, Some(2));
        assert!(problem.suggested_fix.is_some());
    }

    fn parse(yaml: &str) -> EntityType {
        serde_norway::from_str(yaml).unwrap()
    }

    #[test]
    fn legacy_yaml_without_new_fields_parses_with_empty_defaults() {
        let entity_type = parse(
            "
name: title
description: A published educational title
schema:
  required: [name]
",
        );
        assert_eq!(entity_type.name, "title");
        assert!(entity_type.aliases.is_empty());
        assert!(entity_type.exemplars.is_empty());
        assert!(entity_type.negative_examples.is_empty());
        assert_eq!(
            entity_type.embedding_doc().as_deref(),
            Some("A published educational title")
        );
    }

    #[test]
    fn enriched_yaml_parses_all_three_fields() {
        let entity_type = parse(
            "
name: control
base: semantic
description: A security safeguard
aliases: [safeguard, countermeasure]
exemplars:
  - Enforce MFA for all administrative access
negative_examples:
  - An incident report describing a control failure
",
        );
        assert_eq!(entity_type.aliases, ["safeguard", "countermeasure"]);
        assert_eq!(entity_type.exemplars.len(), 1);
        assert_eq!(entity_type.negative_examples.len(), 1);
    }

    #[test]
    fn embedding_doc_orders_description_then_aliases_then_exemplars() {
        let entity_type = parse(
            "
name: control
description: A security safeguard
aliases: [safeguard]
exemplars: [Enforce MFA]
negative_examples: [An incident report]
",
        );
        assert_eq!(
            entity_type.embedding_doc().as_deref(),
            Some("A security safeguard\nsafeguard\nEnforce MFA")
        );
    }

    #[test]
    fn embedding_doc_excludes_negative_examples() {
        let entity_type = parse(
            "
name: control
description: A security safeguard
negative_examples: [An incident report]
",
        );
        let doc = entity_type.embedding_doc().unwrap();
        assert!(!doc.contains("incident report"));
    }

    #[test]
    fn embedding_doc_is_none_when_no_positive_signal_exists() {
        let bare = parse("name: control");
        assert_eq!(bare.embedding_doc(), None);

        let only_negative = parse(
            "
name: control
negative_examples: [An incident report]
",
        );
        assert_eq!(only_negative.embedding_doc(), None);
    }

    #[test]
    fn embedding_doc_skips_empty_strings_but_keeps_the_rest() {
        let entity_type = parse(
            "
name: control
aliases: ['', safeguard]
",
        );
        assert_eq!(entity_type.embedding_doc().as_deref(), Some("safeguard"));
    }
}
