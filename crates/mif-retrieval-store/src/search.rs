//! Full-text and vector search over the passages of the documents a principal
//! may see.
//!
//! Every filter is in the SQL statement, so a document outside the principal's
//! scopes never reaches a ranking (Requirements 4.1 and 11.1). Only the word
//! statistics behind BM25 are those of the whole index.

use mif_core::namespace_spellings;
use mif_retrieval_core::{DocId, Instant, Passage, Principal};
use rusqlite::{OptionalExtension, Row, ToSql, named_params};

use crate::meta::{parsed, scopes, stored};
use crate::{Index, StoreError};

/// Which documents to search. An empty list and a missing instant let every
/// document through.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Filter {
    /// Namespaces, each with those below it: `board` holds `board/notes` and
    /// not `boarding`. A base type is the same with and without an underscore.
    pub namespaces: Vec<String>,
    /// Entity types.
    pub entity_types: Vec<String>,
    /// Concept types.
    pub concept_types: Vec<String>,
    /// An instant at which the document holds.
    pub at: Option<Instant>,
}

/// A document that a search found, with its best passage.
#[derive(Debug, Clone, PartialEq)]
pub struct Hit {
    /// The document.
    pub doc: DocId,
    /// The passage, for [`Index::passage`].
    pub passage: PassageKey,
    /// How good the passage is; higher is better. Scores of the two searches
    /// cannot be compared.
    pub score: f64,
}

/// The key of a passage in the index.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PassageKey(pub i64);

/// The condition every search puts on `doc_meta d`.
const ALLOWED: &str = "d.acl_scope IN (SELECT value FROM json_each(:scopes)) \
    AND (:at IS NULL OR ((d.valid_from IS NULL OR d.valid_from <= :at) \
      AND (d.valid_until IS NULL OR d.valid_until > :at) \
      AND (d.lapses_at IS NULL OR d.lapses_at > :at))) \
    AND (:namespaces = '[]' OR EXISTS (SELECT 1 FROM json_each(:namespaces) n \
      WHERE d.namespace = n.value \
      OR substr(d.namespace, 1, length(n.value) + 1) = n.value || '/')) \
    AND (:entities = '[]' OR d.entity_type IN (SELECT value FROM json_each(:entities))) \
    AND (:concepts = '[]' OR d.concept_type IN (SELECT value FROM json_each(:concepts)))";

impl Index {
    /// The documents with a word of `text` in a passage or its header, best
    /// first by BM25.
    pub fn lexical(
        &self,
        text: &str,
        filter: &Filter,
        who: &Principal,
    ) -> Result<Vec<Hit>, StoreError> {
        let words = match_expression(text);
        if words.is_empty() {
            return Ok(Vec::new());
        }
        // bm25() is lower for a better match.
        let sql = format!(
            "SELECT p.doc_id, p.id, -bm25(passage_fts) FROM passage_fts \
             JOIN passages p ON p.id = passage_fts.rowid JOIN doc_meta d ON d.id = p.doc_id \
             WHERE passage_fts MATCH :words AND {ALLOWED} ORDER BY p.doc_id, p.ord"
        );
        self.best(&sql, (":words", &words), filter, who, |row| Ok(row.get(2)?))
    }

    /// The documents by how close their best passage is to `vector`, closest
    /// first. Call [`Index::check_embedder`] before: the vector must be from
    /// the model the index was built with.
    pub fn dense(
        &self,
        vector: &[f32],
        filter: &Filter,
        who: &Principal,
    ) -> Result<Vec<Hit>, StoreError> {
        let sql = format!(
            "SELECT p.doc_id, p.id, p.vector FROM passages p JOIN doc_meta d ON d.id = p.doc_id \
             WHERE p.dim = :dim AND {ALLOWED} ORDER BY p.doc_id, p.ord"
        );
        self.best(&sql, (":dim", &vector.len()), filter, who, |row| {
            let bytes = row.get_ref(2)?.as_blob().map_err(rusqlite::Error::from)?;
            Ok(cosine(vector, bytes))
        })
    }

    /// The passage `key`, when `who` may see its document.
    pub fn passage(&self, key: PassageKey, who: &Principal) -> Result<Option<Passage>, StoreError> {
        let mut query = self.conn.prepare_cached(
            "SELECT p.section, p.heading, p.header, p.body FROM passages p \
             JOIN doc_meta d ON d.id = p.doc_id WHERE p.id = :id \
             AND d.acl_scope IN (SELECT value FROM json_each(:scopes))",
        )?;
        let values = named_params! { ":id": key.0, ":scopes": scopes(who) };
        let passage = query.query_row(values, |row| {
            Ok(Passage {
                section: row.get(0)?,
                heading: row.get(1)?,
                header: row.get(2)?,
                body: row.get(3)?,
            })
        });
        Ok(passage.optional()?)
    }

    /// The best passage of each document in the rows of `sql`, best document
    /// first. Of equal passages it is the earliest, and equal documents are in
    /// the order of their identifiers.
    fn best(
        &self,
        sql: &str,
        (name, value): (&str, &dyn ToSql),
        filter: &Filter,
        who: &Principal,
        score: impl Fn(&Row<'_>) -> Result<f64, StoreError>,
    ) -> Result<Vec<Hit>, StoreError> {
        let list = |values: &[String]| serde_json::json!(values).to_string();
        let spaces = filter.namespaces.iter();
        let spaces: Vec<String> = spaces
            .flat_map(|space| namespace_spellings(space))
            .collect();
        let mut query = self.conn.prepare_cached(sql)?;
        let mut rows = query.query(&[
            (name, value),
            (":scopes", &scopes(who)),
            (":at", &filter.at.map(stored)),
            (":namespaces", &list(&spaces)),
            (":entities", &list(&filter.entity_types)),
            (":concepts", &list(&filter.concept_types)),
        ])?;
        let mut hits: Vec<Hit> = Vec::new();
        while let Some(row) = rows.next()? {
            let hit = Hit {
                doc: parsed(row, "doc_id")?,
                passage: PassageKey(row.get(1)?),
                score: score(row)?,
            };
            match hits.last_mut().filter(|last| last.doc == hit.doc) {
                Some(held) if hit.score > held.score => *held = hit,
                Some(_) => {},
                None => hits.push(hit),
            }
        }
        hits.sort_by(|a, b| b.score.total_cmp(&a.score));
        Ok(hits)
    }
}

/// The FTS5 expression for any word of `text`. A word is quoted, so that its
/// punctuation is not read as syntax and `ADR-007` matches the two words it is
/// indexed as, next to each other.
fn match_expression(text: &str) -> String {
    let words = text
        .split_whitespace()
        .filter(|word| word.chars().any(char::is_alphanumeric));
    let quoted: Vec<String> = words
        .map(|word| {
            let word: String = word
                .chars()
                .filter(|c| !c.is_control())
                .map(|c| if c == '"' { ' ' } else { c })
                .collect();
            format!("\"{word}\"")
        })
        .collect();
    quoted.join(" OR ")
}

/// The cosine of `vector` and a stored one of the same length, from -1 to 1;
/// 0 when either has no direction.
fn cosine(vector: &[f32], stored: &[u8]) -> f64 {
    let (mut dot, mut a, mut b) = (0.0, 0.0, 0.0);
    let (chunks, _) = stored.as_chunks::<4>();
    for (x, bytes) in vector.iter().zip(chunks) {
        let (x, y) = (f64::from(*x), f64::from(f32::from_le_bytes(*bytes)));
        dot = x.mul_add(y, dot);
        a = x.mul_add(x, a);
        b = y.mul_add(y, b);
    }
    let cosine = dot / (a * b).sqrt();
    if cosine.is_finite() { cosine } else { 0.0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn punctuation_is_not_syntax() {
        assert_eq!(
            match_expression("what does \"ADR-007\" say - NOT much?"),
            "\"what\" OR \"does\" OR \" ADR-007 \" OR \"say\" OR \"NOT\" OR \"much?\""
        );
        assert_eq!(match_expression(" - \u{0} ?"), "");
    }

    #[test]
    fn the_cosine_does_not_depend_on_length() {
        let bytes = |v: &[f32]| -> Vec<u8> { v.iter().flat_map(|x| x.to_le_bytes()).collect() };
        assert!((cosine(&[3.0, 0.0], &bytes(&[0.5, 0.0])) - 1.0).abs() < 1e-6);
        assert!(cosine(&[1.0, 0.0], &bytes(&[0.0, 2.0])).abs() < 1e-6);
        assert!(cosine(&[1.0, 0.0], &bytes(&[0.0, 0.0])).abs() < 1e-6);
    }
}
