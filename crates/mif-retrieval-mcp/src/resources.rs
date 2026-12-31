//! What can be opened by its address: documents, what the index holds, the
//! skill, and the view.

use std::collections::BTreeMap;

use mif_core::comparable_namespace;
use mif_retrieval_core::{DocId, DocMeta, Instant, Stage, cmp_utf16};
use mif_retrieval_graph::{Graph, Standing};
use percent_encoding::percent_decode_str;
use rmcp::model::{
    Annotations, CacheScope, ListResourceTemplatesResult, ListResourcesResult, MetaObject,
    ReadResourceResult, Resource, ResourceContents, ResourceTemplate, Role,
};
use serde::Serialize;
use serde_json::json;

use crate::engine::{Engine, Watch, Work};
use crate::envelope::{Name, Text};
use crate::updates::UpdateState;
use crate::{Refusal, ToolError, skill, view};

/// What the index holds.
pub const INDEX: &str = "mif-retrieval://index";
/// Documents by their path.
pub const BY_PATH: &str = "mif-retrieval://doc/{+path}";
/// Documents by their identifier.
pub const BY_ID: &str = "urn:mif:{uuid}";
/// How long what is the same for everyone can be kept: an hour.
pub const FIXED_MS: u64 = 3_600_000;
/// How long what a principal may read can be kept.
pub const OWN_MS: u64 = 10_000;

const MARKDOWN: &str = "text/markdown";
/// Documents on a page of the list.
const PAGE: usize = 100;
/// The prefix of the server's own metadata.
const META: &str = "dev.mif-spec.retrieval";
/// What the index holds for a principal.
#[derive(Serialize)]
struct Contents {
    built_at: Option<Instant>,
    #[serde(skip_serializing_if = "Option::is_none")]
    update: Option<UpdateState>,
    embedder: Option<String>,
    documents: usize,
    /// Documents that hold now and were not replaced.
    current: usize,
    untrusted: Kinds,
}

/// Each kind that documents have, with how many have it.
#[derive(Default, Serialize)]
struct Kinds {
    namespaces: BTreeMap<Name, usize>,
    concept_types: BTreeMap<Name, usize>,
    entity_types: BTreeMap<Name, usize>,
    relationship_types: BTreeMap<Name, usize>,
}

/// The templates of addresses.
pub fn templates() -> ListResourceTemplatesResult {
    let by_id = ResourceTemplate::new(BY_ID, "document-by-id")
        .with_title("Document by identifier")
        .with_description("The text of a document. The `id` of every result is such an address.")
        .with_mime_type(MARKDOWN);
    let by_path = ResourceTemplate::new(BY_PATH, "document-by-path")
        .with_title("Document by path")
        .with_description("The text of the document at a path in the bundle.")
        .with_mime_type(MARKDOWN);
    ListResourceTemplatesResult::with_all_items(vec![by_id, by_path])
        .with_ttl_ms(FIXED_MS)
        .with_cache_scope(CacheScope::Public)
}

impl Engine {
    /// The page of the list of resources after `cursor`.
    pub fn resources(
        &self,
        cursor: Option<&str>,
        watch: &dyn Watch,
    ) -> Result<ListResourcesResult, Refusal> {
        self.logged("resources/list", watch, |work| {
            let graph = self.graph(work, self.now())?;
            let mut resources = Vec::new();
            if cursor.is_none() {
                resources.push(contents_of_the_index());
                resources.extend(skill::resources());
                resources.push(view::resource());
            }
            let before = |path: &str| cursor.is_some_and(|c| cmp_utf16(path, c).is_le());
            let mut rest = graph.docs().skip_while(|doc| before(&doc.source));
            let page: Vec<&DocId> = rest.by_ref().take(PAGE).map(|doc| &doc.id).collect();
            let more = rest.next().is_some();
            let mut last = None;
            for id in page {
                let who = &self.settings.who;
                let meta = work.step(Stage::Assemble, |index| index.doc(id, who))?;
                last = meta.as_ref().map(|meta| meta.source.clone()).or(last);
                resources.extend(meta.map(|meta| listed(&graph, &meta)));
            }
            let count = resources.len();
            let mut page = ListResourcesResult::with_all_items(resources)
                .with_ttl_ms(OWN_MS)
                .with_cache_scope(CacheScope::Private);
            page.next_cursor = last.filter(|_| more);
            Ok((page, count))
        })
    }

    /// What is at `address`.
    pub fn read(&self, address: &str, watch: &dyn Watch) -> Result<ReadResourceResult, Refusal> {
        self.logged("resources/read", watch, |work| {
            if let Some(contents) = skill::read(address).or_else(|| view::read(address)) {
                let result = ReadResourceResult::new(vec![contents])
                    .with_ttl_ms(FIXED_MS)
                    .with_cache_scope(CacheScope::Public);
                return Ok((result, 1));
            }
            let graph = self.graph(work, self.now())?;
            let contents = if address == INDEX {
                index_contents(&graph, work)?
            } else {
                let nowhere = || ToolError::NoResource(address.to_string());
                let id = at_address(&graph, address).ok_or_else(nowhere)?;
                self.document(&graph, &id, address, work)?
                    .ok_or_else(nowhere)?
            };
            let result = ReadResourceResult::new(vec![contents])
                .with_ttl_ms(OWN_MS)
                .with_cache_scope(CacheScope::Private);
            Ok((result, 1))
        })
    }

    /// The document `id` as a resource at `address`.
    pub(crate) fn document(
        &self,
        graph: &Graph,
        id: &DocId,
        address: &str,
        work: &mut Work<'_>,
    ) -> Result<Option<ResourceContents>, ToolError> {
        let Some(rows) = self.rows(work, id)? else {
            return Ok(None);
        };
        let text: Vec<&str> = rows.sections.iter().map(|s| s.text.as_str()).collect();
        let text = Text {
            doc: id.clone(),
            text: text.join("\n"),
        };
        let contents = ResourceContents::text(text.to_string(), address)
            .with_mime_type(MARKDOWN)
            .with_meta(standing(graph, &rows.meta));
        Ok(Some(contents))
    }
}

/// What the index holds, as a resource.
fn index_contents(graph: &Graph, work: &mut Work<'_>) -> Result<ResourceContents, ToolError> {
    let meta = work.step(Stage::Assemble, mif_retrieval_store::Index::index_meta)?;
    let types = graph.type_counts().into_iter();
    let mut kinds = Kinds {
        relationship_types: types.map(|(name, n)| (Name::from(name), n)).collect(),
        ..Kinds::default()
    };
    let mut current = 0;
    for doc in graph.docs() {
        count(
            &mut kinds.namespaces,
            doc.namespace.as_deref().map(comparable_namespace),
        );
        count(&mut kinds.concept_types, doc.concept_type.as_deref());
        count(&mut kinds.entity_types, doc.entity_type.as_deref());
        current += usize::from(graph.standing(&doc.id) == Some(Standing::Current));
    }
    let contents = Contents {
        built_at: meta.built_at,
        update: work.update,
        embedder: meta.embedder,
        documents: graph.docs().count(),
        current,
        untrusted: kinds,
    };
    let text = serde_json::to_string(&contents)?;
    Ok(ResourceContents::text(text, INDEX).with_mime_type("application/json"))
}

fn count(counts: &mut BTreeMap<Name, usize>, kind: Option<&str>) {
    if let Some(kind) = kind {
        *counts.entry(Name::from(kind)).or_default() += 1;
    }
}

/// The document that `address` leads to.
pub fn at_address(graph: &Graph, address: &str) -> Option<DocId> {
    if let Some(path) = address.strip_prefix("mif-retrieval://doc/") {
        let path = percent_decode_str(path).decode_utf8().ok()?;
        return graph
            .docs()
            .find(|doc| doc.source == path)
            .map(|doc| doc.id.clone());
    }
    let id = address
        .strip_prefix("urn:mif:")
        .and_then(|_| address.parse().ok())?;
    graph.doc(&id).map(|doc| doc.id.clone())
}

fn contents_of_the_index() -> Resource {
    Resource::new(INDEX, "index")
        .with_title("What the index holds")
        .with_description(
            "When the index was built, how it is kept up to date, and the namespaces, types, and \
             relationship types of its documents.",
        )
        .with_mime_type("application/json")
        .with_annotations(
            Annotations::default()
                .with_audience(vec![Role::Assistant, Role::User])
                .with_priority(0.8),
        )
}

fn listed(graph: &Graph, meta: &DocMeta) -> Resource {
    let name = graph.doc(&meta.id).map_or("", |doc| doc.name());
    let mut annotations = Annotations::default().with_audience(vec![Role::User, Role::Assistant]);
    annotations.last_modified = meta.modified.or(meta.created).map(|at| at.to_string());
    let mut resource = Resource::new(
        meta.id.as_str(),
        Name::from(meta.source.as_str()).to_string(),
    )
    .with_title(Name::from(name).to_string())
    .with_mime_type(MARKDOWN)
    .with_annotations(annotations)
    .with_meta(standing(graph, meta));
    resource.description = meta.summary.clone().map(|text| Name(text).to_string());
    resource
}

/// How a document stands, as metadata of its resource.
fn standing(graph: &Graph, meta: &DocMeta) -> MetaObject {
    let mut fields = MetaObject::new();
    let mut put = |name: &str, value| fields.0.insert(format!("{META}/{name}"), value);
    put("freshness", json!(meta.freshness(graph.at())));
    put("standing", json!(graph.standing(&meta.id)));
    if let Some(current) = graph.current_version(&meta.id).filter(|id| **id != meta.id) {
        put("replaced_by", json!(current));
    }
    fields
}
