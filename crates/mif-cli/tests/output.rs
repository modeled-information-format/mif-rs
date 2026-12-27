//! What the command does when the reader of its output has gone.

use std::io::Read;
use std::process::{Command, Stdio};

#[test]
fn a_reader_that_has_gone_does_not_crash_the_command() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("a.md");
    let text = "---\nid: b9ec008c-8581-5ffd-b826-fc0ae7569661\ntype: semantic\n\
                created: 2026-01-01T00:00:00Z\n---\n\nBody.\n";
    std::fs::write(&file, text).unwrap();
    let mut child = Command::new(env!("CARGO_BIN_EXE_mif-cli"))
        .arg("validate")
        .arg(&file)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    drop(child.stdout.take());
    let mut said = String::new();
    child
        .stderr
        .take()
        .unwrap()
        .read_to_string(&mut said)
        .unwrap();
    assert!(child.wait().unwrap().success(), "{said}");
    assert_eq!(said, "");
}
