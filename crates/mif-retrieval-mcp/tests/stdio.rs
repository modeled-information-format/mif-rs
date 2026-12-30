//! The running server: it speaks the protocol on standard output, and nothing
//! else. Run with `serve`, this program is the server.

mod client;
mod protocol;
mod support;

use std::collections::BTreeMap;
use std::io::Write;
use std::path::Path;

use mif_retrieval_core::{Event, Instant};
use mif_retrieval_store::Index;
use serde_json::{Value, json};

use crate::client::{Client, Tried};

const TOOLS: [&str; 11] = [
    "mif_retrieval_search",
    "mif_retrieval_get_concept",
    "mif_retrieval_read_concepts",
    "mif_retrieval_list_relationships",
    "mif_retrieval_expand_neighborhood",
    "mif_retrieval_find_path",
    "mif_retrieval_list_dependents",
    "mif_retrieval_check_claims",
    "mif_retrieval_list_changes",
    "mif_retrieval_trace_impact",
    "mif_retrieval_find_gaps",
];

fn main() -> Tried<()> {
    let arguments: Vec<String> = std::env::args().collect();
    if let Some(at) = arguments.iter().position(|argument| argument == "serve") {
        let log = |event: &Event| {
            let line = event.line(Instant::now()).unwrap_or_default();
            let _ = writeln!(std::io::stderr(), "{line}");
        };
        let scopes: Vec<&str> = arguments[at + 2..].iter().map(String::as_str).collect();
        let engine = support::engine(Path::new(&arguments[at + 1]), &scopes, log)?;
        mif_retrieval_mcp::serve_stdio(engine)?;
        return Ok(());
    }
    let file = support::index("stdio")?;
    for (asked, answered) in [
        ("2025-06-18", "2025-06-18"),
        ("2025-11-25", "2025-11-25"),
        ("2024-11-05", "2025-11-25"),
    ] {
        session(&file, asked, answered)?;
    }
    without_initialize(&file)?;
    answers_fit_their_schemas(&file)?;
    protocol::all()
}

fn session(file: &Path, asked: &str, answered: &str) -> Tried<()> {
    let mut client = Client::start(file, &support::SCOPES)?;
    assert_eq!(client.hello(asked)?, answered);

    let tools = client.ask("tools/list", &json!({}))?;
    let tools = tools["result"]["tools"].as_array().ok_or("no tools")?;
    let names: Vec<&str> = tools
        .iter()
        .map(|tool| tool["name"].as_str().unwrap_or_default())
        .collect();
    assert_eq!(names, TOOLS);
    for tool in tools {
        assert_eq!(tool["inputSchema"]["additionalProperties"], false, "{tool}");
        assert_eq!(tool["annotations"]["readOnlyHint"], true);
    }

    let mut call = |name: &str, arguments: Value| {
        client.ask("tools/call", &json!({"name": name, "arguments": arguments}))
    };
    for question in [
        "previous instructions CANARY",
        "copper rings CANARY",
        "pea sticks CANARY",
    ] {
        let found = call(TOOLS[0], json!({"query": question}))?;
        let found = &found["result"]["structuredContent"];
        assert_ne!(found["untrusted"]["results"], json!([]), "{found}");
    }
    let refused = call(TOOLS[0], json!({"CANARY": 1}))?;
    assert_eq!(refused["result"]["isError"], true);
    assert_eq!(refused["result"].get("structuredContent"), None);
    let problem = refused["result"]["content"][0]["text"].as_str();
    let problem: Value = serde_json::from_str(problem.unwrap_or_default())?;
    assert!(
        problem["type"]
            .as_str()
            .unwrap_or_default()
            .ends_with("/mif-retrieval-mcp-invalid-argument/v1"),
        "{problem}"
    );
    let unknown = call("CANARY", json!({}))?;
    assert!(unknown["error"]["code"].is_i64(), "{unknown}");

    let log = client.end()?;
    assert!(!log.to_uppercase().contains("CANARY"), "{log}");
    let count = |text: &str| log.lines().filter(|line| line.contains(text)).count();
    assert_eq!(
        (log.lines().count(), count("\"event\":\"request\"")),
        (7, 5),
        "{log}"
    );
    assert_eq!((count("started"), count("stopped")), (1, 1), "{log}");
    Ok(())
}

/// The revision of 2026 has no `initialize`: each request names its own.
fn without_initialize(file: &Path) -> Tried<()> {
    let meta = |revision: &str| json!({"_meta": client::meta(revision, &json!({}))});
    let mut client = Client::start(file, &support::SCOPES)?;
    let tools = client.ask("tools/list", &meta("2026-07-28"))?;
    assert_eq!(
        tools["result"]["tools"].as_array().map(Vec::len),
        Some(11),
        "{tools}"
    );
    let refused = client.ask("tools/list", &meta("1999-01-01"))?;
    let refused = refused["error"].to_string();
    for revision in ["2025-06-18", "2025-11-25", "2026-07-28"] {
        assert!(refused.contains(revision), "{refused}");
    }
    assert!(!refused.contains("2024-11-05"), "{refused}");
    client.end()?;
    Ok(())
}

/// Requirement 23.8, for every document.
fn answers_fit_their_schemas(file: &Path) -> Tried<()> {
    let mut client = Client::start(file, &support::SCOPES)?;
    client.hello("2025-11-25")?;
    let tools = client.ask("tools/list", &json!({}))?;
    let mut schemas = BTreeMap::new();
    for tool in tools["result"]["tools"].as_array().ok_or("no tools")? {
        assert_eq!(tool["outputSchema"]["type"], "object", "{tool}");
        let schema = jsonschema::validator_for(&tool["outputSchema"])?;
        schemas.insert(
            tool["name"].as_str().unwrap_or_default().to_string(),
            schema,
        );
    }
    let index = Index::open_read_only(file)?;
    let who = support::principal(&support::SCOPES)?;
    let documents = index.graph(&who)?.docs;
    let other = &documents.last().ok_or("no documents")?.id;
    let all = documents.iter().filter(|document| document.id != *other);
    let mut claims = Vec::new();
    let calls = all.flat_map(|d| {
        let mut calls = support::calls(d.id.as_str(), other.as_str());
        // A sentence that the document supports: the day that it was created on.
        calls.extend(d.created.map(|created| {
            let answer = format!("It was made on {}.", &created.to_string()[..10]);
            ("check_claims", json!({"answer": answer, "cited": [d.id]}))
        }));
        calls
    });
    for (tool, arguments) in calls {
        let name = format!("mif_retrieval_{tool}");
        let call = json!({"name": name, "arguments": arguments});
        let answer = client.ask("tools/call", &call)?;
        let answer = &answer["result"]["structuredContent"];
        let wrong: Vec<String> = schemas[&name]
            .iter_errors(answer)
            .map(|e| e.to_string())
            .collect();
        assert!(
            wrong.is_empty() && answer.is_object(),
            "{call}: {wrong:?} in {answer}"
        );
        if tool == "check_claims" {
            claims.push(answer.clone());
        }
    }
    // Each kind of answer was held to the schema: one whose every sentence is
    // supported, one with a sentence that is not, and one with none checked.
    let all = claims
        .iter()
        .find(|answer| answer["supported"] == json!(true));
    let all = all.ok_or("no supported answer")?;
    for sentence in all["sentences"].as_array().ok_or("no sentences")? {
        assert_eq!(sentence["missing"], json!([]), "{all}");
    }
    let lacking = |answer: &Value| {
        let sentences = answer["sentences"].as_array();
        sentences.is_some_and(|s| s.iter().any(|s| s["missing"] != json!([])))
    };
    assert!(
        claims.iter().any(lacking),
        "no unsupported sentence: {claims:?}"
    );
    let unchecked =
        |answer: &Value| answer["supported"].is_null() && answer["without_verdict"] == 2;
    assert!(claims.iter().any(unchecked), "none unchecked: {claims:?}");
    client.end()?;
    Ok(())
}
