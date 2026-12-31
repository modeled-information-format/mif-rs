//! The traits and namespaces that an ontology definition declares.

use std::collections::BTreeMap;

use mif_core::comparable_namespace;
use serde::Deserialize;
use serde_json::Value;

/// A trait: attributes that several entity types share (`$defs/trait` in
/// `ontology.schema.json`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
pub struct TraitDefinition {
    /// Human-readable description.
    #[serde(default)]
    pub description: Option<String>,
    /// The traits whose `fields` and `requires` this one takes over.
    #[serde(default)]
    pub extends: Vec<String>,
    /// The attributes the trait defines, each name with its JSON Schema.
    #[serde(default)]
    pub fields: BTreeMap<String, Value>,
    /// The MIF fields, such as `citations`, that a concept must have when its
    /// entity type has the trait, or one that extends it.
    #[serde(default)]
    pub requires: Vec<String>,
}

/// A namespace and the ones beneath it (`$defs/namespace` in
/// `ontology.schema.json`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
pub struct NamespaceDefinition {
    /// Human-readable description.
    #[serde(default)]
    pub description: Option<String>,
    /// The memory type that is usual in the namespace.
    #[serde(default)]
    pub type_hint: Option<String>,
    /// The base namespace that this one replaces.
    #[serde(default)]
    pub replaces: Option<String>,
    /// The namespaces beneath this one, by name.
    #[serde(default)]
    pub children: BTreeMap<String, Self>,
}

/// Adds every path in `namespaces`, which lie beneath `above`, to `paths`, in
/// the spelling of [`comparable_namespace`], with the `type_hint` that is
/// stated for it.
pub(crate) fn collect_paths<'a>(
    namespaces: &'a BTreeMap<String, NamespaceDefinition>,
    above: &str,
    paths: &mut BTreeMap<String, Option<&'a str>>,
) {
    for (name, namespace) in namespaces {
        let path = if above.is_empty() {
            comparable_namespace(name).to_string()
        } else {
            format!("{above}/{name}")
        };
        collect_paths(&namespace.children, &path, paths);
        // Two spellings can be one path, and what either states counts.
        let type_hint = paths.entry(path).or_default();
        *type_hint = namespace.type_hint.as_deref().or(*type_hint);
    }
}
