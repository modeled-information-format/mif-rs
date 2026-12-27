//! A document saved with Windows (`\r\n`) line endings is the same document
//! as its `\n` twin, against the compiled binary: it validates, projects,
//! round-trips, and is ingested and searched the same.
//!
//! Each test writes the `\r\n` bytes itself, so it does not depend on how
//! git checked the repository out.

// Helpers outside a `#[test]` function are not covered by this workspace's
// allow-unwrap-in-tests setting.
#![allow(clippy::unwrap_used, clippy::print_stderr)]

use std::path::Path;
use std::process::{Command, Output};

const LF: &str = "---\nid: 5d0f6c1e-7a2b-4c3d-9e8f-0a1b2c3d4e5f\ntype: semantic\n\
                  created: 2026-07-02T00:00:00Z\nnamespace: records\ntitle: Consent handling\n\
                  summary: |\n  How consent is recorded.\n  And by whom.\n---\n\n\
                  # Consent handling\n\nHow consent is recorded.\n\n## Scope\n\n\
                  Practice P23 applies to every [intake form](forms/intake.md).\n\n\
                  ```sh\nrecord --consent\n```\n\n## Owner\n\nThe privacy office.\n";

const ID: &str = "urn:mif:5d0f6c1e-7a2b-4c3d-9e8f-0a1b2c3d4e5f";

fn crlf() -> String {
    let text = LF.replace('\n', "\r\n");
    assert!(text.starts_with("---\r\n"));
    assert!(!text.replace("\r\n", "").contains('\n'));
    text
}

fn mif_cli(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_mif-cli"))
        .args(args)
        .output()
        .unwrap()
}

/// The standard output of a run that must succeed.
fn stdout(args: &[&str]) -> String {
    let output = mif_cli(args);
    assert!(
        output.status.success(),
        "{args:?} failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap()
}

/// Writes `contents` as `<dir>/<folder>/doc.md` and gives the file's path.
fn write(dir: &Path, folder: &str, contents: &str) -> String {
    let folder = dir.join(folder);
    std::fs::create_dir_all(&folder).unwrap();
    let file = folder.join("doc.md");
    std::fs::write(&file, contents).unwrap();
    file.to_string_lossy().into_owned()
}

#[test]
fn a_crlf_document_validates_projects_and_round_trips_as_its_lf_twin() {
    let dir = tempfile::tempdir().unwrap();
    let lf = write(dir.path(), "lf", LF);
    let crlf = write(dir.path(), "crlf", &crlf());

    for file in [&lf, &crlf] {
        assert!(stdout(&["validate", file]).contains(": valid"));
        assert!(stdout(&["validate", file, "--level", "1"]).contains(": valid"));
        assert!(stdout(&["roundtrip", file]).contains("roundtrip lossless"));
    }

    let from_lf = stdout(&["emit-jsonld", &lf]);
    let from_crlf = stdout(&["emit-jsonld", &crlf]);
    assert_eq!(from_crlf, from_lf);
    assert!(!from_crlf.contains("\\r"));
    let jsonld: serde_json::Value = serde_json::from_str(&from_crlf).unwrap();
    assert_eq!(jsonld["@id"], ID);
    assert_eq!(jsonld["summary"], "How consent is recorded.\nAnd by whom.");
    assert!(
        jsonld["content"]
            .as_str()
            .unwrap()
            .contains("```sh\nrecord --consent\n```")
    );

    // The markdown written back from either projection is the same, and
    // has `\n` line endings.
    let markdown = |source: &str, name: &str| {
        let out = dir.path().join(name).to_string_lossy().into_owned();
        stdout(&["emit-jsonld", source, "--out", &out]);
        let written = dir.path().join(format!("{name}.md"));
        stdout(&["emit-markdown", &out, "--out", written.to_str().unwrap()]);
        std::fs::read_to_string(written).unwrap()
    };
    let back_from_lf = markdown(&lf, "lf.json");
    let back_from_crlf = markdown(&crlf, "crlf.json");
    assert_eq!(back_from_crlf, back_from_lf);
    assert!(back_from_crlf.starts_with("---\n"));
    assert!(!back_from_crlf.contains('\r'));
}

#[test]
fn a_crlf_document_with_a_byte_order_mark_is_read() {
    let dir = tempfile::tempdir().unwrap();
    let lf = write(dir.path(), "lf", LF);
    let marked = write(dir.path(), "marked", &format!("\u{feff}{}", crlf()));

    assert!(stdout(&["validate", &marked]).contains(": valid"));
    assert_eq!(
        stdout(&["emit-jsonld", &marked]),
        stdout(&["emit-jsonld", &lf])
    );
}

/// The same conditions the unit tests skip on: the model could not be
/// fetched or cached on this machine.
fn model_unavailable(output: &Output) -> bool {
    let stderr = String::from_utf8_lossy(&output.stderr);
    !output.status.success()
        && [
            "failed to fetch",
            "no home folder is known",
            "Hugging Face Hub client",
        ]
        .iter()
        .any(|reason| stderr.contains(reason))
}

/// Ingests `<root>/docs` into `<root>/.mif/vectors.db` and gives the store's
/// path. `None` when the model is unavailable.
fn ingest(root: &Path, extra: &[&str]) -> Option<(String, String)> {
    std::fs::create_dir_all(root.join(".mif")).unwrap();
    let db = root
        .join(".mif")
        .join("vectors.db")
        .to_string_lossy()
        .into_owned();
    let docs = root.join("docs").to_string_lossy().into_owned();
    let mut args = vec!["ingest", docs.as_str(), "--db-path", db.as_str()];
    args.extend(extra);
    let output = mif_cli(&args);
    if model_unavailable(&output) {
        assert_ne!(
            std::env::var("MIF_MODEL_REQUIRED").as_deref(),
            Ok("1"),
            "the embedding model is required and could not be loaded"
        );
        eprintln!("skipping: could not load embedding model");
        return None;
    }
    assert!(
        output.status.success(),
        "ingest failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    Some((db, String::from_utf8(output.stdout).unwrap()))
}

fn json(args: &[&str]) -> serde_json::Value {
    let mut all = vec!["--format", "json"];
    all.extend(args);
    serde_json::from_str(&stdout(&all)).unwrap()
}

#[test]
fn a_crlf_document_is_ingested_and_searched_as_its_lf_twin() {
    let dir = tempfile::tempdir().unwrap();
    // Two stores, each beside its own copy, so both record `docs/doc.md`.
    let lf_root = dir.path().join("lf");
    let crlf_root = dir.path().join("crlf");
    write(&lf_root, "docs", LF);
    write(&crlf_root, "docs", &crlf());
    let Some((lf_db, _)) = ingest(&lf_root, &[]) else {
        return;
    };
    let (crlf_db, _) = ingest(&crlf_root, &[]).unwrap();

    // The match, its text, and where it sits in the body are the same.
    let search = |db: &str| json(&["search", "--db-path", db, "P23"])["matches"].clone();
    let from_lf = search(&lf_db);
    let from_crlf = search(&crlf_db);
    assert_eq!(from_crlf, from_lf);
    let top = &from_crlf[0];
    assert_eq!(top["id"], ID);
    assert_eq!(top["heading"], "Scope");
    assert_eq!(
        top["text"],
        "Practice P23 applies to every intake form.\nrecord --consent"
    );
    // From line 7 of the body; 56 characters come before it when each
    // line ending is one character, and 62 when it is two.
    let span = &top["span"];
    assert_eq!(
        (span["start_line"].as_u64(), span["end_line"].as_u64()),
        (Some(7), Some(10))
    );
    assert_eq!(span["start_char"], 56);

    // So is the section as it was written.
    let passage = |db: &str| json(&["get-passage", ID, "--db-path", db, "--heading", "Scope"]);
    let from_lf = passage(&lf_db);
    let from_crlf = passage(&crlf_db);
    assert_eq!(from_crlf, from_lf);
    assert_eq!(
        from_crlf["sections"][0]["text"],
        "## Scope\n\nPractice P23 applies to every [intake form](forms/intake.md).\n\n\
         ```sh\nrecord --consent\n```"
    );

    // Saving the stored document with the other line endings does not
    // change it, so there is nothing to ingest again.
    write(&lf_root, "docs", &crlf());
    let (_, report) = ingest(&lf_root, &["--changed-only"]).unwrap();
    assert!(report.contains(": unchanged stored=false"), "{report}");
}
