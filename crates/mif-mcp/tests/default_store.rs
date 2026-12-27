//! The store a tool uses when its call names none, over the protocol.
// Helper functions in an integration test are outside the test-only
// exemptions of clippy.toml, which cover `#[test]` functions alone.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Command, Stdio};

use serde_json::{Value, json};

/// What `corpus_stats` answers in the project `project`.
fn corpus_stats(project: &Path, base: &Path, arguments: &Value) -> Value {
    call(project, base, "corpus_stats", arguments)
}

/// What the tool `tool` answers in the project `project`.
fn call(project: &Path, base: &Path, tool: &str, arguments: &Value) -> Value {
    let mut server = Command::new(env!("CARGO_BIN_EXE_mif-mcp"))
        .current_dir(project)
        .env_remove("MIF_PROJECT_DIR")
        .env("XDG_DATA_HOME", base.join("data"))
        .env("XDG_CONFIG_HOME", base.join("config"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut requests = server.stdin.take().unwrap();
    let client = json!({"protocolVersion": "2025-06-18", "capabilities": {},
        "clientInfo": {"name": "test", "version": "0"}});
    for request in [
        json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": client}),
        json!({"jsonrpc": "2.0", "method": "notifications/initialized"}),
        json!({"jsonrpc": "2.0", "id": 2, "method": "tools/call",
            "params": {"name": tool, "arguments": arguments}}),
    ] {
        writeln!(requests, "{request}").unwrap();
    }
    let answer = BufReader::new(server.stdout.take().unwrap())
        .lines()
        .map(|line| serde_json::from_str::<Value>(&line.unwrap()).unwrap())
        .find(|answer| answer["id"] == 2)
        .unwrap();
    drop(requests);
    server.wait().unwrap();
    let text = answer["result"]["content"][0]["text"].as_str().unwrap();
    serde_json::from_str(text).unwrap()
}

#[test]
fn a_batch_ingest_points_out_the_store_of_an_earlier_release() {
    let dir = tempfile::tempdir().unwrap();
    let project = dir.path().join("project");
    std::fs::create_dir_all(project.join(".mif")).unwrap();
    std::fs::create_dir(project.join("empty")).unwrap();
    mif_store::VectorStore::open(&project.join(".mif").join("vectors.db")).unwrap();
    let report = call(
        &project,
        dir.path(),
        "ingest_mif_corpus",
        &json!({"dir": "empty"}),
    );
    let note = report["note"].as_str().unwrap();
    assert!(note.contains("vectors.db"), "{report}");
}

#[test]
fn a_store_of_an_earlier_release_is_pointed_out_and_used_only_when_named() {
    let dir = tempfile::tempdir().unwrap();
    let project = dir.path().join("project");
    std::fs::create_dir_all(project.join(".mif")).unwrap();
    mif_store::VectorStore::open(&project.join(".mif").join("vectors.db")).unwrap();

    let problem = corpus_stats(&project, dir.path(), &json!({}));
    let uri = problem["type"].as_str().unwrap();
    assert!(uri.ends_with("/earlier-store-unused/v1"), "{problem}");

    // Nor is it passed over in silence once something is stored.
    let stores = dir.path().join("data").join("mif").join("stores");
    let detail = problem["detail"].as_str().unwrap();
    let store = detail.split('\'').nth(1).unwrap();
    assert!(Path::new(store).starts_with(&stores), "{problem}");
    std::fs::create_dir_all(Path::new(store).parent().unwrap()).unwrap();
    mif_store::VectorStore::open(Path::new(store)).unwrap();
    let stats = corpus_stats(&project, dir.path(), &json!({}));
    assert!(stats["note"].is_string(), "{stats}");

    for arguments in [
        json!({"db_path": ".mif/vectors.db"}),
        json!({"extra_db_paths": [".mif/vectors.db"]}),
    ] {
        let stats = corpus_stats(&project, dir.path(), &arguments);
        assert!(stats["note"].is_null(), "{stats}");
    }
}

#[test]
fn the_root_of_the_file_system_is_no_project() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().ancestors().last().unwrap();
    let problem = corpus_stats(root, dir.path(), &json!({}));
    let uri = problem["type"].as_str().unwrap();
    assert!(uri.ends_with("/no-project-folder/v1"), "{problem}");
}

#[test]
fn a_project_with_nothing_stored_is_told_so() {
    let dir = tempfile::tempdir().unwrap();
    let problem = corpus_stats(dir.path(), dir.path(), &json!({}));
    let uri = problem["type"].as_str().unwrap();
    assert!(uri.ends_with("/nothing-stored/v1"), "{problem}");
    assert!(!dir.path().join("data").exists());

    // A store it shares with others can be read before it has its own.
    let shared = dir.path().join("shared.db");
    mif_store::VectorStore::open(&shared).unwrap();
    let stats = corpus_stats(dir.path(), dir.path(), &json!({"extra_db_paths": [shared]}));
    assert!(stats["type"].is_null(), "{stats}");
    assert_eq!(stats["total_count"], 0, "{stats}");
    // The project's own store is told from the shared one.
    assert!(
        stats["db"].as_str().unwrap().ends_with("vectors.db"),
        "{stats}"
    );
    assert_eq!(stats["extra_roots"].as_array().unwrap().len(), 1, "{stats}");
}
