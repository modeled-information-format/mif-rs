//! What the graph is built from: the documents a principal may see and the
//! edges between them.

use mif_core::comparable_namespace;
use mif_retrieval_core::{DocId, Edge, Instant, Principal, Section, Window};
use rusqlite::{Row, ToSql, named_params};

use crate::meta::{instant, parsed, scopes, stored};
use crate::rows::edge;
use crate::{Filter, Identifiers, Index, StoreError};

/// What the graph needs to know of a document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GraphDoc {
    /// The document's identifier.
    pub id: DocId,
    /// Bundle-relative path.
    pub source: String,
    /// The title.
    pub title: Option<String>,
    /// The namespace.
    pub namespace: Option<String>,
    /// The concept type.
    pub concept_type: Option<String>,
    /// The entity type.
    pub entity_type: Option<String>,
    /// When the document was created.
    pub created: Option<Instant>,
    /// When the document was last changed.
    pub modified: Option<Instant>,
    /// When the document was recorded.
    pub recorded_at: Option<Instant>,
    /// When what the document says starts to hold.
    pub valid_from: Option<Instant>,
    /// When what the document says stops holding.
    pub valid_until: Option<Instant>,
    /// When its `ttl` runs out.
    pub lapses_at: Option<Instant>,
}

impl GraphDoc {
    /// When the document holds.
    pub fn window(&self) -> Window {
        let bound = |from, until| Window { from, until };
        bound(self.valid_from, self.valid_until).intersect(&bound(None, self.lapses_at))
    }

    /// The title, or the file's name without `.md`.
    pub fn name(&self) -> &str {
        let file = self.source.rsplit('/').next().unwrap_or_default();
        let stem = file.strip_suffix(".md").unwrap_or(file);
        self.title.as_deref().unwrap_or(stem)
    }

    fn read(row: &Row<'_>) -> Result<Self, StoreError> {
        Ok(Self {
            id: parsed(row, "id")?,
            source: row.get("source")?,
            title: row.get("title")?,
            namespace: row.get("namespace")?,
            concept_type: row.get("concept_type")?,
            entity_type: row.get("entity_type")?,
            created: instant(row, "created")?,
            modified: instant(row, "modified")?,
            recorded_at: instant(row, "recorded_at")?,
            valid_from: instant(row, "valid_from")?,
            valid_until: instant(row, "valid_until")?,
            lapses_at: instant(row, "lapses_at")?,
        })
    }
}

/// Whether `namespace` is `space` or lies below it, in either spelling.
pub fn is_below(namespace: Option<&str>, space: &str) -> bool {
    let rest = namespace
        .and_then(|held| comparable_namespace(held).strip_prefix(comparable_namespace(space)));
    rest.is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
}

impl Filter {
    /// Whether the filter lets `doc` through, as it does in a search.
    pub fn lets(&self, doc: &GraphDoc) -> bool {
        let any = |wanted: &[String], value: &Option<String>| {
            wanted.is_empty() || value.as_ref().is_some_and(|value| wanted.contains(value))
        };
        let below = |space: &String| is_below(doc.namespace.as_deref(), space);
        self.at.is_none_or(|at| doc.window().contains(at))
            && (self.namespaces.is_empty() || self.namespaces.iter().any(below))
            && any(&self.entity_types, &doc.entity_type)
            && any(&self.concept_types, &doc.concept_type)
    }
}

/// What the graph is built from, for one principal.
#[derive(Debug, Default)]
pub struct GraphRows {
    /// The documents that the principal may see, in no particular order.
    pub docs: Vec<GraphDoc>,
    /// The edges that those documents author, by document, origin, and
    /// position.
    pub edges: Vec<Edge>,
    /// What the identifiers of documents and entities lead to.
    pub identifiers: Identifiers,
}

impl Index {
    /// What the graph that `who` may see is built from.
    ///
    /// An edge that leads to a document `who` may not see has no `dst`, like
    /// one that leads to no document. One that leads to an entity has that of
    /// the document that defines it, when `who` may see one alone.
    pub fn graph(&self, who: &Principal) -> Result<GraphRows, StoreError> {
        // One transaction, so that both are of the same build.
        let _reading = self.reading()?;
        let docs = self.graph_docs(who)?;
        let scopes = scopes(who);
        let values: &[(&str, &dyn ToSql)] = named_params! { ":scopes": scopes };
        let mut edges = Vec::new();
        let mut query = self.conn.prepare_cached(
            "WITH seen AS (SELECT id FROM doc_meta \
               WHERE acl_scope IN (SELECT value FROM json_each(:scopes))) \
             SELECT e.origin_doc, e.origin, e.ord, e.derived, e.src_id, d.id AS dst_id, \
               e.dst_raw, e.type, e.strength, e.role, e.valid_from, e.valid_until, e.metadata \
             FROM edges e JOIN seen o ON o.id = e.origin_doc JOIN seen s ON s.id = e.src_id \
             LEFT JOIN seen d ON d.id = e.dst_id \
             ORDER BY e.origin_doc, e.origin, e.ord, e.derived",
        )?;
        let mut rows = query.query(values)?;
        while let Some(row) = rows.next()? {
            edges.push(edge(row)?);
        }
        let identifiers = self.identifiers(&docs, who)?;
        identifiers.tie(&mut edges);
        Ok(GraphRows {
            docs,
            edges,
            identifiers,
        })
    }

    /// The documents that `who` may see, in no particular order.
    fn graph_docs(&self, who: &Principal) -> Result<Vec<GraphDoc>, StoreError> {
        let mut query = self.conn.prepare_cached(
            "SELECT id, source, title, namespace, concept_type, entity_type, created, modified, \
             recorded_at, valid_from, valid_until, lapses_at FROM doc_meta \
             WHERE acl_scope IN (SELECT value FROM json_each(:scopes))",
        )?;
        let mut rows = query.query(named_params! { ":scopes": scopes(who) })?;
        let mut docs = Vec::new();
        while let Some(row) = rows.next()? {
            docs.push(GraphDoc::read(row)?);
        }
        Ok(docs)
    }

    /// The relationships that hold at `at` and lead to the document that defines
    /// an entity, of what `who` may see, and after them the inverse of each that
    /// has one. The index names no document for them, and has no inverse
    /// ([`Self::graph`]).
    pub(crate) fn to_entities(
        &self,
        at: Option<Instant>,
        who: &Principal,
    ) -> Result<Vec<Edge>, StoreError> {
        let mut query = self.conn.prepare_cached(
            "SELECT e.origin_doc, e.origin, e.ord, e.derived, e.src_id, e.dst_id, e.dst_raw, \
               e.type, e.strength, e.role, e.valid_from, e.valid_until, e.metadata \
             FROM edges e JOIN doc_meta o ON o.id = e.origin_doc \
             WHERE o.acl_scope IN (SELECT value FROM json_each(:scopes)) \
             AND e.origin = 'relationship' AND e.dst_id IS NULL \
             AND e.dst_raw LIKE '%urn:mif:entity:%' \
             AND (:at IS NULL OR ((e.valid_from IS NULL OR e.valid_from <= :at) \
               AND (e.valid_until IS NULL OR e.valid_until > :at)))",
        )?;
        let mut rows = query.query(named_params! {
            ":scopes": scopes(who),
            ":at": at.map(stored),
        })?;
        let mut edges = Vec::new();
        while let Some(row) = rows.next()? {
            edges.push(edge(row)?);
        }
        if edges.is_empty() {
            return Ok(edges);
        }
        self.identifiers(&self.graph_docs(who)?, who)?
            .tie(&mut edges);
        edges.retain(|edge| edge.dst.is_some());
        let types = self.index_meta()?.inverse_types;
        let inverse = |edge: &Edge| {
            let dst = edge.dst.as_ref().filter(|dst| **dst != edge.src)?;
            Some(Edge {
                src: dst.clone(),
                dst: Some(edge.src.clone()),
                dst_raw: edge.src.to_string(),
                edge_type: types.get(&edge.edge_type)?.clone(),
                derived: true,
                ..edge.clone()
            })
        };
        let authored = edges.iter().filter(|edge| !edge.derived);
        let inverses: Vec<Edge> = authored.filter_map(inverse).collect();
        edges.extend(inverses);
        Ok(edges)
    }

    /// The sections of every document that `who` may see, in order, by
    /// document.
    pub fn texts(&self, who: &Principal) -> Result<Vec<(DocId, Vec<Section>)>, StoreError> {
        let mut query = self.conn.prepare_cached(
            "SELECT s.doc_id, s.heading, s.text, s.start_line, s.end_line FROM sections s \
             JOIN doc_meta d ON d.id = s.doc_id \
             WHERE d.acl_scope IN (SELECT value FROM json_each(:scopes)) \
             ORDER BY s.doc_id, s.ord",
        )?;
        let mut rows = query.query(named_params! { ":scopes": scopes(who) })?;
        let mut texts: Vec<(DocId, Vec<Section>)> = Vec::new();
        while let Some(row) = rows.next()? {
            let id: DocId = parsed(row, "doc_id")?;
            let section = Section {
                heading: row.get("heading")?,
                text: row.get("text")?,
                start_line: row.get("start_line")?,
                end_line: row.get("end_line")?,
            };
            match texts.last_mut().filter(|(last, _)| *last == id) {
                Some((_, sections)) => sections.push(section),
                None => texts.push((id, vec![section])),
            }
        }
        Ok(texts)
    }
}
