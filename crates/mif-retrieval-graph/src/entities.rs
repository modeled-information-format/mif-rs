//! Entities that no document defines, and only a record in `.mif/entities/`
//! describes.

use std::collections::{BTreeMap, HashSet};

use mif_retrieval_core::{DocId, Target, resolve_target};
use mif_retrieval_store::{EntityFile, GraphDoc};
use serde::Serialize;
use serde_json::Value;

use crate::graph::{Direction, Follow, Graph, Link, Page};
use crate::relationships::{MAX_RELATIONSHIPS, Related, decimal};

/// An entity that has a record and that no document defines.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct EntityRecorded {
    /// Its identifier.
    pub urn: String,
    /// Its name, or else the last part of the identifier.
    pub name: String,
    /// Its type.
    #[serde(rename = "type")]
    pub entity_type: String,
    /// Bundle-relative path of its record.
    pub path: String,
    /// The entity that an accepted merge says it is now.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub replaced_by: Option<String>,
}

/// The relationships that documents declare to an entity.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct DeclaredTo {
    /// How many there are, on this page and the others.
    pub total: usize,
    /// How many were left out because they, or the documents that declare
    /// them, do not hold at the instant.
    pub excluded_expired: usize,
    /// How many there are of each type.
    pub types: BTreeMap<String, usize>,
    /// Those of this page: by type, and then by the path of the document.
    pub relationships: Vec<Declares>,
    /// The offset of the next page, when there is one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub next_offset: Option<usize>,
}

/// A relationship that a document declares to an entity.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Declares {
    /// The document.
    pub from: DocId,
    /// The type.
    #[serde(rename = "type")]
    pub edge_type: String,
    /// The strength, from 0 to 1.
    pub strength: f64,
    /// Its metadata, or `null`.
    #[serde(skip_serializing_if = "Value::is_null")]
    pub metadata: Value,
}

impl Graph {
    /// The document that the identifier `asked` leads to: the concept itself,
    /// or the one that defines the entity.
    pub fn described(&self, asked: &str) -> Option<DocId> {
        self.identifiers.document(asked)
    }

    /// The entity that `asked` leads to, when only a record describes it, and
    /// the record.
    pub fn entity(&self, asked: &str) -> Option<(EntityRecorded, &EntityFile)> {
        let (file, replaced) = self.identifiers.entity(asked)?;
        let entity = EntityRecorded {
            urn: file.urn.clone(),
            name: file.called().to_string(),
            entity_type: file.entity_type.clone(),
            path: file.path.clone(),
            replaced_by: replaced,
        };
        Some((entity, file))
    }

    /// The paths of all that describes the entity `asked`, when there are
    /// several and none of them can be chosen.
    pub fn several(&self, asked: &str) -> Vec<String> {
        self.identifiers.several(asked)
    }

    /// The entity that `link` leads to, when only a record describes it.
    pub(crate) fn far_entity(&self, link: &Link<'_>) -> Option<EntityRecorded> {
        if link.far.is_some() {
            return None;
        }
        match resolve_target(&link.relation.target, "") {
            Target::Entity(urn) => Some(self.entity(&urn)?.0),
            _ => None,
        }
    }

    /// Whether `link` leads to an entity that something describes, be it one
    /// record or several.
    pub(crate) fn is_described(&self, link: &Link<'_>) -> bool {
        match resolve_target(&link.relation.target, "") {
            Target::Entity(urn) => self.identifiers.has(&urn),
            _ => false,
        }
    }

    /// What the other end of `related` is called: the document there, or else the
    /// entity that a record describes, or else the target as written.
    pub fn far_name(&self, related: &Related) -> String {
        let doc = related.to.as_ref().and_then(|to| self.doc(to));
        let entity = || related.entity.as_ref().map(|entity| entity.name.as_str());
        let target = || related.target.as_deref();
        let name = doc.map(GraphDoc::name).or_else(entity).or_else(target);
        name.unwrap_or_default().to_string()
    }

    /// The relationships that documents declare to the entity whose record is
    /// at `path`. The direction of `follow` does not count: what the record
    /// itself declares is not in the graph.
    pub fn declared_to(&self, path: &str, follow: &Follow, page: Page) -> DeclaredTo {
        // One target is looked up once, however many documents name it.
        let mut leads: BTreeMap<&str, bool> = BTreeMap::new();
        let links = self.docs().filter_map(|doc| {
            let node = self.node(&doc.id).ok()?;
            Some(
                self.links(node)
                    .into_iter()
                    .map(move |link| (doc, node, link)),
            )
        });
        let mut answer = DeclaredTo::default();
        let (mut all, mut said) = (Vec::new(), HashSet::new());
        for (doc, node, link) in links.flatten() {
            let relation = link.relation;
            if link.direction != Direction::Outgoing || !follow.typed(&link) {
                continue;
            }
            let lead = leads.entry(relation.target.as_str());
            let is_there = || self.far_entity(&link).is_some_and(|far| far.path == path);
            if link.far.is_some() || !*lead.or_insert_with(is_there) {
                continue;
            }
            if !follow.include_expired && (self.lapsed(node) || self.out_of_window(&link)) {
                answer.excluded_expired += 1;
                continue;
            }
            // A document can say the same twice, in two spellings of the target.
            if said.insert((&doc.id, relation.edge_type.as_str(), &relation.metadata)) {
                *answer.types.entry(relation.edge_type.clone()).or_default() += 1;
                all.push(Declares {
                    from: doc.id.clone(),
                    edge_type: relation.edge_type.clone(),
                    strength: decimal(relation.strength),
                    metadata: relation.metadata.clone(),
                });
            }
        }
        // Documents come by path, and this keeps their order.
        all.sort_by(|a, b| a.edge_type.cmp(&b.edge_type));
        answer.total = all.len();
        (answer.relationships, answer.next_offset) = page.of(all, MAX_RELATIONSHIPS);
        answer
    }
}
