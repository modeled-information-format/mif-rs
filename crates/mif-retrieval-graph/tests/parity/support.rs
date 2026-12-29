//! Graphs for the tests, from lines and from notes.

use std::collections::HashMap;

use mif_retrieval_core::{
    DocId, Edge, EdgeOrigin, Instant, Target, Window, lapse, read_document, resolve_edges,
};
use mif_retrieval_graph::{Direction, Follow, Graph, Page};
use mif_retrieval_store::GraphDoc;
use serde_json::Value;

/// The first items of a list.
pub const FIRST: Page = Page {
    limit: 100,
    offset: 0,
};

pub fn at(text: &str) -> Instant {
    Instant::parse(text).unwrap()
}

/// The identifier with the number `n`.
pub fn id(n: usize) -> DocId {
    DocId::parse(&format!("00000000-0000-4000-8000-{n:012}")).unwrap()
}

/// Relationships of `types`, in one direction or both.
pub fn follow(types: &[&str], direction: Option<Direction>) -> Follow {
    Follow {
        types: types.iter().map(ToString::to_string).collect(),
        direction,
        include_expired: false,
    }
}

/// A document at `source`, whose title is its path.
pub fn doc(n: usize, source: &str) -> GraphDoc {
    GraphDoc {
        id: id(n),
        source: source.to_string(),
        title: Some(source.to_string()),
        namespace: None,
        concept_type: None,
        entity_type: None,
        created: None,
        modified: None,
        recorded_at: None,
        valid_from: None,
        valid_until: None,
        lapses_at: None,
    }
}

/// A relationship that `src` declares, the `ord`th of its relationships.
pub fn edge(src: &DocId, edge_type: &str, dst: Option<&DocId>, raw: &str, ord: usize) -> Edge {
    Edge {
        origin_doc: src.clone(),
        src: src.clone(),
        dst: dst.cloned(),
        dst_raw: raw.to_string(),
        edge_type: edge_type.to_string(),
        strength: 1.0,
        origin: EdgeOrigin::Relationship,
        role: None,
        derived: false,
        ord: u32::try_from(ord).unwrap(),
        valid_from: None,
        valid_until: None,
        metadata: Value::Null,
    }
}

/// A graph with the names that its documents go by in a test.
pub struct Named {
    pub graph: Graph,
    ids: HashMap<String, DocId>,
}

impl Named {
    pub fn new(docs: Vec<GraphDoc>, edges: Vec<Edge>, when: &str) -> Self {
        let named = docs.iter().map(|d| (d.source.clone(), d.id.clone()));
        Self {
            ids: named.collect(),
            graph: Graph::new(docs, edges, at(when)),
        }
    }

    /// A graph from "a type b" lines. A target that starts with `?` leads to
    /// nothing, and the documents in `hidden` have ended.
    pub fn of(lines: &[&str], hidden: &[&str]) -> Self {
        let mut ids: HashMap<&str, DocId> = HashMap::new();
        let mut edges = Vec::new();
        for (ord, line) in lines.iter().enumerate() {
            let words: Vec<&str> = line.split(' ').collect();
            let (from, edge_type, to) = (words[0], words[1], words[2]);
            for name in [from, to].into_iter().filter(|n| !n.starts_with('?')) {
                let next = id(ids.len() + 1);
                ids.entry(name).or_insert(next);
            }
            edges.push(edge(&ids[from], edge_type, ids.get(to), to, ord));
        }
        let docs = ids.iter().map(|(name, id)| GraphDoc {
            id: id.clone(),
            valid_until: hidden.contains(name).then(|| at("2026-01-01")),
            ..doc(0, name)
        });
        Self::new(docs.collect(), edges, "2026-06-15")
    }

    pub fn id(&self, name: &str) -> &DocId {
        &self.ids[name]
    }

    pub fn name(&self, id: &DocId) -> &str {
        &self.graph.doc(id).unwrap().source
    }

    pub fn names<'a>(&'a self, ids: impl IntoIterator<Item = &'a DocId>) -> Vec<&'a str> {
        ids.into_iter().map(|id| self.name(id)).collect()
    }
}

/// The graph of `notes`, each a path and its Markdown, as the index would
/// have it.
pub fn notes(notes: &[(String, String)], when: &str) -> Named {
    let read: Vec<_> = notes
        .iter()
        .map(|(path, text)| read_document(path, text).unwrap())
        .collect();
    let find = |target: &Target| {
        let found = read.iter().find(|note| match target {
            Target::Path(path) => note.path == *path,
            Target::ConceptUrn(urn) => note.id.as_ref().is_some_and(|id| id.as_str() == urn),
            _ => false,
        });
        found.and_then(|note| note.id.clone())
    };
    let mut docs = Vec::new();
    let mut edges = Vec::new();
    for note in &read {
        let id = note.id.clone().unwrap();
        edges.extend(resolve_edges(&id, note.edges.clone(), find));
        let text = |pointer: &str| note.projection.pointer(pointer).and_then(Value::as_str);
        let instant = |pointer| text(pointer).map(at);
        let window = Window {
            from: instant("/temporal/validFrom"),
            until: instant("/temporal/validUntil"),
        };
        docs.push(GraphDoc {
            id,
            title: note.title.clone(),
            namespace: text("/namespace").map(str::to_string),
            concept_type: text("/conceptType").map(str::to_string),
            entity_type: text("/entity/entity_type").map(str::to_string),
            created: instant("/created"),
            recorded_at: instant("/temporal/recordedAt"),
            valid_from: window.from,
            valid_until: window.until,
            lapses_at: lapse(&note.projection),
            ..doc(0, &note.path)
        });
    }
    Named::new(docs, edges, when)
}

/// The first page of `limit` documents.
pub const fn first(limit: usize) -> Page {
    Page { limit, offset: 0 }
}
