//! Links to entities: to those that a document defines, and to those that have
//! only a record in `.mif/entities/`.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use mif_retrieval_core::{Evidence, Merge, MergeStatus, Principal};
use mif_retrieval_mcp::{Engine, Refusal};
use mif_retrieval_store::Index;
use serde_json::{Value, json};

use crate::support::{build_with, engine};

const OPEN: &str = "local/open";
const BOARD: &str = "local/board";
const RULES: &str = "default = \"local/open\"\n\
    [[rules]]\npath = \"board/**\"\nscope = \"local/board\"\n\
    [[rules]]\npath = \".mif/entities/board/**\"\nscope = \"local/board\"\n";

fn id(n: usize) -> String {
    format!("urn:mif:00000000-0000-4000-8000-{n:012}")
}

/// A bundle whose documents link to the entities `targets`, one each.
struct Bundle(PathBuf);

impl Bundle {
    fn new(name: &str, targets: &[&str]) -> Self {
        let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("entities-{name}"));
        let _ = std::fs::remove_dir_all(&root);
        let this = Self(root);
        for (n, target) in targets.iter().enumerate() {
            let relationship = format!("relationships:\n  - type: uses\n    target: {target}\n");
            this.document(&format!("d{n}.md"), n, &relationship);
        }
        this
    }

    fn file(&self, path: &str, text: &str) {
        let path = self.0.join("bundle").join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    fn document(&self, path: &str, n: usize, more: &str) {
        let id = id(n);
        let text = format!(
            "---\nid: {}\ntype: semantic\ncreated: 2026-01-01T00:00:00Z\ntitle: Document {n}\n\
             {more}---\n\n# Document {n}\n\nIt is about seeds.\n",
            id.trim_start_matches("urn:mif:")
        );
        self.file(path, &text);
    }

    fn defining(&self, path: &str, n: usize, urn: &str) {
        let entity = format!("entity:\n  name: Oak\n  entity_type: tree\n  entity_id: {urn}\n");
        self.document(path, n, &entity);
    }

    fn index(&self) -> PathBuf {
        let file = self.0.join("index.db");
        build_with(&file, &self.0.join("bundle"), RULES).unwrap();
        file
    }
}

fn call(engine: &Engine, tool: &str, arguments: Value) -> Result<Value, Refusal> {
    let arguments = serde_json::from_value(arguments).unwrap();
    engine.call(&format!("mif_retrieval_{tool}"), arguments, &())
}

fn as_one(file: &Path, scopes: &[&str]) -> Engine {
    engine(file, scopes, |_| {}).unwrap()
}

fn first_link(engine: &Engine, n: usize) -> Value {
    let found = call(engine, "list_relationships", json!({"concept": id(n)})).unwrap();
    found["untrusted"]["relationships"][0].clone()
}

const ADA: &str = "id: ada\ntype: Person\nname: Ada\naliases: [Countess]\n";

#[test]
fn a_link_to_an_entity_with_a_record_says_what_the_entity_is() {
    let bundle = Bundle::new(
        "record",
        &["urn:mif:entity:person:ada", "urn:mif:entity:person:bob"],
    );
    bundle.file(".mif/entities/ada.yaml", ADA);
    let engine = as_one(&bundle.index(), &[OPEN]);

    let link = first_link(&engine, 0);
    assert_eq!(link["target"], "urn:mif:entity:person:ada");
    assert_eq!(link["entity"]["name"], "Ada");
    assert_eq!(link["entity"]["path"], ".mif/entities/ada.yaml");
    let none = first_link(&engine, 1);
    assert_eq!(none["target"], "urn:mif:entity:person:bob");
    assert!(none.get("entity").is_none(), "{none}");
}

/// A question that names what a document defines means the document, whatever
/// form its `entity_id` has.
#[test]
fn a_question_finds_a_document_by_the_name_of_what_it_defines() {
    for (name, entity_id) in [
        ("named-short", "OAK-1"),
        ("named-whole", "urn:mif:entity:tree:OAK-1"),
        ("named-other", "https://example.org/oak"),
    ] {
        let bundle = Bundle::new(name, &[&id(9), &id(9), "/d1.md"]);
        bundle.defining("oak.md", 9, entity_id);
        let engine = as_one(&bundle.index(), &[OPEN]);
        let search = |text: &str| {
            let asked = json!({"query": text, "limit": 3});
            call(&engine, "search", asked).unwrap()
        };
        let found = search("What uses Oak?");
        assert_eq!(found["mode"], "graph", "{name}: {found}");
        let question = &found["untrusted"]["question"]["names"][0];
        assert_eq!(question["id"], id(9), "{name}: {found}");
        let results = found["untrusted"]["results"].as_array().unwrap();
        let results: BTreeSet<&str> = results.iter().filter_map(|r| r["id"].as_str()).collect();
        let expected = [id(0), id(1), id(9)];
        assert_eq!(
            results,
            expected.iter().map(String::as_str).collect(),
            "{name}"
        );
        // Two documents define it: none of them is it.
        bundle.defining("oak-2.md", 8, entity_id);
        let engine = as_one(&bundle.index(), &[OPEN]);
        let found = call(&engine, "search", json!({"query": "What uses Oak?"})).unwrap();
        // Unless it has no identifier of its own, and each stands for itself.
        let names = found["untrusted"].get("question");
        assert_eq!(names.is_some(), name == "named-other", "{name}: {found}");
    }
}

#[test]
fn a_document_keeps_its_name_when_another_has_its_identifier_for_its_entity() {
    let bundle = Bundle::new("named-copy", &["/d1.md", "/d0.md"]);
    bundle.defining("copy.md", 9, &id(1));
    let engine = as_one(&bundle.index(), &[OPEN]);
    let found = call(&engine, "search", json!({"query": "What uses Document 1?"})).unwrap();
    let names = &found["untrusted"]["question"]["names"];
    assert_eq!(names[0]["id"], id(1), "{found}");
    assert_eq!(names.as_array().unwrap().len(), 1, "{found}");
}

#[test]
fn the_identifier_of_an_entity_reads_its_record_and_lists_what_links_to_it() {
    let ada = "urn:mif:entity:person:ada";
    let bundle = Bundle::new("read", &[ada, "URN:MIF:entity:person:ada"]);
    bundle.file(".mif/entities/ada.yaml", ADA);
    let engine = as_one(&bundle.index(), &[OPEN]);

    let read = call(&engine, "get_concept", json!({"concept": ada})).unwrap();
    let entity = &read["untrusted"]["entity"];
    assert!(read["untrusted"].get("concept").is_none(), "{read}");
    assert_eq!(entity["aliases"], json!(["Countess"]));
    assert_eq!(entity["declared_to"], json!({"uses": 2}));
    let text = entity["text"].as_str().unwrap();
    assert!(text.starts_with("<retrieved-content entity=\""), "{text}");
    assert!(text.contains("id: ada"), "{text}");
    let changed = json!({"concept": ada, "revision": "0"});
    let changed = call(&engine, "get_concept", changed).unwrap_err();
    assert_eq!(changed.problem.status, 409);

    let listed = call(&engine, "list_relationships", json!({"concept": ada})).unwrap();
    assert_eq!(listed["total"], 2);
    let from = |n: usize| listed["untrusted"]["relationships"][n]["to"]["id"].clone();
    assert_eq!([from(0), from(1)], [json!(id(0)), json!(id(1))]);
    let page = json!({"concept": ada, "limit": 1});
    let page = call(&engine, "list_relationships", page).unwrap();
    assert_eq!(
        (&page["total"], &page["next_offset"]),
        (&json!(2), &json!(1))
    );
    let out = json!({"concept": ada, "direction": "outgoing"});
    let out = call(&engine, "list_relationships", out).unwrap();
    assert_eq!(out["total"], 0);

    // A record has none of the parts that a document has.
    let parts = json!({"concept": ada, "include": ["citations"]});
    let problem = call(&engine, "get_concept", parts).unwrap_err().problem;
    assert_eq!(problem.status, 400);
    assert!(problem.detail.contains("`include`"), "{}", problem.detail);

    // The other tools are about documents, and say what to do instead.
    for (tool, arguments) in [
        ("list_relationships", json!({"concept": ada, "depth": 2})),
        ("trace_impact", json!({"concept": ada})),
        ("find_path", json!({"from": ada, "to": id(0)})),
    ] {
        let problem = call(&engine, tool, arguments).unwrap_err().problem;
        assert_eq!(problem.status, 400, "{tool}");
        assert!(problem.detail.contains("get_concept"), "{}", problem.detail);
    }
}

#[test]
fn a_link_to_an_entity_leads_to_the_document_that_defines_it() {
    let oak = "urn:mif:entity:tree:oak";
    let bundle = Bundle::new("defined", &[oak]);
    bundle.defining("oak.md", 7, oak);
    let engine = as_one(&bundle.index(), &[OPEN]);

    let link = first_link(&engine, 0);
    assert_eq!(link["to"]["id"], id(7));
    assert!(link.get("target").is_none(), "{link}");
    let read = call(&engine, "get_concept", json!({"concept": oak})).unwrap();
    assert_eq!(read["untrusted"]["concept"]["id"], id(7));
    let path = json!({"from": id(0), "to": oak});
    assert_eq!(call(&engine, "find_path", path).unwrap()["hops"], 1);
}

#[test]
fn what_describes_a_hidden_entity_is_not_told_from_what_is_missing() {
    let (ada, oak, none) = (
        "urn:mif:entity:person:ada",
        "urn:mif:entity:tree:oak",
        "urn:mif:entity:tree:elm",
    );
    let bundle = Bundle::new("hidden", &[ada, oak, none]);
    bundle.file(".mif/entities/board/ada.yaml", ADA);
    bundle.defining("board/oak.md", 7, oak);
    let file = bundle.index();
    let engine = as_one(&file, &[OPEN]);
    for (n, urn) in [ada, oak, none].into_iter().enumerate() {
        let link = first_link(&engine, n);
        let fields: Vec<&String> = link.as_object().unwrap().keys().collect();
        assert_eq!(
            fields,
            ["hop", "from", "type", "direction", "target", "strength"]
        );
        assert_eq!(link["target"], urn);
        for tool in ["get_concept", "list_relationships"] {
            let problem = call(&engine, tool, json!({"concept": urn}))
                .unwrap_err()
                .problem;
            assert_eq!(problem.status, 404, "{tool} {urn}");
            assert!(problem.detail.contains(urn) && !problem.detail.contains("board"));
        }
    }
    let engine = as_one(&file, &[OPEN, BOARD]);
    assert_eq!(first_link(&engine, 0)["entity"]["name"], "Ada");
    assert_eq!(first_link(&engine, 1)["to"]["id"], id(7));
}

#[test]
fn an_entity_that_two_files_describe_is_not_chosen_between() {
    let ada = "urn:mif:entity:person:ada";
    let bundle = Bundle::new("several", &[ada]);
    bundle.file(".mif/entities/ada.yaml", ADA);
    bundle.file(".mif/entities/board/ada.yaml", ADA);
    let file = bundle.index();
    let both = as_one(&file, &[OPEN, BOARD]);
    assert!(first_link(&both, 0).get("entity").is_none());
    let problem = call(&both, "get_concept", json!({"concept": ada}));
    let refusal = problem.unwrap_err();
    assert_eq!(refusal.problem.status, 400);
    // An author chose the names of the files, so the server's own words have none.
    assert!(!refusal.problem.detail.contains("board"));
    let paths = [".mif/entities/ada.yaml", ".mif/entities/board/ada.yaml"];
    assert_eq!(refusal.untrusted.unwrap()["paths"], json!(paths));
    // Who sees one of them has no choice to make, and is told of no other.
    assert_eq!(
        first_link(&as_one(&file, &[OPEN]), 0)["entity"]["name"],
        "Ada"
    );
}

#[test]
fn an_accepted_merge_leads_to_the_entity_that_was_kept() {
    let (elm, oak) = ("urn:mif:entity:tree:elm", "urn:mif:entity:tree:oak");
    let bundle = Bundle::new("merged", &[elm]);
    bundle.defining("oak.md", 7, oak);
    bundle.document(
        "elm.md",
        8,
        &format!("entities:\n  - '@type': EntityReference\n    entity:\n      '@id': {elm}\n"),
    );
    let file = bundle.index();
    assert_eq!(first_link(&as_one(&file, &[OPEN]), 0)["target"], elm);

    let mut index = Index::open(&file).unwrap();
    let writer = index.writer().unwrap();
    let proposed_at = "2026-01-01T00:00:00Z".parse().unwrap();
    let merge = Merge {
        merge_id: "m1".to_string(),
        kept: oak.to_string(),
        merged: elm.to_string(),
        evidence: Evidence::Alias("Oak".to_string()),
        tier: "high".to_string(),
        status: MergeStatus::Accepted,
        proposed_at,
        accepted_at: Some(proposed_at),
        reversed_at: None,
    };
    writer.put_merges(&[merge]).unwrap();
    writer.commit().unwrap();
    drop(index);
    assert_eq!(first_link(&as_one(&file, &[OPEN]), 0)["to"]["id"], id(7));
}

#[test]
fn an_index_of_0_21_0_answers_as_it_did_and_the_next_build_adds_the_records() {
    let bundle = Bundle::new("earlier", &["urn:mif:entity:person:ada"]);
    bundle.file(".mif/entities/ada.yaml", ADA);
    let file = bundle.index();
    // Version 3 only adds a table, so without it this is a file of version 2.
    let db = rusqlite::Connection::open(&file).unwrap();
    db.execute_batch("DROP TABLE entity_records; PRAGMA user_version = 2;")
        .unwrap();
    drop(db);

    let link = first_link(&as_one(&file, &[OPEN]), 0);
    assert_eq!(link["target"], "urn:mif:entity:person:ada");
    assert!(link.get("entity").is_none(), "{link}");
    bundle.index();
    assert_eq!(
        first_link(&as_one(&file, &[OPEN]), 0)["entity"]["name"],
        "Ada"
    );

    // A record that is removed is gone from the next build too.
    std::fs::remove_file(bundle.0.join("bundle/.mif/entities/ada.yaml")).unwrap();
    bundle.index();
    assert!(
        first_link(&as_one(&file, &[OPEN]), 0)
            .get("entity")
            .is_none()
    );
    let who = Principal {
        subject: "test".to_string(),
        scopes: [OPEN.parse().unwrap()].into(),
    };
    let index = Index::open_read_only(&file).unwrap();
    assert!(index.entity_files(&who).unwrap().is_empty());
}

#[test]
fn a_relationship_to_a_defined_entity_counts_for_a_question_too() {
    let oak = "urn:mif:entity:tree:oak";
    let bundle = Bundle::new("counted", &[oak]);
    bundle.defining("board/oak.md", 7, oak);
    let index = Index::open_read_only(&bundle.index()).unwrap();
    let seen = |docs: usize, scopes: &[&str]| {
        let who = Principal {
            subject: "test".to_string(),
            scopes: scopes.iter().map(|scope| scope.parse().unwrap()).collect(),
        };
        let docs = [id(docs).parse().unwrap()].into();
        index.linked(&docs, None, &who).unwrap()
    };
    let (user, defines) = (id(0).parse().unwrap(), id(7).parse().unwrap());
    let both = seen(7, &[OPEN, BOARD]);
    let user = BTreeSet::from([user]);
    assert_eq!(both[&("uses".to_string(), false)], user);
    assert_eq!(both[&("used-by".to_string(), true)], user);
    let back = seen(0, &[OPEN, BOARD]);
    let defines = BTreeSet::from([defines]);
    assert_eq!(back[&("uses".to_string(), true)], defines);
    assert_eq!(back[&("used-by".to_string(), false)], defines);
    // Who may not see the document that defines it is told nothing of it.
    assert!(seen(0, &[OPEN]).is_empty());

    // The words of the inverse are words that a question can use.
    let types = |scopes: &[&str]| {
        let who = Principal {
            subject: "test".to_string(),
            scopes: scopes.iter().map(|scope| scope.parse().unwrap()).collect(),
        };
        index.edge_types(&who).unwrap()
    };
    assert_eq!(types(&[OPEN, BOARD]), ["used-by", "uses"]);
    assert_eq!(types(&[OPEN]), ["uses"]);
    assert!(index.meanings().unwrap().contains_key("used-by"));
}

#[test]
fn the_letter_case_of_the_prefix_does_not_hide_what_a_document_defines() {
    let bundle = Bundle::new("case", &["urn:mif:entity:tree:oak"]);
    bundle.defining("oak.md", 7, "URN:MIF:entity:tree:oak");
    let engine = as_one(&bundle.index(), &[OPEN]);
    assert_eq!(first_link(&engine, 0)["to"]["id"], id(7));
}

#[test]
fn a_search_shows_an_entity_by_its_name() {
    let bundle = Bundle::new("shown", &["urn:mif:entity:person:ada"]);
    bundle.file(".mif/entities/ada.yaml", ADA);
    let engine = as_one(&bundle.index(), &[OPEN]);
    let found = call(&engine, "search", json!({"query": "seeds"})).unwrap();
    let line = &found["untrusted"]["results"][0]["relationships"][0];
    assert_eq!(line["title"], "Ada", "{found}");
}

#[test]
fn a_relationship_to_an_entity_with_a_record_is_not_a_missing_one() {
    let bundle = Bundle::new("usual", &[]);
    bundle.file(".mif/entities/ada.yaml", ADA);
    for n in 0..12 {
        let target = match n {
            0 => "urn:mif:entity:person:ada".to_string(),
            1 => "urn:mif:entity:person:bob".to_string(),
            _ => id(20),
        };
        let more = format!(
            "entity:\n  name: Pump {n}\n  entity_type: pump\n\
             relationships:\n  - type: uses\n    target: {target}\n"
        );
        bundle.document(&format!("d{n}.md"), n, &more);
    }
    bundle.document("yard.md", 20, "");
    let engine = as_one(&bundle.index(), &[OPEN]);
    let asked = json!({"kinds": ["missing-usual"]});
    let found = call(&engine, "find_gaps", asked).unwrap();
    // Nothing describes the other person.
    assert_eq!(found["total"], 1, "{found}");
    assert_eq!(found["untrusted"]["gaps"][0]["doc"]["id"], id(1), "{found}");
}

#[test]
fn a_short_entity_id_names_the_entity_with_its_type_and_can_have_a_colon() {
    let links = [
        "urn:mif:entity:tree:oak-1",
        "urn:mif:entity:tree:tag:001",
        "urn:mif:entity:tree:https://trees.example/2",
    ];
    let bundle = Bundle::new("short", &links);
    bundle.defining("oak.md", 10, "oak-1");
    bundle.defining("tag.md", 11, "tag:001");
    bundle.defining("page.md", 12, "https://trees.example/2");
    let engine = as_one(&bundle.index(), &[OPEN]);
    for (n, document) in [(0, 10), (1, 11)] {
        let link = first_link(&engine, n);
        assert_eq!(link["to"]["id"], id(document), "{link}");
    }
    let link = first_link(&engine, 2);
    assert_ne!(link["to"]["id"], id(12), "{link}");
}
