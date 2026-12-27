//! What the command does when the reader of its output has gone.

// Helpers outside a `#[test]` function are not covered by this workspace's
// allow-unwrap-in-tests setting.
#![allow(clippy::unwrap_used, clippy::print_stderr)]

use std::path::Path;
use std::process::{Command, Output};

/// Runs the command with an output that nobody reads any more.
fn unread(args: &[&Path]) -> Output {
    let (reader, writer) = std::io::pipe().unwrap();
    drop(reader);
    Command::new(env!("CARGO_BIN_EXE_mif-cli"))
        .args(args)
        .stdout(writer)
        .output()
        .unwrap()
}

fn write_document(file: &Path, name: &str) {
    let id = mif_core::concept_uuid(name);
    let text = format!(
        "---\nid: {id}\ntype: semantic\ncreated: 2026-01-01T00:00:00Z\n---\n\nBody of {name}.\n"
    );
    std::fs::write(file, text).unwrap();
}

#[test]
fn a_reader_that_has_gone_does_not_crash_the_command() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("a.md");
    write_document(&file, "a");
    let output = unread(&["validate".as_ref(), &file]);
    let said = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{said}");
    assert_eq!(said, "");
}

#[test]
fn an_ingest_goes_on_when_its_reader_has_gone() {
    let dir = tempfile::tempdir().unwrap();
    let docs = dir.path().join("docs");
    std::fs::create_dir(&docs).unwrap();
    write_document(&docs.join("a.md"), "a");
    write_document(&docs.join("b.md"), "b");
    let db_path = dir.path().join("vectors.db");
    let output = unread(&["ingest".as_ref(), &docs, "--db-path".as_ref(), &db_path]);
    let said = String::from_utf8_lossy(&output.stderr);
    if [
        "failed to fetch",
        "no home folder is known",
        "Hugging Face Hub client",
    ]
    .iter()
    .any(|reason| said.contains(reason))
    {
        assert_ne!(
            std::env::var("MIF_MODEL_REQUIRED").as_deref(),
            Ok("1"),
            "the embedding model is required and could not be loaded: {said}"
        );
        eprintln!("skipped, the model is not available: {said}");
        return;
    }
    assert!(output.status.success(), "{said}");
    let store = mif_store::VectorStore::open_existing(&db_path).unwrap();
    assert_eq!(store.count().unwrap(), 2);
}
