//! `mif-cli resolve`, and the links of `mif-cli validate --resolve`: concepts,
//! entities, and what an ontology says of both ends.

#[cfg(test)]
mod links {
    use std::fs;
    use std::path::Path;
    use std::process::{Command, Output};

    const SHIP: &str = "4b6f1c9e-2d3a-4e5f-8a7b-9c0d1e2f3a4b";
    const HARBOR: &str = "5c7a2d0f-3e4b-4f6a-9b8c-0d1e2f3a4b5c";
    const ADA: &str = "urn:mif:entity:person:ada";

    fn write(root: &Path, path: &str, text: &str) {
        let file = root.join(path);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, text).unwrap();
    }

    fn document(id: &str, entity_type: &str, links: &[(&str, &str)]) -> String {
        let links = links
            .iter()
            .map(|(kind, target)| format!("  - type: {kind}\n    target: {target}\n"));
        let links = links.collect::<Vec<_>>().concat();
        let links = if links.is_empty() {
            links
        } else {
            format!("relationships:\n{links}")
        };
        format!(
            "---\nid: {id}\ntype: semantic\ncreated: 2026-01-01T00:00:00Z\ntitle: A \
             {entity_type}\nontology:\n  id: sea\nentity:\n  name: It\n  entity_type: \
             {entity_type}\n{links}---\n\n# A Title\n\nBody text.\n"
        )
    }

    /// A folder with an ontology, two concepts, and the records of two
    /// entities, and no `.mif/config.yaml`.
    fn harbor(links: &[(&str, &str)]) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        write(root, "ship.md", &document(SHIP, "ship", links));
        write(root, "harbor.md", &document(HARBOR, "harbor", &[]));
        write(
            root,
            ".mif/entities/person/ada.yaml",
            "id: ada\ntype: Person\nname: Ada\n",
        );
        write(
            root,
            ".mif/entities/tide-table/north.yaml",
            "id: north\ntype: TideTable\nname: North\n",
        );
        write(
            root,
            ".mif/ontologies/sea.yaml",
            "ontology:\n  id: sea\n  version: 1.0.0\nentity_types:\n  - name: ship\n    base: \
             semantic\n  - name: harbor\n    base: semantic\n  - name: person\n    base: \
             semantic\nrelationships:\n  sails-to:\n    description: The harbor a ship sails \
             to.\n    from: [ship]\n    to: [harbor]\n",
        );
        dir
    }

    fn run(folder: &Path, arguments: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_mif-cli"))
            .current_dir(folder)
            .args(arguments)
            .output()
            .unwrap()
    }

    fn text(output: &Output) -> String {
        String::from_utf8_lossy(&output.stdout).into_owned()
    }

    #[test]
    fn a_link_to_an_entity_resolves_to_its_record() {
        let dir = harbor(&[
            ("relates-to", ADA),
            ("relates-to", "urn:mif:entity:person:nobody"),
            ("relates-to", "urn:mif:entity:ada"),
        ]);
        let output = run(
            dir.path(),
            &["validate", "ship.md", "--resolve", "--bundle", "."],
        );
        let stdout = text(&output);
        assert_eq!(output.status.code(), Some(0), "{stdout}");
        assert!(
            stdout.contains("links to an entity by identifier: 1 in this bundle, 2 unresolved"),
            "{stdout}"
        );
        assert!(
            stdout.contains("urn:mif:entity:person:nobody names no entity in this bundle"),
            "{stdout}"
        );
        assert!(!stdout.contains(&format!("{ADA} names")), "{stdout}");
        assert!(
            stdout.contains("an entity identifier has a type and a name"),
            "{stdout}"
        );
    }

    #[test]
    fn the_bundle_that_is_given_needs_no_configuration() {
        let dir = harbor(&[("sails-to", &format!("urn:mif:{HARBOR}"))]);
        let without = text(&run(dir.path(), &["validate", "ship.md", "--resolve"]));
        assert!(without.contains("is in no bundle"), "{without}");
        assert!(without.contains("--bundle"), "{without}");
        let root = dir.path().to_str().unwrap();
        let given = text(&run(
            dir.path(),
            &["validate", "ship.md", "--resolve", "--bundle", root],
        ));
        assert!(given.contains("1 in this bundle"), "{given}");
        assert!(!given.contains("warning"), "{given}");

        let gone = run(
            dir.path(),
            &["validate", "ship.md", "--resolve", "--bundle", "gone"],
        );
        assert_eq!(gone.status.code(), Some(1));
        assert!(String::from_utf8_lossy(&gone.stderr).contains("gone"));
    }

    #[test]
    fn both_ends_of_a_link_are_held_to_the_ontology_that_the_document_names() {
        let harbor_urn = format!("urn:mif:{HARBOR}");
        let dir = harbor(&[
            ("sails-to", ADA),
            ("relates-to", "urn:mif:entity:tide-table:north"),
            ("sails-to", &harbor_urn),
        ]);
        let check = |arguments: &[&str]| {
            let given = ["validate", "ship.md", "--resolve", "--bundle", "."];
            text(&run(dir.path(), &[&given, arguments].concat()))
        };
        let stdout = check(&[]);
        let warnings: Vec<_> = stdout.lines().filter(|l| l.contains("warning")).collect();
        assert_eq!(
            warnings,
            [
                format!(
                    "ship.md: warning: sails-to -> {ADA}: 'sails-to' cannot lead to the entity \
                     type 'person'"
                ),
                "ship.md: warning: relates-to -> urn:mif:entity:tide-table:north: the ontology \
                 'sea' does not declare the entity type 'tide-table'"
                    .to_owned(),
            ]
        );
        // The definitions may lie elsewhere, and must then have the ontology.
        fs::create_dir(dir.path().join("other")).unwrap();
        let other = check(&["--ontologies-dir", "other"]);
        assert!(
            other.contains("entity types are not checked against 'sea'"),
            "{other}"
        );
        // Broken definitions of the bundle leave the links resolved.
        write(dir.path(), ".mif/ontologies/sea.yaml", "ontology: 1\n");
        let broken = check(&[]);
        assert!(
            broken.contains("the bundle's ontologies are not used"),
            "{broken}"
        );
        assert!(broken.contains("1 in this bundle"), "{broken}");
    }

    #[test]
    fn resolve_shows_the_record_and_where_it_looked() {
        let dir = harbor(&[]);
        let output = run(dir.path(), &["resolve", ADA, "--bundle", "."]);
        assert_eq!(output.status.code(), Some(0));
        let stdout = text(&output);
        for line in [
            "urn:mif:entity:person:ada: found",
            "  name: Ada",
            "  entity type: Person",
            "looked in: own bundle: holds 1 record",
        ] {
            assert!(stdout.lines().any(|printed| printed == line), "{stdout}");
        }

        let output = run(
            dir.path(),
            &["--format", "json", "resolve", ADA, "--bundle", "."],
        );
        let answer: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(answer["outcome"], "found");
        assert_eq!(answer["record"]["record"], "entity");
        assert_eq!(answer["trail"][0]["told"], "holds 1 record");
        assert!(answer.get("findings").is_none(), "{answer}");
    }

    #[test]
    fn resolve_exits_one_when_there_is_no_one_record() {
        let dir = harbor(&[]);
        for (id, outcome) in [
            ("urn:mif:entity:person:nobody", "unresolved"),
            ("urn:mif:my-note", "malformed"),
            ("urn:mif:agent:writer", "not-dereferenceable"),
            ("harbor.md", "not-dereferenceable"),
        ] {
            let output = run(
                dir.path(),
                &["--format", "json", "resolve", id, "--bundle", "."],
            );
            assert_eq!(output.status.code(), Some(1), "{id}");
            let answer: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
            assert_eq!(answer["outcome"], outcome, "{id}");
            assert!(output.stderr.is_empty(), "{id}");
        }
    }

    #[test]
    fn resolve_finds_the_bundle_of_the_current_folder_or_says_that_there_is_none() {
        let dir = harbor(&[]);
        let inner = dir.path().join("inner");
        fs::create_dir(&inner).unwrap();
        let output = run(&inner, &["--format", "json", "resolve", ADA]);
        assert_eq!(output.status.code(), Some(2));
        let problem: serde_json::Value = serde_json::from_slice(&output.stderr).unwrap();
        let uri = problem["type"].as_str().unwrap();
        assert!(uri.ends_with("/mif-cli-no-bundle/v1"), "{uri}");

        write(dir.path(), ".mif/config.yaml", "");
        assert_eq!(run(&inner, &["resolve", ADA]).status.code(), Some(0));
    }

    #[test]
    fn resolve_checks_the_type_against_an_ontology_that_is_asked_for() {
        let dir = harbor(&[]);
        let id = "urn:mif:entity:tide-table:north";
        let ask = |ontology: &str| {
            run(
                dir.path(),
                &["resolve", id, "--bundle", ".", "--ontology", ontology],
            )
        };
        let output = ask("sea");
        assert_eq!(output.status.code(), Some(0));
        assert!(
            text(&output).contains("finding: the ontology 'sea' does not declare"),
            "{}",
            text(&output)
        );
        let output = ask("sky");
        assert_eq!(output.status.code(), Some(3));
        assert!(String::from_utf8_lossy(&output.stderr).contains("ontology-not-found"));
    }

    #[test]
    fn a_record_of_the_bundle_itself_is_not_called_one_of_a_linked_bundle() {
        let target = format!("urn:mif:{HARBOR}");
        let dir = harbor(&[("sails-to", &target)]);
        let (root, bundle) = (dir.path(), dir.path().to_str().unwrap());
        let config = "linked_bundles:\n  - name: far\n    location: ../far\n";
        let story = root.join("story");
        write(&story, ".mif/config.yaml", config);
        write(
            &story,
            "ship.md",
            &document(SHIP, "ship", &[("sails-to", &target)]),
        );
        write(&story, "harbor.md", &document(HARBOR, "harbor", &[]));
        write(
            &root.join("far"),
            "harbor.md",
            &document(HARBOR, "harbor", &[]),
        );
        let linked = text(&run(&story, &["validate", "ship.md", "--resolve"]));
        assert!(!linked.contains("also held"), "{linked}");
        assert!(linked.contains("1 in this bundle"), "{linked}");

        // Two files of one bundle with one id are told, as what they are.
        write(root, "z-copy.md", &document(HARBOR, "harbor", &[]));
        let twice = text(&run(
            root,
            &["validate", "ship.md", "--resolve", "--bundle", bundle],
        ));
        assert!(twice.contains("is the id of more than one file"), "{twice}");
        assert!(!twice.contains("linked bundle 'own bundle'"), "{twice}");
    }

    #[test]
    fn a_record_that_cannot_be_used_is_told_beside_the_answer() {
        let dir = harbor(&[]);
        write(dir.path(), ".mif/entities/person/bo.yaml", "name: Bo\n");
        let bundle = dir.path().to_str().unwrap();
        let asked = ["resolve", "urn:mif:entity:person:bo", "--bundle", bundle];
        let output = run(dir.path(), &[&asked[..], &["--format", "pretty"]].concat());
        assert_eq!(output.status.code(), Some(1));
        assert!(text(&output).contains("bo.yaml is not used"));
    }

    #[test]
    fn a_broken_ontology_is_the_error_when_an_ontology_is_asked_for() {
        let dir = harbor(&[]);
        write(dir.path(), ".mif/ontologies/bad.yaml", "ontology: [\n");
        let bundle = dir.path().to_str().unwrap();
        let asked = ["resolve", ADA, "--bundle", bundle];
        let plain = run(dir.path(), &asked);
        assert_eq!(plain.status.code(), Some(0));
        let output = run(dir.path(), &[&asked[..], &["--ontology", "sea"]].concat());
        assert!(!output.status.success());
        let error = String::from_utf8_lossy(&output.stderr);
        assert!(error.contains("bad.yaml"), "{error}");
    }

    #[test]
    fn a_linked_bundle_with_an_id_twice_does_not_hide_another_that_has_it() {
        let target = format!("urn:mif:{HARBOR}");
        let dir = tempfile::tempdir().unwrap();
        let story = dir.path().join("story");
        let config = "linked_bundles:\n  - name: far\n    location: ../far\n  - name: near\n    \
                      location: ../near\n";
        write(&story, ".mif/config.yaml", config);
        write(
            &story,
            "ship.md",
            &document(SHIP, "ship", &[("sails-to", &target)]),
        );
        for file in ["far/a.md", "far/b.md", "near/a.md"] {
            write(dir.path(), file, &document(HARBOR, "harbor", &[]));
        }
        let told = text(&run(&story, &["validate", "ship.md", "--resolve"]));
        assert!(told.contains("is the id of more than one file"), "{told}");
        assert!(told.contains("is also held by 'near'"), "{told}");
    }

    #[cfg(unix)]
    #[test]
    fn a_document_reached_by_a_link_is_in_the_bundle_of_the_link() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let ship = document(SHIP, "ship", &[("sails-to", "harbor.md")]);
        write(root, "shared/ship.md", &ship);
        write(root, "shared/.mif/config.yaml", "{}");
        write(root, "bundle/harbor.md", &document(HARBOR, "harbor", &[]));
        write(root, "bundle/.mif/config.yaml", "{}");
        let link = root.join("bundle/ship.md");
        std::os::unix::fs::symlink(root.join("shared/ship.md"), link).unwrap();
        let there = text(&run(root, &["validate", "bundle/ship.md", "--resolve"]));
        assert!(!there.contains("names no"), "{there}");
        assert!(!there.contains("warning"), "{there}");
        let own = text(&run(root, &["validate", "shared/ship.md", "--resolve"]));
        assert!(own.contains("warning"), "{own}");
    }
}
