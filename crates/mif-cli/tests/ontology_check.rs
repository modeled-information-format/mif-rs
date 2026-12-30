//! `mif-cli ontology check`, run as the program.

#[cfg(test)]
mod ontology_check {
    use std::path::{Path, PathBuf};
    use std::process::{Command, Output};

    use serde_json::Value;
    use tempfile::TempDir;

    const HARBOR: &str = "
ontology: {id: harbor, version: 1.0.0}
entity_types:
  - {name: berth, base: semantic, schema: {properties: {depth: {type: number}}}}
";

    fn cases() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/ontology-check/cases")
    }

    fn run(json: bool, strict: bool, ontologies: &Path, paths: &[&Path]) -> Output {
        let mut command = Command::new(env!("CARGO_BIN_EXE_mif-cli"));
        if json {
            command.args(["--format", "json"]);
        }
        command.args(["ontology", "check"]);
        if strict {
            command.arg("--strict");
        }
        command.args(paths).arg("--ontologies-dir").arg(ontologies);
        command.output().unwrap()
    }

    fn text(bytes: &[u8]) -> String {
        String::from_utf8(bytes.to_vec()).unwrap()
    }

    fn write(folder: &Path, file: &str, contents: &str) -> PathBuf {
        let file = folder.join(file);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(&file, contents).unwrap();
        file
    }

    /// A folder with an ontology, and a record whose entity has `attributes`.
    fn harbor(attributes: &str) -> (TempDir, PathBuf) {
        let folder = tempfile::tempdir().unwrap();
        write(folder.path(), "ontologies/harbor.yaml", HARBOR);
        let record = write(folder.path(), "records/quay.md", &quay(1, attributes));
        (folder, record)
    }

    fn quay(number: u8, attributes: &str) -> String {
        format!(
            "---\nid: 00000000-0000-4000-8000-{number:012}\ntype: semantic\ncreated: \
             2026-01-01T00:00:00Z\nontology: {{id: harbor}}\nentity: {{name: North Quay, \
             entity_type: berth, {attributes}}}\n---\n\nAn invented quay.\n"
        )
    }

    fn field(value: &Value, key: &str) -> String {
        value[key].as_str().unwrap_or_default().to_owned()
    }

    /// The problems in `report`, each with the severity that `severity` gives.
    fn problems(report: &Value, severity: impl Fn(&Value) -> String) -> Vec<[String; 4]> {
        let problems = report["problems"].as_array().unwrap().iter();
        let mut problems: Vec<[String; 4]> = problems
            .map(|one| {
                let whose = field(one, "record") + &field(one, "ontology");
                [
                    field(one, "code"),
                    whose,
                    field(one, "place"),
                    severity(one),
                ]
            })
            .collect();
        problems.sort();
        problems
    }

    /// Runs one shared case, and compares its problems and the exit code.
    fn compare(case: &Path, strict: bool) {
        let name = format!("{}, strict: {strict}", case.display());
        let expected = std::fs::read_to_string(case.join("expected.yaml")).unwrap();
        let expected: Value = serde_norway::from_str(&expected).unwrap();
        let stated = problems(&expected, |one| {
            let is_other = strict && one.get("strict").is_some();
            field(one, if is_other { "strict" } else { "severity" })
        });
        let output = run(
            true,
            strict,
            &case.join("ontologies"),
            &[&case.join("records")],
        );
        let report: Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(
            problems(&report, |one| field(one, "severity")),
            stated,
            "{name}"
        );
        assert_eq!(report["unchecked"], serde_json::json!([]), "{name}");
        let failed = stated.iter().any(|one| one[3] == "error");
        let code = i32::from(failed) * 2;
        assert_eq!(output.status.code(), Some(code), "{name}");
    }

    #[test]
    fn every_shared_case_gives_its_problems_and_exit_code() {
        let cases: Vec<_> = std::fs::read_dir(cases()).unwrap().collect();
        assert!(cases.len() > 50, "{}", cases.len());
        for case in cases {
            let case = case.unwrap().path();
            compare(&case, false);
            compare(&case, true);
        }
    }

    #[test]
    fn each_problem_is_a_line_and_an_error_gives_exit_code_2() {
        let (folder, record) = harbor("depth: deep, colour: red");
        let output = run(false, false, &folder.path().join("ontologies"), &[&record]);
        let file = record.display();
        let expected = format!(
            "{file}: warning: undeclared-attribute at entity.colour: neither the entity type \
             'berth' nor one of its traits defines 'colour'\n\
             {file}: error: wrong-value at entity.depth: \"deep\" is not of type \"number\"\n\
             checked 1 record: 1 error, 1 warning\n"
        );
        assert_eq!(text(&output.stdout), expected);
        assert_eq!(output.status.code(), Some(2));
        let problem = text(&output.stderr);
        assert!(problem.contains("ontology-check-failed/v1"), "{problem}");
        assert!(problem.contains("found 1 error"), "{problem}");
    }

    #[test]
    fn warnings_alone_give_exit_code_0_and_strict_turns_them_into_errors() {
        let (folder, record) = harbor("depth: 9, colour: red");
        let ontologies = folder.path().join("ontologies");
        let output = run(false, false, &ontologies, &[&record]);
        assert_eq!(output.status.code(), Some(0));
        assert!(text(&output.stdout).ends_with("checked 1 record: 0 errors, 1 warning\n"));
        let output = run(false, true, &ontologies, &[&record]);
        assert_eq!(output.status.code(), Some(2));
    }

    #[test]
    fn a_document_that_cannot_be_checked_is_an_error_and_the_others_are_checked() {
        let (folder, record) = harbor("depth: deep");
        let records = folder.path().join("records");
        let broken = write(&records, "broken.md", "---\nid: [\n---\n\nText.\n");
        write(
            &records,
            "invalid.md",
            "---\nid: x\ntype: semantic\n---\n\nText.\n",
        );
        write(
            &records,
            "index.md",
            "---\nokf_version: '0.1'\n---\n\nThe list.\n",
        );
        write(&records, "plain.md", "No frontmatter.\n");
        let ontologies = folder.path().join("ontologies");

        let output = run(false, false, &ontologies, &[&records]);
        assert_eq!(output.status.code(), Some(2));
        let lines = text(&output.stdout);
        assert!(
            lines.contains(&format!("{}: error: ", broken.display())),
            "{lines}"
        );
        assert!(lines.contains(&format!("{}: error: wrong-value", record.display())));
        assert!(!lines.contains("index.md"), "{lines}");
        let errors = text(&output.stderr);
        assert!(
            errors.contains("mif-cli-documents-not-checked/v1"),
            "{errors}"
        );
        assert!(
            errors.contains("1 `.md` without frontmatter passed over"),
            "{errors}"
        );

        let output = run(true, false, &ontologies, &[&records]);
        let report: Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(report["unchecked"].as_array().unwrap().len(), 2);
        assert_eq!(
            (&report["records"], &report["errors"]),
            (&1.into(), &1.into())
        );

        // Nothing but unreadable documents is not the same as no document.
        let output = run(true, false, &ontologies, &[&broken]);
        let report: Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(report["problems"], serde_json::json!([]));
        assert_eq!(report["errors"], 0);
        assert_eq!(output.status.code(), Some(2));
    }

    #[test]
    fn a_bundle_with_a_configuration_that_is_not_valid_hides_no_other_record() {
        let (folder, record) = harbor("depth: deep");
        let other = write(folder.path(), "other/quay.md", &quay(2, "depth: 9"));
        write(
            folder.path(),
            "other/.mif/config.yaml",
            "relationship_types: 5",
        );
        let ontologies = folder.path().join("ontologies");
        let records = record.parent().unwrap();
        let output = run(
            true,
            false,
            &ontologies,
            &[records, other.parent().unwrap()],
        );
        assert_eq!(output.status.code(), Some(2));
        let report: Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(
            (&report["records"], &report["errors"]),
            (&1.into(), &1.into())
        );
        let unchecked = report["unchecked"].as_array().unwrap();
        assert_eq!(unchecked.len(), 1);
        assert_eq!(field(&unchecked[0], "file"), other.display().to_string());
    }

    /// A folder in no bundle in which `sub/a.md` links twice to a record above it that
    /// its relationship does not allow.
    fn linked() -> TempDir {
        let (folder, _) = harbor("depth: 9");
        let harbor = HARBOR.to_owned() + "relationships: {moors-at: {to: [ferry]}}\n";
        write(folder.path(), "ontologies/harbor.yaml", &harbor);
        let link = "}\nrelationships: [{type: moors-at, target: \
                    'urn:mif:00000000-0000-4000-8000-000000000001'}, \
                    {type: moors-at, target: /quay.md}]\nx-a: {b: 1";
        write(folder.path(), "records/sub/a.md", &quay(2, link));
        folder
    }

    #[test]
    fn folders_that_hold_each_other_give_one_answer_in_any_order_and_spelling() {
        let folder = linked();
        let ontologies = folder.path().join("ontologies");
        let outer = folder.path().join("records");
        let inner = outer.join("sub");
        // Sorts before the outer one as text.
        let odd = folder.path().join("ontologies/../records/sub");
        for paths in [[&outer, &inner], [&inner, &outer], [&odd, &outer]] {
            let output = run(false, false, &ontologies, &paths.map(PathBuf::as_path));
            let lines = text(&output.stdout);
            assert_eq!(
                lines.matches("forbidden-target").count(),
                2,
                "{paths:?}: {lines}"
            );
        }
    }

    #[cfg(unix)]
    #[test]
    fn a_document_that_a_link_leads_to_is_in_the_folder_of_the_link() {
        let folder = linked();
        let elsewhere = folder.path().join("elsewhere.md");
        let place = folder.path().join("records/sub/a.md");
        std::fs::rename(&place, &elsewhere).unwrap();
        std::os::unix::fs::symlink(&elsewhere, &place).unwrap();
        let ontologies = folder.path().join("ontologies");
        let output = run(false, false, &ontologies, &[&folder.path().join("records")]);
        let lines = text(&output.stdout);
        assert_eq!(lines.matches("forbidden-target").count(), 2, "{lines}");
    }

    #[test]
    fn a_file_named_beside_its_folder_is_looked_at_in_that_folder() {
        let folder = linked();
        // Folders pass over a file with this name.
        let named = folder.path().join("records/sub/index.md");
        std::fs::rename(folder.path().join("records/sub/a.md"), &named).unwrap();
        let ontologies = folder.path().join("ontologies");
        let records = folder.path().join("records");
        let output = run(false, false, &ontologies, &[&named, &records]);
        let lines = text(&output.stdout);
        assert_eq!(lines.matches("forbidden-target").count(), 2, "{lines}");
    }

    #[test]
    fn records_in_two_directories_find_each_other() {
        let folder = linked();
        let one = folder.path().join("records/sub");
        let two = folder.path().join("more");
        std::fs::create_dir(&two).unwrap();
        std::fs::rename(folder.path().join("records/quay.md"), two.join("quay.md")).unwrap();
        let ontologies = folder.path().join("ontologies");
        for paths in [[&one, &two], [&two, &one]] {
            let output = run(false, false, &ontologies, &paths.map(PathBuf::as_path));
            let lines = text(&output.stdout);
            // By its id. No bundle starts at a place where `/quay.md` is.
            assert_eq!(lines.matches("forbidden-target").count(), 1, "{lines}");
            assert_eq!(lines.matches("missing-target").count(), 1, "{lines}");
        }
    }

    #[cfg(unix)]
    #[test]
    fn a_document_at_two_places_is_checked_at_both() {
        let (folder, _) = harbor("depth: 9");
        let harbor = HARBOR.to_owned() + "relationships: {moors-at: {to: [ferry]}}\n";
        write(folder.path(), "ontologies/harbor.yaml", &harbor);
        let link = "}\nrelationships: [{type: moors-at, target: quay.md}]\nx-a: {b: 1";
        let real = write(folder.path(), "records/a/b/real.md", &quay(2, link));
        std::os::unix::fs::symlink(&real, folder.path().join("records/alias.md")).unwrap();
        let ontologies = folder.path().join("ontologies");
        let output = run(false, false, &ontologies, &[&folder.path().join("records")]);
        let lines = text(&output.stdout);
        assert!(
            lines.contains("alias.md: error: forbidden-target"),
            "{lines}"
        );
        assert!(
            lines.contains("real.md: warning: missing-target"),
            "{lines}"
        );
        assert!(lines.contains("checked 2 records"), "{lines}");
    }

    #[test]
    fn a_target_with_a_mistake_in_its_frontmatter_is_noted() {
        let folder = linked();
        write(
            folder.path(),
            "records/quay.md",
            "---\nid: [\n---\n\nText.\n",
        );
        let ontologies = folder.path().join("ontologies");
        let record = folder.path().join("records/sub/a.md");
        let records = folder.path().join("records");
        let output = run(false, false, &ontologies, &[&record, &records]);
        let notes = text(&output.stderr);
        assert!(notes.contains("which could not be read"), "{notes}");
    }

    #[test]
    fn the_order_of_the_arguments_does_not_change_the_output() {
        let (folder, record) = harbor("depth: deep");
        let ontologies = folder.path().join("ontologies");
        let records = folder.path().join("records");
        let other = write(folder.path(), "more/pier.md", &quay(2, "colour: red"));
        let one = run(true, false, &ontologies, &[&records, &other, &record]);
        let two = run(true, false, &ontologies, &[&record, &other, &records]);
        assert_eq!(text(&one.stdout), text(&two.stdout));
        let report: Value = serde_json::from_slice(&one.stdout).unwrap();
        assert_eq!(report["records"], 2);
    }

    #[test]
    fn a_path_or_an_ontology_folder_that_is_not_there_is_an_error() {
        let (folder, record) = harbor("depth: 9");
        let gone = folder.path().join("gone");
        let output = run(false, false, &gone, &[&record]);
        assert_eq!(output.status.code(), Some(1));
        let output = run(false, false, &folder.path().join("ontologies"), &[&gone]);
        assert_eq!(output.status.code(), Some(2));
        assert!(text(&output.stdout).contains("gone: error: failed to read"));
    }

    #[test]
    fn a_json_ld_document_is_checked_too() {
        let (folder, _) = harbor("depth: 9");
        let record = serde_json::json!({
            "@context": "https://mif-spec.dev/schema/context.jsonld",
            "@type": "Concept",
            "@id": "urn:mif:00000000-0000-4000-8000-000000000003",
            "conceptType": "semantic",
            "content": "An invented quay.",
            "created": "2026-01-01T00:00:00Z",
            "ontology": {"@type": "OntologyReference", "id": "harbor"},
            "entity": {"name": "South Quay", "entity_type": "berth", "depth": "deep"},
        });
        let record = write(folder.path(), "south.json", &record.to_string());
        let output = run(false, false, &folder.path().join("ontologies"), &[&record]);
        let lines = text(&output.stdout);
        assert!(lines.contains("wrong-value at entity.depth"), "{lines}");
    }
}
