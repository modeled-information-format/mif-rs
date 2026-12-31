//! A minimal edge reader over MIF frontmatter.
//!
//! It reads the edges a document authors: `relationships[]`, `entities[]`,
//! `citations[]`, PROV lineage, and body links under `## Relationships`. It
//! resolves nothing against an index: a [`AuthoredEdge::target`] says what the
//! text names, and [`resolve_edges`] turns authored edges into [`Edge`]s with a
//! caller's document lookup.

use std::collections::BTreeSet;
use std::sync::LazyLock;

use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::space::is_js_space;
use crate::{CoreError, DocId, Instant, Target, relationship_token, resolve_target};

/// Where an edge was authored.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum EdgeOrigin {
    /// Frontmatter `relationships[]`.
    Relationship,
    /// Frontmatter `entities[]`.
    EntityReference,
    /// Frontmatter `citations[]` naming a document.
    Citation,
    /// `provenance.wasDerivedFrom` and `provenance.wasGeneratedBy`.
    Lineage,
    /// A link line under a `## Relationships` heading.
    BodyLink,
}

impl EdgeOrigin {
    /// Every origin.
    pub const ALL: [Self; 5] = [
        Self::Relationship,
        Self::EntityReference,
        Self::Citation,
        Self::Lineage,
        Self::BodyLink,
    ];

    /// The origin as its stored kebab-case token.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Relationship => "relationship",
            Self::EntityReference => "entity-reference",
            Self::Citation => "citation",
            Self::Lineage => "lineage",
            Self::BodyLink => "body-link",
        }
    }
}

/// A typed edge of the retrieval graph.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Edge {
    /// The document that authored the edge.
    pub origin_doc: DocId,
    /// The source document.
    pub src: DocId,
    /// The target document, when it resolves to one.
    pub dst: Option<DocId>,
    /// The target as written.
    pub dst_raw: String,
    /// The normalized edge type.
    pub edge_type: String,
    /// Strength from 0 to 1; 1 when not authored.
    pub strength: f32,
    /// Where the edge was authored.
    pub origin: EdgeOrigin,
    /// Citation role, entity role, or the PROV property of a lineage edge.
    pub role: Option<String>,
    /// Whether the edge is a derived inverse rather than authored.
    pub derived: bool,
    /// Position among the edges of its origin in the authoring document.
    pub ord: u32,
    /// Start of the edge's own validity window.
    pub valid_from: Option<Instant>,
    /// End of the edge's own validity window.
    pub valid_until: Option<Instant>,
    /// The relationship's `metadata`, or `null`.
    pub metadata: Value,
}

/// An edge as authored, before its target is resolved to a document.
#[derive(Debug, Clone, PartialEq)]
pub struct AuthoredEdge {
    /// Where the edge was authored.
    pub origin: EdgeOrigin,
    /// The normalized edge type.
    pub edge_type: String,
    /// What the target text names.
    pub target: Target,
    /// The target as written.
    pub dst_raw: String,
    /// Strength from 0 to 1; 1 when not authored.
    pub strength: f32,
    /// Citation role, entity role, or the PROV property of a lineage edge.
    pub role: Option<String>,
    /// Position among the edges of its origin.
    pub ord: u32,
    /// `metadata.validFrom`, when it is a date or date-time.
    pub valid_from: Option<Instant>,
    /// `metadata.validUntil`, when it is a date or date-time.
    pub valid_until: Option<Instant>,
    /// The relationship's `metadata`, or `null`.
    pub metadata: Value,
}

impl AuthoredEdge {
    /// Turns the edge into an [`Edge`] from `doc`; see [`resolve_edges`].
    ///
    /// `lookup` says which known document a path or concept URN names, and is
    /// not asked about other targets. An edge whose target names no known
    /// document is dangling (`dst` is `None`).
    ///
    /// Returns `None` for an unresolved citation, and for unresolved lineage
    /// that is not a `urn:mif:`: those fields also hold free text and outside
    /// identifiers, which are not edges.
    fn into_edge(self, doc: &DocId, lookup: impl Fn(&Target) -> Option<DocId>) -> Option<Edge> {
        let dst = match &self.target {
            Target::ConceptUrn(_) | Target::Path(_) => lookup(&self.target),
            // Which document defines an entity can depend on who asks, so the
            // graph looks it up.
            Target::Entity(_) | Target::OtherUrn(_) | Target::External(_) | Target::Empty => None,
        };
        let kept = match self.origin {
            EdgeOrigin::Citation => dst.is_some(),
            EdgeOrigin::Lineage => dst.is_some() || !matches!(self.target, Target::Path(_)),
            EdgeOrigin::Relationship | EdgeOrigin::EntityReference | EdgeOrigin::BodyLink => true,
        };
        kept.then(|| Edge {
            origin_doc: doc.clone(),
            src: doc.clone(),
            dst,
            dst_raw: self.dst_raw,
            edge_type: self.edge_type,
            strength: self.strength,
            origin: self.origin,
            role: self.role,
            derived: false,
            ord: self.ord,
            valid_from: self.valid_from,
            valid_until: self.valid_until,
            metadata: self.metadata,
        })
    }
}

/// Resolves the edges `doc` authors.
///
/// `lookup` says which known document a path or concept URN names. An edge
/// whose target names no known document is kept dangling (`dst` is `None`),
/// except an unresolved citation, and unresolved lineage that is not a
/// `urn:mif:`: those fields also hold free text and outside identifiers.
///
/// A body link to a document that a frontmatter relationship already targets
/// is dropped here, because the relationship may name it by URN and the body
/// line by path.
pub fn resolve_edges(
    doc: &DocId,
    authored: Vec<AuthoredEdge>,
    lookup: impl Fn(&Target) -> Option<DocId>,
) -> Vec<Edge> {
    let edges = authored.into_iter();
    without_repeats(edges.filter_map(|e| e.into_edge(doc, &lookup)).collect())
}

/// `edges` of one document without the body links to a document that one of
/// its frontmatter relationships targets.
pub fn without_repeats(mut edges: Vec<Edge>) -> Vec<Edge> {
    let related: BTreeSet<DocId> = edges
        .iter()
        .filter(|e| e.origin == EdgeOrigin::Relationship)
        .filter_map(|e| e.dst.clone())
        .collect();
    edges.retain(|e| {
        e.origin != EdgeOrigin::BodyLink || e.dst.as_ref().is_none_or(|d| !related.contains(d))
    });
    edges
}

/// A MIF document read from Markdown.
#[derive(Debug, Clone, PartialEq)]
pub struct ReadDocument {
    /// Bundle-relative path, such as `sub/c.md`.
    pub path: String,
    /// The document's identifier, when its frontmatter holds a valid one.
    pub id: Option<DocId>,
    /// The title, when authored.
    pub title: Option<String>,
    /// The canonical JSON-LD projection from `mif-frontmatter`.
    pub projection: Value,
    /// The Markdown body.
    pub body: String,
    /// The edges the document authors.
    pub edges: Vec<AuthoredEdge>,
}

/// Reads the Markdown document at bundle path `path` and its authored edges.
///
/// Parsing and projection are `mif-frontmatter`'s; this adds only the edges.
pub fn read_document(path: &str, markdown: &str) -> Result<ReadDocument, CoreError> {
    let invalid = |e: mif_frontmatter::FrontmatterError| CoreError::InvalidDocument {
        path: path.to_string(),
        reason: e.to_string(),
    };
    let (frontmatter, body) = mif_frontmatter::parse_markdown(markdown).map_err(invalid)?;
    let projection = mif_frontmatter::md_to_jsonld(&frontmatter, &body).map_err(invalid)?;
    let id = frontmatter
        .get("id")
        .and_then(|v| v.as_str())
        .or_else(|| projection.get("@id").and_then(Value::as_str))
        .and_then(|s| DocId::parse(s).ok());
    let title = projection
        .get("title")
        .and_then(Value::as_str)
        .map(str::to_string);
    let edges = read_edges(path, &projection, &body);
    Ok(ReadDocument {
        path: path.to_string(),
        id,
        title,
        projection,
        body,
        edges,
    })
}

/// The edges authored by the document at `path`, from its JSON-LD projection
/// and Markdown body, in the order relationships, entity references,
/// citations, lineage, body links.
///
/// - A citation is read only when its `url` names a concept or a path.
/// - A lineage value is read only when it names a concept, another
///   `urn:mif:`, or a path. [`resolve_edges`] drops a citation or
///   lineage path that names no document.
/// - A body link is an edge only when no frontmatter relationship has the
///   same resolved target.
pub fn read_edges(path: &str, projection: &Value, body: &str) -> Vec<AuthoredEdge> {
    let mut out = relationships(path, projection);
    let body_links = body_links(path, body, &out);
    out.extend(entity_references(projection));
    out.extend(citations(path, projection));
    out.extend(lineage(path, projection));
    out.extend(body_links);
    out
}

fn items<'a>(projection: &'a Value, key: &str) -> impl Iterator<Item = &'a Value> {
    projection
        .get(key)
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
}

fn ord(n: usize) -> u32 {
    u32::try_from(n).unwrap_or(u32::MAX)
}

/// A string, or the identifier of a node object (`@id`, then `id`).
fn node_text(v: &Value) -> Option<&str> {
    v.as_str()
        .or_else(|| v.get("@id").and_then(Value::as_str))
        .or_else(|| v.get("id").and_then(Value::as_str))
}

fn metadata_instant(metadata: &Value, key: &str) -> Option<Instant> {
    Instant::parse(metadata.get(key)?.as_str()?).ok()
}

/// Reads an authored strength, clamped to the schema's 0 to 1.
fn strength(rel: &Value) -> f32 {
    rel.get("strength")
        .and_then(|s| f32::deserialize(s).ok())
        .map_or(1.0, |s| s.clamp(0.0, 1.0))
}

fn relationships(path: &str, projection: &Value) -> Vec<AuthoredEdge> {
    items(projection, "relationships")
        .enumerate()
        .filter_map(|(n, rel)| {
            let kind = rel
                .get("type")
                .or_else(|| rel.get("relationshipType"))
                .and_then(Value::as_str)?;
            let target = rel.get("target")?;
            let raw = target
                .as_str()
                .or_else(|| target.get("path").and_then(Value::as_str))
                .or_else(|| target.get("@id").and_then(Value::as_str))?;
            let metadata = rel
                .get("metadata")
                .filter(|m| m.is_object())
                .cloned()
                .unwrap_or(Value::Null);
            Some(AuthoredEdge {
                origin: EdgeOrigin::Relationship,
                edge_type: relationship_token(kind),
                target: resolve_target(raw, path),
                dst_raw: raw.to_string(),
                strength: strength(rel),
                role: None,
                ord: ord(n),
                valid_from: metadata_instant(&metadata, "validFrom"),
                valid_until: metadata_instant(&metadata, "validUntil"),
                metadata,
            })
        })
        .collect()
}

/// An edge with no authored strength, window, or metadata.
fn plain(
    origin: EdgeOrigin,
    edge_type: &str,
    target: Target,
    raw: &str,
    role: Option<&str>,
    n: usize,
) -> AuthoredEdge {
    AuthoredEdge {
        origin,
        edge_type: edge_type.to_string(),
        target,
        dst_raw: raw.to_string(),
        strength: 1.0,
        role: role.map(str::to_string),
        ord: ord(n),
        valid_from: None,
        valid_until: None,
        metadata: Value::Null,
    }
}

fn entity_references(projection: &Value) -> Vec<AuthoredEdge> {
    let origin = EdgeOrigin::EntityReference;
    items(projection, "entities")
        .enumerate()
        .filter_map(|(n, e)| {
            let urn = e.get("entity").and_then(node_text)?;
            let role = e.get("role").and_then(Value::as_str);
            let target = Target::OtherUrn(urn.to_string());
            Some(plain(origin, origin.as_str(), target, urn, role, n))
        })
        .collect()
}

fn citations(path: &str, projection: &Value) -> Vec<AuthoredEdge> {
    let origin = EdgeOrigin::Citation;
    items(projection, "citations")
        .enumerate()
        .filter_map(|(n, c)| {
            let url = c.get("url").and_then(Value::as_str)?;
            let target = resolve_target(url, path);
            let role = c.get("citationRole").and_then(Value::as_str);
            matches!(target, Target::Path(_) | Target::ConceptUrn(_))
                .then(|| plain(origin, origin.as_str(), target, url, role, n))
        })
        .collect()
}

fn lineage(path: &str, projection: &Value) -> Vec<AuthoredEdge> {
    let origin = EdgeOrigin::Lineage;
    let Some(provenance) = projection.get("provenance") else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for (key, role) in [
        ("wasDerivedFrom", "was-derived-from"),
        ("wasGeneratedBy", "was-generated-by"),
    ] {
        let Some(value) = provenance.get(key) else {
            continue;
        };
        let nodes = value
            .as_array()
            .map_or_else(|| std::slice::from_ref(value), Vec::as_slice);
        for raw in nodes.iter().filter_map(node_text) {
            let target = resolve_target(raw, path);
            let kept = match &target {
                Target::Path(_) | Target::ConceptUrn(_) | Target::Entity(_) => true,
                Target::OtherUrn(urn) => urn.starts_with(mif_core::CONCEPT_URN_PREFIX),
                Target::External(_) | Target::Empty => false,
            };
            if kept {
                let n = out.len();
                out.push(plain(origin, origin.as_str(), target, raw, Some(role), n));
            }
        }
    }
    out
}

/// `okf_validate.REL_LINE_RE`: `- type [text](target)`.
static REL_LINE: LazyLock<Option<Regex>> = LazyLock::new(|| {
    Regex::new(r"^-\s+([a-z0-9][a-z0-9-]*(?::[a-z0-9][a-z0-9-]*)?)\s+\[([^\]]+)\]\(([^)]+)\)\s*$")
        .ok()
});

/// Link lines in every `## Relationships` section, as the plugin's
/// `bodyRelationships` reads them, minus those `authored` already covers.
fn body_links(path: &str, body: &str, authored: &[AuthoredEdge]) -> Vec<AuthoredEdge> {
    let Some(pattern) = REL_LINE.as_ref() else {
        return Vec::new();
    };
    let mut inside = false;
    let mut out = Vec::new();
    for line in body.split('\n') {
        let line = line.trim_matches(is_js_space);
        if let Some(heading) = line.strip_prefix("## ") {
            inside = heading.trim_matches(is_js_space).to_lowercase() == "relationships";
            continue;
        }
        if !inside {
            continue;
        }
        let Some(found) = pattern.captures(line) else {
            continue;
        };
        let raw = &found[3];
        let target = resolve_target(raw, path);
        if authored.iter().any(|e| e.target == target) {
            continue;
        }
        let n = out.len();
        let kind = relationship_token(&found[1]);
        out.push(plain(EdgeOrigin::BodyLink, &kind, target, raw, None, n));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const DOC: &str = "---
id: C3C3C3C3-0000-4000-8000-000000000003
type: semantic
created: '2026-01-01T00:00:00Z'
title: Reader sample
relationships:
  - type: DerivedFrom
    target: ../a.md
    strength: 0.4
    metadata:
      validFrom: '2026-02-01'
      validUntil: '2026-03-01T00:00:00Z'
  - type: relates-to
    target: urn:mif:D4D4D4D4-0000-4000-8000-000000000004
entities:
  - '@type': EntityReference
    entity:
      '@id': urn:mif:entity:person:jane-smith
    role: author
citations:
  - '@type': Citation
    citationType: documentation
    citationRole: supports
    title: Inside
    url: /sub/d.md
  - '@type': Citation
    citationType: website
    citationRole: background
    title: Outside
    url: https://example.org/x
provenance:
  '@type': Provenance
  wasDerivedFrom:
    - '@id': urn:mif:e5e5e5e5-0000-4000-8000-000000000005
    - https://example.org/source
  wasGeneratedBy: urn:mif:activity:review
---

Text.

## Relationships

- derived-from [A](/a.md)
- uses [Tool](/tool.md)

## Notes

- uses [Not a relationship](/other.md)
";

    fn edges_of(origin: EdgeOrigin) -> Vec<AuthoredEdge> {
        let doc = read_document("sub/c.md", DOC).unwrap();
        doc.edges
            .into_iter()
            .filter(|e| e.origin == origin)
            .collect()
    }

    #[test]
    fn reads_identity() {
        let doc = read_document("sub/c.md", DOC).unwrap();
        assert_eq!(
            doc.id.unwrap().as_str(),
            "urn:mif:c3c3c3c3-0000-4000-8000-000000000003"
        );
        assert_eq!(doc.title.as_deref(), Some("Reader sample"));
        assert_eq!(doc.edges.len(), 7);
    }

    #[test]
    fn reads_relationships_with_strength_and_window() {
        let rels = edges_of(EdgeOrigin::Relationship);
        assert_eq!(rels.len(), 2);
        assert_eq!(rels[0].edge_type, "derived-from");
        assert_eq!(rels[0].target, Target::Path("a.md".into()));
        assert!((rels[0].strength - 0.4).abs() < 1e-6);
        assert_eq!(
            rels[0].valid_from.unwrap().to_string(),
            "2026-02-01T00:00:00Z"
        );
        assert_eq!(
            rels[0].valid_until.unwrap().to_string(),
            "2026-03-01T00:00:00Z"
        );
        assert!((rels[1].strength - 1.0).abs() < 1e-6);
        assert_eq!(rels[1].ord, 1);
        assert_eq!(rels[1].metadata, Value::Null);
    }

    #[test]
    fn reads_entities_citations_and_lineage() {
        let entities = edges_of(EdgeOrigin::EntityReference);
        assert_eq!(entities.len(), 1);
        assert_eq!(entities[0].dst_raw, "urn:mif:entity:person:jane-smith");
        assert_eq!(entities[0].role.as_deref(), Some("author"));

        let citations = edges_of(EdgeOrigin::Citation);
        assert_eq!(citations.len(), 1);
        assert_eq!(citations[0].target, Target::Path("sub/d.md".into()));
        assert_eq!(citations[0].role.as_deref(), Some("supports"));

        let lineage = edges_of(EdgeOrigin::Lineage);
        let roles: Vec<_> = lineage.iter().filter_map(|e| e.role.as_deref()).collect();
        assert_eq!(roles, ["was-derived-from", "was-generated-by"]);
        assert_eq!(lineage[1].ord, 1);
    }

    #[test]
    fn body_links_skip_targets_the_frontmatter_holds() {
        let links = edges_of(EdgeOrigin::BodyLink);
        assert_eq!(links.len(), 1);
        assert_eq!(links[0].edge_type, "uses");
        assert_eq!(links[0].target, Target::Path("tool.md".into()));
    }

    fn known(path: &'static str, id: &DocId) -> impl Fn(&Target) -> Option<DocId> {
        let id = id.clone();
        move |t| (*t == Target::Path(path.into())).then(|| id.clone())
    }

    #[test]
    fn into_edge_resolves_known_documents_only() {
        let doc = read_document("sub/c.md", DOC).unwrap();
        let id = doc.id.clone().unwrap();
        let a = DocId::parse("a1a1a1a1-0000-4000-8000-000000000001").unwrap();
        let edges = resolve_edges(&id, doc.edges, known("a.md", &a));
        assert_eq!(edges[0].dst.as_ref(), Some(&a));
        // The unresolved citation `/sub/d.md` is gone; the rest dangle,
        // the concept URN no document has included.
        let dangling: Vec<_> = edges
            .iter()
            .filter(|e| e.dst.is_none())
            .map(|e| e.dst_raw.as_str())
            .collect();
        assert_eq!(
            dangling,
            [
                "urn:mif:D4D4D4D4-0000-4000-8000-000000000004",
                "urn:mif:entity:person:jane-smith",
                "urn:mif:e5e5e5e5-0000-4000-8000-000000000005",
                "urn:mif:activity:review",
                "/tool.md"
            ]
        );
        assert!(edges.iter().all(|e| !e.derived && e.src == id));
    }

    #[test]
    fn free_text_lineage_and_citations_are_not_edges() {
        let projection = serde_json::json!({
            "provenance": {"wasDerivedFrom": "doi:10.1000/xyz", "wasGeneratedBy": "Weekly review"},
            "citations": [{"url": "doi:10.1000/xyz"}, {"url": "/a.md"}],
        });
        let a = DocId::parse("a1a1a1a1-0000-4000-8000-000000000001").unwrap();
        let authored = read_edges("sub/c.md", &projection, "");
        let edges = resolve_edges(&a, authored, known("a.md", &a));
        assert_eq!(edges.len(), 1);
        assert_eq!(edges[0].dst_raw, "/a.md");
    }

    #[test]
    fn a_body_mirror_of_a_urn_relationship_is_one_edge() {
        let a = DocId::parse("a1a1a1a1-0000-4000-8000-000000000001").unwrap();
        let projection = serde_json::json!({
            "relationships": [{"type": "derived-from", "target": a.as_str()}],
        });
        let body = "## Relationships\n\n- derived-from [A](/a.md)\n- uses [T](/tool.md)\n";
        let lookup = |t: &Target| match t {
            Target::Path(p) if p == "a.md" => Some(a.clone()),
            Target::ConceptUrn(_) => Some(a.clone()),
            _ => None,
        };
        let edges = resolve_edges(&a, read_edges("c.md", &projection, body), lookup);
        let raw: Vec<_> = edges.iter().map(|e| e.dst_raw.as_str()).collect();
        assert_eq!(raw, [a.as_str(), "/tool.md"]);
    }

    #[test]
    fn body_links_keep_a_different_external_target() {
        let projection = serde_json::json!({
            "relationships": [{"type": "relates-to", "target": "https://a.example/x"}],
        });
        let body = "## Relationships\n\n- relates-to [A](https://a.example/x)\n- uses [B](https://b.example/y)\n- uses [C](../../out.md)\n";
        let raw: Vec<String> = read_edges("a.md", &projection, body)
            .into_iter()
            .filter(|e| e.origin == EdgeOrigin::BodyLink)
            .map(|e| e.dst_raw)
            .collect();
        assert_eq!(raw, ["https://b.example/y", "../../out.md"]);
    }

    #[test]
    fn malformed_entries_are_skipped() {
        let projection = serde_json::json!({
            "relationships": ["x", {"type": "uses"}, {"target": "/a.md"}, {"type": "uses", "target": {"path": "/a.md"}}],
            "entities": [{"name": "no urn"}],
            "citations": [{"title": "no url"}],
        });
        let edges = read_edges("a.md", &projection, "");
        assert_eq!(edges.len(), 1);
        assert_eq!(edges[0].ord, 3);
    }

    #[test]
    fn no_frontmatter_is_an_error() {
        let err = read_document("x.md", "plain text").unwrap_err();
        assert!(matches!(err, CoreError::InvalidDocument { path, .. } if path == "x.md"));
    }
}
