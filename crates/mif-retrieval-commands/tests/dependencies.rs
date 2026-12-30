//! Which crates of the workspace may depend on the ones that hold a command
//! line, an MCP server, or an MCP client (ADR-027, which amends ADR-004).

#[cfg(test)]
mod dependencies {
    use std::process::Command;

    use serde_json::{Value, json};

    /// Each crate that is kept to a few others, and those that may depend on it
    /// besides the binary crates, or instead of them.
    const RULES: [(&str, &[&str], bool); 3] = [
        ("mif-retrieval-commands", &[], true),
        ("mif-retrieval-mcp", &["mif-retrieval-commands"], true),
        ("mif-retrieval-eval", &["mif-retrieval-cli"], false),
    ];

    /// The crates that a release publishes: all of them, today (ADR-028).
    const PUBLISHED: [&str; 20] = [
        "mif-cli",
        "mif-core",
        "mif-embed",
        "mif-frontmatter",
        "mif-mcp",
        "mif-ontology",
        "mif-problem",
        "mif-resolve",
        "mif-retrieval-cli",
        "mif-retrieval-commands",
        "mif-retrieval-core",
        "mif-retrieval-eval",
        "mif-retrieval-graph",
        "mif-retrieval-ingest",
        "mif-retrieval-mcp",
        "mif-retrieval-models",
        "mif-retrieval-pipeline",
        "mif-retrieval-store",
        "mif-schema",
        "mif-store",
    ];

    /// Whether `package` is a program and has no library.
    fn is_binary(package: &Value) -> bool {
        let kinds = |target: &Value| target["kind"].as_array().cloned().unwrap_or_default();
        let kinds: Vec<Value> = package["targets"]
            .as_array()
            .unwrap()
            .iter()
            .flat_map(kinds)
            .collect();
        let library = ["lib", "rlib", "dylib", "cdylib", "staticlib", "proc-macro"];
        kinds.iter().any(|kind| kind == "bin")
            && !kinds.iter().any(|kind| library.iter().any(|l| kind == l))
    }

    /// Whether the rules let `package` depend on the crate `on`.
    fn allows(package: &Value, on: &Value) -> bool {
        let rule = RULES.iter().find(|(kept, ..)| on == kept);
        rule.is_none_or(|(_, allowed, binaries)| {
            allowed.iter().any(|name| package["name"] == *name) || (*binaries && is_binary(package))
        })
    }

    /// Every dependency in `metadata`, of any kind and behind any feature, that
    /// a rule does not allow.
    fn broken(metadata: &Value) -> Vec<String> {
        let mut broken = Vec::new();
        for package in metadata["packages"].as_array().unwrap() {
            let on = package["dependencies"].as_array().unwrap().iter();
            let refused = on.map(|d| &d["name"]).filter(|on| !allows(package, on));
            broken.extend(refused.map(|on| format!("{} may not depend on {on}", package["name"])));
        }
        broken
    }

    fn metadata() -> Value {
        let output = Command::new(env!("CARGO"))
            .args(["metadata", "--no-deps", "--format-version", "1", "--locked"])
            .current_dir(env!("CARGO_MANIFEST_DIR"))
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        serde_json::from_slice(&output.stdout).unwrap()
    }

    #[test]
    fn the_workspace_keeps_the_rules() {
        let metadata = metadata();
        // A crate that was renamed would be kept to nobody.
        let packages = metadata["packages"].as_array().unwrap();
        for (kept, ..) in RULES {
            assert!(packages.iter().any(|p| p["name"] == kept), "no {kept}");
        }
        assert_eq!(broken(&metadata), Vec::<String>::new(), "see ADR-027");
    }

    /// A new crate is published by hand the first time, so this list changes
    /// only on purpose: see `docs/runbooks/RELEASING.md`.
    #[test]
    fn a_release_publishes_the_crates_that_were_decided() {
        let metadata = metadata();
        let packages = metadata["packages"].as_array().unwrap();
        let published = packages.iter().filter(|p| p["publish"] != json!([]));
        let mut names: Vec<_> = published.map(|p| p["name"].as_str().unwrap()).collect();
        names.sort_unstable();
        assert_eq!(names, PUBLISHED, "see ADR-028");
    }

    /// crates.io refuses a crate that depends on one that it does not have. Cargo
    /// leaves out a development dependency without a version when it packages.
    #[test]
    fn no_published_crate_depends_on_an_unpublished_one() {
        let metadata = metadata();
        let packages = metadata["packages"].as_array().unwrap();
        for package in packages {
            let name = package["name"].as_str().unwrap();
            if !PUBLISHED.contains(&name) {
                continue;
            }
            let needed = package["dependencies"].as_array().unwrap().iter();
            let needed = needed.filter(|d| !d["path"].is_null());
            for on in needed.filter(|d| d["kind"] != "dev" || d["req"] != "*") {
                let on = on["name"].as_str().unwrap();
                assert!(PUBLISHED.contains(&on), "{name} depends on {on}");
            }
        }
    }

    /// The released `mif-cli` is built without its feature.
    #[test]
    fn mif_cli_has_retrieval_only_when_asked() {
        let metadata = metadata();
        let packages = metadata["packages"].as_array().unwrap();
        let mif_cli = packages.iter().find(|p| p["name"] == "mif-cli").unwrap();
        let on = |d: &&Value| d["name"].as_str().unwrap().starts_with("mif-retrieval-");
        let dependencies = mif_cli["dependencies"].as_array().unwrap().iter();
        let found: Vec<_> = dependencies.filter(on).collect();
        assert_eq!(found.len(), 1);
        assert_eq!(found[0]["name"], "mif-retrieval-commands");
        assert_eq!(found[0]["optional"], true);
        assert_eq!(
            mif_cli["features"],
            json!({"retrieval": ["dep:mif-retrieval-commands"]})
        );
    }

    #[test]
    fn a_broken_rule_is_found() {
        let depends = |name: &str, kinds: &[&str], on: &str| {
            json!({"packages": [{
                "name": name,
                "targets": [{"kind": kinds}, {"kind": ["test"]}],
                "dependencies": [{"name": "clap"}, {"name": on, "kind": "dev", "optional": true}],
            }]})
        };
        for (name, kinds, on) in [
            ("mif-cli", ["bin"], "mif-retrieval-commands"),
            ("mif-cli", ["bin"], "mif-retrieval-mcp"),
            ("mif-retrieval-commands", ["lib"], "mif-retrieval-mcp"),
            ("mif-retrieval-cli", ["bin"], "mif-retrieval-eval"),
            ("mif-store", ["lib"], "mif-core"),
        ] {
            assert!(
                broken(&depends(name, &kinds, on)).is_empty(),
                "{name}, {on}"
            );
        }
        for (name, kinds, on) in [
            ("mif-store", ["lib"].as_slice(), "mif-retrieval-commands"),
            ("mif-store", &["lib", "bin"], "mif-retrieval-commands"),
            ("mif-retrieval-eval", &["lib"], "mif-retrieval-mcp"),
            ("mif-retrieval-commands", &["lib"], "mif-retrieval-eval"),
            ("mif-cli", &["bin"], "mif-retrieval-eval"),
        ] {
            let found = broken(&depends(name, kinds, on));
            assert_eq!(found, [format!("\"{name}\" may not depend on \"{on}\"")]);
        }
    }
}
