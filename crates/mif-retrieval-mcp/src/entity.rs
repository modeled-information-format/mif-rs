//! Entities that no document defines: `mif_retrieval_get_concept` and
//! `mif_retrieval_list_relationships` of a record in `.mif/entities/`.

use std::collections::BTreeMap;

use mif_retrieval_core::Stage;
use mif_retrieval_graph::{EntityRecorded, Follow, Graph, Page};
use schemars::JsonSchema;
use serde::Serialize;

use crate::ToolError;
use crate::engine::Work;
use crate::envelope::{Name, RecordText};

/// What an entity is, by its record.
#[derive(Debug, Serialize, JsonSchema)]
pub struct EntityOf {
    urn: Name,
    name: Name,
    #[serde(rename = "type")]
    entity_type: Name,
    /// The path of its record in the bundle.
    path: Name,
    /// The entity that an accepted merge says it is now.
    #[serde(skip_serializing_if = "Option::is_none")]
    replaced_by: Option<Name>,
}

impl From<EntityRecorded> for EntityOf {
    fn from(entity: EntityRecorded) -> Self {
        Self {
            urn: Name(entity.urn),
            name: Name(entity.name),
            entity_type: Name(entity.entity_type),
            path: Name(entity.path),
            replaced_by: entity.replaced_by.map(Name),
        }
    }
}

/// An entity, to read.
#[derive(Serialize, JsonSchema)]
pub struct EntityRead {
    #[serde(flatten)]
    entity: EntityOf,
    aliases: Vec<Name>,
    /// How many relationships documents declare to it, by type.
    #[schemars(with = "BTreeMap<String, usize>")]
    declared_to: BTreeMap<Name, usize>,
    /// Its record.
    text: RecordText,
}

impl EntityRead {
    /// The entity `asked`, when only a record describes it, and the whole text
    /// of the record.
    pub fn of(
        graph: &Graph,
        asked: &str,
        work: &mut Work<'_>,
    ) -> Result<Option<(Self, String)>, ToolError> {
        let Some((entity, file)) = graph.entity(asked) else {
            return Ok(None);
        };
        let page = Page {
            limit: 1,
            offset: 0,
        };
        let declared = work.step(Stage::Graph, |_| {
            let declared = graph.declared_to(&file.path, &Follow::default(), page);
            Ok::<_, ToolError>(declared)
        })?;
        let types = declared.types.into_iter();
        let read = Self {
            aliases: file.aliases.iter().map(|name| Name(name.clone())).collect(),
            declared_to: types.map(|(name, n)| (Name(name), n)).collect(),
            text: RecordText {
                urn: entity.urn.clone(),
                text: String::new(),
            },
            entity: entity.into(),
        };
        Ok(Some((read, file.text.clone())))
    }

    /// The entity's identifier.
    pub fn urn(&self) -> &str {
        &self.text.urn
    }

    /// The same, with `text` of its record.
    #[must_use]
    pub fn with_text(mut self, text: &str) -> Self {
        self.text.text = text.to_string();
        self
    }
}
