//! The view of the graph around a document, for hosts that show views.

use rmcp::model::{MetaObject, Resource, ResourceContents};
use serde_json::json;

/// The address of the view.
pub const ADDRESS: &str = "ui://mif-retrieval/neighborhood.html";

const MIME_TYPE: &str = "text/html;profile=mcp-app";
const PAGE: &str = include_str!("view/neighborhood.html");

/// The metadata of a tool whose answer the view shows.
pub fn of_tool() -> MetaObject {
    ui(&json!({"resourceUri": ADDRESS, "visibility": ["model", "app"]}))
}

/// The view needs nothing from anywhere, and says so.
fn of_view() -> MetaObject {
    ui(&json!({
        "csp": {"connectDomains": [], "resourceDomains": []},
        "prefersBorder": true,
    }))
}

fn ui(settings: &serde_json::Value) -> MetaObject {
    let mut meta = MetaObject::new();
    meta.0.insert("ui".to_string(), settings.clone());
    meta
}

/// The view, for the list of resources.
pub fn resource() -> Resource {
    let mut resource = Resource::new(ADDRESS, "neighborhood")
        .with_title("The graph around a document")
        .with_description("Shows the documents around one, and paths between two.")
        .with_mime_type(MIME_TYPE)
        .with_meta(of_view());
    resource.size = Some(PAGE.len() as u64);
    resource
}

/// The view, when `address` is its own.
pub fn read(address: &str) -> Option<ResourceContents> {
    let contents = ResourceContents::text(PAGE, address)
        .with_mime_type(MIME_TYPE)
        .with_meta(of_view());
    (address == ADDRESS).then_some(contents)
}
