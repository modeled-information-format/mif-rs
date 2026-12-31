//! A short name that is the whole title of one document, and a part of the
//! titles of others.

use std::collections::BTreeSet;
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
        let (title, more) = title.split_once('\n').unwrap_or((title, ""));
        let text = format!(
            "---\n{more}\nid: {}\ntype: semantic\ncreated: 2026-01-01T00:00:00Z\ntitle: {title}\n\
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

/// What a search says that the question `query` names, and leads to.
fn asked(engine: &Engine, query: &str) -> (Vec<(String, String)>, Vec<String>, Value) {
    let answer = call(engine, "search", json!({"query": query}));
    let text = |value: &Value| value.as_str().unwrap_or_default().to_string();
    let names = answer["untrusted"]["question"]["names"].as_array();
    let names = names.into_iter().flatten();
    let names = names.map(|n| (text(&n["title"]), text(&n["matched"])));
    let better = answer["better_asked"].as_array().into_iter().flatten();
    let ids = ["concept", "from", "to"];
    let ids = better.flat_map(|to| ids.map(|key| text(&to["arguments"][key])));
    let ids = ids.filter(|id| !id.is_empty());
    let pairs = answer["untrusted"]["question"]["pairs"].clone();
    (names.collect(), ids.collect(), pairs)
}

#[test]
fn what_joins_two_is_told_of_the_namesake_that_is_meant() {
    let engine = people("pairs");
    let (_, _, pairs) = asked(&engine, "How does Ada know Ben Ortiz?");
    let pair = &pairs[0];
    let ends: BTreeSet<_> = [&pair["from"], &pair["to"]].map(Value::to_string).into();
    assert_eq!(
        ends,
        [json!(id(0)), json!(id(1))].map(|id| id.to_string()).into()
    );
    assert_eq!(pair["hops"], 1, "{pairs}");
}

/// The alias of a document says nothing of those that have its title in theirs.
#[test]
fn a_document_that_is_found_by_an_alias_has_no_namesakes() {
    let engine = bundle(
        "alias",
        &[
            ("Pump\naliases: [Quillon]", "pump", None),
            ("Pump house roof", "roof", Some(2)),
            ("Yard", "place", None),
        ],
    );
    let (names, better, _) = asked(&engine, "What is Quillon for?");
    assert!(
        names.contains(&("Pump".to_string(), "name".to_string())),
        "{names:?}"
    );
    assert!(names.iter().all(|(_, how)| how != "part"), "{names:?}");
    assert!(
        better.contains(&id(0)) && !better.contains(&id(1)),
        "{better:?}"
    );
}

#[test]
fn one_of_two_namesakes_is_not_taken_because_the_question_names_the_other() {
    let engine = bundle(
        "two",
        &[
            ("Ada", "pronunciation", None),
            ("Ada Lovell", "person", Some(3)),
            ("Ada Byron", "person", Some(3)),
            ("Yard", "place", None),
        ],
    );
    let (_, better, _) = asked(&engine, "What did Ada Lovell say when Ada left?");
    assert!(
        better.contains(&id(1)) && !better.contains(&id(2)),
        "{better:?}"
    );
}

#[test]
fn a_namesake_is_named_right_after_the_document_that_it_may_replace() {
    let engine = bundle(
        "four",
        &[
            ("Ada", "pronunciation", None),
            ("Ada Lovell", "person", Some(2)),
            ("North Yard", "place", None),
            ("South Yard", "place", None),
            ("West Yard", "place", None),
        ],
    );
    let query = "Did Ada see the North Yard, the South Yard, and the West Yard?";
    let (names, _, _) = asked(&engine, query);
    let place = |title: &str| names.iter().position(|(name, _)| name == title);
    assert_eq!(
        place("Ada Lovell"),
        place("Ada").map(|at| at + 1),
        "{names:?}"
    );
    // The four that the question names, and the one that may be meant.
    assert_eq!(names.len(), 5, "{names:?}");
}

#[test]
fn a_relationship_that_has_ended_makes_nobody_the_one_that_is_meant() {
    let engine = bundle(
        "ended",
        &[
            ("Ada", "pronunciation", Some(3)),
            ("Ada Lovell", "person", Some(2)),
            ("Yard", "place", None),
            (
                "Old Yard\ntemporal: {validUntil: 2020-01-01T00:00:00Z}",
                "place",
                None,
            ),
        ],
    );
    let (names, better, _) = asked(&engine, "Who does Ada know?");
    assert!(
        names.contains(&("Ada Lovell".to_string(), "part".to_string())),
        "{names:?}"
    );
    assert_eq!(better, [id(1)]);
}

#[test]
fn a_document_and_its_namesake_are_two_when_the_question_names_both() {
    let engine = bundle(
        "both",
        &[
            ("Pump", "word", None),
            ("Pump house", "place", Some(2)),
            ("Yard", "place", None),
        ],
    );
    let query = "How does the Pump relate to the Pump house?";
    let (_, better, pairs) = asked(&engine, query);
    assert!(
        better.contains(&id(0)) && better.contains(&id(1)),
        "{better:?}"
    );
    assert_eq!(pairs.as_array().map(Vec::len), Some(1), "{pairs}");
    // Without the longer title around it, the short one is not in this one.
    let (_, better, _) = asked(&engine, "What is the Pump house for?");
    assert!(!better.contains(&id(0)), "{better:?}");
}

#[test]
fn what_joins_two_is_told_once() {
    let engine = bundle(
        "once",
        &[
            ("Adah", "pronunciation", None),
            ("Adah Lovell", "person", Some(2)),
            ("North Yard", "place", None),
            ("Lovell", "pronunciation", None),
        ],
    );
    let query = "Did Adah leave the North Yard to the Lovell family?";
    let (_, _, pairs) = asked(&engine, query);
    let ends = |pair: &Value| -> BTreeSet<String> {
        [&pair["from"], &pair["to"]].map(Value::to_string).into()
    };
    let pairs = pairs.as_array().unwrap();
    let different: BTreeSet<_> = pairs.iter().map(ends).collect();
    assert_eq!((different.len(), pairs.len()), (1, 1), "{pairs:?}");
}

#[test]
fn a_document_that_has_ended_is_not_the_one_that_is_meant() {
    let engine = bundle(
        "lapsed",
        &[
            ("Pump", "word", None),
            (
                "Pump 2019 edition\ntemporal: {validUntil: 2020-01-01T00:00:00Z}",
                "pump",
                Some(2),
            ),
            ("Yard", "place", None),
        ],
    );
    let (names, better, _) = asked(&engine, "What is the Pump for?");
    assert!(names.iter().all(|(_, how)| how != "part"), "{names:?}");
    assert!(
        better.contains(&id(0)) && !better.contains(&id(1)),
        "{better:?}"
    );
}

#[test]
fn a_name_in_two_spellings_lists_the_others_once() {
    let engine = people("spellings");
    let arguments = json!({"concepts": ["Ada"], "about": "ada"});
    let answer = call(&engine, "read_concepts", arguments);
    let also = &answer["untrusted"]["also_named"];
    assert_eq!(also.as_array().map(Vec::len), Some(1), "{answer}");
}

#[test]
fn a_refusal_and_a_prompt_name_the_others_too() {
    let engine = people("refusal");
    let arguments = json!({"concept": "Ada", "section": "Career"});
    let arguments = serde_json::from_value(arguments).unwrap();
    let refusal = engine.call("mif_retrieval_get_concept", arguments, &());
    let untrusted = refusal.unwrap_err().untrusted.unwrap();
    assert_eq!(untrusted["also_named"][0]["others"][0]["id"], id(0));
    assert!(untrusted["headings"].is_array(), "{untrusted}");

    let prompt = |name: &str| {
        let arguments = serde_json::from_value(json!({"concept": name})).unwrap();
        let filled = engine.prompt("trace_impact", &arguments, &()).unwrap();
        serde_json::to_value(filled).unwrap()["messages"].clone()
    };
    let messages = prompt("Ada");
    let last = messages.as_array().unwrap().last().unwrap();
    let said = last["content"]["text"].as_str().unwrap();
    let (_, others) = said.split_once("ask which one is: ").unwrap();
    let others: Value = serde_json::from_str(others).unwrap();
    assert_eq!(others["untrusted"]["also_named"][0]["taken_for"], id(2));
    assert!(
        last["content"]["text"].as_str().unwrap().contains(&id(0)),
        "{messages}"
    );
    assert_eq!(prompt("Ada Lovell").as_array().map(Vec::len), Some(2));
}

/// The short title of one is an alias of the other, so the search links both.
#[test]
fn a_namesake_with_the_short_name_as_alias_is_the_one_that_is_meant() {
    let engine = bundle(
        "same-alias",
        &[
            ("Ada", "pronunciation", None),
            ("Ada Lovell\naliases: [Ada, Countess]", "person", Some(2)),
            ("Yard", "place", None),
        ],
    );
    let (names, better, _) = asked(&engine, "Who does Ada know?");
    assert_eq!(names.len(), 2, "{names:?}");
    assert_eq!(better, [id(1)]);
    // By another name of its own it is named beside the short title.
    let (_, better, _) = asked(&engine, "How do you say Ada, as in the Countess?");
    assert!(better.contains(&id(0)), "{better:?}");
}

#[test]
fn a_title_inside_a_longer_one_is_not_what_the_question_names() {
    let engine = bundle(
        "inside",
        &[
            ("Ada\naliases: [Pronunciation guide]", "pronunciation", None),
            ("Ada Lovell", "person", Some(3)),
            ("Ada Lovell House", "place", Some(3)),
            ("Yard", "place", Some(1)),
        ],
    );
    let query = "Does the pronunciation guide cover Ada Lovell House?";
    let (_, better, _) = asked(&engine, query);
    assert!(
        better.contains(&id(2)) && !better.contains(&id(1)),
        "{better:?}"
    );
}

#[test]
fn a_short_title_is_found_with_other_punctuation() {
    let engine = bundle(
        "punctuation",
        &[
            ("Scout-Worker", "word", None),
            ("Scout-Worker pattern", "pattern", Some(2)),
            ("Yard", "place", None),
        ],
    );
    let (names, better, _) = asked(&engine, "What does the scout worker do?");
    assert!(names.iter().any(|(_, how)| how == "part"), "{names:?}");
    assert_eq!(better, [id(1)]);
}

#[test]
fn a_symbol_in_a_title_tells_it_from_another() {
    let engine = bundle(
        "symbols",
        &[
            ("C", "language", None),
            ("C++", "language", None),
            ("C++ guide", "guide", Some(1)),
        ],
    );
    let (names, _, _) = asked(&engine, "What is C?");
    assert!(names.iter().all(|(_, how)| how != "part"), "{names:?}");
}

#[test]
fn a_symbol_inside_a_title_only_parts_its_words() {
    for (name, short, long, query) in [
        (
            "plus",
            "Scout+Worker",
            "Scout+Worker pattern",
            "What does the scout worker do?",
        ),
        (
            "half",
            "Scout",
            "Scout+Worker pattern",
            "What does the scout do?",
        ),
        ("same", "C++", "C++ guide\naliases: [C++]", "What is C++?"),
    ] {
        let documents = [
            (short, "word", None),
            (long, "pattern", Some(2)),
            ("Yard", "place", None),
        ];
        let (names, better, _) = asked(&bundle(name, &documents), query);
        assert_eq!(better, [id(1)], "{query} {names:?}");
    }
}

#[test]
fn another_document_with_the_very_title_is_meant_before_a_longer_one() {
    let engine = bundle(
        "twins",
        &[
            ("Ada", "pronunciation", None),
            ("Ada", "person", Some(3)),
            ("Ada Lovell", "person", Some(3)),
            ("Yard", "place", None),
        ],
    );
    let (names, better, _) = asked(&engine, "Who does Ada know?");
    assert!(better.contains(&id(1)), "{names:?} {better:?}");
    assert!(!better.contains(&id(2)), "{names:?} {better:?}");
}

#[test]
fn an_empty_document_with_the_very_title_is_not_meant() {
    let engine = bundle(
        "empty-twins",
        &[
            ("Ada", "pronunciation", None),
            ("Ada", "stub", None),
            ("Ada Lovell", "person", Some(3)),
            ("Yard", "place", None),
        ],
    );
    let (names, better, _) = asked(&engine, "Who does Ada know?");
    assert_eq!(better, [id(2)], "{names:?}");
}
