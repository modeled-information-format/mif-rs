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
    let mut server = Command::new(env!("CARGO_BIN_EXE_mif-mcp"))
        .current_dir(project)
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
            "params": {"name": "corpus_stats", "arguments": arguments}}),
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
fn a_store_of_an_earlier_release_is_pointed_out_and_used_only_when_named() {
    let dir = tempfile::tempdir().unwrap();
    let project = dir.path().join("project");
    std::fs::create_dir_all(project.join(".mif")).unwrap();
    std::fs::write(project.join(".mif").join("vectors.db"), "").unwrap();

    let problem = corpus_stats(&project, dir.path(), &json!({}));
    let uri = problem["type"].as_str().unwrap();
    assert!(uri.ends_with("/earlier-store-unused/v1"), "{problem}");

    for arguments in [
        json!({"db_path": ".mif/vectors.db"}),
        json!({"extra_db_paths": [".mif/vectors.db"]}),
    ] {
        let stats = corpus_stats(&project, dir.path(), &arguments);
        assert_eq!(stats["db"], ".mif/vectors.db", "{stats}");
    }
}
