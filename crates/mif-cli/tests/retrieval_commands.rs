//! `mif-cli retrieval`: the global options, the errors, and the server.

#![cfg(feature = "retrieval")]
// Helpers outside a `#[test]` function are not covered by this workspace's
// allow-unwrap-in-tests setting.
#![allow(clippy::unwrap_used)]

use std::io::{BufRead as _, BufReader, Write as _};
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

use serde_json::{Value, json};

/// A bundle `kb`, and folders of its own for what the program keeps.
struct Bench {
    folder: tempfile::TempDir,
}

impl Bench {
    fn new() -> Self {
        let folder = tempfile::tempdir().unwrap();
        let bench = Self { folder };
        std::fs::create_dir(bench.kb()).unwrap();
        bench
    }

    fn at(&self, name: &str) -> PathBuf {
        self.folder.path().join(name)
    }

    fn kb(&self) -> PathBuf {
        self.at("kb")
    }

    /// `mif-cli retrieval`, which finds no folder but those of this bench.
    fn with_network(&self, arguments: &[&str]) -> Command {
        let mut program = Command::new(env!("CARGO_BIN_EXE_mif-cli"));
        program
            .arg("retrieval")
            .args(arguments)
            .env("XDG_CONFIG_HOME", self.at("config"))
            .env("XDG_DATA_HOME", self.at("data"))
            .env("XDG_CACHE_HOME", self.at("cache"));
        program
    }

    /// The same without a network: every request goes to a proxy that is not there.
    fn program(&self, arguments: &[&str]) -> Command {
        let mut program = self.with_network(arguments);
        for name in ["ALL_PROXY", "HTTPS_PROXY", "HTTP_PROXY", "NO_PROXY"] {
            program.env_remove(name).env_remove(name.to_lowercase());
        }
        // The first that the HTTP client reads. It is set last, because Windows does
        // not tell `all_proxy` from it.
        program.env("ALL_PROXY", "http://127.0.0.1:1");
        program
    }

    fn run(&self, arguments: &[&str]) -> Output {
        self.program(arguments).output().unwrap()
    }
}

fn text(path: &Path) -> &str {
    path.to_str().unwrap()
}

/// What a command that failed with `code` says. It prints no answer.
fn refused(output: &Output, code: i32) -> String {
    let said = String::from_utf8(output.stderr.clone()).unwrap();
    assert_eq!(output.status.code(), Some(code), "{said}");
    assert!(output.stdout.is_empty());
    said
}

#[test]
fn an_index_is_looked_for_where_mif_retrieval_keeps_it_or_in_data_dir() {
    let bench = Bench::new();
    let (kb, other) = (bench.kb(), bench.at("other"));
    let list = ["entities", "merges", text(&kb)];
    let said = refused(&bench.run(&list), 2);
    let kept = bench.at("data").join("mif-retrieval").join("kb-");
    let missing = |folder: &Path| format!("there is no index '{}", folder.display());
    let said_plainly = said.replace("\\\\", "\\");
    assert!(said_plainly.contains(&missing(&kept)), "{said}");

    let given = [&list[..], &["--data-dir", text(&other)]].concat();
    let said = refused(&bench.run(&given), 2);
    let said_plainly = said.replace("\\\\", "\\");
    assert!(
        said_plainly.contains(&missing(&other.join("kb-"))),
        "{said}"
    );
}

#[test]
fn an_error_is_written_as_the_format_says() {
    let bench = Bench::new();
    let kb = bench.kb();
    let of = |format: &[&str]| {
        let list = [&["entities", "merges", text(&kb)], format].concat();
        refused(&bench.run(&list), 2)
    };
    // Standard error is no terminal here, so JSON is the default.
    for said in [of(&[]), of(&["--format", "json"])] {
        let problem: Value = serde_json::from_str(&said).unwrap();
        let address = problem["type"].as_str().unwrap();
        assert!(
            address.ends_with("/mif-retrieval-commands-invalid-config/v1"),
            "{address}"
        );
        assert_eq!(problem["exit_code"], 2);
    }
    assert!(of(&["--format", "pretty"]).starts_with("Error: "));
    // The evaluation is in the program `mif-retrieval` only.
    refused(&bench.run(&["eval"]), 2);
}

/// The folder has a model of an invented commit that cannot be read. Without the
/// option, the program looks in the empty `cache`, and then asks the network.
#[test]
fn the_model_is_looked_for_in_cache_dir() {
    let bench = Bench::new();
    let (kb, given) = (bench.kb(), bench.at("given"));
    let commit = "00000000000000000000000000000000000000aa";
    let model = given.join("models/models--sentence-transformers--all-MiniLM-L6-v2");
    let files = model.join("snapshots").join(commit);
    std::fs::create_dir_all(&files).unwrap();
    std::fs::create_dir_all(model.join("refs")).unwrap();
    std::fs::write(model.join("refs/main"), commit).unwrap();
    for name in ["config.json", "tokenizer.json", "model.safetensors"] {
        std::fs::write(files.join(name), "{}").unwrap();
    }
    let index = ["index", text(&kb), "--log-level", "off"];
    let said = refused(&bench.run(&index), 2);
    assert!(said.contains("cannot fetch"), "{said}");
    let given = [&index[..], &["--cache-dir", text(&given)]].concat();
    let said = refused(&bench.run(&given), 2);
    assert!(said.contains("failed to parse model config"), "{said}");
}

/// Every command answers as the global options say, and the server writes
/// nothing but its messages on standard output.
#[test]
#[ignore = "loads the embedding model"]
fn a_bundle_is_indexed_searched_and_served() {
    let bench = Bench::new();
    let kb = bench.kb();
    let document = "---\nid: 00000000-0000-4000-8000-000000000001\ntype: semantic\n\
                    created: 2026-01-01T00:00:00Z\ntitle: Pump\n---\n\n# Pump\n\nIt is new.\n";
    std::fs::write(kb.join("pump.md"), document).unwrap();
    let cache = mif_core::Folders::load().unwrap().cache.unwrap();
    let given = [
        "--data-dir",
        text(&bench.at("other")),
        "--cache-dir",
        text(&cache),
    ]
    .map(ToString::to_string);
    let program = |arguments: &[&str]| {
        let mut program = bench.with_network(arguments);
        program.args(&given);
        program
    };
    let answer = |arguments: &[&str]| {
        let output = program(arguments).output().unwrap();
        let said = String::from_utf8_lossy(&output.stderr);
        assert!(output.status.success(), "{said}");
        String::from_utf8(output.stdout).unwrap()
    };

    let commands: [&[&str]; 5] = [
        &["index", text(&kb), "--log-level", "off"],
        &["search", text(&kb), "Is the pump new?"],
        &["impact", text(&kb), "Pump"],
        &["gaps", text(&kb)],
        &["entities", "merges", text(&kb)],
    ];
    for command in commands {
        let plain = answer(command);
        assert!(serde_json::from_str::<Value>(&plain).is_err(), "{plain}");
        assert!(
            plain.ends_with('\n') && !plain.ends_with("\n\n"),
            "{plain:?}"
        );
        // The two differ only in when the answer was made.
        let fields = |asked: &[&str]| {
            let text = answer(&[command, asked].concat());
            let json: serde_json::Map<String, Value> = serde_json::from_str(&text).unwrap();
            json.keys().cloned().collect::<Vec<_>>()
        };
        assert_eq!(fields(&["--format", "json"]), fields(&["--json"]));
    }
    let indexes = std::fs::read_dir(bench.at("other")).unwrap();
    assert!(indexes.count() > 0 && !bench.at("data").exists());

    let mut server = program(&["serve", text(&kb), "--stdio"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let messages = [
        json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {
            "protocolVersion": "2025-06-18", "capabilities": {},
            "clientInfo": {"name": "test", "version": "0"}}}),
        json!({"jsonrpc": "2.0", "method": "notifications/initialized"}),
        json!({"jsonrpc": "2.0", "id": 2, "method": "tools/call", "params": {
            "name": "mif_retrieval_get_concept", "arguments": {"concept": "Pump"}}}),
    ];
    let mut input = server.stdin.take().unwrap();
    for message in messages {
        writeln!(input, "{message}").unwrap();
    }
    let output = BufReader::new(server.stdout.take().unwrap());
    let mut lines = output.lines().map(|line| {
        let line = line.unwrap();
        serde_json::from_str::<Value>(&line).expect("a message, and nothing else")
    });
    assert_eq!(lines.next().unwrap()["id"], 1);
    let called = lines.next().unwrap();
    assert!(called["result"].to_string().contains("Pump"), "{called}");
    // Without a client, the server ends, and says nothing more.
    drop(input);
    assert_eq!(lines.count(), 0);
    assert!(server.wait().unwrap().success());
}
