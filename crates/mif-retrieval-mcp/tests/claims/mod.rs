//! The verdict of the claim check on a whole answer.

use std::path::Path;

use serde_json::{Value, json};

use crate::support::{build_with, engine};

const ID: &str = "00000000-0000-4000-8000-000000000001";

#[test]
fn an_answer_with_an_unclear_figure_is_not_called_supported() {
    let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join("claims-unclear");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("bundle")).unwrap();
    let text = format!(
        "---\nid: {ID}\ntype: semantic\ncreated: 2026-01-01T00:00:00Z\ntitle: Load\n---\n\n\
         # Load\n\nThroughput was 45 requests.\n\nIt serves a thousand users.\n\n\
         The team wrote twenty one-page reports.\n"
    );
    std::fs::write(root.join("bundle/load.md"), text).unwrap();
    let file = root.join("index.db");
    build_with(&file, &root.join("bundle"), "default = \"local/open\"\n").unwrap();
    let engine = engine(&file, &["local/open"], |_| {}).unwrap();
    let check = |answer: &str| -> Value {
        let arguments = json!({"answer": answer, "cited": [ID]});
        let arguments = serde_json::from_value(arguments).unwrap();
        let tool = "mif_retrieval_check_claims";
        engine.call(tool, arguments, &()).unwrap()
    };
    let stated = "Throughput was 45 requests.";
    for (more, supported) in [
        ("The team likes it.", json!(true)),
        ("The team wrote 20 reports.", json!(null)),
        ("The team wrote 30 reports.", json!(false)),
        ("It is 73914 in all.", json!(false)),
        ("The team wrote 20 reports. It has 77 users.", json!(false)),
    ] {
        let answer = check(&format!("{stated} {more}"));
        assert_eq!(answer["supported"], supported, "{more}: {answer}");
    }
    let answer = check("The team wrote 20 reports.");
    assert_eq!(answer["sentences"][0]["unclear"], json!(["20"]), "{answer}");
    assert_eq!(answer["without_verdict"], 1);
}
