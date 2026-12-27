//! What `corpus-stats` says of the project's own store.

use std::process::Command;

#[test]
fn the_projects_own_store_is_listed_when_nothing_is_stored_for_it() {
    let dir = tempfile::tempdir().unwrap();
    let project = dir.path().join("project");
    std::fs::create_dir(&project).unwrap();
    let shared = dir.path().join("shared.db");
    mif_store::VectorStore::open(&shared)
        .unwrap()
        .upsert("a", &[1.0, 0.0], "h", "t")
        .unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_mif-cli"))
        .args(["corpus-stats", "--extra-db-path"])
        .arg(&shared)
        .current_dir(&project)
        .env("HOME", dir.path())
        .env("XDG_DATA_HOME", dir.path().join("data"))
        .env("XDG_CONFIG_HOME", dir.path().join("config"))
        .output()
        .unwrap();
    let said = String::from_utf8_lossy(&output.stdout);
    let lines: Vec<_> = said.lines().collect();
    assert_eq!(lines.len(), 3, "{output:?}");
    assert_eq!(lines[0], "total_count=1");
    assert!(lines[1].starts_with("  count=0 db="), "{said}");
    assert!(lines[2].starts_with("  count=1 "), "{said}");
}
