//! The check of a set of records, where the shared cases leave something open.

#[cfg(test)]
mod record_set {
    use std::path::{Path, PathBuf};

    use mif_ontology::{OntologyCheck, OntologyError};
    use mif_problem::ToProblem;
    use mif_resolve::{CheckFinding, CheckReport, RecordSetCheck, refuse_errors};
    use serde_json::{Value, json};
    use tempfile::TempDir;

    const HARBOR: &str = "
ontology: {id: harbor, version: 1.0.0}
namespaces: {semantic: {children: {harbors: {}}}}
entity_types:
  - {name: berth, base: semantic}
  - {name: ferry, base: semantic}
relationships:
  moors-at: {from: [ferry], to: [berth]}
";

    /// A document with this frontmatter: JSON is YAML too.
    fn document(frontmatter: &Value) -> String {
        format!("---\n{frontmatter}\n---\n\nInvented.\n")
    }

    fn uuid(number: u8) -> String {
        format!("00000000-0000-4000-8000-{number:012}")
    }

    fn folder() -> TempDir {
        let folder = tempfile::tempdir().unwrap();
        write(folder.path(), "ontologies/harbor.yaml", HARBOR);
        folder
    }

    fn write(folder: &Path, file: &str, text: &str) -> PathBuf {
        let file = folder.join(file);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(&file, text).unwrap();
        file
    }

    fn record(folder: &Path, file: &str, number: u8, kind: &str, targets: &[&str]) -> PathBuf {
        let links = targets
            .iter()
            .map(|target| json!({"type": "moors-at", "target": target}));
        let record = json!({
            "id": uuid(number),
            "type": "semantic",
            "created": "2026-01-01T00:00:00Z",
            "namespace": "_semantic/harbors",
            "ontology": {"id": "harbor"},
            "entity": {"name": "Invented", "entity_type": kind},
            "relationships": links.collect::<Vec<_>>(),
        });
        write(folder, file, &document(&record))
    }

    fn read(file: &Path) -> std::io::Result<Option<Value>> {
        let text = std::fs::read_to_string(file)?;
        let Ok((frontmatter, body)) = mif_frontmatter::parse_markdown(&text) else {
            return Ok(serde_json::from_str(&text).ok());
        };
        Ok(mif_frontmatter::md_to_jsonld(&frontmatter, &body).ok())
    }

    fn set(folder: &TempDir) -> RecordSetCheck<'static> {
        let check = OntologyCheck::load(&folder.path().join("ontologies")).unwrap();
        RecordSetCheck::new(check, false, read)
    }

    fn add(set: &mut RecordSetCheck<'_>, file: &Path) -> Vec<CheckFinding> {
        set.record(file, &read(file).unwrap().unwrap()).unwrap()
    }

    fn codes(findings: &[CheckFinding]) -> Vec<String> {
        findings
            .iter()
            .map(|found| format!("{} {}", found.code, found.place))
            .collect()
    }

    fn report(folder: &TempDir, files: &[&PathBuf]) -> CheckReport {
        given(folder, &["records"], files)
    }

    /// The report on `files`, of a set to which `paths` were given too.
    fn given(folder: &TempDir, paths: &[&str], files: &[&PathBuf]) -> CheckReport {
        let mut set = set(folder);
        let paths = paths.iter().map(|path| folder.path().join(path));
        set.give(&paths.collect::<Vec<_>>());
        set.give(&files.iter().copied().cloned().collect::<Vec<_>>());
        for file in files {
            add(&mut set, file);
        }
        set.finish()
    }

    #[test]
    fn the_order_of_the_records_does_not_change_the_report() {
        let folder = folder();
        let ferry = record(
            folder.path(),
            "records/a.md",
            1,
            "ferry",
            &["b.md", "gone.md"],
        );
        let berth = record(folder.path(), "records/b.md", 2, "berth", &["a.md"]);
        let one = report(&folder, &[&ferry, &berth]);
        assert_eq!(one, report(&folder, &[&berth, &ferry]));
        assert_eq!(one, report(&folder, &[&berth, &ferry, &berth]));
        assert_eq!(
            codes(&one.problems),
            [
                "missing-target relationships[1]",
                "forbidden-source relationships[0]",
                "forbidden-target relationships[0]",
            ]
        );
        assert_eq!((one.records, one.errors, one.warnings), (2, 2, 1));
        let line = one.problems[1].to_string();
        assert!(line.starts_with(&berth.display().to_string()));
        assert!(line.ends_with(
            ": error: forbidden-source at relationships[0]: 'moors-at' cannot start from the \
             entity type 'berth'"
        ));
    }

    #[test]
    fn files_in_no_bundle_know_each_other_and_what_a_path_names() {
        let folder = folder();
        let target = format!("urn:mif:{}", uuid(2));
        let unknown = format!("urn:mif:{}", uuid(3));
        let links = [target.as_str(), "../b/berth.md", &unknown, "/berth.md"];
        let ferry = record(folder.path(), "a/ferry.md", 1, "ferry", &links);
        let berth = record(folder.path(), "b/berth.md", 2, "berth", &[]);

        let mut both = set(&folder);
        both.give(&[ferry.clone(), berth]);
        assert_eq!(
            codes(&add(&mut both, &ferry)),
            [
                "missing-target relationships[2]",
                "missing-target relationships[3]"
            ]
        );

        let mut alone = set(&folder);
        alone.give(std::slice::from_ref(&ferry));
        let found = codes(&add(&mut alone, &ferry));
        assert_eq!(found[0], "missing-target relationships[0]");
        assert_eq!(found.len(), 3);
    }

    #[test]
    fn a_web_page_or_another_urn_is_no_missing_target() {
        let folder = folder();
        let links = [
            "https://harbor.example/quay",
            "mailto:quay@harbor.example",
            "urn:isbn:0000000000",
            "#section",
        ];
        let ferry = record(folder.path(), "records/a.md", 1, "ferry", &links);
        assert_eq!(codes(&report(&folder, &[&ferry]).problems), [""; 0]);
    }

    #[test]
    fn a_link_to_an_entity_is_judged_and_can_be_missing() {
        let folder = folder();
        write(folder.path(), "records/.mif/config.yaml", "{}");
        let entity = |file: &str, text: &str| {
            write(
                folder.path(),
                &format!("records/.mif/entities/{file}"),
                text,
            )
        };
        entity("ferry/ada.yaml", "id: ada\ntype: Ferry\n");
        entity("berth/quay.yaml", "id: quay\ntype: Berth\n");
        let links = [
            "urn:mif:entity:ferry:ada",
            "urn:mif:entity:berth:quay",
            "urn:mif:entity:berth:gone",
            "urn:mif:entity:quay",
        ];
        let ferry = record(folder.path(), "records/a.md", 1, "ferry", &links);
        assert_eq!(
            codes(&report(&folder, &[&ferry]).problems),
            [
                "forbidden-target relationships[0]",
                "missing-target relationships[2]",
                "missing-target relationships[3]",
            ]
        );
    }

    /// A concept that describes an entity.
    fn described(folder: &TempDir, file: &str, number: u8, kind: &str, id: &str) -> PathBuf {
        let entity = json!({"name": "It", "entity_type": kind, "entity_id": id});
        let ontology = json!({"id": "harbor"});
        let record = json!({
            "id": uuid(number), "type": "semantic", "created": "2026-01-01T00:00:00Z",
            "namespace": "semantic/harbors", "ontology": ontology, "entity": entity,
        });
        write(folder.path(), file, &document(&record))
    }

    #[test]
    fn an_entity_that_is_claimed_twice_is_reported_and_not_judged() {
        let folder = folder();
        let ada = "urn:mif:entity:ferry:ada";
        let entity = "id: ada\ntype: Ferry\n";
        write(folder.path(), "records/.mif/entities/ada.yaml", entity);
        let a = record(folder.path(), "records/a.md", 1, "ferry", &[ada]);
        let lone = record(folder.path(), "records/lone.md", 9, "ferry", &[]);
        let b = described(&folder, "records/b.md", 2, "ferry", "ada");
        for configured in [false, true] {
            if configured {
                write(folder.path(), "records/.mif/config.yaml", "{}");
            }
            // Also if the file that claims it, or the link to it, is not given.
            for files in [&[&a, &b][..], &[&a], &[&lone]] {
                let found = report(&folder, files);
                let repeated = format!("repeated-entity {ada}");
                assert_eq!(codes(&found.problems), [repeated], "{configured} {files:?}");
                let only = &found.problems[0];
                assert_eq!(
                    (&only.file, &only.record, &only.ontology),
                    (&None, &None, &None)
                );
                assert_eq!((found.errors, found.warnings), (0, 1));
            }
        }
    }

    #[test]
    fn a_short_entity_id_names_the_entity_with_its_type() {
        let folder = folder();
        let links = [
            "urn:mif:entity:ferry:bo",
            "urn:mif:entity:berth:bo",
            "urn:mif:entity:ferry:other",
            "urn:mif:entity:ferry:tag:001",
        ];
        let a = record(folder.path(), "records/a.md", 1, "ferry", &links);
        described(&folder, "records/e.md", 5, "ferry", "tag:001");
        described(&folder, "records/c.md", 3, "ferry", "bo");
        described(
            &folder,
            "records/d.md",
            4,
            "ferry",
            "https://harbor.example/other",
        );
        let expected = [
            "forbidden-target relationships[0]",
            "missing-target relationships[1]",
            "missing-target relationships[2]",
            "forbidden-target relationships[3]",
        ];
        assert_eq!(codes(&report(&folder, &[&a]).problems), expected);
    }

    #[test]
    fn an_entity_of_a_linked_bundle_is_not_found() {
        let folder = folder();
        let config = "linked_bundles: [{name: other, location: ../other}]";
        write(folder.path(), "records/.mif/config.yaml", config);
        let entity = "id: quay\ntype: Berth\n";
        write(folder.path(), "other/.mif/entities/quay.yaml", entity);
        let bo = described(&folder, "other/bo.md", 2, "berth", "bo");
        let links = ["urn:mif:entity:berth:quay", "urn:mif:entity:berth:bo"];
        let a = record(folder.path(), "records/a.md", 1, "ferry", &links);
        let missing = [0, 1].map(|index| format!("missing-target relationships[{index}]"));
        assert_eq!(codes(&report(&folder, &[&a, &bo]).problems), missing);
    }

    #[test]
    fn a_document_with_a_mistake_in_its_frontmatter_is_named() {
        let folder = folder();
        write(folder.path(), "records/.mif/config.yaml", "{}");
        write(folder.path(), "records/b.md", "---\nid: [\n---\n\nText.\n");
        write(folder.path(), "records/page.md", "No document.\n");
        let a = record(folder.path(), "records/a.md", 1, "ferry", &[]);
        let notes = report(&folder, &[&a]).notes;
        assert_eq!(notes.len(), 1, "{notes:?}");
        assert!(notes[0].contains("b.md is not used"), "{notes:?}");
    }

    #[test]
    fn a_path_can_be_percent_encoded_and_have_a_fragment() {
        let folder = folder();
        let links = [
            "North%20Quay.md#depth",
            "North%2.md",
            "%00.md",
            "/deep/North%20Quay.md",
        ];
        let ferry = record(folder.path(), "records/a.md", 1, "ferry", &links);
        record(folder.path(), "records/North Quay.md", 2, "ferry", &[]);
        assert_eq!(
            codes(&report(&folder, &[&ferry]).problems),
            [
                "forbidden-target relationships[0]",
                "missing-target relationships[1]",
                "missing-target relationships[2]",
                "missing-target relationships[3]",
            ]
        );
    }

    #[test]
    fn a_record_in_a_linked_bundle_is_checked_in_that_bundle() {
        let folder = folder();
        let config = "linked_bundles: [{name: pier, location: pier}]";
        write(folder.path(), "records/.mif/config.yaml", config);
        let target = format!("urn:mif:{}", uuid(2));
        let ferry = record(
            folder.path(),
            "records/pier/a.md",
            1,
            "ferry",
            &[&target, "/b.md"],
        );
        record(folder.path(), "records/pier/b.md", 2, "berth", &[]);
        let from_above = record(
            folder.path(),
            "records/c.md",
            3,
            "ferry",
            &[&target, "/b.md"],
        );
        assert_eq!(
            codes(&report(&folder, &[&ferry, &from_above]).problems),
            ["missing-target relationships[1]"]
        );
    }

    #[test]
    fn a_limit_keeps_the_check_from_reading_outside_it() {
        let folder = folder();
        write(folder.path(), ".mif/config.yaml", "relationship_types: 5");
        let links = ["../secret.md", "b.md"];
        let ferry = record(folder.path(), "project/a.md", 1, "ferry", &links);
        record(folder.path(), "project/b.md", 2, "berth", &[]);
        record(folder.path(), "secret.md", 3, "berth", &[]);

        let project = ferry.parent().unwrap().to_path_buf();
        for given in [ferry.clone(), project.clone()] {
            let mut set = set(&folder).within(&project);
            set.give(&[given]);
            let found = add(&mut set, &ferry);
            assert_eq!(codes(&found), ["missing-target relationships[0]"]);
            // The configuration, and the path that leads out.
            assert_eq!(set.finish().notes.len(), 2);
        }
        // Without the limit, the configuration above the record counts.
        let mut open = set(&folder);
        let error = open
            .record(&ferry, &read(&ferry).unwrap().unwrap())
            .unwrap_err();
        assert!(matches!(error, OntologyError::Bundle(_)));
        assert!(
            error
                .to_problem()
                .problem_type
                .ends_with("/bundle-config-invalid/v1")
        );
    }

    #[test]
    fn a_type_that_a_configuration_outside_the_limit_may_declare_is_no_error() {
        let folder = folder();
        let config = "relationship_types: [{name: faces}]";
        write(folder.path(), ".mif/config.yaml", config);
        let record = json!({
            "ontology": {"id": "harbor"},
            "relationships": [
                {"type": "faces", "target": "a.md"},
                {"type": "guards", "target": "a.md"},
            ],
        });
        let file = write(folder.path(), "project/a.md", &record.to_string());
        let mut open = set(&folder);
        let undeclared = "undeclared-relationship relationships[1]";
        assert_eq!(codes(&add(&mut open, &file)), [undeclared]);
        let mut limited = set(&folder).within(file.parent().unwrap());
        assert!(add(&mut limited, &file).is_empty());
        assert_eq!(limited.finish().notes.len(), 1);
    }

    #[test]
    fn no_record_or_no_ontology_is_the_only_problem() {
        let folder = folder();
        let empty = report(&folder, &[]);
        assert_eq!(codes(&empty.problems), ["no-records records"]);
        assert_eq!(empty.errors, 1);

        std::fs::remove_file(folder.path().join("ontologies/harbor.yaml")).unwrap();
        let ferry = record(folder.path(), "records/a.md", 1, "ferry", &["gone.md"]);
        assert!(set(&folder).without_ontologies().is_some());
        for files in [&[][..], &[&ferry]] {
            let none = report(&folder, files);
            assert_eq!(codes(&none.problems), ["no-ontologies ontologies"]);
        }
    }

    #[test]
    fn a_report_counts_the_records_that_name_no_ontology() {
        let folder = folder();
        let plain = write(folder.path(), "records/a.md", "{}");
        let found = report(&folder, &[&plain, &plain]);
        assert_eq!((found.records, found.without_ontology), (1, 1));
        assert!(found.problems.is_empty());
    }

    #[test]
    fn one_file_under_two_spellings_of_its_path_is_one_record() {
        let folder = folder();
        let berth = record(folder.path(), "records/a.md", 1, "berth", &["gone.md"]);
        let same = folder.path().join("records/../records/a.md");
        let found = report(&folder, &[&berth, &same]);
        assert_eq!((found.records, found.problems.len()), (1, 2));
        assert_eq!(found, report(&folder, &[&same, &berth]));

        let plain = write(folder.path(), "records/b.md", "{}");
        let same = folder.path().join("records/../records/b.md");
        let found = report(&folder, &[&plain, &same]);
        assert_eq!((found.records, found.without_ontology), (1, 1));
    }

    #[cfg(unix)]
    #[test]
    fn a_note_about_files_that_cannot_be_read_names_their_folder() {
        let folder = folder();
        let mut set = set(&folder);
        for bundle in ["east", "west"] {
            write(folder.path(), &format!("{bundle}/.mif/config.yaml"), "{}");
            let broken = folder.path().join(bundle).join("broken.md");
            std::fs::write(&broken, "closed").unwrap();
            let closed = std::os::unix::fs::PermissionsExt::from_mode(0o000);
            std::fs::set_permissions(&broken, closed).unwrap();
            let ferry = record(folder.path(), &format!("{bundle}/a.md"), 1, "ferry", &[]);
            add(&mut set, &ferry);
        }
        let notes = set.finish().notes;
        assert_eq!(notes.len(), 2, "{notes:?}");
        for (note, bundle) in notes.iter().zip(["east", "west"]) {
            assert!(note.contains(&format!("{bundle}: 1 file(s)")), "{note}");
        }
    }

    #[test]
    fn a_definition_that_cannot_be_used_is_noted() {
        let folder = folder();
        let harbor = "
ontology: {id: harbor, version: 1.0.0}
namespaces: {_semantic: {children: {harbors: {}}}}
entity_types:
  - name: ferry
    base: semantic
    schema: {properties: {name: {$ref: '#/$defs/unheard-of'}}}
";
        write(folder.path(), "ontologies/harbor.yaml", harbor);
        let ferry = record(folder.path(), "records/a.md", 1, "ferry", &["gone.md"]);
        let found = report(&folder, &[&ferry]);
        assert_eq!(
            codes(&found.problems),
            [
                "missing-target relationships[0]",
                "undeclared-relationship relationships[0]"
            ]
        );
        assert_eq!(found.notes.len(), 1);
        let note = &found.notes[0];
        assert!(note.starts_with("the attribute 'name' of the entity type 'ferry' is not checked"));
        assert!(note.ends_with(", in the ontology 'harbor'"), "{note}");
    }

    #[test]
    fn a_name_that_no_document_can_write_is_pointed_at() {
        for name in ["moors_at", "MoorsAt", "Moors-At"] {
            let folder = folder();
            let harbor = HARBOR.replace("moors-at", name);
            write(folder.path(), "ontologies/harbor.yaml", &harbor);
            let ferry = record(folder.path(), "records/a.md", 1, "ferry", &["a.md"]);
            let problems = report(&folder, &[&ferry]).problems;
            assert_eq!(
                problems[0].message,
                format!(
                    "nothing declares the relationship type 'moors-at': the chain of 'harbor' has \
                     '{name}', which no record can use. Write it in lowercase with hyphens where \
                     it is defined"
                )
            );
        }
    }

    #[test]
    fn a_path_without_a_slash_in_front_starts_at_the_folder_of_the_record() {
        let folder = folder();
        let targets = ["places/quay.md", "/places/quay.md", "pier.md"];
        let ferry = record(folder.path(), "records/boats/a.md", 1, "ferry", &targets);
        record(folder.path(), "records/places/quay.md", 2, "ferry", &[]);
        // The one beside the record is meant.
        record(folder.path(), "records/pier.md", 3, "ferry", &[]);
        record(folder.path(), "records/boats/pier.md", 4, "berth", &[]);
        assert_eq!(
            codes(&report(&folder, &[&ferry]).problems),
            [
                "missing-target relationships[0]",
                "forbidden-target relationships[1]",
            ]
        );
    }

    #[test]
    fn a_path_in_other_letters_than_the_file_leads_nowhere() {
        let folder = folder();
        let targets = [
            "../Places/quay.md",
            "../places/Quay.md",
            "../places/quay.md",
        ];
        let ferry = record(folder.path(), "records/boats/a.md", 1, "ferry", &targets);
        record(folder.path(), "records/places/quay.md", 2, "berth", &[]);
        assert_eq!(
            codes(&report(&folder, &[&ferry]).problems),
            [
                "missing-target relationships[0]",
                "missing-target relationships[1]",
            ]
        );
    }

    #[cfg(unix)]
    #[test]
    fn a_configuration_that_a_link_leads_to_outside_the_limit_is_not_read() {
        let folder = folder();
        let secret = write(folder.path(), "secret.yaml", "relationship_types: secret");
        let outside = write(
            folder.path(),
            "outside/config.yaml",
            "linked_bundles: secret",
        );
        let ferry = record(folder.path(), "project/a/a.md", 1, "ferry", &[]);
        std::fs::create_dir(folder.path().join("project/a/.mif")).unwrap();
        let link = folder.path().join("project/a/.mif/config.yaml");
        std::os::unix::fs::symlink(secret, link).unwrap();
        let other = record(folder.path(), "project/b/b.md", 2, "ferry", &[]);
        let link = folder.path().join("project/b/.mif");
        std::os::unix::fs::symlink(outside.parent().unwrap(), link).unwrap();
        for file in [ferry, other] {
            let mut set = set(&folder).within(&folder.path().join("project"));
            assert!(add(&mut set, &file).is_empty());
            let notes = set.finish().notes;
            assert!(
                notes[0].contains("the folder that this check may read"),
                "{notes:?}"
            );
        }
    }

    #[test]
    fn a_record_outside_the_limit_is_noted_when_a_path_from_it_is_not_followed() {
        let folder = folder();
        let ferry = record(folder.path(), "records/a.md", 1, "ferry", &["b.md"]);
        record(folder.path(), "records/b.md", 2, "berth", &[]);
        let mut set = set(&folder).within(&folder.path().join("ontologies"));
        let found = add(&mut set, &ferry);
        assert_eq!(codes(&found), ["missing-target relationships[0]"]);
        let notes = set.finish().notes;
        assert_eq!(notes.len(), 1);
        assert!(
            notes[0].contains("the folder that this check may read"),
            "{notes:?}"
        );
    }

    /// The problems of the first of `files`, in a set with `paths`.
    fn first(folder: &TempDir, paths: &[&str], files: &[&PathBuf]) -> Vec<String> {
        let report = given(folder, paths, files);
        let file = files[0].display().to_string();
        let problems = report.problems.into_iter();
        codes(
            &problems
                .filter(|one| one.file.as_ref() == Some(&file))
                .collect::<Vec<_>>(),
        )
    }

    #[test]
    fn a_set_without_a_configuration_is_one_whatever_names_it() {
        let folder = folder();
        let id = format!("urn:mif:{}", uuid(2));
        let links = [id.as_str(), "/two/b.md", "../two/b.md"];
        let one = record(folder.path(), "one/a.md", 1, "ferry", &links);
        let two = record(folder.path(), "two/b.md", 2, "ferry", &[]);
        let all = [0, 1, 2].map(|index| format!("forbidden-target relationships[{index}]"));
        for paths in [
            &["one", "two"][..],
            &["two", "one"],
            &["."],
            &["one/../two", "one"],
            &[],
        ] {
            assert_eq!(first(&folder, paths, &[&one, &two]), all, "{paths:?}");
            assert_eq!(first(&folder, paths, &[&two, &one]), [""; 0], "{paths:?}");
        }
        // Beside one of the two folders, the other document is named alone.
        assert_eq!(first(&folder, &["one"], &[&one, &two]), all);
    }

    #[test]
    fn two_documents_with_one_id_are_noted() {
        let folder = folder();
        let id = format!("urn:mif:{}", uuid(2));
        let one = record(folder.path(), "records/a.md", 1, "ferry", &[&id]);
        let berth = record(folder.path(), "records/b.md", 2, "berth", &[]);
        let ferry = record(folder.path(), "records/c.md", 2, "ferry", &[]);
        let odd = folder.path().join("records/../records/b.md");
        for configured in [false, true] {
            if configured {
                write(folder.path(), "records/.mif/config.yaml", "{}");
            }
            for others in [[&berth, &ferry], [&ferry, &berth], [&ferry, &odd]] {
                let mut set = set(&folder);
                set.give(&others.map(Clone::clone));
                assert!(add(&mut set, &one).is_empty());
                let notes = set.finish().notes;
                assert_eq!(notes.len(), 1, "{notes:?}");
                assert!(notes[0].starts_with("2 documents have the id"), "{notes:?}");
            }
        }
    }

    #[cfg(unix)]
    #[test]
    fn a_document_that_is_a_link_is_a_target_where_the_link_is() {
        let folder = folder();
        let id = format!("urn:mif:{}", uuid(2));
        let one = record(folder.path(), "records/a.md", 1, "ferry", &["b.md", &id]);
        let elsewhere = record(folder.path(), "elsewhere/b.md", 2, "ferry", &[]);
        let link = folder.path().join("records/b.md");
        std::os::unix::fs::symlink(elsewhere, &link).unwrap();
        for configured in [false, true] {
            if configured {
                write(folder.path(), "records/.mif/config.yaml", "{}");
            }
            assert_eq!(
                first(&folder, &["records"], &[&one, &link]),
                [
                    "forbidden-target relationships[0]",
                    "forbidden-target relationships[1]",
                ]
            );
        }
        // With a limit, a link that leads out of it is not followed.
        let mut set = set(&folder).within(&folder.path().join("records"));
        assert_eq!(codes(&add(&mut set, &one)).len(), 2);
    }

    #[cfg(unix)]
    #[test]
    fn a_document_at_two_places_is_checked_at_both_and_counted_once() {
        let folder = folder();
        let real = record(folder.path(), "records/z/real.md", 1, "ferry", &["b.md"]);
        record(folder.path(), "records/z/b.md", 2, "ferry", &[]);
        let alias = folder.path().join("records/alias.md");
        std::os::unix::fs::symlink(&real, &alias).unwrap();
        for file in [&real, &alias] {
            let mut set = set(&folder);
            set.give(&[alias.clone(), real.clone()]);
            assert_eq!(add(&mut set, file).len(), 2);
            let report = set.finish();
            assert_eq!((report.records, report.errors, report.warnings), (1, 1, 1));
        }
    }

    #[cfg(unix)]
    #[test]
    fn a_folder_that_a_link_leads_to_does_not_hide_its_neighbors() {
        let folder = folder();
        record(folder.path(), "else/a.md", 1, "ferry", &["b.md", "/b.md"]);
        record(folder.path(), "else/b.md", 2, "ferry", &[]);
        write(
            folder.path(),
            "bundle/.mif/config.yaml",
            "relationship_types: [{name: faces}]",
        );
        let link = folder.path().join("bundle/sub");
        std::os::unix::fs::symlink(folder.path().join("else"), &link).unwrap();
        let file = link.join("a.md");
        for paths in [&[][..], &["bundle"], &["else"]] {
            assert_eq!(first(&folder, paths, &[&file]).len(), 2, "{paths:?}");
        }
        // The bundle keeps its configuration, whichever is checked first.
        let inside = json!({
            "ontology": {"id": "harbor"},
            "relationships": [{"type": "faces", "target": "c.md"}],
        });
        let inside = write(folder.path(), "bundle/c.md", &inside.to_string());
        for files in [[&inside, &file], [&file, &inside]] {
            let report = given(&folder, &["bundle"], &files);
            assert_eq!(report.errors, 2, "{:?}", report.problems);
        }
    }

    #[test]
    fn an_empty_list_sets_no_limit_at_its_end() {
        // The record at each end has a type that a list with a name in it refuses.
        for (from, to, expected) in [
            ("[ferry]", "[berth]", &["source", "target"][..]),
            ("[]", "[berth]", &["target"]),
            ("[ferry]", "[]", &["source"]),
            ("[]", "[]", &[]),
        ] {
            let folder = folder();
            let harbor = HARBOR.replace(
                "{from: [ferry], to: [berth]}",
                &format!("{{from: {from}, to: {to}}}"),
            );
            write(folder.path(), "ontologies/harbor.yaml", &harbor);
            let berth = record(folder.path(), "records/a.md", 1, "berth", &["b.md"]);
            record(folder.path(), "records/b.md", 2, "ferry", &[]);
            let expected: Vec<String> = expected
                .iter()
                .map(|end| format!("forbidden-{end} relationships[0]"))
                .collect();
            let found = codes(&report(&folder, &[&berth]).problems);
            assert_eq!(found, expected, "from {from} to {to}");
        }
    }

    #[test]
    fn a_trait_that_nothing_defines_is_noted_once() {
        let folder = folder();
        let reef = "
ontology: {id: harbor, version: 1.0.0}
namespaces: {_semantic: {children: {harbors: {}}}}
traits: {logged: {extends: [dated]}}
entity_types: [{name: ferry, base: semantic, traits: [logged, moored]}]
";
        write(folder.path(), "ontologies/harbor.yaml", reef);
        let ferry = record(folder.path(), "records/a.md", 1, "ferry", &[]);
        let other = record(folder.path(), "records/b.md", 2, "ferry", &[]);
        let notes = report(&folder, &[&ferry, &other]).notes;
        assert_eq!(
            notes,
            [
                "no ontology of the chain of 'harbor' defines the trait 'dated'",
                "no ontology of the chain of 'harbor' defines the trait 'moored'",
            ]
        );
    }

    #[test]
    fn a_part_of_an_ontology_that_is_not_checked_is_noted() {
        let folder = folder();
        let reef = "
ontology: {id: harbor, version: 1.0.0}
namespaces: {_semantic: {children: {harbors: {}}}}
entity_types:
  - name: ferry
    base: semantic
    schema: {type: object, minProperties: 9, additionalProperties: true, x-owner: me}
";
        write(folder.path(), "ontologies/harbor.yaml", reef);
        let ferry = record(folder.path(), "records/a.md", 1, "ferry", &[]);
        let found = report(&folder, &[&ferry]);
        assert!(found.problems.is_empty());
        assert_eq!(
            found.notes,
            [
                "the keyword 'minProperties' in the schema of the entity type 'ferry' is not \
              checked, in the ontology 'harbor'"
            ]
        );
    }

    #[test]
    fn findings_with_an_error_become_one_problem_that_names_each() {
        let folder = folder();
        let berth = record(folder.path(), "records/a.md", 1, "berth", &["gone.md"]);
        let found = report(&folder, &[&berth]).problems;
        let error = refuse_errors(&found).unwrap_err().to_problem();
        assert_eq!(error.exit_code, Some(2));
        assert_eq!(error.status, 422);
        assert_eq!(
            error.detail,
            "the check against the ontology found 1 error: forbidden-source at \
             relationships[0]: 'moors-at' cannot start from the entity type 'berth'; warning: \
             missing-target at relationships[0]: the target 'gone.md' cannot be found"
        );
        let warnings: Vec<CheckFinding> = found.into_iter().take(1).collect();
        assert_eq!(codes(&warnings), ["missing-target relationships[0]"]);
        assert!(refuse_errors(&warnings).is_ok());
    }

    #[test]
    fn a_target_that_cannot_be_read_is_there_and_not_judged() {
        let folder = folder();
        let ferry = record(folder.path(), "records/a.md", 1, "ferry", &["map.png"]);
        write(folder.path(), "records/map.png", "no document");
        assert!(report(&folder, &[&ferry]).problems.is_empty());
    }

    #[test]
    fn a_target_whose_file_cannot_be_opened_is_noted() {
        let folder = folder();
        let ferry = record(folder.path(), "records/a.md", 1, "ferry", &["b.md", "c"]);
        record(folder.path(), "records/b.md", 2, "berth", &[]);
        std::fs::create_dir(folder.path().join("records/c")).unwrap();
        let check = OntologyCheck::load(&folder.path().join("ontologies")).unwrap();
        let mut set = RecordSetCheck::new(check, false, |file: &Path| {
            if file.ends_with("b.md") {
                return Err(std::io::ErrorKind::PermissionDenied.into());
            }
            read(file)
        });
        assert!(add(&mut set, &ferry).is_empty());
        let notes = set.finish().notes;
        assert_eq!(notes.len(), 1, "{notes:?}");
        assert!(notes[0].contains("b.md") && notes[0].contains("not judged"));
    }

    const MISSING: &str = "missing-target relationships[0]";
    const FORBIDDEN: &str = "forbidden-target relationships[0]";

    #[cfg(unix)]
    #[test]
    fn a_link_out_of_the_limit_is_not_read_in_a_configured_bundle_either() {
        let folder = folder();
        let secret = record(folder.path(), "secret.md", 3, "ferry", &[]);
        let ferry = record(folder.path(), "project/a.md", 1, "ferry", &["b.md"]);
        std::os::unix::fs::symlink(secret, folder.path().join("project/b.md")).unwrap();
        let project = ferry.parent().unwrap().to_path_buf();
        for configured in [false, true] {
            if configured {
                write(&project, ".mif/config.yaml", "{}");
            }
            let mut set = set(&folder).within(&project);
            set.give(std::slice::from_ref(&ferry));
            assert_eq!(codes(&add(&mut set, &ferry)), [MISSING], "{configured}");
            let notes = set.finish().notes;
            assert!(notes[0].contains("leads out of the folder"), "{notes:?}");
        }
        // A file that the caller names may be read, wherever a link leads.
        let mut set = set(&folder).within(&project);
        set.give(&[ferry.clone(), project.join("b.md")]);
        assert_eq!(codes(&add(&mut set, &ferry)), [FORBIDDEN]);
    }

    #[cfg(unix)]
    #[test]
    fn an_entity_claimed_by_the_bundle_and_by_a_given_file_is_not_judged() {
        let folder = folder();
        let urn = "urn:mif:entity:ferry:gull";
        let ferry = record(folder.path(), "records/a.md", 1, "ferry", &[urn]);
        write(folder.path(), "records/.mif/config.yaml", "{}");
        let gull = "id: gull\ntype: Ferry\n";
        write(folder.path(), "records/.mif/entities/gull.yaml", gull);
        // The walk of a bundle follows no link, so only the caller names this one.
        described(&folder, "elsewhere/b.md", 2, "ferry", urn);
        let link = folder.path().join("records/b.md");
        std::os::unix::fs::symlink(folder.path().join("elsewhere/b.md"), &link).unwrap();
        let alone = given(&folder, &[], &[&ferry]).problems;
        assert_eq!(codes(&alone), [FORBIDDEN]);
        let both = given(&folder, &[], &[&ferry, &link]).problems;
        assert_eq!(codes(&both), [format!("repeated-entity {urn}")]);
    }

    #[test]
    fn a_record_in_no_bundle_is_not_led_to_a_bundle_beside_it() {
        let folder = folder();
        let id = format!("urn:mif:{}", uuid(2));
        let ferry = record(folder.path(), "records/a.md", 1, "ferry", &[&id]);
        record(folder.path(), "atlas/b.md", 2, "ferry", &[]);
        let paths = ["atlas", "records"];
        assert_eq!(first(&folder, &paths, &[&ferry]), [FORBIDDEN]);
        write(folder.path(), "atlas/.mif/config.yaml", "{}");
        assert_eq!(first(&folder, &paths, &[&ferry]), [MISSING]);
        record(folder.path(), "records/c.md", 2, "berth", &[]);
        assert_eq!(first(&folder, &paths, &[&ferry]), [""; 0]);
    }

    #[test]
    fn a_bundle_in_a_linked_one_is_not_linked_to() {
        let folder = folder();
        let id = format!("urn:mif:{}", uuid(2));
        let ferry = record(folder.path(), "records/a.md", 1, "ferry", &[&id]);
        let config = "linked_bundles: [{name: atlas, location: ../atlas}]";
        write(folder.path(), "records/.mif/config.yaml", config);
        let inner = record(folder.path(), "atlas/inner/b.md", 2, "ferry", &[]);
        assert_eq!(first(&folder, &[], &[&ferry, &inner]), [FORBIDDEN]);
        write(folder.path(), "atlas/inner/.mif/config.yaml", "{}");
        assert_eq!(first(&folder, &[], &[&ferry, &inner]), [MISSING]);
    }

    #[test]
    fn a_file_with_a_reserved_name_is_no_target() {
        let folder = folder();
        let id = format!("urn:mif:{}", uuid(2));
        let ferry = record(
            folder.path(),
            "records/a.md",
            1,
            "ferry",
            &[&id, "index.md"],
        );
        let index = record(folder.path(), "records/index.md", 2, "ferry", &[]);
        // It is there, and is no concept (MIF specification, section 3.3).
        for files in [&[&ferry][..], &[&ferry, &index]] {
            assert_eq!(first(&folder, &["records"], files), [MISSING]);
        }
    }

    #[test]
    fn bundles_whose_configuration_may_not_be_read_stay_apart() {
        let folder = folder();
        let urn = "urn:mif:entity:berth:quay";
        let mut files = Vec::new();
        for (name, number) in [("one", 1), ("two", 2)] {
            write(folder.path(), &format!("{name}/.mif/config.yaml"), "{}");
            let file = format!("{name}/a.md");
            files.push(described(&folder, &file, number, "berth", urn));
        }
        let mut set = set(&folder).within(&folder.path().join("ontologies"));
        set.give(&files);
        for file in &files {
            add(&mut set, file);
        }
        assert_eq!(set.finish().problems, []);
    }

    #[test]
    fn the_entities_of_a_folder_below_belong_to_a_set_without_a_configuration() {
        let folder = folder();
        let link = "urn:mif:entity:ferry:gull";
        let ferry = record(folder.path(), "records/sub/a.md", 1, "ferry", &[link]);
        let gull = "id: gull\ntype: Ferry\n";
        write(folder.path(), "records/sub/.mif/entities/gull.yaml", gull);
        assert_eq!(first(&folder, &["records"], &[&ferry]), [FORBIDDEN]);
        assert_eq!(first(&folder, &["records/sub"], &[&ferry]), [FORBIDDEN]);
    }

    #[test]
    fn an_entity_in_a_linked_bundle_below_is_not_claimed_by_the_bundle_that_links() {
        let folder = folder();
        let config = "linked_bundles: [{name: atlas, location: atlas}, {name: inner, location: \
                      atlas/inner}]";
        write(folder.path(), "records/.mif/config.yaml", config);
        let urn = "urn:mif:entity:berth:quay";
        described(&folder, "records/b.md", 2, "berth", urn);
        described(&folder, "records/atlas/c.md", 3, "berth", urn);
        described(&folder, "records/atlas/inner/d.md", 4, "berth", urn);
        let plain = record(folder.path(), "other/a.md", 1, "ferry", &[]);
        let atlas = record(folder.path(), "records/atlas/a.md", 5, "ferry", &[urn]);
        // The folder is given, and none of the documents in it is checked.
        assert_eq!(given(&folder, &["records"], &[&plain]).problems, []);
        assert_eq!(given(&folder, &["records"], &[&atlas]).problems, []);
    }

    #[test]
    fn a_concept_without_an_id_claims_its_entity() {
        let folder = folder();
        let urn = "urn:mif:entity:ferry:gull";
        let ferry = record(folder.path(), "records/a.md", 1, "ferry", &[urn]);
        let nameless = json!({"entity": {"entity_type": "ferry", "entity_id": "gull"}});
        let file = write(folder.path(), "records/b.md", &document(&nameless));
        for configured in [false, true] {
            if configured {
                write(folder.path(), "records/.mif/config.yaml", "{}");
            }
            for (paths, files) in [(&["records"][..], &[&ferry][..]), (&[], &[&ferry, &file])] {
                assert_eq!(first(&folder, paths, files), [FORBIDDEN], "{paths:?}");
            }
        }
    }

    #[test]
    fn a_display_name_is_the_type_that_an_ontology_writes_with_hyphens() {
        let folder = folder();
        let ferry = record(folder.path(), "records/a.md", 1, "ferry", &["b.md", "c.md"]);
        record(folder.path(), "records/b.md", 2, "Berth", &[]);
        record(folder.path(), "records/c.md", 3, "Ferry", &[]);
        let found = first(&folder, &["records"], &[&ferry]);
        assert_eq!(found, ["forbidden-target relationships[1]"]);
    }

    #[test]
    fn a_configuration_with_a_statement_that_is_not_used_is_reported_once_for_its_bundle() {
        let folder = folder();
        let config = "relationship_types: [{name: Uses, symmetric: true}, {name: MoorsAt, \
                      inverse: Holds}]";
        let mut files = Vec::new();
        for (bundle, number) in [("east", 1), ("west", 3)] {
            write(folder.path(), &format!("{bundle}/.mif/config.yaml"), config);
            for number in [number, number + 1] {
                let file = format!("{bundle}/{number}.md");
                files.push(record(folder.path(), &file, number, "berth", &[]));
            }
        }
        let files: Vec<&PathBuf> = files.iter().collect();
        let report = report(&folder, &files);
        assert_eq!(
            codes(&report.problems),
            [
                "fixed-core-type relationship_types[0].symmetric",
                "fixed-core-type relationship_types[0].symmetric"
            ]
        );
        assert_eq!((report.errors, report.warnings), (0, 2));
        for (found, bundle) in report.problems.iter().zip(["east", "west"]) {
            let file = found.file.as_deref().unwrap();
            assert!(
                file.contains(bundle) && file.ends_with("config.yaml"),
                "{file}"
            );
            assert_eq!((&found.record, &found.ontology), (&None, &None));
        }
    }

    #[test]
    fn a_problem_of_a_configuration_is_named_with_its_file_beside_an_error() {
        let folder = folder();
        let config = "relationship_types: [{name: Uses, symmetric: true}]";
        write(folder.path(), ".mif/config.yaml", config);
        let quay = record(folder.path(), "quay.md", 1, "berth", &["quay.md"]);
        let findings = add(&mut set(&folder), &quay);
        let error = refuse_errors(&findings).unwrap_err().to_string();
        let expected = "config.yaml: fixed-core-type at relationship_types[0].symmetric";
        assert!(error.contains(expected), "{error}");
    }

    #[test]
    fn a_problem_of_a_configuration_comes_with_one_record_and_the_path_that_was_given() {
        let folder = folder();
        let config = "relationship_types: [{name: Uses, symmetric: true}]";
        write(folder.path(), "records/.mif/config.yaml", config);
        let files = [("a.md", 1), ("sub/b.md", 2)].map(|(file, number)| {
            record(&folder.path().join("records"), file, number, "berth", &[])
        });
        let mut set = set(&folder);
        let first = add(&mut set, &files[0]);
        let expected = folder.path().join("records").join(".mif/config.yaml");
        assert_eq!(first[0].file.as_deref(), expected.to_str());
        assert_eq!(add(&mut set, &files[1]), []);
        assert_eq!(set.finish().problems, first);
    }

    #[test]
    fn a_type_that_an_unread_configuration_can_make_symmetric_may_run_both_ways() {
        let folder = folder();
        let config = "relationship_types: [{name: MoorsAt, symmetric: true}]";
        write(folder.path(), ".mif/config.yaml", config);
        let berth = record(folder.path(), "project/a.md", 1, "berth", &["b.md", "c.md"]);
        record(folder.path(), "project/b.md", 2, "ferry", &[]);
        record(folder.path(), "project/c.md", 3, "berth", &[]);
        let project = berth.parent().unwrap();
        // From a berth to a berth fits neither way.
        let expected = ["forbidden-source relationships[1]"];
        for mut set in [set(&folder), set(&folder).within(project)] {
            assert_eq!(codes(&add(&mut set, &berth)), expected);
        }
    }
}
