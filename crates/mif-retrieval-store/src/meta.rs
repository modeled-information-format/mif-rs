//! Reading and writing `doc_meta`, `sources`, and `index_meta`.

use chrono::{Datelike, SecondsFormat};
use mif_retrieval_core::{DocId, DocMeta, IndexMeta, Instant, Principal, Scope};
use std::collections::BTreeMap;

use rusqlite::{
    Connection, OptionalExtension, Row, Transaction, TransactionBehavior, named_params,
};
use serde_json::Value;

use crate::changes::{Before, before};
use crate::schema::SCHEMA_VERSION;
use crate::{Index, StoreError};

/// Changes to an index, applied together when committed and not at all
/// otherwise (Requirement 2.5).
#[derive(Debug)]
pub struct Writer<'a> {
    pub(crate) tx: Transaction<'a>,
    /// What the documents were when the changes began.
    pub(crate) before: Before,
}

impl Index {
    /// Starts a set of changes.
    pub fn writer(&mut self) -> Result<Writer<'_>, StoreError> {
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let before = before(&tx)?;
        Ok(Writer { tx, before })
    }

    /// The metadata of the document `id`, when `who` may see it.
    pub fn doc(&self, id: &DocId, who: &Principal) -> Result<Option<DocMeta>, StoreError> {
        let found = self
            .conn
            .prepare_cached(
                "SELECT * FROM doc_meta WHERE id = :id \
                 AND acl_scope IN (SELECT value FROM json_each(:scopes))",
            )?
            .query_row(
                named_params! { ":id": id.as_str(), ":scopes": scopes(who) },
                |row| Ok(doc_meta(row)),
            )
            .optional()?;
        found.transpose()
    }

    /// What the index says about how it was built.
    pub fn index_meta(&self) -> Result<IndexMeta, StoreError> {
        read_index_meta(&self.conn)
    }

    /// Fails unless the vectors of the index are those of the embedding model
    /// `repository` at `revision` with `dims` dimensions. Call it before any
    /// search by vector: vectors of two models cannot be compared, and the
    /// result would look like an answer.
    pub fn check_embedder(
        &self,
        repository: &str,
        revision: &str,
        dims: usize,
    ) -> Result<(), StoreError> {
        let meta = self.index_meta()?;
        let describe = |model: Option<&str>, revision: Option<&str>, dims: Option<usize>| {
            format!(
                "{} at {} with {} dimensions",
                model.unwrap_or("(none recorded)"),
                revision.unwrap_or("(none recorded)"),
                dims.unwrap_or(0)
            )
        };
        let index = describe(
            meta.embedder.as_deref(),
            meta.embedder_revision.as_deref(),
            meta.dims,
        );
        let running = describe(Some(repository), Some(revision), Some(dims));
        if index == running {
            return Ok(());
        }
        Err(StoreError::ModelMismatch { index, running })
    }
}

impl Writer<'_> {
    /// Writes a document's metadata, in place of any it had.
    ///
    /// Another document recorded at the same path is removed: its file now
    /// holds this one. An identifier recorded at another path is refused, since
    /// one document would hide the other and decide its scope; for a document
    /// that has moved, call [`Writer::remove_doc`] first.
    pub fn put_doc(&self, doc: &DocMeta) -> Result<(), StoreError> {
        if let Some(other) = self.recorded(
            "SELECT path FROM sources WHERE doc_id = ?1 AND path <> ?2",
            doc,
        )? {
            return Err(StoreError::DuplicateId {
                id: doc.id.to_string(),
                path: doc.source.clone(),
                other,
            });
        }
        if let Some(old) = self.recorded(
            "SELECT doc_id FROM sources WHERE doc_id <> ?1 AND path = ?2",
            doc,
        )? {
            self.remove(&old)?;
        }
        let history = doc.reinforcement_history.as_ref().map(Value::to_string);
        self.tx
            .prepare_cached(
                "INSERT OR REPLACE INTO doc_meta (id, acl_scope, source, title, namespace, \
                 concept_type, entity_type, ontology_id, ontology_version, summary, created, \
                 modified, valid_from, valid_until, recorded_at, ttl, lapses_at, decay_model, \
                 half_life, decay_strength, last_reinforced, last_accessed, access_count, \
                 reinforcement_history, trust_level, confidence, source_type, release, \
                 content_hash, pii_findings, indexed_at) \
                 VALUES (:id, :acl_scope, :source, :title, :namespace, :concept_type, \
                 :entity_type, :ontology_id, :ontology_version, :summary, :created, :modified, \
                 :valid_from, :valid_until, :recorded_at, :ttl, :lapses_at, :decay_model, \
                 :half_life, :decay_strength, :last_reinforced, :last_accessed, :access_count, \
                 :reinforcement_history, :trust_level, :confidence, :source_type, :release, \
                 :content_hash, :pii_findings, :indexed_at)",
            )?
            .execute(named_params! {
                ":id": doc.id.as_str(),
                ":acl_scope": doc.acl_scope.to_string(),
                ":source": doc.source,
                ":title": doc.title,
                ":namespace": doc.namespace,
                ":concept_type": doc.concept_type,
                ":entity_type": doc.entity_type,
                ":ontology_id": doc.ontology_id,
                ":ontology_version": doc.ontology_version,
                ":summary": doc.summary,
                ":created": doc.created.map(stored),
                ":modified": doc.modified.map(stored),
                ":valid_from": doc.valid_from.map(stored),
                ":valid_until": doc.valid_until.map(stored),
                ":recorded_at": doc.recorded_at.map(stored),
                ":ttl": doc.ttl,
                ":lapses_at": doc.lapses_at.map(stored),
                ":decay_model": doc.decay_model,
                ":half_life": doc.half_life,
                ":decay_strength": doc.decay_strength,
                ":last_reinforced": doc.last_reinforced.map(stored),
                ":last_accessed": doc.last_accessed.map(stored),
                ":access_count": doc.access_count,
                ":reinforcement_history": history,
                ":trust_level": doc.trust_level,
                ":confidence": doc.confidence,
                ":source_type": doc.source_type,
                ":release": doc.release,
                ":content_hash": doc.content_hash,
                ":pii_findings": doc.pii_findings,
                ":indexed_at": stored(doc.indexed_at),
            })?;
        self.tx
            .prepare_cached(
                "INSERT OR REPLACE INTO sources (path, doc_id, content_hash) VALUES (?1, ?2, ?3)",
            )?
            .execute([&doc.source, doc.id.as_str(), &doc.content_hash])?;
        Ok(())
    }

    /// Removes a document and every row derived from it. Edges of other
    /// documents that lead to it stay, and lead nowhere (Requirement 2.2).
    pub fn remove_doc(&self, id: &DocId) -> Result<(), StoreError> {
        self.remove(id.as_str())
    }

    fn remove(&self, id: &str) -> Result<(), StoreError> {
        for sql in [
            "DELETE FROM passages WHERE doc_id = ?1",
            "DELETE FROM sections WHERE doc_id = ?1",
            "DELETE FROM edges WHERE origin_doc = ?1",
            "DELETE FROM edges WHERE src_id = ?1 AND derived = 1",
            "UPDATE edges SET dst_id = NULL WHERE dst_id = ?1",
            "DELETE FROM entities WHERE source_doc = ?1",
            "DELETE FROM aliases WHERE source_doc = ?1",
            "DELETE FROM entity_mentions WHERE doc_id = ?1",
            "DELETE FROM citations WHERE doc_id = ?1",
            "DELETE FROM doc_meta WHERE id = ?1",
            "DELETE FROM sources WHERE doc_id = ?1",
        ] {
            self.tx.prepare_cached(sql)?.execute([id])?;
        }
        Ok(())
    }

    /// The first text that `sql` finds for the document's identifier and path.
    fn recorded(&self, sql: &str, doc: &DocMeta) -> Result<Option<String>, StoreError> {
        let found = self
            .tx
            .prepare_cached(sql)?
            .query_row([doc.id.as_str(), &doc.source], |row| row.get(0))
            .optional()?;
        Ok(found)
    }

    /// Writes what the index says about how it was built, in place of what it
    /// said.
    pub fn put_index_meta(&self, meta: &IndexMeta) -> Result<(), StoreError> {
        let ontologies = serde_json::json!(meta.ontologies).to_string();
        let weights = serde_json::json!(meta.type_weights).to_string();
        let inverses = serde_json::json!(meta.inverse_types).to_string();
        self.tx.execute(
            "DELETE FROM index_meta WHERE key NOT IN ('change_log', 'build', 'dropped')",
            [],
        )?;
        let mut insert = self
            .tx
            .prepare_cached("INSERT INTO index_meta (key, value) VALUES (?1, ?2)")?;
        for (key, value) in [
            ("schema_version", Some(SCHEMA_VERSION.to_string())),
            ("embedder", meta.embedder.clone()),
            ("embedder_revision", meta.embedder_revision.clone()),
            ("dims", meta.dims.map(|n| n.to_string())),
            ("reranker", meta.reranker.clone()),
            ("reranker_revision", meta.reranker_revision.clone()),
            ("ontologies", Some(ontologies)),
            ("type_weights", Some(weights)),
            ("inverse_types", Some(inverses)),
            ("source_commit", meta.source_commit.clone()),
            ("release_version", meta.release_version.clone()),
            ("scope", meta.scope.as_ref().map(Scope::to_string)),
            ("pii_check", meta.pii_check.clone()),
            ("built_at", meta.built_at.map(stored)),
        ] {
            if let Some(value) = value {
                insert.execute([key, &value])?;
            }
        }
        Ok(())
    }

    /// The types of the relationships, inverses included.
    pub fn edge_types(&self) -> Result<Vec<String>, StoreError> {
        let mut query = self.tx.prepare_cached(
            "SELECT DISTINCT type FROM edges WHERE origin = 'relationship' ORDER BY 1",
        )?;
        let rows = query.query_map([], |row| row.get(0))?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// The vectors of what each relationship type means, as they are now.
    pub fn meanings(&self) -> Result<Meanings, StoreError> {
        read_meanings(&self.tx)
    }

    /// Writes the vectors of what each relationship type means. Call it after
    /// [`Writer::put_index_meta`], which takes away what was there.
    pub fn put_meanings(&self, meanings: &Meanings) -> Result<(), StoreError> {
        self.tx.execute(
            "INSERT OR REPLACE INTO index_meta (key, value) VALUES ('meanings', ?1)",
            [serde_json::json!(meanings).to_string()],
        )?;
        Ok(())
    }

    /// The ordinary words for the relationship types, as they are now.
    pub fn link_phrases(&self) -> Result<LinkPhrases, StoreError> {
        read_link_phrases(&self.tx)
    }

    /// Writes the ordinary words for the relationship types. Call it after
    /// [`Writer::put_index_meta`], which takes away what was there.
    pub fn put_link_phrases(&self, phrases: &LinkPhrases) -> Result<(), StoreError> {
        self.tx.execute(
            "INSERT OR REPLACE INTO index_meta (key, value) VALUES ('phrases', ?1)",
            [serde_json::json!(phrases).to_string()],
        )?;
        Ok(())
    }

    /// Writes how the index was made, for whoever is to make it again the same
    /// way. Call it after [`Writer::put_index_meta`], which takes away what was
    /// there: a build that does not say how it was made leaves nothing.
    ///
    /// # Errors
    ///
    /// Fails when the index cannot be written.
    ///
    /// # Examples
    ///
    /// ```no_run
    /// # use std::path::Path;
    /// # use mif_retrieval_store::{Index, StoreError};
    /// # fn main() -> Result<(), StoreError> {
    /// let mut index = Index::open(Path::new("index.db"))?;
    /// let writer = index.writer()?;
    /// writer.put_made_by("{}")?;
    /// writer.commit()?;
    /// # Ok(())
    /// # }
    /// ```
    pub fn put_made_by(&self, made_by: &str) -> Result<(), StoreError> {
        self.tx.execute(
            "INSERT OR REPLACE INTO index_meta (key, value) VALUES ('made_by', ?1)",
            [made_by],
        )?;
        Ok(())
    }

    /// Applies the changes, and logs which documents they changed.
    pub fn commit(self) -> Result<(), StoreError> {
        self.log_changes()?;
        Ok(self.tx.commit()?)
    }
}

/// The texts that say what each relationship type means, with their vectors.
pub type Meanings = BTreeMap<String, BTreeMap<String, Vec<f32>>>;

/// The ordinary words for each relationship type, by its name in kebab case:
/// those that read from the document with the relationship to its target, and
/// those that read the other way.
pub type LinkPhrases = BTreeMap<String, (Vec<String>, Vec<String>)>;

/// What the index says about how it was built.
pub fn read_index_meta(conn: &Connection) -> Result<IndexMeta, StoreError> {
    let get = |key: &str| {
        conn.prepare_cached("SELECT value FROM index_meta WHERE key = ?1")?
            .query_row([key], |row| row.get::<_, String>(0))
            .optional()
            .map_err(StoreError::from)
    };
    let damaged = |key: &str| StoreError::Damaged(format!("index_meta.{key} is not readable"));
    let dims = get("dims")?.map(|n| n.parse().map_err(|_| damaged("dims")));
    let ontologies = get("ontologies")?
        .map(|json| serde_json::from_str(&json).map_err(|_| damaged("ontologies")));
    let type_weights = get("type_weights")?
        .map(|json| serde_json::from_str(&json).map_err(|_| damaged("type_weights")));
    let inverse_types = get("inverse_types")?
        .map(|json| serde_json::from_str(&json).map_err(|_| damaged("inverse_types")));
    let scope = get("scope")?.map(|s| s.parse().map_err(|_| damaged("scope")));
    let built_at = get("built_at")?.map(|s| s.parse().map_err(|_| damaged("built_at")));
    Ok(IndexMeta {
        embedder: get("embedder")?,
        embedder_revision: get("embedder_revision")?,
        dims: dims.transpose()?,
        reranker: get("reranker")?,
        reranker_revision: get("reranker_revision")?,
        ontologies: ontologies.transpose()?.unwrap_or_default(),
        type_weights: type_weights.transpose()?.unwrap_or_default(),
        inverse_types: inverse_types.transpose()?.unwrap_or_default(),
        source_commit: get("source_commit")?,
        release_version: get("release_version")?,
        scope: scope.transpose()?,
        pii_check: get("pii_check")?,
        built_at: built_at.transpose()?,
    })
}

impl Index {
    /// The vectors of what each relationship type means; none in an index of
    /// before they were kept.
    pub fn meanings(&self) -> Result<Meanings, StoreError> {
        read_meanings(&self.conn)
    }

    /// The ordinary words for the relationship types; none in an index of
    /// before they were kept.
    pub fn link_phrases(&self) -> Result<LinkPhrases, StoreError> {
        read_link_phrases(&self.conn)
    }

    /// How the last build was made, as [`Writer::put_made_by`] wrote it.
    ///
    /// # Errors
    ///
    /// Fails when the index cannot be read.
    ///
    /// # Examples
    ///
    /// ```no_run
    /// # use std::path::Path;
    /// # use mif_retrieval_store::{Index, StoreError};
    /// # fn main() -> Result<(), StoreError> {
    /// let index = Index::open_read_only(Path::new("index.db"))?;
    /// let is_known = index.made_by()?.is_some();
    /// # Ok(())
    /// # }
    /// ```
    pub fn made_by(&self) -> Result<Option<String>, StoreError> {
        let mut query = self
            .conn
            .prepare_cached("SELECT value FROM index_meta WHERE key = 'made_by'")?;
        Ok(query.query_row([], |row| row.get(0)).optional()?)
    }
}

fn read_link_phrases(conn: &Connection) -> Result<LinkPhrases, StoreError> {
    let mut query = conn.prepare_cached("SELECT value FROM index_meta WHERE key = 'phrases'")?;
    let held: Option<String> = query.query_row([], |row| row.get(0)).optional()?;
    let read = held.map(|json| serde_json::from_str(&json));
    let damaged = |_| StoreError::Damaged("index_meta.phrases is not readable".to_string());
    Ok(read.transpose().map_err(damaged)?.unwrap_or_default())
}

fn read_meanings(conn: &Connection) -> Result<Meanings, StoreError> {
    let mut query = conn.prepare_cached("SELECT value FROM index_meta WHERE key = 'meanings'")?;
    let held: Option<String> = query.query_row([], |row| row.get(0)).optional()?;
    let read = held.map(|json| serde_json::from_str(&json));
    let damaged = |_| StoreError::Damaged("index_meta.meanings is not readable".to_string());
    Ok(read.transpose().map_err(damaged)?.unwrap_or_default())
}

/// The principal's scopes as a JSON array, for `json_each`.
pub fn scopes(who: &Principal) -> String {
    let scopes: Vec<String> = who.scopes.iter().map(Scope::to_string).collect();
    serde_json::json!(scopes).to_string()
}

/// An instant as it is stored: always as long, so that text order is time
/// order. One beyond the years that four digits hold becomes the last of them.
pub fn stored(instant: Instant) -> String {
    match instant.0.year() {
        ..0 => "0000-01-01T00:00:00.000000Z".to_string(),
        10_000.. => "9999-12-31T23:59:59.999999Z".to_string(),
        _ => instant.0.to_rfc3339_opts(SecondsFormat::Micros, true),
    }
}

/// The metadata in a row of `doc_meta`.
pub fn doc_meta(row: &Row<'_>) -> Result<DocMeta, StoreError> {
    Ok(DocMeta {
        id: parsed(row, "id")?,
        acl_scope: parsed(row, "acl_scope")?,
        source: row.get("source")?,
        title: row.get("title")?,
        namespace: row.get("namespace")?,
        concept_type: row.get("concept_type")?,
        entity_type: row.get("entity_type")?,
        ontology_id: row.get("ontology_id")?,
        ontology_version: row.get("ontology_version")?,
        summary: row.get("summary")?,
        created: instant(row, "created")?,
        modified: instant(row, "modified")?,
        valid_from: instant(row, "valid_from")?,
        valid_until: instant(row, "valid_until")?,
        recorded_at: instant(row, "recorded_at")?,
        ttl: row.get("ttl")?,
        lapses_at: instant(row, "lapses_at")?,
        decay_model: row.get("decay_model")?,
        half_life: row.get("half_life")?,
        decay_strength: row.get("decay_strength")?,
        last_reinforced: instant(row, "last_reinforced")?,
        last_accessed: instant(row, "last_accessed")?,
        access_count: row.get("access_count")?,
        reinforcement_history: maybe(row, "reinforcement_history", |json| {
            serde_json::from_str(json).ok()
        })?,
        trust_level: row.get("trust_level")?,
        confidence: row.get("confidence")?,
        source_type: row.get("source_type")?,
        release: row.get("release")?,
        content_hash: row.get("content_hash")?,
        pii_findings: row.get("pii_findings")?,
        indexed_at: parsed(row, "indexed_at")?,
    })
}

/// The instant in a column that may be empty.
pub fn instant(row: &Row<'_>, column: &str) -> Result<Option<Instant>, StoreError> {
    maybe(row, column, |text| text.parse().ok())
}

/// The value of a column that is never empty.
pub fn parsed<T: std::str::FromStr>(row: &Row<'_>, column: &str) -> Result<T, StoreError> {
    let text: String = row.get(column)?;
    text.parse().map_err(|_| unreadable(column))
}

/// The value of a column that may be empty. One that is not as it was written
/// is damage, never an empty one: a lost end date would revive a document.
pub fn maybe<T>(
    row: &Row<'_>,
    column: &str,
    read: impl Fn(&str) -> Option<T>,
) -> Result<Option<T>, StoreError> {
    let text: Option<String> = row.get(column)?;
    text.map(|text| read(&text).ok_or_else(|| unreadable(column)))
        .transpose()
}

fn unreadable(column: &str) -> StoreError {
    StoreError::Damaged(format!("the column {column} is not readable"))
}
