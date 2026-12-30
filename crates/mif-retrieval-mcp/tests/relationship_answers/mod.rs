//! The exact answers about the small bundle of `fixtures/relationship-answers`.
//!
//! Each case is a tool, its arguments, and the whole answer. A case whose answer the
//! server does not give yet is in `pending.txt`, and fails the run once it passes.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use mif_retrieval_core::Instant;
use mif_retrieval_ingest::{Build, Ontologies};
use serde_json::Value;

use crate::support::{build_at, engine_at, fixtures};

/// When the index is built, and a week later, when it is asked.
const BUILT: &str = "2026-03-01T06:00:00Z";
const ASKED: &str = "2026-03-08T06:00:00Z";
const SCOPES: &str = "default = \"local/all\"\n";

fn folder() -> PathBuf {
    fixtures().join("relationship-answers")
}

fn built(name: &str) -> (PathBuf, Build) {
    let out = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("answers-{name}"));
    let _ = std::fs::remove_dir_all(&out);
    std::fs::create_dir_all(&out).unwrap();
    let (file, root) = (out.join("index.db"), folder().join("bundle"));
    let ontologies = Ontologies::of_bundle(&root).unwrap();
    let at = Instant::parse(BUILT).unwrap();
    let build = build_at(&file, &root, SCOPES, ontologies, at).unwrap();
    (file, build)
}

/// Every case by name: its call, or none for the notices of the build, and its answer.
fn cases() -> BTreeMap<String, Value> {
    let files = std::fs::read_dir(folder().join("cases")).unwrap();
    let read = |file: std::io::Result<std::fs::DirEntry>| {
        let path = file.unwrap().path();
        let case = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        let name = path.file_stem().unwrap().to_str().unwrap().to_string();
        (name, case)
    };
    files.map(read).collect()
}

#[test]
fn every_case_that_is_not_pending_passes_and_no_pending_one_does() {
    let (file, build) = built("cases");
    let now = Some(Instant::parse(ASKED).unwrap());
    let engine = engine_at(&file, &["local/all"], now, |_| {}).unwrap();
    let pending = std::fs::read_to_string(folder().join("pending.txt")).unwrap();
    let pending: BTreeSet<&str> = pending.lines().collect();
    let cases = cases();
    assert!(cases.len() >= 10, "{}", cases.len());
    let mut wrong = Vec::new();
    for (name, case) in &cases {
        let given = match case["tool"].as_str() {
            None => serde_json::to_value(&build.report.notices).unwrap(),
            Some(tool) => {
                let arguments = case["arguments"].as_object().unwrap().clone();
                match engine.call(&format!("mif_retrieval_{tool}"), arguments, &()) {
                    Ok(answer) => answer,
                    Err(refusal) => serde_json::to_value(&*refusal.problem).unwrap(),
                }
            },
        };
        let passes = given == case["answer"];
        if passes == pending.contains(name.as_str()) {
            let given = serde_json::to_string_pretty(&given).unwrap();
            wrong.push(format!("{name}: passes is {passes}, given:\n{given}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n\n"));
    let unknown: Vec<_> = pending
        .iter()
        .filter(|p| !cases.contains_key(**p))
        .collect();
    assert!(unknown.is_empty(), "pending, but no case: {unknown:?}");
}
