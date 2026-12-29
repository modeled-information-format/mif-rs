//! All that the index holds of one document, for the indexer: it compares this
//! with what the index should hold, and writes it when they differ.

use std::collections::BTreeMap;

use mif_retrieval_core::{
    DocId, DocMeta, Edge, EdgeOrigin, IndexMeta, Instant, Names, Passage, Principal, Section,
};
use rusqlite::{OptionalExtension, Row, named_params};
use serde_json::Value;

use crate::entities::vector;
use crate::meta::{doc_meta, instant, maybe, parsed, read_index_meta, stored};
use crate::{Index, StoreError, Writer};

/// The rows of one document.
#[derive(Debug, Clone, PartialEq)]
pub struct DocRows {
    /// Its metadata.
    pub meta: DocMeta,
    /// The edges it authors.
    pub edges: Vec<Edge>,
    /// Its sections.
    pub sections: Vec<Section>,
    /// Its passages.
    pub passages: Vec<Passage>,
    /// The vector of each passage.
    pub vectors: Vec<Vec<f32>>,
    /// What it names.
    pub names: Names,
    /// The vector of each entity it names.
    pub entity_vectors: Vec<Vec<f32>>,
}

impl Index {
    /// All that the index holds of the document `id`, when `who` may see it,
    /// but for its edges: those may lead to documents that `who` may not, and
    /// [`Index::graph`] has them as `who` sees them.
    pub fn rows(&self, id: &DocId, who: &Principal) -> Result<Option<DocRows>, StoreError> {
        // Nothing is written, and all that is read is of the same build.
        let reader = Writer {
            tx: self.conn.unchecked_transaction()?,
            before: BTreeMap::new(),
        };
        if self.doc(id, who)?.is_none() {
            return Ok(None);
        }
        let rows = reader.rows(id)?;
        Ok(rows.map(|rows| DocRows {
            edges: Vec::new(),
            ..rows
        }))
    }
}

impl DocRows {
    /// Whether the index would hold the same for `self` and `other`, apart
    /// from the vectors and the time of indexing.
    pub fn same(&self, other: &Self) -> bool {
        let meta = |rows: &Self| DocMeta {
            indexed_at: other.meta.indexed_at,
            ..as_stored(rows.meta.clone())
        };
        meta(self) == meta(other)
            && sorted(&self.edges) == sorted(&other.edges)
            && self.sections == other.sections
            && self.passages == other.passages
            && self.names == other.names
    }
}

/// `meta` as it is read back: an instant is stored to the microsecond.
fn as_stored(mut meta: DocMeta) -> DocMeta {
    for value in [
        &mut meta.created,
        &mut meta.modified,
        &mut meta.valid_from,
        &mut meta.valid_until,
        &mut meta.recorded_at,
        &mut meta.lapses_at,
        &mut meta.last_reinforced,
        &mut meta.last_accessed,
    ] {
        *value = value.map(rounded);
    }
    meta
}

fn rounded(instant: Instant) -> Instant {
    stored(instant).parse().unwrap_or(instant)
}

/// `edges` as they are read back, in the order of their key.
fn sorted(edges: &[Edge]) -> Vec<Edge> {
    let mut edges: Vec<Edge> = edges
        .iter()
        .map(|edge| Edge {
            valid_from: edge.valid_from.map(rounded),
            valid_until: edge.valid_until.map(rounded),
            ..edge.clone()
        })
        .collect();
    edges.sort_by_key(|edge| (edge.origin.as_str(), edge.ord, edge.derived));
    edges
}

/// Reading here is not limited to a principal's scopes: it is for the
/// indexer, which writes the index and answers nobody.
impl Writer<'_> {
    /// What the index says about how it was built.
    pub fn index_meta(&self) -> Result<IndexMeta, StoreError> {
        read_index_meta(&self.tx)
    }

    /// The path and identifier of every document.
    pub fn documents(&self) -> Result<Vec<(String, DocId)>, StoreError> {
        let mut query = self
            .tx
            .prepare_cached("SELECT path, doc_id FROM sources ORDER BY path")?;
        let mut rows = query.query([])?;
        let mut documents = Vec::new();
        while let Some(row) = rows.next()? {
            documents.push((row.get(0)?, parsed(row, "doc_id")?));
        }
        Ok(documents)
    }

    /// All that the index holds of the document `id`.
    pub fn rows(&self, id: &DocId) -> Result<Option<DocRows>, StoreError> {
        let meta = self
            .tx
            .prepare_cached("SELECT * FROM doc_meta WHERE id = ?1")?
            .query_row([id.as_str()], |row| Ok(doc_meta(row)))
            .optional()?
            .transpose()?;
        let Some(meta) = meta else {
            return Ok(None);
        };
        let edges = self.all(
            "SELECT * FROM edges WHERE origin_doc = ?1 ORDER BY origin, ord, derived",
            id,
            edge,
        )?;
        let sections = self.all(
            "SELECT * FROM sections WHERE doc_id = ?1 ORDER BY ord",
            id,
            |row| {
                Ok(Section {
                    heading: row.get("heading")?,
                    text: row.get("text")?,
                    start_line: row.get("start_line")?,
                    end_line: row.get("end_line")?,
                })
            },
        )?;
        let passages = self.all(
            "SELECT * FROM passages WHERE doc_id = ?1 ORDER BY ord",
            id,
            |row| {
                let passage = Passage {
                    section: row.get("section")?,
                    heading: row.get("heading")?,
                    header: row.get("header")?,
                    body: row.get("body")?,
                };
                Ok((passage, vector(row)?))
            },
        )?;
        let (passages, vectors) = passages.into_iter().unzip();
        let (names, entity_vectors) = self.names(id)?;
        Ok(Some(DocRows {
            meta,
            edges,
            sections,
            passages,
            vectors,
            names,
            entity_vectors,
        }))
    }

    /// Writes `rows` in place of all that the index held of the document.
    pub fn put_rows(&self, rows: &DocRows) -> Result<(), StoreError> {
        let id = &rows.meta.id;
        self.put_doc(&rows.meta)?;
        self.put_edges(id, &rows.edges, rows.meta.indexed_at)?;
        self.put_names(id, &rows.names, &rows.entity_vectors)?;
        self.put_text(id, &rows.sections, &rows.passages, &rows.vectors)
    }

    fn put_edges(&self, id: &DocId, edges: &[Edge], at: Instant) -> Result<(), StoreError> {
        self.tx
            .prepare_cached("DELETE FROM edges WHERE origin_doc = ?1")?
            .execute([id.as_str()])?;
        let mut insert = self.tx.prepare_cached(
            "INSERT INTO edges (origin_doc, origin, ord, derived, src_id, dst_id, dst_raw, type, \
             strength, role, valid_from, valid_until, metadata, indexed_at) \
             VALUES (:origin_doc, :origin, :ord, :derived, :src_id, :dst_id, :dst_raw, :type, \
             :strength, :role, :valid_from, :valid_until, :metadata, :indexed_at)",
        )?;
        for edge in edges {
            let metadata = (!edge.metadata.is_null()).then(|| edge.metadata.to_string());
            insert.execute(named_params! {
                ":origin_doc": id.as_str(),
                ":origin": edge.origin.as_str(),
                ":ord": edge.ord,
                ":derived": edge.derived,
                ":src_id": edge.src.as_str(),
                ":dst_id": edge.dst.as_ref().map(DocId::as_str),
                ":dst_raw": edge.dst_raw,
                ":type": edge.edge_type,
                ":strength": edge.strength,
                ":role": edge.role,
                ":valid_from": edge.valid_from.map(stored),
                ":valid_until": edge.valid_until.map(stored),
                ":metadata": metadata,
                ":indexed_at": stored(at),
            })?;
        }
        Ok(())
    }

    /// What `read` makes of each row that `sql` finds for `id`.
    pub(crate) fn all<T>(
        &self,
        sql: &str,
        id: &DocId,
        read: impl Fn(&Row<'_>) -> Result<T, StoreError>,
    ) -> Result<Vec<T>, StoreError> {
        let mut query = self.tx.prepare_cached(sql)?;
        let mut rows = query.query([id.as_str()])?;
        let mut found = Vec::new();
        while let Some(row) = rows.next()? {
            found.push(read(row)?);
        }
        Ok(found)
    }
}

pub fn edge(row: &Row<'_>) -> Result<Edge, StoreError> {
    let origin: String = row.get("origin")?;
    let origin = EdgeOrigin::ALL
        .into_iter()
        .find(|known| known.as_str() == origin)
        .ok_or_else(|| StoreError::Damaged(format!("no edge has the origin '{origin}'")))?;
    Ok(Edge {
        origin_doc: parsed(row, "origin_doc")?,
        src: parsed(row, "src_id")?,
        dst: maybe(row, "dst_id", |text| text.parse().ok())?,
        dst_raw: row.get("dst_raw")?,
        edge_type: row.get("type")?,
        strength: row.get("strength")?,
        origin,
        role: row.get("role")?,
        derived: row.get("derived")?,
        ord: row.get("ord")?,
        valid_from: instant(row, "valid_from")?,
        valid_until: instant(row, "valid_until")?,
        metadata: maybe(row, "metadata", |json| serde_json::from_str(json).ok())?
            .unwrap_or(Value::Null),
    })
}
