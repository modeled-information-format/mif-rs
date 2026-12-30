//! Reading and writing entities, aliases, mentions, citations, and merges.

use std::str::FromStr;

use mif_retrieval_core::{
    Alias, AliasKind, Citation, DocId, Entity, Instant, Mention, Merge, MergeStatus, Names,
    TypeText,
};
use rusqlite::{Row, named_params, params};

use crate::meta::{instant, parsed, stored};
use crate::{StoreError, Writer};

/// An entity as one document has it, for comparing entities.
#[derive(Debug, Clone, PartialEq)]
pub struct EntityRow {
    /// The document.
    pub source: DocId,
    /// What it says.
    pub entity: Entity,
    /// The vector of the entity's text.
    pub vector: Vec<f32>,
}

/// The little-endian bytes of a vector.
pub fn to_bytes(vector: &[f32]) -> Vec<u8> {
    vector.iter().flat_map(|x| x.to_le_bytes()).collect()
}

/// The vector in the column `vector`.
pub fn vector(row: &Row<'_>) -> Result<Vec<f32>, StoreError> {
    let bytes: Vec<u8> = row.get("vector")?;
    let (numbers, _) = bytes.as_chunks::<4>();
    Ok(numbers.iter().map(|b| f32::from_le_bytes(*b)).collect())
}

fn entity(row: &Row<'_>) -> Result<Entity, StoreError> {
    Ok(Entity {
        urn: row.get("urn")?,
        entity_type: row.get("entity_type")?,
        name: row.get("name")?,
        defined: row.get("defined")?,
        text: row.get("text")?,
    })
}

pub fn alias(row: &Row<'_>) -> Result<Alias, StoreError> {
    let known = |kind: &str| AliasKind::ALL.into_iter().find(|k| k.as_str() == kind);
    Ok(Alias {
        alias: row.get("alias")?,
        target: row.get("target")?,
        kind: named(row, "kind", known)?,
    })
}

/// What `known` makes of the text in `column`.
fn named<T>(
    row: &Row<'_>,
    column: &str,
    known: impl Fn(&str) -> Option<T>,
) -> Result<T, StoreError> {
    let text: String = row.get(column)?;
    known(&text).ok_or_else(|| StoreError::Damaged(format!("no {column} is '{text}'")))
}

fn merge(row: &Row<'_>) -> Result<Merge, StoreError> {
    let status = |text: &str| MergeStatus::ALL.into_iter().find(|s| s.as_str() == text);
    Ok(Merge {
        merge_id: row.get("merge_id")?,
        kept: row.get("kept")?,
        merged: row.get("merged")?,
        evidence: named(row, "evidence", |json| serde_json::from_str(json).ok())?,
        tier: row.get("tier")?,
        status: named(row, "status", status)?,
        proposed_at: named(row, "proposed_at", |text| Instant::from_str(text).ok())?,
        accepted_at: instant(row, "accepted_at")?,
        reversed_at: instant(row, "reversed_at")?,
    })
}

impl Writer<'_> {
    /// What the document `id` names, and the vector of each entity.
    pub(crate) fn names(&self, id: &DocId) -> Result<(Names, Vec<Vec<f32>>), StoreError> {
        let entities = self.all(
            "SELECT * FROM entities WHERE source_doc = ?1 ORDER BY urn",
            id,
            |row| Ok((entity(row)?, vector(row)?)),
        )?;
        let (entities, vectors) = entities.into_iter().unzip();
        let names = Names {
            entities,
            aliases: self.all(
                "SELECT * FROM aliases WHERE source_doc = ?1 ORDER BY alias, target",
                id,
                alias,
            )?,
            mentions: self.all(
                "SELECT * FROM entity_mentions WHERE doc_id = ?1 ORDER BY entity_urn",
                id,
                |row| {
                    Ok(Mention {
                        entity: row.get("entity_urn")?,
                        role: row.get("role")?,
                    })
                },
            )?,
            citations: self.all(
                "SELECT * FROM citations WHERE doc_id = ?1 ORDER BY ord",
                id,
                |row| {
                    Ok(Citation {
                        url: row.get("url")?,
                        title: row.get("title")?,
                        role: row.get("role")?,
                        citation_type: row.get("citation_type")?,
                        relevance: row.get("relevance")?,
                    })
                },
            )?,
        };
        Ok((names, vectors))
    }

    /// Writes what the document `id` names, in place of what it did.
    pub(crate) fn put_names(
        &self,
        id: &DocId,
        names: &Names,
        vectors: &[Vec<f32>],
    ) -> Result<(), StoreError> {
        if vectors.len() != names.entities.len() || vectors.iter().any(Vec::is_empty) {
            return Err(StoreError::Vectors(format!(
                "{id} has {} entities and {} vectors, which must be as many and not empty",
                names.entities.len(),
                vectors.len()
            )));
        }
        for sql in [
            "DELETE FROM entities WHERE source_doc = ?1",
            "DELETE FROM aliases WHERE source_doc = ?1",
            "DELETE FROM entity_mentions WHERE doc_id = ?1",
            "DELETE FROM citations WHERE doc_id = ?1",
        ] {
            self.tx.prepare_cached(sql)?.execute([id.as_str()])?;
        }
        let mut insert = self.tx.prepare_cached(
            "INSERT INTO entities (urn, source_doc, entity_type, name, defined, text, dim, vector) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        )?;
        for (e, vector) in names.entities.iter().zip(vectors) {
            insert.execute(params![
                e.urn,
                id.as_str(),
                e.entity_type,
                e.name,
                e.defined,
                e.text,
                vector.len(),
                to_bytes(vector)
            ])?;
        }
        self.put_aliases(Some(id), &names.aliases)?;
        let mut insert = self.tx.prepare_cached(
            "INSERT INTO entity_mentions (doc_id, entity_urn, role) VALUES (?1, ?2, ?3)",
        )?;
        for mention in &names.mentions {
            insert.execute(params![id.as_str(), mention.entity, mention.role])?;
        }
        let mut insert = self.tx.prepare_cached(
            "INSERT INTO citations (doc_id, ord, url, title, role, citation_type, relevance) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        )?;
        for (ord, c) in names.citations.iter().enumerate() {
            insert.execute(params![
                id.as_str(),
                ord,
                c.url,
                c.title,
                c.role,
                c.citation_type,
                c.relevance
            ])?;
        }
        Ok(())
    }

    fn put_aliases(&self, source: Option<&DocId>, aliases: &[Alias]) -> Result<(), StoreError> {
        let mut insert = self.tx.prepare_cached(
            "INSERT INTO aliases (alias, target, kind, source_doc) VALUES (?1, ?2, ?3, ?4)",
        )?;
        for a in aliases {
            let source = source.map(DocId::as_str);
            insert.execute(params![a.alias, a.target, a.kind.as_str(), source])?;
        }
        Ok(())
    }

    /// The entity types, each with its vector.
    pub fn entity_types(&self) -> Result<Vec<(TypeText, Vec<f32>)>, StoreError> {
        self.every(
            "SELECT * FROM entity_types ORDER BY ontology_id, name",
            |row| {
                let text = TypeText {
                    ontology_id: row.get("ontology_id")?,
                    name: row.get("name")?,
                    text: row.get("text")?,
                };
                Ok((text, vector(row)?))
            },
        )
    }

    /// Writes the entity types and the names they go by, in place of those
    /// that the index held.
    pub fn put_entity_types(
        &self,
        types: &[(TypeText, Vec<f32>)],
        aliases: &[Alias],
    ) -> Result<(), StoreError> {
        self.tx.execute("DELETE FROM entity_types", [])?;
        self.tx
            .execute("DELETE FROM aliases WHERE source_doc IS NULL", [])?;
        let mut insert = self.tx.prepare_cached(
            "INSERT INTO entity_types (ontology_id, name, text, dim, vector) \
             VALUES (?1, ?2, ?3, ?4, ?5)",
        )?;
        for (t, vector) in types {
            let bytes = to_bytes(vector);
            insert.execute(params![t.ontology_id, t.name, t.text, vector.len(), bytes])?;
        }
        self.put_aliases(None, aliases)
    }

    /// Every entity of every document, by URN and then by document.
    pub fn entities(&self) -> Result<Vec<EntityRow>, StoreError> {
        self.every("SELECT * FROM entities ORDER BY urn, source_doc", |row| {
            Ok(EntityRow {
                source: parsed(row, "source_doc")?,
                entity: entity(row)?,
                vector: vector(row)?,
            })
        })
    }

    /// Every name of an entity type: those that come from no document.
    pub fn type_aliases(&self) -> Result<Vec<Alias>, StoreError> {
        self.every(
            "SELECT * FROM aliases WHERE source_doc IS NULL ORDER BY alias, target, kind",
            alias,
        )
    }

    /// Every name that comes from a document.
    pub fn aliases(&self) -> Result<Vec<Alias>, StoreError> {
        self.every(
            "SELECT * FROM aliases WHERE source_doc IS NOT NULL ORDER BY alias, target, kind",
            alias,
        )
    }

    /// Which documents refer to which documents or entities, as identifiers.
    pub fn references(&self) -> Result<Vec<(String, String)>, StoreError> {
        self.every(
            "SELECT origin_doc AS a, dst_id AS b FROM edges WHERE dst_id IS NOT NULL AND derived = 0 \
             UNION SELECT doc_id, entity_urn FROM entity_mentions",
            |row| Ok((row.get("a")?, row.get("b")?)),
        )
    }

    /// Every merge, proposed or decided.
    pub fn merges(&self) -> Result<Vec<Merge>, StoreError> {
        self.every("SELECT * FROM entity_merges ORDER BY merge_id", merge)
    }

    /// Writes `merges` in place of those that the index held.
    pub fn put_merges(&self, merges: &[Merge]) -> Result<(), StoreError> {
        self.tx.execute("DELETE FROM entity_merges", [])?;
        let mut insert = self.tx.prepare_cached(
            "INSERT INTO entity_merges (merge_id, kept, merged, evidence, tier, status, \
             proposed_at, accepted_at, reversed_at) VALUES (:merge_id, :kept, :merged, \
             :evidence, :tier, :status, :proposed_at, :accepted_at, :reversed_at)",
        )?;
        for m in merges {
            insert.execute(named_params! {
                ":merge_id": m.merge_id,
                ":kept": m.kept,
                ":merged": m.merged,
                ":evidence": serde_json::json!(m.evidence).to_string(),
                ":tier": m.tier,
                ":status": m.status.as_str(),
                ":proposed_at": stored(m.proposed_at),
                ":accepted_at": m.accepted_at.map(stored),
                ":reversed_at": m.reversed_at.map(stored),
            })?;
        }
        Ok(())
    }

    /// What `read` makes of each row that `sql` finds.
    pub(crate) fn every<T>(
        &self,
        sql: &str,
        read: impl Fn(&Row<'_>) -> Result<T, StoreError>,
    ) -> Result<Vec<T>, StoreError> {
        let mut query = self.tx.prepare_cached(sql)?;
        let mut rows = query.query([])?;
        let mut found = Vec::new();
        while let Some(row) = rows.next()? {
            found.push(read(row)?);
        }
        Ok(found)
    }
}
