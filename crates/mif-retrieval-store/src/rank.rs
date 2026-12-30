//! What ranking over the graph, and linking a question to what it names, read
//! of the index.

use std::collections::{BTreeMap, BTreeSet};

use mif_retrieval_core::{Alias, DocId, Edge, Instant, MergeStatus, Principal};
use rusqlite::{Row, named_params};

use crate::entities::{alias, vector};
use crate::meta::{parsed, scopes, stored};
use crate::{GraphDoc, GraphRows, Index, PassageKey, StoreError};

/// All that a ranking over the graph walks: what a principal may see of it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RankSource {
    /// The documents.
    pub docs: Vec<GraphDoc>,
    /// The edges that they author, with the derived ones.
    pub edges: Vec<Edge>,
    /// The passages, each with its document, in order.
    pub passages: Vec<(PassageKey, DocId)>,
    /// Which document defines or mentions which entity.
    pub mentions: Vec<(DocId, String)>,
    /// The trust level of each document that says one.
    pub trust: BTreeMap<DocId, String>,
    /// The entity or document that each accepted merge merged, and what it
    /// merged it into.
    pub merged: BTreeMap<String, String>,
}

/// What `urn` is after the merges in `merged`, each of which leads to the
/// next.
#[must_use]
pub fn kept<'a>(merged: &'a BTreeMap<String, String>, urn: &'a str) -> &'a str {
    let mut urn = urn;
    // At most once each, should they lead in a circle.
    for _ in merged {
        match merged.get(urn) {
            Some(next) => urn = next,
            None => break,
        }
    }
    urn
}

/// The entities that exactly one document defines, each with that document.
struct Defined(BTreeMap<String, String>);

impl Defined {
    /// `urn`, or the document that it is.
    fn document(&self, urn: String) -> String {
        self.0.get(&urn).cloned().unwrap_or(urn)
    }
}

impl Index {
    /// The entities that are documents for `who`: a question that names one means
    /// the document, whatever identifier the entity has in it.
    fn defined_once(&self, who: &Principal) -> Result<Defined, StoreError> {
        let mut all: BTreeMap<String, Vec<DocId>> = BTreeMap::new();
        for (urn, doc) in self.defined(who)? {
            // The identifier of a document is that document, whoever else has it.
            if DocId::parse(&urn).is_err() {
                all.entry(urn).or_default().push(doc);
            }
        }
        let once = all.into_iter().filter_map(|(urn, docs)| match &docs[..] {
            [doc] => Some((urn, doc.to_string())),
            _ => None,
        });
        Ok(Defined(once.collect()))
    }

    /// What a ranking over the graph walks for `who`.
    pub fn rank_source(&self, who: &Principal) -> Result<RankSource, StoreError> {
        let GraphRows { docs, edges, .. } = self.graph(who)?;
        let defined = self.defined_once(who)?;
        Ok(RankSource {
            docs,
            edges,
            passages: self.seen(
                "SELECT p.id, p.doc_id FROM passages p JOIN seen d ON d.id = p.doc_id \
                 ORDER BY p.id",
                who,
                |row| Ok((PassageKey(row.get(0)?), parsed(row, "doc_id")?)),
            )?,
            mentions: self.seen(
                "SELECT m.doc_id AS doc, m.entity_urn AS urn FROM entity_mentions m \
                 JOIN seen d ON d.id = m.doc_id \
                 UNION SELECT e.source_doc, e.urn FROM entities e \
                 JOIN seen d ON d.id = e.source_doc WHERE e.urn <> e.source_doc \
                 ORDER BY 1, 2",
                who,
                |row| Ok((parsed(row, "doc")?, defined.document(row.get("urn")?))),
            )?,
            trust: self
                .seen(
                    "SELECT d.id, d.trust_level FROM doc_meta d JOIN seen ON seen.id = d.id \
                     WHERE d.trust_level IS NOT NULL",
                    who,
                    |row| Ok((parsed(row, "id")?, row.get("trust_level")?)),
                )?
                .into_iter()
                .collect(),
            merged: self.merged(who)?,
        })
    }

    /// What each accepted merge merged, and into what: of what `who` may see
    /// named, and only that. An entity that one document defines is the document.
    pub fn merged(&self, who: &Principal) -> Result<BTreeMap<String, String>, StoreError> {
        let defined = self.defined_once(who)?;
        let merged = self.merges_seen(who)?.into_iter();
        let merged = merged.map(|(from, into)| (defined.document(from), defined.document(into)));
        Ok(merged.filter(|(from, into)| from != into).collect())
    }

    /// The same, by the identifiers that the merges have.
    pub(crate) fn merges_seen(
        &self,
        who: &Principal,
    ) -> Result<BTreeMap<String, String>, StoreError> {
        let named = self.seen(
            "SELECT id AS urn FROM seen \
             UNION SELECT e.urn FROM entities e JOIN seen d ON d.id = e.source_doc \
             UNION SELECT m.entity_urn FROM entity_mentions m JOIN seen d ON d.id = m.doc_id",
            who,
            |row| Ok(row.get::<_, String>("urn")?),
        )?;
        let named: BTreeSet<String> = named.into_iter().collect();
        let mut merged = BTreeMap::new();
        let all = self.accepted()?;
        for (from, into) in &all {
            let mut into = into;
            // Those on the way that are out of sight are passed over.
            for _ in &all {
                match all.get(into) {
                    Some(next) if !named.contains(into) => into = next,
                    _ => break,
                }
            }
            if from != into && named.contains(from) && named.contains(into) {
                merged.insert(from.clone(), into.clone());
            }
        }
        Ok(merged)
    }

    /// Every accepted merge, whoever may see it.
    fn accepted(&self) -> Result<BTreeMap<String, String>, StoreError> {
        let mut query = self
            .conn
            .prepare_cached("SELECT merged, kept FROM entity_merges WHERE status = ?1")?;
        let accepted = MergeStatus::Accepted.as_str();
        let rows = query.query_map([accepted], |row| Ok((row.get(0)?, row.get(1)?)))?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// The names in the documents that `who` may see, without those of entity
    /// types. An entity that one document defines is the document.
    pub fn called(&self, who: &Principal) -> Result<Vec<Alias>, StoreError> {
        let defined = self.defined_once(who)?;
        self.seen(
            "SELECT DISTINCT a.alias, a.target, a.kind FROM aliases a \
             JOIN seen d ON d.id = a.source_doc ORDER BY a.alias, a.target, a.kind",
            who,
            |row| {
                let alias = alias(row)?;
                let target = defined.document(alias.target);
                Ok(Alias { target, ..alias })
            },
        )
    }

    /// The vector of each entity that a document `who` may see names: the one
    /// from a document that defines it, if there is one. An entity that one
    /// document defines is the document.
    pub fn entity_vectors(&self, who: &Principal) -> Result<Vec<(String, Vec<f32>)>, StoreError> {
        let defined = self.defined_once(who)?;
        let mut all = self.seen(
            "SELECT e.urn, e.vector FROM entities e JOIN seen d ON d.id = e.source_doc \
             ORDER BY e.urn, e.defined DESC, e.source_doc",
            who,
            |row| Ok((row.get::<_, String>("urn")?, vector(row)?)),
        )?;
        all.dedup_by(|next, first| next.0 == first.0);
        for (urn, _) in &mut all {
            *urn = defined.document(std::mem::take(urn));
        }
        Ok(all)
    }

    /// The types of the edges that the documents `who` may see author, and
    /// their inverses.
    pub fn edge_types(&self, who: &Principal) -> Result<Vec<String>, StoreError> {
        let mut types: Vec<String> = self.seen(
            "SELECT DISTINCT e.type FROM edges e JOIN seen d ON d.id = e.origin_doc ORDER BY 1",
            who,
            |row| Ok(row.get(0)?),
        )?;
        let tied = self.to_entities(None, who)?;
        types.extend(tied.into_iter().map(|edge| edge.edge_type));
        types.sort_unstable();
        types.dedup();
        Ok(types)
    }

    /// The entity type of each document that `who` may see and that has one.
    pub fn kinds(&self, who: &Principal) -> Result<BTreeMap<DocId, String>, StoreError> {
        let kinds = self.seen(
            "SELECT d.id, d.entity_type FROM doc_meta d JOIN seen ON seen.id = d.id \
             WHERE d.entity_type IS NOT NULL",
            who,
            |row| Ok((parsed(row, "id")?, row.get("entity_type")?)),
        )?;
        Ok(kinds.into_iter().collect())
    }

    /// The documents that have a relationship with one of `docs`, by its type
    /// and whether it leads from that one: those that `who` may see, by
    /// relationships that hold at `at`. An inverse counts like what it is the
    /// inverse of.
    pub fn linked(
        &self,
        docs: &BTreeSet<DocId>,
        at: Option<Instant>,
        who: &Principal,
    ) -> Result<BTreeMap<(String, bool), BTreeSet<DocId>>, StoreError> {
        let named: Vec<&str> = docs.iter().map(DocId::as_str).collect();
        let mut query = self.conn.prepare_cached(
            "WITH seen AS (SELECT id FROM doc_meta \
               WHERE acl_scope IN (SELECT value FROM json_each(:scopes))), \
             named AS (SELECT s.id FROM json_each(:docs) n JOIN seen s ON s.id = n.value), \
             ties AS ( \
               SELECT e.dst_id AS other, 1 AS out, e.* FROM named n \
                 JOIN edges e ON e.src_id = n.id \
               UNION ALL \
               SELECT e.src_id AS other, 0 AS out, e.* FROM named n \
                 JOIN edges e ON e.dst_id = n.id) \
             SELECT DISTINCT t.type, t.out, s.id FROM ties t \
             JOIN seen o ON o.id = t.origin_doc JOIN seen s ON s.id = t.other \
             WHERE t.origin = 'relationship' \
             AND (:at IS NULL OR ((t.valid_from IS NULL OR t.valid_from <= :at) \
               AND (t.valid_until IS NULL OR t.valid_until > :at)))",
        )?;
        let mut rows = query.query(named_params! {
            ":scopes": scopes(who),
            ":docs": serde_json::json!(named).to_string(),
            ":at": at.map(stored),
        })?;
        let mut found: BTreeMap<(String, bool), BTreeSet<DocId>> = BTreeMap::new();
        while let Some(row) = rows.next()? {
            let way = (row.get("type")?, row.get("out")?);
            found.entry(way).or_default().insert(parsed(row, "id")?);
        }
        for edge in self.to_entities(at, who)? {
            let ends = edge.dst.map(|dst| {
                [
                    (edge.src.clone(), true, dst.clone()),
                    (dst, false, edge.src),
                ]
            });
            let ends = ends.into_iter().flatten();
            for (_, out, to) in ends.filter(|(from, ..)| docs.contains(from)) {
                let way = (edge.edge_type.clone(), out);
                found.entry(way).or_default().insert(to);
            }
        }
        Ok(found)
    }

    /// What `read` makes of each row that `sql` finds, in which `seen` has the
    /// documents that `who` may see.
    pub(crate) fn seen<T>(
        &self,
        sql: &str,
        who: &Principal,
        read: impl Fn(&Row<'_>) -> Result<T, StoreError>,
    ) -> Result<Vec<T>, StoreError> {
        let mut query = self.conn.prepare_cached(&format!(
            "WITH seen AS (SELECT id FROM doc_meta \
             WHERE acl_scope IN (SELECT value FROM json_each(:scopes))) {sql}"
        ))?;
        let mut rows = query.query(named_params! { ":scopes": scopes(who) })?;
        let mut found = Vec::new();
        while let Some(row) = rows.next()? {
            found.push(read(row)?);
        }
        Ok(found)
    }
}
