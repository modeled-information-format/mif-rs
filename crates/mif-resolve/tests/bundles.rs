//! The files of invented bundles, and the checks against an ontology.

#[cfg(test)]
mod bundles {
    use std::fs;
    use std::path::Path;

    use mif_core::DeclaredTypes;
    use mif_ontology::{ResolvedOntology, load_definitions_from_dir};
    use mif_resolve::{
        BundleRecords, Finding, Identifier, Located, Ontologies, Outcome, Record, Resolution,
        SourceError, Told, Vocabulary, type_token,
    };

    const OWN: &str = "aaaaaaaa-0000-4000-8000-000000000001";
    const NEAR: &str = "aaaaaaaa-0000-4000-8000-000000000002";
    const SHARED: &str = "aaaaaaaa-0000-4000-8000-000000000003";
    const FAR: &str = "aaaaaaaa-0000-4000-8000-000000000004";

    fn write(root: &Path, file: &str, text: &str) {
        let path = root.join(file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn concept(root: &Path, file: &str, id: &str) {
        write(root, file, &format!("---\nid: {id}\n---\n\nText.\n"));
    }

    /// `harbor` links to `near` and `other`; `near` links to `far`.
    fn bundles() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        let harbor = dir.path().join("harbor");
        concept(&harbor, "a.md", OWN);
        concept(&harbor, "copy.md", &OWN.to_uppercase());
        write(
            &harbor,
            ".mif/config.yaml",
            "linked_bundles:\n  - {name: near, location: ../near}\n  - {name: gone, location: \
             ../gone}\n  - {name: other, location: ../other}\nentity_types:\n  - name: LightHouse\n",
        );
        write(
            &harbor,
            ".mif/entities/person/ada.yaml",
            "id: ada\ntype: Person\nname: Ada\n",
        );
        write(&harbor, ".mif/entities/person/broken.yaml", "name: No id\n");
        // An entity file and a concept that both describe one entity.
        write(
            &harbor,
            ".mif/entities/ship/tern.yaml",
            "id: tern\ntype: Ship\nname: Tern\n",
        );
        write(
            &harbor,
            "tern.md",
            "---\nid: aaaaaaaa-0000-4000-8000-000000000009\nentity:\n  name: Tern\n  entity_type: \
             ship\n  entity_id: urn:mif:entity:ship:tern\n---\n\nText.\n",
        );
        let near = dir.path().join("near");
        concept(&near, "b.md", NEAR);
        concept(&near, "s.md", SHARED);
        write(
            &near,
            ".mif/config.yaml",
            "linked_bundles:\n  - {name: far, location: ../far}\n",
        );
        write(
            &near,
            ".mif/entities/person/bo.yaml",
            "id: bo\ntype: Person\nname: Bo\n",
        );
        concept(&dir.path().join("other"), "s.md", &SHARED.to_uppercase());
        concept(&dir.path().join("far"), "c.md", FAR);
        dir
    }

    fn resolver(dir: &tempfile::TempDir) -> BundleRecords {
        BundleRecords::read(&dir.path().join("harbor")).unwrap()
    }

    fn found(answer: &Resolution) -> &Located {
        answer.found().unwrap()
    }

    fn told<'a>(answer: &'a Resolution, source: &str) -> &'a Told {
        let step = answer.trail.iter().find(|step| step.source == source);
        &step.unwrap().told
    }

    #[test]
    fn concepts_are_found_in_the_order_of_the_specification() {
        let dir = bundles();
        let resolver = resolver(&dir);
        let ask = |uuid: &str| resolver.resolve(&format!("urn:mif:{uuid}"));

        let own = ask(OWN);
        assert!(found(&own).place.as_ref().unwrap().ends_with("harbor/a.md"));
        // A second file of the bundle with the id is told, and is no answer.
        assert_eq!(own.also_in.len(), 1);

        let shared = ask(SHARED);
        assert_eq!(found(&shared).source, "near");
        assert_eq!(shared.also_in[0].source, "other");
        assert_eq!(told(&shared, "own bundle"), &Told::HoldsNone);
        assert_eq!(told(&shared, "gone"), &Told::Failed(SourceError::NotRead));

        // The bundles of a linked bundle are not followed.
        assert_eq!(ask(FAR).outcome, Outcome::Unresolved);
        assert_eq!(
            found(&resolver.resolve(&format!("URN:MIF:{NEAR}"))).source,
            "near"
        );
    }

    #[test]
    fn an_entity_file_is_found_in_the_own_bundle_only() {
        let dir = bundles();
        let resolver = resolver(&dir);
        let ada = resolver.resolve("urn:mif:entity:person:ada");
        assert_eq!(found(&ada).record, Record::Entity);
        assert_eq!(found(&ada).entity_type.as_deref(), Some("Person"));

        let bo = resolver.resolve("urn:mif:entity:person:bo");
        assert_eq!(bo.outcome, Outcome::Unresolved);
        assert_eq!(told(&bo, "near"), &Told::NotAskedForEntities);

        assert_eq!(resolver.own().unusable().len(), 1);
    }

    #[test]
    fn an_entity_file_and_a_concept_with_one_identifier_are_ambiguous() {
        let dir = bundles();
        let answer = resolver(&dir).resolve("urn:mif:entity:ship:tern");
        let Outcome::Ambiguous(records) = &answer.outcome else {
            unreachable!("{answer:?}");
        };
        let kinds: Vec<Record> = records.iter().map(|record| record.record).collect();
        assert_eq!(kinds, [Record::Entity, Record::ConceptOfEntity]);
    }

    const SEA: &str = "
    ontology: {id: sea, version: 1.0.0}
    entity_types:
      - {name: vessel, base: semantic}
      - {name: contract, base: semantic}
    relationships:
      near: {from: [], to: []}
      moored-at: {from: [vessel], to: [quay]}
      signals: {from: [vessel], to: [quay], symmetric: true}
    ";

    const HARBOR: &str = "
    ontology: {id: harbor, version: 1.0.0, extends: [sea]}
    entity_types:
      - {name: ship, base: semantic, subtype_of: [vessel]}
      - {name: tall-ship, base: semantic, subtype_of: [ship]}
      - {name: quay, base: semantic}
    ";

    /// Declares `contract` too, which is not the `contract` of `sea`.
    const LAW: &str = "
    ontology: {id: law, version: 1.0.0}
    entity_types:
      - {name: contract, base: semantic, subtype_of: [instrument]}
      - {name: instrument, base: semantic}
    relationships:
      amends: {from: [instrument], to: [instrument]}
    ";

    fn ontology(id: &str) -> ResolvedOntology {
        let dir = tempfile::tempdir().unwrap();
        for (name, text) in [("sea", SEA), ("harbor", HARBOR), ("law", LAW)] {
            fs::write(dir.path().join(format!("{name}.yaml")), text).unwrap();
        }
        let definitions = load_definitions_from_dir(dir.path()).unwrap();
        ResolvedOntology::resolve(id, &definitions).unwrap()
    }

    #[test]
    fn the_ontologies_of_a_bundle_may_lie_in_folders() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("bundle");
        assert!(Ontologies::of_bundle(&root).unwrap().is_none());
        write(&root, ".mif/ontologies/sea.yaml", SEA);
        write(&root, ".mif/ontologies/domain/harbor.ontology.yaml", HARBOR);
        write(&root, ".mif/ontologies/.old/harbor.yaml", "ontology: [");
        let found = Ontologies::of_bundle(&root).unwrap().unwrap();
        assert!(
            found
                .resolve("harbor")
                .unwrap()
                .entity_type("vessel")
                .is_some()
        );
        // Two files with one ontology are still an error, wherever they lie.
        // Another kind of file in a folder does not stop the definitions.
        write(&root, ".mif/ontologies/domain/notes.yaml", "a: note\n");
        assert!(Ontologies::of_bundle(&root).unwrap().is_some());
        write(&root, ".mif/ontologies/domain/sea.ontology.yaml", SEA);
        let twice = Ontologies::of_bundle(&root).unwrap_err().to_string();
        assert!(twice.contains("sea.yaml"), "{twice}");
    }

    #[cfg(unix)]
    #[test]
    fn no_link_to_an_ontology_outside_the_bundle_is_followed() {
        use std::os::unix::fs::symlink;

        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("bundle");
        write(dir.path(), "outside/law.yaml", LAW);
        write(&root, "shared/harbor.yaml", HARBOR);
        write(&root, ".mif/ontologies/sea.yaml", SEA);
        let folder = root.join(".mif/ontologies");
        symlink(dir.path().join("outside"), folder.join("folder")).unwrap();
        symlink(dir.path().join("outside/law.yaml"), folder.join("law.yaml")).unwrap();
        symlink(root.join("shared/harbor.yaml"), folder.join("harbor.yaml")).unwrap();
        symlink(&folder, folder.join("loop")).unwrap();
        let found = Ontologies::of_bundle(&root).unwrap().unwrap();
        assert!(found.resolve("harbor").is_ok());
        assert!(found.resolve("law").is_err());
    }

    #[test]
    fn an_undeclared_type_is_told_and_the_record_is_found_all_the_same() {
        let dir = bundles();
        let harbor = ontology("harbor");
        let words = Vocabulary::new(Some(&harbor)).with_bundle_types(&dir.path().join("harbor"));
        let check = |text: &str| {
            let id = Identifier::parse(text).identifier.unwrap();
            words.check_type(&id, None)
        };
        for valid in ["ship", "vessel", "person", "light-house"] {
            assert_eq!(check(&format!("urn:mif:entity:{valid}:x")), [], "{valid}");
        }
        let wrong = check("urn:mif:entity:submarine:x");
        assert!(matches!(&wrong[..], [Finding::UndeclaredType { .. }]));
        // With no ontology, nothing can be called undeclared.
        let id = Identifier::entity("submarine", "x");
        assert_eq!(Vocabulary::new(None).check_type(&id, None), []);
    }

    #[test]
    fn a_record_that_states_another_type_is_told() {
        let dir = bundles();
        let answer = resolver(&dir).resolve("urn:mif:entity:person:ada");
        let words = Vocabulary::new(None);
        let ada = found(&answer);
        assert_eq!(
            words.check_type(
                answer.identifier.as_ref().unwrap(),
                ada.entity_type.as_deref()
            ),
            []
        );
        let other = Identifier::entity("ship", "ada");
        assert!(matches!(
            &words.check_type(&other, ada.entity_type.as_deref())[..],
            [Finding::TypeDisagrees { .. }]
        ));
        // Another way to write the same type is no other type, and is declared.
        let person = Identifier::entity("Person", "ada");
        let harbor = ontology("harbor");
        let words = Vocabulary::new(Some(&harbor));
        assert_eq!(words.check_type(&person, Some("person")), []);
        let ship = Identifier::entity("TallShip", "tern");
        assert_eq!(words.check_type(&ship, Some("tall_ship")), []);
    }

    #[test]
    fn an_end_admits_a_subtype_at_any_depth() {
        let harbor = ontology("harbor");
        let unread = Vocabulary::new(Some(&harbor));
        let words =
            Vocabulary::new(Some(&harbor)).with_relationship_types(DeclaredTypes::default());
        let faults = |name, from, to| words.check_ends(name, from, to).len();
        assert_eq!(faults("moored-at", Some("ship"), Some("quay")), 0);
        assert_eq!(faults("moored-at", Some("TallShip"), Some("quay")), 0);
        assert_eq!(faults("moored-at", Some("quay"), Some("ship")), 2);
        // Where nobody knows what the bundle declares, the type can be symmetric.
        let turned = unread.check_ends("moored-at", Some("quay"), Some("ship"));
        assert_eq!(turned, []);
        // Not turned about: a supertype is no subtype.
        let narrow = ontology("law");
        let narrow = Vocabulary::new(Some(&narrow));
        assert_eq!(
            narrow.check_ends("amends", Some("contract"), Some("contract")),
            []
        );
        // Symmetric, open, or unknown: no fault.
        assert_eq!(faults("signals", Some("quay"), Some("ship")), 0);
        assert_eq!(faults("signals", Some("quay"), Some("quay")), 1);
        assert_eq!(faults("near", Some("quay"), Some("ship")), 0);
        let unknown = unread.check_ends("no-such-relationship", Some("quay"), Some("ship"));
        assert_eq!(unknown, []);
        // The whole chain is there, so a type that it lacks is none of those listed.
        assert_eq!(faults("moored-at", None, Some("submarine")), 1);
    }

    #[test]
    fn a_type_name_in_two_ontologies_is_judged_by_the_document_s_own() {
        let (sea, law) = (ontology("sea"), ontology("law"));
        let amends = |o| Vocabulary::new(Some(o)).check_ends("amends", Some("contract"), None);
        assert_eq!(amends(&law), []);
        // `sea` has a `contract` and no `amends`: nothing to judge by.
        assert_eq!(amends(&sea), []);
        let moored = |o| Vocabulary::new(Some(o)).check_ends("moored-at", Some("contract"), None);
        assert_eq!(moored(&sea).len(), 1);
        assert_eq!(moored(&law), []);
    }

    #[test]
    fn a_display_name_and_a_token_are_one_type() {
        for (name, token) in [
            ("LearningPolicy", "learning-policy"),
            ("Person", "person"),
            ("URLShortener", "url-shortener"),
            ("board_game", "board-game"),
            ("tall-ship", "tall-ship"),
        ] {
            assert_eq!(type_token(name), token);
        }
    }

    #[test]
    fn an_answer_in_json_has_the_record_the_faults_and_the_trail() {
        let dir = bundles();
        let bundle = resolver(&dir);
        let harbor = ontology("harbor");
        let words = Vocabulary::new(Some(&harbor));
        let json = |asked: &str| {
            let answer = bundle.resolve(asked);
            answer.to_json(&words.check_link("moored-at", Some("quay"), &answer))
        };
        let ada = json("URN:mif:entity:person:ada#life");
        assert_eq!(ada["outcome"], "found");
        let record = &ada["record"];
        assert_eq!(record["record"], "entity");
        assert_eq!(record["id"], "urn:mif:entity:person:ada");
        assert_eq!(record["name"], "Ada");
        assert_eq!(record["entity_type"], "Person");
        assert!(record["path"].as_str().unwrap().ends_with("ada.yaml"));
        assert_eq!(ada["notes"].as_array().unwrap().len(), 2);
        let told: Vec<_> = ada["trail"].as_array().unwrap().iter().collect();
        assert_eq!(told[0]["told"], "holds 1 record");
        let start = "'moored-at' cannot start from the entity type 'quay'";
        let end = "'moored-at' cannot lead to the entity type 'person'";
        assert_eq!(ada["findings"], serde_json::json!([start, end]));

        let shared = json(&format!("urn:mif:{SHARED}"));
        assert_eq!(shared["also_in"][0]["source"], "other");
        assert_eq!(
            json("urn:mif:entity:ship:tern")["records"][1]["record"],
            "concept-of-entity"
        );
        let agent = json("urn:mif:agent:writer");
        assert_eq!(agent["outcome"], "not-dereferenceable");
        assert!(agent["reason"].as_str().unwrap().contains("urn:mif:agent:"));
        assert_eq!(json("urn:mif:my-note")["outcome"], "malformed");
    }

    #[test]
    fn a_path_leads_to_each_record_that_the_check_of_a_set_finds_there() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().canonicalize().unwrap();
        let berth = format!("---\nid: {NEAR}\nentity: {{entity_type: berth}}\n---\n\nText.\n");
        for file in ["b.md", "inner/b.md", "index.md"] {
            write(&root, file, &berth);
        }
        // Another bundle, which the walk of this one leaves out.
        write(&root, "inner/.mif/config.yaml", "{}");
        let without_id = "---\nentity: {entity_type: berth}\n---\n\nText.\n";
        write(&root, "c.md", without_id);
        let json =
            format!("{{\"@id\": \"urn:mif:{NEAR}\", \"entity\": {{\"entity_type\": \"berth\"}}}}");
        write(&root, "d.json", &json);
        write(&root, "package.json", "{\"name\": \"berth\"}");
        let records = BundleRecords::read(&root).unwrap();
        for (target, is_record) in [
            ("b.md", true),
            ("inner/b.md", true),
            ("c.md", true),
            ("d.json", true),
            // They are there, and are no concepts.
            ("index.md", false),
            ("package.json", false),
        ] {
            let answer = records.resolve_link(target, &root, &|_| true);
            let kind = answer.found().and_then(|one| one.entity_type.as_deref());
            assert_eq!(kind, is_record.then_some("berth"), "{target}");
            assert_ne!(answer.outcome, Outcome::Unresolved, "{target}");
        }
    }
}
