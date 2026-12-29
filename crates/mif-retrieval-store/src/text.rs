//! Reading and writing `sections` and `passages`.

use mif_retrieval_core::{DocId, Passage, Principal, Section};
use rusqlite::{named_params, params};

use crate::entities::to_bytes;
use crate::meta::scopes;
use crate::{Index, StoreError, Writer};

impl Index {
    /// The sections of the document `id`, in order, when `who` may see it.
    pub fn sections(&self, id: &DocId, who: &Principal) -> Result<Vec<Section>, StoreError> {
        let mut query = self.conn.prepare_cached(
            "SELECT s.heading, s.text, s.start_line, s.end_line FROM sections s \
             JOIN doc_meta d ON d.id = s.doc_id WHERE s.doc_id = :id \
             AND d.acl_scope IN (SELECT value FROM json_each(:scopes)) ORDER BY s.ord",
        )?;
        let sections = query
            .query_map(
                named_params! { ":id": id.as_str(), ":scopes": scopes(who) },
                |row| {
                    Ok(Section {
                        heading: row.get(0)?,
                        text: row.get(1)?,
                        start_line: row.get(2)?,
                        end_line: row.get(3)?,
                    })
                },
            )?
            .collect::<Result<_, _>>()?;
        Ok(sections)
    }
}

impl Writer<'_> {
    /// Writes the sections and passages of the document `id`, in place of any
    /// it had. `vectors` has the vector of each passage, in the same order.
    pub fn put_text(
        &self,
        id: &DocId,
        sections: &[Section],
        passages: &[Passage],
        vectors: &[Vec<f32>],
    ) -> Result<(), StoreError> {
        let dims = vectors.first().map_or(0, Vec::len);
        if vectors.len() != passages.len() || vectors.iter().any(|v| v.len() != dims || dims == 0) {
            return Err(StoreError::Vectors(format!(
                "{id} has {} passages and {} vectors, which must be as many and of one length",
                passages.len(),
                vectors.len()
            )));
        }
        for sql in [
            "DELETE FROM sections WHERE doc_id = ?1",
            "DELETE FROM passages WHERE doc_id = ?1",
        ] {
            self.tx.prepare_cached(sql)?.execute([id.as_str()])?;
        }
        let mut insert = self.tx.prepare_cached(
            "INSERT INTO sections (doc_id, ord, heading, text, start_line, end_line) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        )?;
        for (ord, s) in sections.iter().enumerate() {
            insert.execute(params![
                id.as_str(),
                ord,
                s.heading,
                s.text,
                s.start_line,
                s.end_line
            ])?;
        }
        let mut insert = self.tx.prepare_cached(
            "INSERT INTO passages (doc_id, ord, section, heading, header, body, dim, vector) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        )?;
        for (ord, (p, vector)) in passages.iter().zip(vectors).enumerate() {
            insert.execute(params![
                id.as_str(),
                ord,
                p.section,
                p.heading,
                p.header,
                p.body,
                dims,
                to_bytes(vector)
            ])?;
        }
        Ok(())
    }
}
