//! One ontology as its `extends` chain defines it.
//!
//! [`crate::resolve_chain`] orders the chain; [`ResolvedOntology`] also
//! collects what the chain defines (namespaces, entity types, traits, and
//! relationships) by the rules of the MIF specification, sections 10.8.6 to
//! 10.8.8, and checks an entity block against one of those types.

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::hash::BuildHasher;

use serde_json::{Map, Value};

use crate::definition::collect_paths;
use crate::discovery::{Route, routes_of};
use crate::{
    EntityType, EntityViolation, OntologyDefinition, OntologyError, TraitDefinition,
    comparable_namespace, resolve_chain_of, resolve_known_chain_of,
};

/// What two definitions of a chain disagree on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[non_exhaustive]
pub enum ConflictKind {
    /// The traits of an entity type define one field differently, and the
    /// entity type does not define it itself.
    Trait,
    /// Ontologies that do not extend each other state one field of a
    /// relationship differently, and no nearer one states it.
    Relationship,
    /// Ontologies that do not extend each other state another `type_hint` for
    /// one namespace, and no nearer one states it.
    Namespace,
}

/// A field that a chain defines in two ways, with nothing to choose between
/// them.
///
/// It displays as its place in the ontology, such as
/// `entity_types.ferry.side`, `relationships.moors-at.to`, or
/// `namespaces.semantic/harbors.type_hint`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Conflict {
    /// What the definitions are of.
    pub kind: ConflictKind,
    /// The name of the entity type or of the relationship, or the whole path of
    /// the namespace.
    pub name: String,
    /// The field that is defined in two ways.
    pub field: String,
    /// Who defines it, a trait or an ontology, and each definition as JSON
    /// text. Those that a nearer one replaces are not among them.
    pub definitions: Vec<(String, String)>,
}

impl std::fmt::Display for Conflict {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let section = match self.kind {
            ConflictKind::Trait => "entity_types",
            ConflictKind::Relationship => "relationships",
            ConflictKind::Namespace => "namespaces",
        };
        write!(f, "{section}.{}.{}", self.name, self.field)
    }
}

/// What the traits of an entity type add to it. See
/// [`ResolvedOntology::trait_fields`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TraitFields {
    /// Each attribute with its JSON Schema.
    pub definitions: BTreeMap<String, Value>,
    /// The attributes that the traits define differently, each with the traits
    /// and their definitions, as in [`Conflict::definitions`]. They are not in
    /// [`Self::definitions`].
    pub conflicts: BTreeMap<String, Vec<(String, String)>>,
}

/// One ontology resolved against a set of loaded definitions: its `extends`
/// chain, and what that chain defines.
///
/// The chain is walked base first. Where two definitions in it declare an
/// entity type or a trait of the same name, the one later in the chain (nearer
/// the resolved ontology) replaces the earlier one whole. A relationship is
/// combined field by field: each field is the one of the nearest ontology that
/// states it. A namespace is declared when any definition declares it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedOntology {
    id: String,
    version: String,
    chain: Vec<(String, String)>,
    missing: Vec<String>,
    namespaces: BTreeSet<String>,
    entity_types: BTreeMap<String, EntityType>,
    traits: BTreeMap<String, TraitDefinition>,
    relationships: BTreeMap<String, Value>,
    /// What the ontology itself states of relationships.
    own_relationships: BTreeMap<String, Value>,
    /// The relationships whose `inverse` is stated differently, also where that is
    /// no conflict.
    inverses_differ: BTreeSet<String>,
    routes: BTreeMap<String, Route>,
    conflicts: Vec<Conflict>,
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
        Ok(Self::of_chain(id, &chain, Vec::new()))
    }

    /// Resolves the ontology `id` from what there is: a parent that is not in
    /// `definitions` is left out of the chain, and [`Self::missing`] names it.
    /// What only that parent defines is then unknown.
    ///
    /// # Errors
    ///
    /// Returns [`OntologyError::NotFound`] if `id` itself is missing from
    /// `definitions`, or [`OntologyError::Cycle`] if the `extends` graph is
    /// cyclic.
    pub fn resolve_known<S: BuildHasher>(
        id: &str,
        definitions: &HashMap<String, OntologyDefinition, S>,
    ) -> Result<Self, OntologyError> {
        let (chain, missing) =
            resolve_known_chain_of(id, definitions, |definition| &definition.metadata)?;
        Ok(Self::of_chain(id, &chain, missing))
    }

    /// Collects what `chain`, which ends with the ontology `id`, defines.
    fn of_chain(id: &str, chain: &[&OntologyDefinition], missing: Vec<String>) -> Self {
        let mut entity_types = BTreeMap::new();
        let mut traits = BTreeMap::new();
        for definition in chain {
            for entity_type in &definition.entity_types {
                entity_types.insert(entity_type.name.clone(), entity_type.clone());
            }
            for (name, defined) in &definition.traits {
                traits.insert(name.clone(), defined.clone());
            }
        }
        let above = extended(chain);
        let (relationships, mut in_conflict) = combine_relationships(chain, &above);
        let (namespaces, hints_in_conflict) = combine_namespaces(chain, &above);
        in_conflict.extend(hints_in_conflict);
        let own = chain.last().map(|definition| &definition.relationships);
        let of_inverses = in_conflict.iter().filter(|one| {
            one.kind == ConflictKind::Relationship && one.field.as_str() == "inverse"
        });
        let inverses_differ = of_inverses.map(|one| one.name.clone()).collect();
        let mut resolved = Self {
            id: id.to_string(),
            version: chain
                .last()
                .map(|definition| definition.metadata.version.clone())
                .unwrap_or_default(),
            chain: chain
                .iter()
                .map(|definition| {
                    (
                        definition.metadata.id.clone(),
                        definition.metadata.version.clone(),
                    )
                })
                .collect(),
            missing,
            namespaces,
            entity_types,
            traits,
            relationships,
            own_relationships: own.cloned().unwrap_or_default(),
            inverses_differ,
            routes: routes_of(chain),
            conflicts: Vec::new(),
        };
        in_conflict.retain(|one| {
            one.kind != ConflictKind::Relationship || !resolved.is_settled(&one.name, &one.field)
        });
        let of_traits = resolved.entity_types.keys().flat_map(|name| {
            let fields = resolved.trait_fields(name).conflicts.into_iter();
            fields.map(|(field, definitions)| Conflict {
                kind: ConflictKind::Trait,
                name: name.clone(),
                field,
                definitions,
            })
        });
        let mut conflicts: Vec<Conflict> = of_traits.chain(in_conflict).collect();
        conflicts.sort();
        resolved.conflicts = conflicts;
        resolved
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

    /// The ids that an ontology of the chain extends and that were not there.
    /// Always empty after [`Self::resolve`], which refuses such a chain; see
    /// [`Self::resolve_known`].
    #[must_use]
    pub const fn missing(&self) -> &[String] {
        self.missing.as_slice()
    }

    /// The fields that the chain defines in two ways, sorted. An ontology has
    /// the conflicts of the ontologies it extends too, unless it settles them.
    #[must_use]
    pub const fn conflicts(&self) -> &[Conflict] {
        self.conflicts.as_slice()
    }

    /// The path of every namespace the chain declares, such as
    /// `semantic/harbors`, in the spelling of [`comparable_namespace`].
    #[must_use]
    pub const fn namespaces(&self) -> &BTreeSet<String> {
        &self.namespaces
    }

    /// Whether the chain declares the namespace `path`. A path beneath a
    /// declared one is not declared by it.
    #[must_use]
    pub fn declares_namespace(&self, path: &str) -> bool {
        self.namespaces.contains(comparable_namespace(path))
    }

    /// Every trait the chain defines, by name.
    #[must_use]
    pub const fn traits(&self) -> &BTreeMap<String, TraitDefinition> {
        &self.traits
    }

    /// The traits that extend themselves, directly or through another, sorted.
    #[must_use]
    pub fn trait_cycles(&self) -> Vec<&str> {
        let names = self.traits.keys().map(String::as_str);
        names
            .filter(|name| self.traits_above(name).contains(name))
            .collect()
    }

    /// The traits that the trait `name` extends, directly or through another.
    fn traits_above(&self, name: &str) -> BTreeSet<&str> {
        let parents = |name: &str| -> &[String] {
            let defined = self.traits.get(name);
            defined.map_or(&[], |defined| defined.extends.as_slice())
        };
        let mut above = BTreeSet::new();
        let mut open: Vec<&String> = parents(name).iter().collect();
        while let Some(name) = open.pop() {
            if above.insert(name.as_str()) {
                open.extend(parents(name));
            }
        }
        above
    }

    /// The traits that `entity_type` names, and all that those extend.
    fn traits_of<'a>(&'a self, entity_type: &'a EntityType) -> BTreeSet<&'a str> {
        let named = entity_type.traits.iter();
        named
            .flat_map(|name| std::iter::once(name.as_str()).chain(self.traits_above(name)))
            .collect()
    }

    /// The MIF fields, such as `citations`, that a concept of the entity type
    /// `entity_type` must have, because one of its traits requires them. A
    /// trait takes over what the traits that it extends require. Empty when the
    /// chain defines no such entity type.
    #[must_use]
    pub fn required_fields(&self, entity_type: &str) -> BTreeSet<&str> {
        let entity_type = self.entity_types.get(entity_type).into_iter();
        entity_type
            .flat_map(|one| self.traits_of(one))
            .filter_map(|name| self.traits.get(name))
            .flat_map(|used| used.requires.iter().map(String::as_str))
            .collect()
    }

    /// The attributes that the traits of the entity type `entity_type` add to
    /// it (MIF specification, section 10.8.6). An attribute that the entity
    /// type defines itself ([`EntityType::properties`]) is not among them.
    /// Empty when the chain defines no such entity type.
    ///
    /// Of two definitions of one field, that of a trait comes before that of a
    /// trait it extends. Definitions that are left and differ are a conflict,
    /// unless only their `mappings` differ. One of them is then given, with its own
    /// `mappings` only: [`Self::traits`] has those of each trait.
    #[must_use]
    pub fn trait_fields(&self, entity_type: &str) -> TraitFields {
        let Some(entity_type) = self.entity_types.get(entity_type) else {
            return TraitFields::default();
        };
        let used: BTreeMap<&str, BTreeSet<&str>> = self
            .traits_of(entity_type)
            .into_iter()
            .map(|name| (name, self.traits_above(name)))
            .collect();
        let mut stated: BTreeMap<&String, Vec<(&str, &Value)>> = BTreeMap::new();
        for (name, defined) in used
            .keys()
            .filter_map(|name| self.traits.get_key_value(*name))
        {
            for (field, schema) in &defined.fields {
                stated.entry(field).or_default().push((name, schema));
            }
        }
        let mut fields = TraitFields::default();
        for (field, statements) in stated {
            if entity_type
                .properties()
                .is_some_and(|own| own.contains_key(field))
            {
                continue;
            }
            match agreed(&nearest(&statements, &used), same_attribute) {
                // Traits that extend each other: see `trait_cycles`.
                Agreed::Nothing => {},
                Agreed::On(schema) => {
                    fields.definitions.insert(field.clone(), schema.clone());
                },
                Agreed::Not(_) => {
                    // Without the `mappings`, which are not what differs.
                    let left = nearest(&statements, &used).into_iter();
                    let mut definitions: Vec<(String, String)> = left
                        .map(|(name, schema)| (name.to_owned(), asked(schema).to_string()))
                        .collect();
                    definitions.sort();
                    fields.conflicts.insert(field.clone(), definitions);
                },
            }
        }
        fields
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

    /// The entity type `name` and all that it is a subtype of, directly or
    /// through another (MIF specification, section 7.3.1). `name` itself is in
    /// it also when the chain does not define that type.
    #[must_use]
    pub fn self_and_supertypes<'a>(&'a self, name: &'a str) -> BTreeSet<&'a str> {
        let mut found = BTreeSet::new();
        let mut open = vec![name];
        while let Some(name) = open.pop() {
            if found.insert(name) {
                let entity_type = self.entity_types.get(name).into_iter();
                open.extend(entity_type.flat_map(|one| one.subtype_of.iter().map(String::as_str)));
            }
        }
        found
    }

    /// The relationship the chain defines under `name`, if any: an object
    /// with each field that is stated, as the nearest definition states it. A
    /// field in conflict is not in it (see [`Self::conflicts`]). Where ontologies
    /// that do not extend each other give another `description` or other
    /// `mappings`, one of them is given.
    #[must_use]
    pub fn relationship(&self, name: &str) -> Option<&Value> {
        self.relationships.get(name)
    }

    /// Every relationship the chain defines, by name.
    #[must_use]
    pub const fn relationships(&self) -> &BTreeMap<String, Value> {
        &self.relationships
    }

    /// The routes through the relationships that the chain names in its discovery
    /// strategies, by name (MIF specification, section 10.8.4). They are hints. Of two
    /// with one name, the one nearer this ontology holds as a whole.
    ///
    /// # Examples
    ///
    /// ```
    /// let harbor = mif_ontology::parse_full_definition(
    ///     "
    /// ontology: {id: harbor, version: 1.0.0}
    /// discovery:
    ///   strategies: [{name: ships, start: berth, follow: [uses]}]
    /// ",
    ///     "harbor.yaml",
    /// )?;
    /// let all = [("harbor".to_owned(), harbor)].into();
    /// let harbor = mif_ontology::ResolvedOntology::resolve("harbor", &all)?;
    /// assert_eq!(harbor.routes()["ships"].start, "berth");
    /// # Ok::<(), mif_ontology::OntologyError>(())
    /// ```
    #[must_use]
    pub const fn routes(&self) -> &BTreeMap<String, Route> {
        &self.routes
    }

    /// What the ontology itself states of relationships, by name.
    pub(crate) const fn own_relationships(&self) -> &BTreeMap<String, Value> {
        &self.own_relationships
    }

    /// Whether the ontology itself states phrases for the relationship `name`.
    pub(crate) fn states_phrases(&self, name: &str) -> bool {
        let own = self.own_relationships.get(name);
        own.is_some_and(|stated| stated.get("phrases").is_some())
    }

    /// Whether ontologies that do not extend each other state another `inverse` for
    /// the relationship `name`, and no nearer one states it.
    pub(crate) fn has_inverses_that_differ(&self, name: &str) -> bool {
        self.inverses_differ.contains(name)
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
    /// [`EntityType::check_entity`] for the schema applied. What the traits of
    /// the type add is not checked here.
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

/// The statements of `stated`, each with the name of who makes it, that no
/// nearer one comes before. `above` has, for each name, those it extends.
#[must_use]
fn nearest<'a>(
    stated: &[(&'a str, &'a Value)],
    above: &BTreeMap<&str, BTreeSet<&str>>,
) -> Vec<(&'a str, &'a Value)> {
    let is_behind = |name: &str| {
        let mut others = stated.iter().filter(|(other, _)| *other != name);
        others.any(|(other, _)| above.get(other).is_some_and(|above| above.contains(name)))
    };
    let left = stated.iter().filter(|(name, _)| !is_behind(name));
    left.copied().collect()
}

/// What some statements come to.
#[derive(Debug)]
enum Agreed<'a> {
    /// There is no statement.
    Nothing,
    /// They all say the same.
    On(&'a Value),
    /// They differ. Each is given with who makes it, as JSON text.
    Not(Vec<(String, String)>),
}

#[must_use]
fn agreed<'a>(statements: &[(&str, &'a Value)], same: fn(&Value, &Value) -> bool) -> Agreed<'a> {
    match statements {
        [] => Agreed::Nothing,
        [(_, first), others @ ..] if others.iter().all(|(_, other)| same(first, other)) => {
            Agreed::On(first)
        },
        _ => {
            let each = statements.iter();
            let mut each: Vec<(String, String)> = each
                .map(|(name, value)| ((*name).to_owned(), value.to_string()))
                .collect();
            each.sort();
            Agreed::Not(each)
        },
    }
}

/// Whether two JSON values are the same. A whole number is the same as the
/// decimal with its value, as in JSON Schema.
#[must_use]
fn same_value(one: &Value, other: &Value) -> bool {
    match (one, other) {
        (Value::Number(one), Value::Number(other)) if one.is_f64() || other.is_f64() => {
            one.as_f64() == other.as_f64()
        },
        (Value::Array(one), Value::Array(other)) => {
            one.len() == other.len() && one.iter().zip(other).all(|(a, b)| same_value(a, b))
        },
        (Value::Object(one), Value::Object(other)) => {
            let same = |(key, value)| other.get(key).is_some_and(|other| same_value(value, other));
            one.len() == other.len() && one.iter().all(same)
        },
        _ => one == other,
    }
}

/// What the definition of an attribute asks of a value. Its matches to terms of
/// other vocabularies, `mappings`, ask nothing (MIF specification, section
/// 10.8.9).
#[must_use]
fn asked(definition: &Value) -> Cow<'_, Value> {
    if definition.get("mappings").is_none() {
        return Cow::Borrowed(definition);
    }
    let mut definition = definition.clone();
    if let Some(fields) = definition.as_object_mut() {
        fields.remove("mappings");
    }
    Cow::Owned(definition)
}

/// Whether two definitions of an attribute ask the same of a value.
#[must_use]
fn same_attribute(one: &Value, other: &Value) -> bool {
    same_value(&asked(one), &asked(other))
}

/// Whether two values of `from` or `to` name the same entity types: their
/// order has no meaning.
#[must_use]
fn same_ends(one: &Value, other: &Value) -> bool {
    let names = |value: &Value| -> Option<BTreeSet<String>> {
        let names = value.as_array()?.iter();
        Some(names.map(ToString::to_string).collect())
    };
    names(one) == names(other)
}

/// For each ontology of `chain`, those that it extends, directly or through
/// another.
#[must_use]
fn extended<'a>(chain: &[&'a OntologyDefinition]) -> BTreeMap<&'a str, BTreeSet<&'a str>> {
    let mut above: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
    for definition in chain {
        let metadata = &definition.metadata;
        // Base first, so what each parent extends is known already.
        let mut behind = BTreeSet::new();
        for parent in &metadata.extends {
            behind.insert(parent.as_str());
            behind.extend(above.get(parent.as_str()).into_iter().flatten());
        }
        above.insert(&metadata.id, behind);
    }
    above
}

/// The paths of the namespaces that `chain` declares, and those whose
/// `type_hint` is in conflict (MIF specification, section 10.8.7).
fn combine_namespaces(
    chain: &[&OntologyDefinition],
    above: &BTreeMap<&str, BTreeSet<&str>>,
) -> (BTreeSet<String>, Vec<Conflict>) {
    let mut declared = BTreeSet::new();
    let mut stated: BTreeMap<String, Vec<(&str, Value)>> = BTreeMap::new();
    for definition in chain {
        let mut paths = BTreeMap::new();
        collect_paths(&definition.namespaces, "", &mut paths);
        for (path, type_hint) in paths {
            if let Some(type_hint) = type_hint {
                let statement = (definition.metadata.id.as_str(), Value::from(type_hint));
                stated.entry(path.clone()).or_default().push(statement);
            }
            declared.insert(path);
        }
    }
    let mut conflicts = Vec::new();
    for (path, statements) in stated {
        let statements: Vec<(&str, &Value)> =
            statements.iter().map(|(id, hint)| (*id, hint)).collect();
        if let Agreed::Not(definitions) =
            agreed(&nearest(&statements, above), |one, other| one == other)
        {
            conflicts.push(Conflict {
                kind: ConflictKind::Namespace,
                name: path,
                field: "type_hint".to_owned(),
                definitions,
            });
        }
    }
    (declared, conflicts)
}

/// The relationships that `chain` defines, each combined field by field, and
/// the fields in conflict (MIF specification, section 10.8.7).
fn combine_relationships(
    chain: &[&OntologyDefinition],
    above: &BTreeMap<&str, BTreeSet<&str>>,
) -> (BTreeMap<String, Value>, Vec<Conflict>) {
    let mut stated: BTreeMap<&String, Vec<(&str, &Value)>> = BTreeMap::new();
    for definition in chain {
        for (name, relationship) in &definition.relationships {
            let statement = (definition.metadata.id.as_str(), relationship);
            stated.entry(name).or_default().push(statement);
        }
    }
    let mut relationships = BTreeMap::new();
    let mut conflicts = Vec::new();
    for (name, statements) in stated {
        let objects = statements.iter().filter_map(|(_, value)| value.as_object());
        let fields: BTreeSet<&String> = objects.flat_map(Map::keys).collect();
        let mut combined = Map::new();
        for field in fields {
            let of_field: Vec<(&str, &Value)> = statements
                .iter()
                .filter_map(|(id, value)| Some((*id, value.get(field)?)))
                .collect();
            let same: fn(&Value, &Value) -> bool = match field.as_str() {
                "from" | "to" => same_ends,
                "phrases" => crate::phrases::same_phrases,
                // They change nothing for a record, so two that differ are no
                // conflict (sections 10.8.7 and 10.8.9).
                "description" | "mappings" => |_, _| true,
                _ => same_value,
            };
            match agreed(&nearest(&of_field, above), same) {
                Agreed::Nothing => {},
                Agreed::On(value) => {
                    combined.insert(field.clone(), value.clone());
                },
                Agreed::Not(definitions) => conflicts.push(Conflict {
                    kind: ConflictKind::Relationship,
                    name: name.clone(),
                    field: field.clone(),
                    definitions,
                }),
            }
        }
        relationships.insert(name.clone(), Value::Object(combined));
    }
    (relationships, conflicts)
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
    fn a_later_definition_states_only_some_fields_of_a_relationship() {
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
