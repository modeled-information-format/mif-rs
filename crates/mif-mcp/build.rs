//! Embeds the vendored mif-docs skills that `skills/VENDOR.json` lists.
//!
//! The lock file is the manifest: a file it does not name is not embedded,
//! and a file it names that is missing fails the build.
// A build script talks to cargo on standard output.
#![allow(clippy::print_stdout)]

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::{env, fs};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let root = PathBuf::from(env::var("CARGO_MANIFEST_DIR")?).join("skills");
    println!("cargo:rerun-if-changed=skills");

    let lock: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(root.join("VENDOR.json"))?)?;
    let version = lock
        .get("pluginVersion")
        .and_then(serde_json::Value::as_str)
        .ok_or("skills/VENDOR.json has no pluginVersion")?;
    println!("cargo:rustc-env=MIF_DOCS_SKILLS_VERSION={version}");

    let files = lock
        .get("files")
        .and_then(serde_json::Value::as_object)
        .ok_or("skills/VENDOR.json has no files")?;
    let mut table = String::from("&[\n");
    for relative in files.keys() {
        // Quoted as a Rust string literal, so a Windows path keeps its backslashes.
        let absolute = root.join(relative).display().to_string();
        writeln!(table, "    ({relative:?}, include_bytes!({absolute:?})),")?;
    }
    table.push_str("]\n");
    fs::write(
        Path::new(&env::var("OUT_DIR")?).join("embedded_skills.rs"),
        table,
    )?;
    Ok(())
}
