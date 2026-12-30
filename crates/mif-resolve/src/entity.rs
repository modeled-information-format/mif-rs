//! The record of an entity, as a bundle keeps it.

use serde_json::Value;

use crate::{Identifier, type_token};

/// The record of an entity: a file in `.mif/entities/` (section 7.4).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EntityRecord {
    /// Its identifier, made of its `type` and its `id`.
    pub id: Identifier,
    /// Its type, as written.
    pub entity_type: String,
    /// Its name, if it has one.
    pub name: Option<String>,
    /// Its other names.
    pub aliases: Vec<String>,
    /// Its `properties`, or null.
    pub properties: Value,
}

impl EntityRecord {
    /// Reads the text of a file. `None` if it is not YAML, or has no `id` or no
    /// `type`: then it is the record of nothing.
    ///
    /// ```
    /// use mif_resolve::EntityRecord;
    ///
    /// let ada = EntityRecord::parse("id: ada\ntype: Person\nname: Ada\n");
    /// let urn = ada.and_then(|ada| ada.id.urn());
    /// assert_eq!(urn.as_deref(), Some("urn:mif:entity:person:ada"));
    /// assert_eq!(EntityRecord::parse("name: Ada\n"), None);
    /// ```
    #[must_use]
    pub fn parse(yaml: &str) -> Option<Self> {
        let record: Value = serde_norway::from_str(yaml).ok()?;
        let text = |key: &str| {
            let text = record.get(key)?.as_str()?.trim();
            (!text.is_empty()).then(|| text.to_owned())
        };
        let (slug, entity_type) = (text("id")?, text("type")?);
        let aliases = record.get("aliases").and_then(Value::as_array);
        let aliases = aliases.into_iter().flatten().filter_map(Value::as_str);
        Some(Self {
            id: Identifier::entity(&type_token(&entity_type), &slug),
            entity_type,
            name: text("name"),
            aliases: aliases.map(str::to_owned).collect(),
            properties: record.get("properties").cloned().unwrap_or(Value::Null),
        })
    }
}
