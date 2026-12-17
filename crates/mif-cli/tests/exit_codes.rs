//! Verifies `main()`'s actual process exit code end-to-end, against the
//! compiled binary. Unit tests inside `main.rs` can prove
//! `CliError::to_problem().exit_code` maps correctly, but only a real
//! subprocess invocation proves `main()` itself carries that value through
//! `std::process::ExitCode` — this is the exact behavior a prior review
//! flagged as always returning `ExitCode::FAILURE` (1) regardless of the
//! error's mapped code.

use std::process::Command;

#[test]
fn missing_file_exits_with_the_io_error_code() {
    let output = Command::new(env!("CARGO_BIN_EXE_mif-cli"))
        .args(["validate", "/nonexistent/mif-cli-fixture.json"])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
}

#[test]
fn invalid_json_exits_with_the_mapped_error_code() {
    let file = tempfile::NamedTempFile::new().unwrap();
    std::fs::write(file.path(), "not valid json").unwrap();

    let output = Command::new(env!("CARGO_BIN_EXE_mif-cli"))
        .args(["validate", file.path().to_str().unwrap()])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(2));
}

#[test]
fn a_conformant_document_exits_zero() {
    let file = tempfile::NamedTempFile::new().unwrap();
    std::fs::write(
        file.path(),
        r#"{
            "@context": "https://mif-spec.dev/schema/context.jsonld",
            "@type": "Concept",
            "@id": "urn:mif:2f44adca-c71e-5f55-b2e8-76092d14c770",
            "conceptType": "semantic",
            "content": "Content.",
            "created": "2026-07-02T00:00:00Z"
        }"#,
    )
    .unwrap();

    let output = Command::new(env!("CARGO_BIN_EXE_mif-cli"))
        .args(["validate", file.path().to_str().unwrap()])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(0));
}

#[test]
fn roundtrip_on_a_lossless_document_exits_zero() {
    let file = tempfile::NamedTempFile::new().unwrap();
    std::fs::write(
        file.path(),
        "---\nid: a632b776-4af0-5067-ac73-6ca5cf7d4b91\ntype: semantic\ncreated: 2026-07-02T00:00:00Z\n---\n\nBody.\n",
    )
    .unwrap();

    let output = Command::new(env!("CARGO_BIN_EXE_mif-cli"))
        .args(["roundtrip", file.path().to_str().unwrap()])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(0));
    assert!(
        String::from_utf8_lossy(&output.stdout).contains("roundtrip lossless"),
        "stdout: {}",
        String::from_utf8_lossy(&output.stdout)
    );
}

#[test]
fn roundtrip_on_a_drifting_document_exits_with_the_mapped_error_code() {
    let file = tempfile::NamedTempFile::new().unwrap();
    std::fs::write(
        file.path(),
        "---\nid: b9ec008c-8581-5ffd-b826-fc0ae7569661\ntype: semantic\n123: orphaned-value\n---\n\nBody.\n",
    )
    .unwrap();

    let output = Command::new(env!("CARGO_BIN_EXE_mif-cli"))
        .args(["roundtrip", file.path().to_str().unwrap()])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(4));
}

#[test]
fn emit_jsonld_prints_the_projection_and_exits_zero() {
    let file = tempfile::NamedTempFile::new().unwrap();
    std::fs::write(
        file.path(),
        "---\nid: d1e832d4-b6f7-549f-80b1-0f0680c2db6c\ntype: semantic\ncreated: 2026-07-02T00:00:00Z\n---\n\nBody.\n",
    )
    .unwrap();

    let output = Command::new(env!("CARGO_BIN_EXE_mif-cli"))
        .args(["emit-jsonld", file.path().to_str().unwrap()])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(0));
    let value: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(value["@id"], "urn:mif:d1e832d4-b6f7-549f-80b1-0f0680c2db6c");
}

#[test]
fn emit_jsonld_with_out_writes_the_file_and_exits_zero() {
    let file = tempfile::NamedTempFile::new().unwrap();
    std::fs::write(
        file.path(),
        "---\nid: a38d3194-18f9-5e95-bb51-b2f4dd8179de\ntype: semantic\ncreated: 2026-07-02T00:00:00Z\n---\n\nBody.\n",
    )
    .unwrap();
    let out_dir = tempfile::tempdir().unwrap();
    let out_path = out_dir.path().join("out.json");

    let output = Command::new(env!("CARGO_BIN_EXE_mif-cli"))
        .args([
            "emit-jsonld",
            file.path().to_str().unwrap(),
            "--out",
            out_path.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(0));
    let written = std::fs::read_to_string(&out_path).unwrap();
    let value: serde_json::Value = serde_json::from_str(&written).unwrap();
    assert_eq!(value["@id"], "urn:mif:a38d3194-18f9-5e95-bb51-b2f4dd8179de");
}

#[test]
fn emit_markdown_prints_the_projection_and_exits_zero() {
    let file = tempfile::NamedTempFile::new().unwrap();
    std::fs::write(
        file.path(),
        r#"{
            "@context": "https://mif-spec.dev/schema/context.jsonld",
            "@type": "Concept",
            "@id": "urn:mif:3511e0ad-61f0-5c23-934b-0f47921d8b30",
            "conceptType": "semantic",
            "content": "Content.",
            "created": "2026-07-02T00:00:00Z"
        }"#,
    )
    .unwrap();

    let output = Command::new(env!("CARGO_BIN_EXE_mif-cli"))
        .args(["emit-markdown", file.path().to_str().unwrap()])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(0));
    assert!(String::from_utf8_lossy(&output.stdout).starts_with("---\n"));
}

#[test]
fn emit_markdown_on_invalid_json_exits_with_the_mapped_error_code() {
    let file = tempfile::NamedTempFile::new().unwrap();
    std::fs::write(file.path(), "not valid json").unwrap();

    let output = Command::new(env!("CARGO_BIN_EXE_mif-cli"))
        .args(["emit-markdown", file.path().to_str().unwrap()])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(2));
}

#[test]
fn a_document_missing_a_level_floor_field_exits_with_the_mapped_error_code() {
    let file = tempfile::NamedTempFile::new().unwrap();
    std::fs::write(
        file.path(),
        r#"{
            "@context": "https://mif-spec.dev/schema/context.jsonld",
            "@type": "Concept",
            "@id": "urn:mif:b07fd412-2fab-556b-bce1-c937e5bbc5d6",
            "conceptType": "semantic",
            "content": "Content.",
            "created": "2026-07-02T00:00:00Z"
        }"#,
    )
    .unwrap();

    let output = Command::new(env!("CARGO_BIN_EXE_mif-cli"))
        .args(["validate", file.path().to_str().unwrap(), "--level", "2"])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(5));
}

#[test]
fn an_out_of_range_level_exits_with_the_mapped_error_code() {
    let file = tempfile::NamedTempFile::new().unwrap();
    std::fs::write(
        file.path(),
        r#"{
            "@context": "https://mif-spec.dev/schema/context.jsonld",
            "@type": "Concept",
            "@id": "urn:mif:76bb9a07-2280-5f2c-8fca-1a935f7910e4",
            "conceptType": "semantic",
            "content": "Content.",
            "created": "2026-07-02T00:00:00Z"
        }"#,
    )
    .unwrap();

    let output = Command::new(env!("CARGO_BIN_EXE_mif-cli"))
        .args(["validate", file.path().to_str().unwrap(), "--level", "9"])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(2));
}

/// Regression test (mif-rs#69's bug class): `search`'s `QUERY` positional
/// is free-authored prose that can legitimately start with `-`. Without
/// `allow_hyphen_values`, clap misparses it as an unrecognized flag.
/// A full success run needs a downloaded embedding model, so this proves
/// the narrower thing that matters: clap accepts the value and the run
/// reaches vector-store resolution (an unrelated, expected failure in an
/// empty data folder) instead of failing at
/// argument parsing.
#[test]
fn search_accepts_a_query_starting_with_a_hyphen() {
    let dir = tempfile::tempdir().unwrap();

    let output = Command::new(env!("CARGO_BIN_EXE_mif-cli"))
        .current_dir(dir.path())
        .env("XDG_DATA_HOME", dir.path())
        .args(["search", "-foo bar"])
        .output()
        .unwrap();

    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        !stderr.contains("unexpected argument") && !stderr.contains("Usage: mif-cli search"),
        "clap must not misparse the leading-hyphen query as a flag: {stderr}"
    );
    assert!(
        stderr.contains("nothing-stored"),
        "expected the query to reach vector-store resolution, got: {stderr}"
    );
}

/// Every command that needs what is stored says that nothing is, and leaves
/// no store behind.
#[test]
fn a_project_with_nothing_stored_is_told_so() {
    let dir = tempfile::tempdir().unwrap();
    for arguments in [
        &["corpus-stats"][..],
        &["search", "widgets"],
        &["find-similar", "urn:mif:x"],
        &["remove", "urn:mif:x"],
        &["corpus-stats", "--extra-db-path", "other.db"],
    ] {
        let output = Command::new(env!("CARGO_BIN_EXE_mif-cli"))
            .current_dir(dir.path())
            .env("XDG_DATA_HOME", dir.path().join("data"))
            .env("XDG_CONFIG_HOME", dir.path().join("config"))
            .args(arguments)
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(2), "{arguments:?}");
        let problem: serde_json::Value = serde_json::from_slice(&output.stderr).unwrap();
        let uri = problem["type"].as_str().unwrap();
        assert!(uri.ends_with("/nothing-stored/v1"), "{problem}");
        let fix = problem["suggested_fix"]["description"].as_str().unwrap();
        assert!(fix.contains("Ingest the documents"), "{problem}");
    }
    assert!(!dir.path().join("data").exists());
}

/// The default store is in the XDG data folder, the command line comes before
/// it, and a store of an earlier release is pointed out but not used.
#[test]
fn the_default_store_is_in_the_data_folder() {
    let dir = tempfile::tempdir().unwrap();
    let project = dir.path().join("project");
    std::fs::create_dir_all(project.join(".mif")).unwrap();
    std::fs::write(project.join(".mif").join("vectors.db"), "").unwrap();
    let run = |arguments: &[&str]| {
        let output = Command::new(env!("CARGO_BIN_EXE_mif-cli"))
            .current_dir(&project)
            .env("XDG_DATA_HOME", dir.path().join("data"))
            .env("XDG_CONFIG_HOME", dir.path().join("config"))
            .args(arguments)
            .output()
            .unwrap();
        String::from_utf8_lossy(&output.stderr).into_owned()
    };

    // What the problem says: its JSON escapes the backslashes of a path.
    let detail = |stderr: &str| -> String {
        let problem: serde_json::Value = serde_json::from_str(stderr).unwrap();
        problem["detail"].as_str().unwrap().to_owned()
    };
    let stderr = run(&["corpus-stats"]);
    let stores = dir.path().join("data").join("mif").join("stores");
    assert!(
        detail(&stderr).contains(stores.to_str().unwrap()),
        "{stderr}"
    );
    // One document, as it was before there was anything to point out.
    let problem: serde_json::Value = serde_json::from_str(&stderr).unwrap();
    let uri = problem["type"].as_str().unwrap();
    assert!(uri.ends_with("/earlier-store-unused/v1"), "{stderr}");
    assert!(!stores.exists());

    // Named as an extra store, it is used.
    let stderr = run(&["corpus-stats", "--extra-db-path", ".mif/vectors.db"]);
    assert_eq!(stderr, "");

    // A document that is not stored leaves one problem, and no note.
    std::fs::write(project.join("bad.md"), "---\nid: x\n---\n").unwrap();
    let stderr = run(&["--format", "json", "ingest", "bad.md"]);
    serde_json::from_str::<serde_json::Value>(&stderr).unwrap();

    let given = dir.path().join("given");
    let stderr = run(&["corpus-stats", "--data-dir", given.to_str().unwrap()]);
    assert!(
        detail(&stderr).contains(given.to_str().unwrap()),
        "{stderr}"
    );
    assert!(
        !detail(&stderr).contains(stores.to_str().unwrap()),
        "{stderr}"
    );

    std::fs::create_dir_all(dir.path().join("config").join("mif")).unwrap();
    let file = dir.path().join("config").join("mif").join("config.toml");
    std::fs::write(&file, "mistyped = 1").unwrap();
    let stderr = run(&["corpus-stats"]);
    assert!(stderr.contains("user-config-invalid"), "{stderr}");
}
