//! The links from one bundle to another (MIF 1.6.0, section 5.3.1).

#[cfg(test)]
mod linked_bundles {
    use std::fs;
    use std::path::{Path, PathBuf};

    use mif_core::{BUNDLE_CONFIG, LinkedBundle, LinkedBundleProblem, bundle_root, linked_bundles};
    use mif_problem::ToProblem;
    use mif_resolve::{BundleRecords, OWN_BUNDLE, Outcome};

    const HERE: &str = "aaaaaaaa-0000-4000-8000-000000000001";
    const THERE: &str = "aaaaaaaa-0000-4000-8000-000000000002";
    const BOTH: &str = "aaaaaaaa-0000-4000-8000-000000000003";
    const NOWHERE: &str = "aaaaaaaa-0000-4000-8000-000000000009";

    /// What a target comes to, as far as these tests ask.
    #[derive(Debug, PartialEq, Eq)]
    enum Resolution {
        NoRule,
        Malformed,
        Own(PathBuf),
        Linked {
            bundle: String,
            file: PathBuf,
            also_in: Vec<String>,
        },
        Unresolved,
    }

    fn ask(links: &BundleRecords, target: &str) -> Resolution {
        let answer = links.resolve(target);
        match answer.outcome {
            Outcome::NotDereferenceable(_) => Resolution::NoRule,
            Outcome::Malformed(_) => Resolution::Malformed,
            Outcome::Unresolved => Resolution::Unresolved,
            Outcome::Found(found) if found.source == OWN_BUNDLE => {
                Resolution::Own(found.place.unwrap())
            },
            Outcome::Found(found) => Resolution::Linked {
                bundle: found.source,
                file: found.place.unwrap(),
                also_in: answer.also_in.into_iter().map(|at| at.source).collect(),
            },
            Outcome::Ambiguous(records) => unreachable!("{records:?}"),
        }
    }

    fn is_in_universe(answer: &Resolution) -> bool {
        matches!(answer, Resolution::Linked { bundle, .. } if bundle == "universe")
    }

    fn within(root: &Path, declared: Vec<LinkedBundle>, allowed: &Path) -> BundleRecords {
        BundleRecords::with_declared(root, declared, Some(allowed), &|| false)
    }

    fn concept(folder: &Path, name: &str, id: &str) {
        fs::create_dir_all(folder).unwrap();
        fs::write(folder.join(name), format!("---\nid: {id}\n---\n\nText.\n")).unwrap();
    }

    fn config(root: &Path, text: &str) {
        fs::create_dir_all(root.join(".mif")).unwrap();
        fs::write(root.join(BUNDLE_CONFIG), text).unwrap();
    }

    /// A story bundle that links to `universe` and then `second`.
    fn bundles() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        let story = dir.path().join("story");
        concept(&story.join("semantic"), "scene.md", HERE);
        config(
            &story,
            "linked_bundles:\n  - name: universe\n    location: ../universe\n  - name: second\n    \
             location: ../second\n",
        );
        concept(&dir.path().join("universe"), "harbor.md", THERE);
        concept(&dir.path().join("universe"), "shared.md", BOTH);
        concept(
            &dir.path().join("second"),
            "shared.md",
            &BOTH.to_uppercase(),
        );
        dir
    }

    fn urn(uuid: &str) -> String {
        format!("urn:mif:{uuid}")
    }

    #[test]
    fn a_target_resolves_in_the_bundle_then_in_the_linked_bundles_in_order() {
        let dir = bundles();
        let links = BundleRecords::read(&dir.path().join("story")).unwrap();
        assert_eq!(links.declared(), 2);
        assert!(links.notes().is_empty(), "{:?}", links.notes());

        assert!(
            matches!(ask(&links, &urn(HERE)), Resolution::Own(file) if file.ends_with("scene.md"))
        );
        let harbor = fs::canonicalize(dir.path().join("universe").join("harbor.md")).unwrap();
        assert_eq!(
            ask(&links, &urn(THERE)),
            Resolution::Linked {
                bundle: "universe".to_owned(),
                file: harbor,
                also_in: Vec::new(),
            }
        );
        // Held by both linked bundles: the first declared is the answer.
        let shared = fs::canonicalize(dir.path().join("universe").join("shared.md")).unwrap();
        assert_eq!(
            ask(&links, &urn(BOTH)),
            Resolution::Linked {
                bundle: "universe".to_owned(),
                file: shared,
                also_in: vec!["second".to_owned()],
            }
        );
        assert_eq!(ask(&links, &urn(NOWHERE)), Resolution::Unresolved);
    }

    #[test]
    fn uuids_are_compared_without_regard_to_letter_case() {
        let dir = bundles();
        let links = BundleRecords::read(&dir.path().join("story")).unwrap();
        assert!(is_in_universe(&ask(&links, &urn(&THERE.to_uppercase()))));
    }

    #[test]
    fn the_rule_does_not_apply_to_other_targets() {
        let dir = bundles();
        let links = BundleRecords::read(&dir.path().join("story")).unwrap();
        for target in [
            "../universe/harbor.md",
            "https://example.org/a",
            "urn:isbn:0451450523",
            "urn:mif:agent:writer",
            "urn:mif:activity:extraction:mem-001",
            "urn:mif:conversation:conv-456",
            "urn:mif:vector:550e8400-e29b-41d4-a716-446655440000",
            "urn:mif:bundle:ncp-requirements",
        ] {
            assert_eq!(ask(&links, target), Resolution::NoRule, "{target}");
        }
        for target in [
            "urn:mif:my-note",
            "urn:mif:aaaaaaaa-0000-4000-8000-00000000000",
        ] {
            assert_eq!(ask(&links, target), Resolution::Malformed, "{target}");
        }
    }

    #[test]
    fn the_bundles_of_a_linked_bundle_are_not_followed() {
        let dir = bundles();
        config(
            &dir.path().join("universe"),
            "linked_bundles:\n  - name: far\n    location: ../far\n",
        );
        concept(&dir.path().join("far"), "moon.md", NOWHERE);
        let links = BundleRecords::read(&dir.path().join("story")).unwrap();
        assert_eq!(ask(&links, &urn(NOWHERE)), Resolution::Unresolved);
    }

    #[test]
    fn a_bundle_with_no_configuration_declares_none() {
        let dir = tempfile::tempdir().unwrap();
        concept(dir.path(), "a.md", HERE);
        let links = BundleRecords::read(dir.path()).unwrap();
        assert_eq!(links.declared(), 0);
        assert!(matches!(ask(&links, &urn(HERE)), Resolution::Own(_)));
        assert_eq!(ask(&links, &urn(THERE)), Resolution::Unresolved);

        // A file with other keys only, and an empty file, declare none too.
        config(dir.path(), "relationship_types: []\n");
        assert!(linked_bundles(dir.path()).unwrap().is_empty());
        config(dir.path(), "");
        assert!(linked_bundles(dir.path()).unwrap().is_empty());
    }

    #[test]
    fn locations_that_are_not_read_are_noted_by_name() {
        let dir = bundles();
        let story = dir.path().join("story");
        fs::write(dir.path().join("a-file"), "text").unwrap();
        config(
            &story,
            "linked_bundles:\n  - name: remote\n    location: https://example.org/bundles/a/\n  - \
             name: missing\n    location: ../not-there\n  - name: a-file\n    location: \
             ../a-file\n  - name: itself\n    location: .\n  - name: parent\n    location: ..\n  - \
             name: root\n    location: /\n  - name: universe\n    location: ../universe\n",
        );
        let links = BundleRecords::read(&story).unwrap();
        let noted: Vec<(&str, &LinkedBundleProblem)> = links
            .notes()
            .iter()
            .map(|note| (note.name.as_str(), &note.problem))
            .collect();
        assert_eq!(
            noted,
            [
                ("remote", &LinkedBundleProblem::Uri),
                ("missing", &LinkedBundleProblem::NotAFolder),
                ("a-file", &LinkedBundleProblem::NotAFolder),
                ("itself", &LinkedBundleProblem::HoldsDeclaringBundle),
                ("parent", &LinkedBundleProblem::HoldsDeclaringBundle),
                ("root", &LinkedBundleProblem::HoldsDeclaringBundle),
            ]
        );
        // A bundle that is not read holds nothing; the one after it is read.
        assert!(is_in_universe(&ask(&links, &urn(THERE))));
        let text = links.notes()[0].to_string();
        assert!(
            text.starts_with("linked bundle 'remote': location https://"),
            "{text}"
        );
    }

    #[cfg(unix)]
    #[test]
    fn another_spelling_of_a_holding_folder_is_not_read() {
        let dir = bundles();
        let story = dir.path().join("story");
        let link = dir.path().join("link-to-parent");
        std::os::unix::fs::symlink(dir.path(), &link).unwrap();
        config(
            &story,
            &format!(
                "linked_bundles:\n  - name: by-link\n    location: {}\n",
                link.display()
            ),
        );
        let links = BundleRecords::read(&story).unwrap();
        assert_eq!(
            links.notes()[0].problem,
            LinkedBundleProblem::HoldsDeclaringBundle
        );
    }

    #[cfg(unix)]
    #[test]
    fn a_linked_bundle_that_cannot_be_read_in_full_is_noted() {
        use std::os::unix::fs::PermissionsExt;

        let dir = bundles();
        let closed = dir.path().join("universe").join("people");
        concept(&closed, "ada.md", NOWHERE);
        fs::set_permissions(&closed, fs::Permissions::from_mode(0o000)).unwrap();
        let listable = fs::read_dir(&closed).is_ok(); // true for a superuser
        let links = BundleRecords::read(&dir.path().join("story"));
        fs::set_permissions(&closed, fs::Permissions::from_mode(0o700)).unwrap();
        let links = links.unwrap();
        if listable {
            return;
        }
        assert_eq!(links.notes().len(), 1, "{:?}", links.notes());
        assert_eq!(links.notes()[0].name, "universe");
        assert_eq!(links.notes()[0].problem, LinkedBundleProblem::PartlyRead(1));
        assert_eq!(ask(&links, &urn(NOWHERE)), Resolution::Unresolved);
    }

    #[test]
    fn reserved_files_and_hidden_folders_hold_no_concept() {
        let dir = tempfile::tempdir().unwrap();
        concept(dir.path(), "index.md", HERE);
        concept(&dir.path().join(".obsidian"), "a.md", THERE);
        concept(&dir.path().join("node_modules"), "a.md", THERE);
        concept(&dir.path().join(".mif").join("entities"), "ada.md", BOTH);
        let links = BundleRecords::read(dir.path()).unwrap();
        assert_eq!(ask(&links, &urn(HERE)), Resolution::Unresolved);
        assert_eq!(ask(&links, &urn(THERE)), Resolution::Unresolved);
        assert!(matches!(ask(&links, &urn(BOTH)), Resolution::Own(_)));
    }

    #[test]
    fn a_malformed_configuration_is_an_error() {
        let dir = tempfile::tempdir().unwrap();
        for (text, reason) in [
            ("linked_bundles: [", "linked_bundles"),
            ("linked_bundles: universe\n", "invalid type"),
            ("linked_bundles:\n  - name: universe\n", "location"),
            (
                "linked_bundles:\n  - name: universe\n    location: ../u\n    extra: 1\n",
                "extra",
            ),
            (
                "linked_bundles:\n  - name: The Universe\n    location: ../u\n",
                "not lower-case",
            ),
            (
                "linked_bundles:\n  - name: universe\n    location: ''\n",
                "empty location",
            ),
            (
                "linked_bundles:\n  - name: universe\n    location: ../u\n  - name: universe\n    \
                 location: ../v\n",
                "more than once",
            ),
        ] {
            config(dir.path(), text);
            let error = BundleRecords::read(dir.path()).unwrap_err();
            let message = error.to_string();
            assert!(
                message.contains(reason) || text.ends_with('['),
                "{text}: {message}"
            );
            assert!(message.contains("config.yaml"), "{message}");
            let problem = error.to_problem();
            assert!(problem.problem_type.contains("bundle-config-invalid/v1"));
            assert_eq!(problem.exit_code, Some(2));
        }
    }

    #[test]
    fn a_linked_bundle_inside_the_bundle_keeps_its_concepts() {
        let dir = tempfile::tempdir().unwrap();
        concept(dir.path(), "scene.md", HERE);
        concept(&dir.path().join("universe"), "harbor.md", THERE);
        config(
            dir.path(),
            "linked_bundles:\n  - name: universe\n    location: ./universe\n",
        );
        let links = BundleRecords::read(dir.path()).unwrap();
        assert!(links.notes().is_empty(), "{:?}", links.notes());
        assert!(matches!(ask(&links, &urn(HERE)), Resolution::Own(_)));
        assert!(is_in_universe(&ask(&links, &urn(THERE))));
    }

    #[cfg(unix)]
    #[test]
    fn what_the_bundle_itself_could_not_read_is_counted() {
        use std::os::unix::fs::PermissionsExt;

        let dir = bundles();
        let closed = dir.path().join("story").join("private");
        concept(&closed, "secret.md", NOWHERE);
        fs::set_permissions(&closed, fs::Permissions::from_mode(0o000)).unwrap();
        let listable = fs::read_dir(&closed).is_ok(); // true for a superuser
        let links = BundleRecords::read(&dir.path().join("story"));
        fs::set_permissions(&closed, fs::Permissions::from_mode(0o700)).unwrap();
        if !listable {
            assert_eq!(links.unwrap().own().unread(), 1);
        }
    }

    #[test]
    fn a_folder_with_a_configuration_of_its_own_is_another_bundle() {
        let dir = bundles();
        let story = dir.path().join("story");
        // Not declared by `story`, and a bundle all the same.
        concept(&story.join("drafts"), "x.md", NOWHERE);
        config(&story.join("drafts"), "");
        let links = BundleRecords::read(&story).unwrap();
        assert_eq!(ask(&links, &urn(NOWHERE)), Resolution::Unresolved);
        // And a file in it has that folder as its bundle.
        assert_eq!(
            bundle_root(&story.join("drafts").join("x.md")),
            Some(fs::canonicalize(story.join("drafts")).unwrap())
        );
    }

    #[test]
    fn a_linked_bundle_outside_the_allowed_folder_is_not_read() {
        let dir = bundles();
        let story = dir.path().join("story");
        let declared = linked_bundles(&story).unwrap();
        // Allowed: the folder that holds all three bundles.
        let allowed = fs::canonicalize(dir.path()).unwrap();
        let links = within(&story, declared.clone(), &allowed);
        assert!(links.notes().is_empty(), "{:?}", links.notes());
        // Allowed: the story bundle alone. Both linked bundles are outside.
        let allowed = fs::canonicalize(&story).unwrap();
        let links = within(&story, declared, &allowed);
        let problems: Vec<&LinkedBundleProblem> =
            links.notes().iter().map(|note| &note.problem).collect();
        assert_eq!(problems, [&LinkedBundleProblem::OutsideAllowedFolder; 2]);
        assert_eq!(ask(&links, &urn(THERE)), Resolution::Unresolved);
        assert!(
            links.notes()[0]
                .to_string()
                .contains("not a folder inside the folder")
        );
    }

    #[test]
    fn a_linked_bundle_inside_the_bundle_that_may_not_be_read_is_not_read_as_its_own() {
        let dir = tempfile::tempdir().unwrap();
        concept(&dir.path().join("set"), "scene.md", HERE);
        concept(&dir.path().join("universe"), "harbor.md", THERE);
        config(
            dir.path(),
            "linked_bundles:\n  - name: universe\n    location: ./universe\n",
        );
        let allowed = fs::canonicalize(dir.path().join("set")).unwrap();
        let declared = linked_bundles(dir.path()).unwrap();
        let links = within(dir.path(), declared, &allowed);
        assert_eq!(
            links.notes()[0].problem,
            LinkedBundleProblem::OutsideAllowedFolder
        );
        assert_eq!(ask(&links, &urn(THERE)), Resolution::Unresolved);
        assert!(matches!(ask(&links, &urn(HERE)), Resolution::Own(_)));
    }

    #[cfg(unix)]
    #[test]
    fn a_link_to_a_file_is_not_followed() {
        let dir = bundles();
        let story = dir.path().join("story");
        // To a file outside the bundle, and to a file of a linked bundle.
        concept(&dir.path().join("private"), "secret.md", NOWHERE);
        std::os::unix::fs::symlink(
            dir.path().join("private").join("secret.md"),
            story.join("leak.md"),
        )
        .unwrap();
        std::os::unix::fs::symlink(
            dir.path().join("universe").join("harbor.md"),
            story.join("alias.md"),
        )
        .unwrap();
        let links = BundleRecords::read(&story).unwrap();
        assert_eq!(links.own().unread(), 0);
        assert_eq!(ask(&links, &urn(NOWHERE)), Resolution::Unresolved);
        // The concept of the linked bundle is still the linked bundle's.
        assert!(is_in_universe(&ask(&links, &urn(THERE))));
    }

    #[test]
    fn with_a_limit_every_refusal_has_one_answer() {
        let dir = bundles();
        let story = dir.path().join("story");
        fs::write(story.join("a-file"), "text").unwrap();
        let allowed = fs::canonicalize(&story).unwrap();
        let entry = |name: &str, location: &str| LinkedBundle {
            name: name.to_owned(),
            location: location.to_owned(),
        };
        let mut declared = vec![
            entry("there", "../universe"),
            entry("not-there", "/no/such/folder/anywhere"),
            entry("missing-inside", "./missing"),
            entry("a-file", "./a-file"),
            entry("holder", ".."),
        ];
        // A link inside the bundle that leads outside it.
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(dir.path().join("universe"), story.join("probe")).unwrap();
            declared.push(entry("by-link", "./probe"));
        }
        let count = declared.len();
        declared.push(entry("remote", "https://example.org/a/"));
        let links = within(&story, declared, &allowed);
        let problems: Vec<&LinkedBundleProblem> =
            links.notes().iter().map(|note| &note.problem).collect();
        assert_eq!(problems.len(), count + 1, "{problems:?}");
        assert!(
            problems[..count]
                .iter()
                .all(|problem| **problem == LinkedBundleProblem::OutsideAllowedFolder),
            "{problems:?}"
        );
        assert_eq!(problems[count], &LinkedBundleProblem::Uri);
        assert_eq!(ask(&links, &urn(THERE)), Resolution::Unresolved);
    }

    #[test]
    fn a_location_written_in_another_spelling_of_the_allowed_folder_is_read() {
        let dir = bundles();
        let story = dir.path().join("story");
        // The temporary folder's own spelling may differ from its resolved
        // one (`/tmp` and `/private/tmp`); the declaration uses the first.
        let written = dir.path().join("universe");
        let declared = vec![LinkedBundle {
            name: "universe".to_owned(),
            location: written.display().to_string(),
        }];
        let allowed = fs::canonicalize(dir.path()).unwrap();
        let links = within(&story, declared, &allowed);
        assert!(links.notes().is_empty(), "{:?}", links.notes());
        assert!(matches!(
            ask(&links, &urn(THERE)),
            Resolution::Linked { .. }
        ));
    }

    #[test]
    fn a_declared_bundle_inside_another_declared_bundle_keeps_its_concepts() {
        let dir = bundles();
        let story = dir.path().join("story");
        concept(
            &dir.path().join("universe").join("characters"),
            "ada.md",
            NOWHERE,
        );
        for order in [
            "  - name: chars\n    location: ../universe/characters\n  - name: universe\n    \
             location: ../universe\n",
            "  - name: universe\n    location: ../universe\n  - name: chars\n    location: \
             ../universe/characters\n",
        ] {
            config(&story, &format!("linked_bundles:\n{order}"));
            let links = BundleRecords::read(&story).unwrap();
            assert_eq!(
                ask(&links, &urn(NOWHERE)),
                Resolution::Linked {
                    bundle: "chars".to_owned(),
                    file: fs::canonicalize(
                        dir.path()
                            .join("universe")
                            .join("characters")
                            .join("ada.md")
                    )
                    .unwrap(),
                    also_in: Vec::new(),
                },
                "{order}"
            );
        }
    }
}
