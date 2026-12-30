//! A short name that is the whole title of one document, and a part of the
//! titles of others.

use std::path::{Path, PathBuf};

use mif_retrieval_mcp::Engine;
use serde_json::{Value, json};

use crate::support::{build_with, engine};

fn id(n: usize) -> String {
    format!("urn:mif:00000000-0000-4000-8000-{n:012}")
}

/// An engine for a bundle of documents, each with its title, its entity type,
/// and the document that it knows.
fn bundle(name: &str, documents: &[(&str, &str, Option<usize>)]) -> Engine {
    let root: PathBuf = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("namesakes-{name}"));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("bundle")).unwrap();
    for (n, (title, entity, knows)) in documents.iter().enumerate() {
        let knows = knows.map_or_else(String::new, |other| {
            format!(
                "relationships:\n  - type: knows\n    target: {}\n",
                id(other)
            )
        });
        let text = format!(
            "---\nid: {}\ntype: semantic\ncreated: 2026-01-01T00:00:00Z\ntitle: {title}\n\
             entity:\n  name: {title}\n  entity_type: {entity}\n{knows}---\n\n# {title}\n\n\
             A record of the harbor.\n",
            id(n).trim_start_matches("urn:mif:")
        );
        std::fs::write(root.join(format!("bundle/d{n}.md")), text).unwrap();
    }
    let file = root.join("index.db");
    build_with(&file, &root.join("bundle"), "default = \"local/open\"\n").unwrap();
    engine(&file, &["local/open"], |_| {}).unwrap()
}

/// The bundle of the report: two people who know each other, and how the first
/// name of one is said.
fn people(name: &str) -> Engine {
    let documents = [
        ("Ada Lovell", "person", Some(1)),
        ("Ben Ortiz", "person", Some(0)),
        ("Ada", "pronunciation", None),
    ];
    bundle(name, &documents)
}

fn call(engine: &Engine, tool: &str, arguments: Value) -> Value {
    let arguments = serde_json::from_value(arguments).unwrap();
    engine
        .call(&format!("mif_retrieval_{tool}"), arguments, &())
        .unwrap()
}

#[test]
fn a_name_taken_for_one_document_lists_the_others_that_have_it() {
    let engine = people("tools");
    let calls = [
        ("list_relationships", json!({"concept": "Ada"})),
        ("get_concept", json!({"concept": "ada"})),
        ("read_concepts", json!({"concepts": ["Ada", "Ada"]})),
        ("trace_impact", json!({"concept": "Ada"})),
        ("find_path", json!({"from": "Ada", "to": "Ben Ortiz"})),
        ("search", json!({"similar_to": "Ada"})),
    ];
    for (tool, arguments) in calls {
        let answer = call(&engine, tool, arguments);
        let also = &answer["untrusted"]["also_named"];
        assert_eq!(also.as_array().map(Vec::len), Some(1), "{tool}: {answer}");
        assert_eq!(also[0]["taken_for"], id(2), "{tool}");
        assert_eq!(also[0]["others"][0]["id"], id(0), "{tool}");
        assert_eq!(also[0]["others_total"], 1, "{tool}");
    }
}

#[test]
fn a_name_that_no_other_title_has_lists_nothing() {
    let engine = people("alone");
    for concept in ["Ada Lovell".to_string(), "Ben Ortiz".to_string(), id(2)] {
        let answer = call(&engine, "list_relationships", json!({"concept": concept}));
        assert!(answer["untrusted"].get("also_named").is_none(), "{answer}");
    }
    // "Ada" is not a word of "Adamant".
    let engine = bundle(
        "words",
        &[("Ada", "person", None), ("Adamant", "rock", None)],
    );
    let answer = call(&engine, "list_relationships", json!({"concept": "Ada"}));
    assert!(answer["untrusted"].get("also_named").is_none(), "{answer}");
}

#[test]
fn a_search_leads_to_the_namesake_that_has_relationships() {
    let engine = people("search");
    let answer = call(&engine, "search", json!({"query": "Who does Ada know?"}));
    let names = answer["untrusted"]["question"]["names"].as_array().unwrap();
    let how: Vec<_> = names.iter().map(|n| (&n["title"], &n["matched"])).collect();
    assert_eq!(
        how,
        [
            (&json!("Ada"), &json!("name")),
            (&json!("Ada Lovell"), &json!("part")),
        ]
    );
    let better = answer["better_asked"].as_array().unwrap();
    assert_eq!(better.len(), 1, "{answer}");
    assert_eq!(better[0]["arguments"]["concept"], id(0));
}

#[test]
fn of_several_namesakes_none_is_taken_and_at_most_five_are_listed() {
    let mut documents = vec![("Pump", "word", None), ("Yard", "place", None)];
    let pumps = [
        "Pump 1 west",
        "Pump 2 west",
        "Pump 3 west",
        "Pump 4 west",
        "Pump 5 west",
        "Pump 6 west",
    ];
    documents.extend(pumps.map(|title| (title, "pump", Some(1))));
    let engine = bundle("several", &documents);
    let answer = call(&engine, "list_relationships", json!({"concept": "Pump"}));
    let also = &answer["untrusted"]["also_named"][0];
    assert_eq!(also["others"].as_array().map(Vec::len), Some(5));
    assert_eq!(also["others_total"], 6);
    let answer = call(&engine, "search", json!({"query": "Where is the Pump?"}));
    assert_eq!(
        answer["better_asked"][0]["arguments"]["concept"],
        id(0),
        "{answer}"
    );
}
