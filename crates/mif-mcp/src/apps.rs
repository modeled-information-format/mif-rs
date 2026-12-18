//! The interactive views `mif-mcp` serves as MCP Apps
//! (`io.modelcontextprotocol/ui`).
//!
//! A view is an HTML page a host shows beside a tool's result. There is one
//! page, built from `ui/` to a single self-contained file that is committed
//! and embedded here: it draws the result of whichever tool it was opened
//! for. Every tool still returns its whole answer as text, so a client
//! without Apps loses nothing.
//!
//! A view may call the server's tools. The tools that write are marked as
//! the model's alone, so a click in a view never changes a file or the
//! store.

use rmcp::model::{MetaObject, ReadResourceResult, Resource, ResourceContents, Tool};
use serde_json::json;

/// The view's resource URI.
pub(crate) const VIEW_URI: &str = "ui://mif-mcp/app.html";

/// The media type that marks a resource as an MCP App.
pub(crate) const VIEW_MIME_TYPE: &str = "text/html;profile=mcp-app";

/// The page, as `ui/` built it. CI rebuilds it and fails on any difference.
const PAGE: &str = include_str!("../ui/dist/app.html");

/// The tools whose result the view draws.
const WITH_VIEW: &[&str] = &["ingest_mif_corpus", "validate_mif_corpus"];

/// The tools that write a file or the store: a view may not call them.
const WRITES: &[&str] = &[
    "emit_jsonld_document",
    "emit_markdown_document",
    "ingest_mif_corpus",
    "ingest_mif_document",
    "remove_document",
];

fn meta(value: serde_json::Value) -> MetaObject {
    match value {
        serde_json::Value::Object(map) => MetaObject(map),
        _ => MetaObject::default(),
    }
}

/// The view as `resources/list` shows it.
pub(crate) fn resource() -> Resource {
    Resource::new(VIEW_URI, "mif-mcp views")
        .with_mime_type(VIEW_MIME_TYPE)
        .with_size(PAGE.len() as u64)
}

/// The view's page, when `uri` names it. It asks for no network access and
/// no permissions.
pub(crate) fn read(uri: &str) -> Option<ReadResourceResult> {
    (uri == VIEW_URI).then(|| {
        let page = ResourceContents::text(PAGE, VIEW_URI)
            .with_mime_type(VIEW_MIME_TYPE)
            .with_meta(meta(json!({"ui": {"prefersBorder": true}})));
        ReadResourceResult::new(vec![page])
    })
}

/// `tool` with what a host needs to know about views: the view to show for
/// its result, if it has one, and that a view may not call it, if it writes.
pub(crate) fn describe(mut tool: Tool) -> Tool {
    let name: &str = &tool.name;
    let mut ui = serde_json::Map::new();
    if WITH_VIEW.contains(&name) {
        ui.insert("resourceUri".to_owned(), json!(VIEW_URI));
    }
    if WRITES.contains(&name) {
        ui.insert("visibility".to_owned(), json!(["model"]));
    }
    if ui.is_empty() {
        return tool;
    }
    let mut fields = tool.meta.take().map(|meta| meta.0).unwrap_or_default();
    if WITH_VIEW.contains(&name) {
        // The key hosts read before `_meta.ui.resourceUri` existed.
        fields.insert("ui/resourceUri".to_owned(), json!(VIEW_URI));
    }
    fields.insert("ui".to_owned(), serde_json::Value::Object(ui));
    tool.meta = Some(MetaObject(fields));
    tool
}

#[cfg(test)]
mod tests {
    use super::{VIEW_MIME_TYPE, VIEW_URI, WITH_VIEW, WRITES, describe, read, resource};
    use crate::Mif;

    #[test]
    fn the_page_is_one_file_that_loads_nothing_from_outside() {
        let page = super::PAGE;
        assert!(page.starts_with("<!doctype html>"), "not an HTML page");
        for outside in ["src=\"http", "href=\"http", "src=\"//", "@import url("] {
            assert!(!page.contains(outside), "the page loads {outside}");
        }
        assert_eq!(resource().mime_type.as_deref(), Some(VIEW_MIME_TYPE));
        assert!(read(VIEW_URI).is_some());
        assert!(read("ui://mif-mcp/other.html").is_none());
    }

    #[test]
    fn every_tool_named_here_exists() {
        let router = Mif::tool_router();
        for name in WITH_VIEW.iter().chain(WRITES) {
            assert!(router.get(name).is_some(), "no tool named {name}");
        }
    }

    #[test]
    fn a_view_may_call_only_tools_that_read() {
        for tool in Mif::tool_router().list_all() {
            let name = tool.name.to_string();
            let read_only = tool
                .annotations
                .as_ref()
                .and_then(|annotations| annotations.read_only_hint)
                .unwrap_or(false);
            let described = serde_json::to_value(describe(tool)).unwrap();
            let visibility = &described["_meta"]["ui"]["visibility"];
            if read_only {
                assert!(
                    visibility.is_null(),
                    "{name} reads and is hidden from views"
                );
            } else {
                assert_eq!(visibility, &serde_json::json!(["model"]), "{name} writes");
            }
        }
    }

    #[test]
    fn the_batch_tools_point_at_the_view_under_both_keys() {
        for name in WITH_VIEW {
            let tool = Mif::tool_router().get(name).cloned().unwrap();
            let described = serde_json::to_value(describe(tool)).unwrap();
            assert_eq!(described["_meta"]["ui"]["resourceUri"], VIEW_URI);
            assert_eq!(described["_meta"]["ui/resourceUri"], VIEW_URI);
        }
    }
}
