//! One ontology as its `extends` chain defines it.
//!
//! [`crate::resolve_chain`] orders the chain; [`ResolvedOntology`] also
//! collects what the chain defines (entity types and relationships) and
//! checks an entity block against one of those types.

use std::collections::{BTreeMap, HashMap};
use std::hash::BuildHasher;

use serde_json::Value;

use crate::{EntityType, EntityViolation, OntologyDefinition, OntologyError, resolve_chain_of};

/// One ontology resolved against a set of loaded definitions: its `extends`
/// chain, and the entity types and relationships that chain defines.
///
/// The chain is walked base first, so where two definitions in it declare an
/// entity type or a relationship of the same name, the one later in the
/// chain (nearer the resolved ontology) replaces the earlier one whole;
/// nothing is merged.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedOntology {
    id: String,
    version: String,
    chain: Vec<(String, String)>,
    entity_types: BTreeMap<String, EntityType>,
    relationships: BTreeMap<String, Value>,
}

impl ResolvedOntology {
    /// Resolves the ontology `id` against `definitions` (keyed by ontology
    /// ID, as [`crate::load_definitions_from_dir`] returns them).
    ///
    /// # Errors
    ///
    /// Returns [`OntologyError::NotFound`] if `id` or any ontology it
    /// (transitively) extends is missing from `definitions`, or
    /// [`OntologyError::Cycle`] if the `extends` graph is cyclic.
    ///
    /// # Examples
    ///
    /// ```
    /// use std::collections::HashMap;
    ///
    /// use mif_ontology::{ResolvedOntology, parse_full_definition};
    ///
    /// let mut definitions = HashMap::new();
    /// for yaml in [
    ///     "
    /// ontology: {id: garden-base, version: 1.0.0}
    /// entity_types:
    ///   - {name: plant, base: semantic, description: Any plant}
    /// ",
    ///     "
    /// ontology: {id: orchard, version: 2.1.0, extends: [garden-base]}
    /// entity_types:
    ///   - {name: plant, base: semantic, description: A fruit tree}
    /// ",
    /// ] {
    ///     let definition = parse_full_definition(yaml, "example.yaml")?;
    ///     definitions.insert(definition.metadata.id.clone(), definition);
    /// }
    ///
    /// let orchard = ResolvedOntology::resolve("orchard", &definitions)?;
    /// assert_eq!(orchard.version(), "2.1.0");
    /// assert_eq!(orchard.chain().len(), 2);
    /// let plant = orchard.entity_type("plant").and_then(|t| t.description.as_deref());
    /// assert_eq!(plant, Some("A fruit tree"));
    /// # Ok::<(), mif_ontology::OntologyError>(())
    /// ```
    pub fn resolve<S: BuildHasher>(
        id: &str,
        definitions: &HashMap<String, OntologyDefinition, S>,
    ) -> Result<Self, OntologyError> {
        let chain = resolve_chain_of(id, definitions, |definition| &definition.metadata)?;
        let version = chain
            .last()
            .map(|definition| definition.metadata.version.clone())
            .ok_or_else(|| OntologyError::NotFound(id.to_string()))?;
        let mut entity_types = BTreeMap::new();
        let mut relationships = BTreeMap::new();
        for definition in &chain {
            for entity_type in &definition.entity_types {
                entity_types.insert(entity_type.name.clone(), entity_type.clone());
            }
            for (name, relationship) in &definition.relationships {
                relationships.insert(name.clone(), relationship.clone());
            }
        }
        Ok(Self {
            id: id.to_string(),
            version,
            chain: chain
                .iter()
                .map(|definition| {
                    (
                        definition.metadata.id.clone(),
                        definition.metadata.version.clone(),
                    )
                })
                .collect(),
            entity_types,
            relationships,
        })
    }

    /// The resolved ontology's ID.
    #[must_use]
    pub const fn id(&self) -> &str {
        self.id.as_str()
    }

    /// The resolved ontology's version.
    ///
    /// This is the loaded version to pass to
    /// [`mif_core::OntologyReference::resolved_version`] and
    /// [`mif_core::OntologyReference::agrees_with`]: a reference whose
    /// `version` is `latest` stands for exactly this version, and is never a
    /// mismatch.
    #[must_use]
    pub const fn version(&self) -> &str {
        self.version.as_str()
    }

    /// The `extends` chain as `(id, version)` pairs, base first; the
    /// resolved ontology itself is last.
    #[must_use]
    pub const fn chain(&self) -> &[(String, String)] {
        self.chain.as_slice()
    }

    /// The entity type the chain defines under `name`, if any.
    #[must_use]
    pub fn entity_type(&self, name: &str) -> Option<&EntityType> {
        self.entity_types.get(name)
    }

    /// Every entity type the chain defines, by name.
    #[must_use]
    pub const fn entity_types(&self) -> &BTreeMap<String, EntityType> {
        &self.entity_types
    }

    /// The relationship the chain defines under `name`, if any, as its
    /// definition holds it.
    #[must_use]
    pub fn relationship(&self, name: &str) -> Option<&Value> {
        self.relationships.get(name)
    }

    /// Every relationship the chain defines, by name.
    #[must_use]
    pub const fn relationships(&self) -> &BTreeMap<String, Value> {
        &self.relationships
    }

    /// True when the ontology `id` is this one, or extends this one
    /// (directly or transitively) according to `definitions`.
    ///
    /// False when `id` is some other ontology whose chain does not resolve
    /// against `definitions` (missing, or cyclic).
    ///
    /// Pass the definitions this ontology was resolved from. Another set
    /// answers for its own `extends` graph, which may disagree with
    /// [`Self::chain`].
    #[must_use]
    pub fn is_self_or_extended_by<S: BuildHasher>(
        &self,
        id: &str,
        definitions: &HashMap<String, OntologyDefinition, S>,
    ) -> bool {
        id == self.id
            || resolve_chain_of(id, definitions, |definition| &definition.metadata).is_ok_and(
                |chain| {
                    chain
                        .iter()
                        .any(|definition| definition.metadata.id == self.id)
                },
            )
    }

    /// Checks an entity block against the schema of the entity type the
    /// chain defines under `entity_type`, returning every violation. An
    /// empty list means the block conforms. See
    /// [`EntityType::check_entity`] for the schema applied.
    ///
    /// # Errors
    ///
    /// Returns [`OntologyError::UnknownEntityType`] if the chain defines no
    /// entity type of that name, or
    /// [`OntologyError::EntityTypeSchemaUnusable`] if the type's schema is
    /// not a valid JSON Schema.
    pub fn check_entity(
        &self,
        entity_type: &str,
        entity: &Value,
    ) -> Result<Vec<EntityViolation>, OntologyError> {
        self.entity_type(entity_type)
            .ok_or_else(|| OntologyError::UnknownEntityType {
                ontology: self.id.clone(),
                entity_type: entity_type.to_string(),
            })?
            .check_entity(entity)
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use mif_problem::ToProblem;
    use serde_json::json;

    use super::ResolvedOntology;
    use crate::{OntologyDefinition, OntologyError, parse_full_definition};

    const BASE: &str = "
ontology:
  id: garden-base
  version: 1.0.0
entity_types:
  - name: plant
    base: semantic
    description: Any plant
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
  shades:
    from: [plant]
    to: [plant]
";

    const ORCHARD: &str = "
ontology:
  id: orchard
  version: 2.1.0
  extends: [garden-base]
entity_types:
  - name: plant
    base: semantic
    description: A fruit tree
    schema:
      required: [name, rootstock]
      properties:
        name: {type: string}
        rootstock: {type: string}
  - name: harvest
    base: episodic
relationships:
  shades:
    description: A tree shades a bed
    from: [plant]
    to: [bed]
  yields:
    from: [plant]
    to: [harvest]
";

    const POND: &str = "
ontology:
  id: pond
  version: 0.3.0
";

    fn definitions() -> HashMap<String, OntologyDefinition> {
        [BASE, ORCHARD, POND]
            .into_iter()
            .map(|yaml| {
                let definition = parse_full_definition(yaml, "fixture.yaml").unwrap();
                (definition.metadata.id.clone(), definition)
            })
            .collect()
    }

    #[test]
    fn resolves_id_version_and_chain_base_first() {
        let orchard = ResolvedOntology::resolve("orchard", &definitions()).unwrap();
        assert_eq!(orchard.id(), "orchard");
        assert_eq!(orchard.version(), "2.1.0");
        assert_eq!(
            orchard.chain(),
            [
                ("garden-base".to_string(), "1.0.0".to_string()),
                ("orchard".to_string(), "2.1.0".to_string()),
            ]
        );
    }

    #[test]
    fn a_later_definition_replaces_an_entity_type_of_the_same_name() {
        let definitions = definitions();
        let base = ResolvedOntology::resolve("garden-base", &definitions).unwrap();
        let orchard = ResolvedOntology::resolve("orchard", &definitions).unwrap();

        let base_plant = base.entity_type("plant").unwrap();
        assert_eq!(base_plant.description.as_deref(), Some("Any plant"));
        assert_eq!(base_plant.schema["required"], json!(["name"]));

        let orchard_plant = orchard.entity_type("plant").unwrap();
        assert_eq!(orchard_plant.description.as_deref(), Some("A fruit tree"));
        assert_eq!(
            orchard_plant.schema["required"],
            json!(["name", "rootstock"])
        );

        let names: Vec<&str> = orchard.entity_types().keys().map(String::as_str).collect();
        assert_eq!(names, ["bed", "harvest", "plant"]);
        assert!(base.entity_type("harvest").is_none());
    }

    #[test]
    fn a_later_definition_replaces_a_relationship_of_the_same_name() {
        let orchard = ResolvedOntology::resolve("orchard", &definitions()).unwrap();
        let names: Vec<&str> = orchard.relationships().keys().map(String::as_str).collect();
        assert_eq!(names, ["grows_in", "shades", "yields"]);
        assert_eq!(
            orchard.relationship("shades"),
            Some(&json!({
                "description": "A tree shades a bed",
                "from": ["plant"],
                "to": ["bed"],
            }))
        );
        assert_eq!(
            orchard.relationship("grows_in").unwrap()["to"],
            json!(["bed"])
        );
        assert!(orchard.relationship("eats").is_none());
    }

    #[test]
    fn resolve_reports_a_missing_ontology_and_a_missing_parent() {
        let mut definitions = definitions();
        assert!(matches!(
            ResolvedOntology::resolve("meadow", &definitions),
            Err(OntologyError::NotFound(id)) if id == "meadow"
        ));
        definitions.remove("garden-base");
        assert!(matches!(
            ResolvedOntology::resolve("orchard", &definitions),
            Err(OntologyError::NotFound(id)) if id == "garden-base"
        ));
    }

    #[test]
    fn is_self_or_extended_by_answers_both_ways() {
        let definitions = definitions();
        let base = ResolvedOntology::resolve("garden-base", &definitions).unwrap();
        let orchard = ResolvedOntology::resolve("orchard", &definitions).unwrap();

        assert!(base.is_self_or_extended_by("garden-base", &definitions));
        assert!(base.is_self_or_extended_by("orchard", &definitions));
        assert!(!orchard.is_self_or_extended_by("garden-base", &definitions));
        assert!(!base.is_self_or_extended_by("pond", &definitions));
        assert!(!base.is_self_or_extended_by("meadow", &definitions));
    }

    #[test]
    fn check_entity_uses_the_type_as_the_chain_resolves_it() {
        let definitions = definitions();
        let base = ResolvedOntology::resolve("garden-base", &definitions).unwrap();
        let orchard = ResolvedOntology::resolve("orchard", &definitions).unwrap();
        let entity = json!({"name": "pear"});

        assert!(base.check_entity("plant", &entity).unwrap().is_empty());

        let violations = orchard.check_entity("plant", &entity).unwrap();
        assert_eq!(violations.len(), 1);
        assert_eq!(violations[0].attribute, None);
        assert!(violations[0].message.contains("rootstock"));

        let wrong_type = json!({"name": "pear", "rootstock": 9});
        let violations = orchard.check_entity("plant", &wrong_type).unwrap();
        assert_eq!(violations.len(), 1);
        assert_eq!(violations[0].attribute.as_deref(), Some("rootstock"));
    }

    #[test]
    fn check_entity_accepts_anything_for_a_type_without_a_schema() {
        let orchard = ResolvedOntology::resolve("orchard", &definitions()).unwrap();
        let violations = orchard
            .check_entity("harvest", &json!({"weight_kg": 12}))
            .unwrap();
        assert!(violations.is_empty());
    }

    #[test]
    fn an_unknown_entity_type_is_its_own_error_and_problem_type() {
        let orchard = ResolvedOntology::resolve("orchard", &definitions()).unwrap();
        let error = orchard.check_entity("weed", &json!({})).unwrap_err();
        assert!(matches!(
            &error,
            OntologyError::UnknownEntityType { ontology, entity_type }
                if ontology == "orchard" && entity_type == "weed"
        ));

        let problem = error.to_problem();
        assert_eq!(
            problem.problem_type,
            "https://modeled-information-format.github.io/mif-rs/references/errors/unknown-entity-type/v1"
        );
        assert_eq!(problem.status, 404);
        assert_eq!(problem.exit_code, Some(3));
        assert!(problem.suggested_fix.is_some());
    }

    #[test]
    fn an_unusable_schema_surfaces_through_the_resolved_ontology() {
        // `ontology.schema.json` constrains each property schema loosely
        // enough that a definition can pass it and still carry a property
        // schema the JSON Schema engine rejects.
        let mut definitions = definitions();
        let mut pond = definitions.remove("pond").unwrap();
        pond.entity_types.push(
            serde_json::from_value(json!({
                "name": "fish",
                "schema": {"properties": {"length_cm": {"type": "no-such-type"}}},
            }))
            .unwrap(),
        );
        definitions.insert("pond".to_string(), pond);

        let pond = ResolvedOntology::resolve("pond", &definitions).unwrap();
        assert!(matches!(
            pond.check_entity("fish", &json!({})),
            Err(OntologyError::EntityTypeSchemaUnusable { entity_type, .. })
                if entity_type == "fish"
        ));
    }
}
