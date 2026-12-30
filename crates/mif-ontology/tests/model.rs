//! What an ontology defines across its `extends` chain (MIF specification, sections 10.8.6 to
//! 10.8.8).

#[cfg(test)]
mod model {
    use std::collections::HashMap;

    use mif_ontology::{
        ConflictKind, OntologyDefinition, OntologyError, ResolvedOntology, parse_full_definition,
    };
    use serde_json::{Value, json};

    fn definitions(yaml: &[&str]) -> HashMap<String, OntologyDefinition> {
        yaml.iter()
            .map(|yaml| {
                let definition = parse_full_definition(yaml, "invented.yaml").unwrap();
                (definition.metadata.id.clone(), definition)
            })
            .collect()
    }

    fn resolve(id: &str, yaml: &[&str]) -> ResolvedOntology {
        ResolvedOntology::resolve(id, &definitions(yaml)).unwrap()
    }

    fn places(ontology: &ResolvedOntology) -> Vec<String> {
        ontology
            .conflicts()
            .iter()
            .map(ToString::to_string)
            .collect()
    }

    const COAST: &str = "
ontology: {id: coast, version: 1.0.0}
namespaces:
  _semantic:
    type_hint: semantic
    children:
      harbors:
        description: Places
        children: {north: {}}
traits:
  dated:
    fields:
      seen: {type: string}
      ended: {type: string}
entity_types:
  - {name: ferry, base: semantic, traits: [dated]}
relationships:
  moors-at: {description: One, from: [ferry], to: [berth]}
";

    #[test]
    fn a_definition_holds_its_traits_and_namespaces() {
        let coast = parse_full_definition(COAST, "coast.yaml").unwrap();
        assert_eq!(
            coast.traits["dated"].fields["seen"],
            json!({"type": "string"})
        );
        let semantic = &coast.namespaces["_semantic"];
        assert_eq!(semantic.type_hint.as_deref(), Some("semantic"));
        let harbors = &semantic.children["harbors"];
        assert_eq!(harbors.description.as_deref(), Some("Places"));
        assert!(harbors.children.contains_key("north"));
    }

    #[test]
    fn a_namespace_is_declared_by_any_ontology_of_the_chain() {
        let harbor = "
ontology: {id: harbor, version: 1.0.0, extends: [coast]}
namespaces: {episodic: {children: {tides: {}}}}
";
        let harbor = resolve("harbor", &[COAST, harbor]);
        let declared: Vec<&String> = harbor.namespaces().iter().collect();
        assert_eq!(
            declared,
            [
                "_episodic",
                "_episodic/tides",
                "_semantic",
                "_semantic/harbors",
                "_semantic/harbors/north",
            ]
        );
        for path in ["_semantic/harbors", "semantic/harbors", "_episodic/tides"] {
            assert!(harbor.declares_namespace(path), "{path}");
        }
        for path in [
            "_semantic/harbors/south",
            "_semantic/_harbors",
            "_semantic/harbor",
            "harbors",
            "",
        ] {
            assert!(!harbor.declares_namespace(path), "{path}");
        }
    }

    #[test]
    fn a_trait_read_later_replaces_the_whole_trait_for_an_inherited_type_too() {
        let harbor = "
ontology: {id: harbor, version: 1.0.0, extends: [coast]}
traits: {dated: {fields: {met: {type: integer}}}}
";
        let harbor = resolve("harbor", &[COAST, harbor]);
        let fields = harbor.trait_fields("ferry");
        assert_eq!(fields.definitions.keys().collect::<Vec<_>>(), ["met"]);
        assert_eq!(harbor.traits()["dated"].fields.len(), 1);
    }

    /// Four traits: `left` and `right` extend `top`, which defines `depth`.
    fn diamond(left: &str, right: &str) -> ResolvedOntology {
        let yaml = format!(
            "
ontology: {{id: harbor, version: 1.0.0}}
traits:
  top: {{fields: {{depth: {{type: number}}}}}}
  left: {{extends: [top], fields: {{{left}}}}}
  right: {{extends: [top], fields: {{{right}}}}}
entity_types:
  - {{name: berth, base: semantic, traits: [left, right]}}
  - {{name: quay, base: semantic, traits: [right, left]}}
"
        );
        resolve("harbor", &[&yaml])
    }

    #[test]
    fn a_field_inherited_on_two_paths_is_one_definition() {
        let fields = diamond("", "").trait_fields("berth");
        assert_eq!(fields.definitions["depth"], json!({"type": "number"}));
        assert!(fields.conflicts.is_empty());
    }

    #[test]
    fn an_override_on_one_path_wins_whatever_the_order() {
        for (left, right) in [
            ("depth: {type: integer}", ""),
            ("", "depth: {type: integer}"),
        ] {
            let harbor = diamond(left, right);
            for name in ["berth", "quay"] {
                let fields = harbor.trait_fields(name);
                assert_eq!(fields.definitions["depth"], json!({"type": "integer"}));
            }
            assert!(harbor.conflicts().is_empty());
        }
    }

    #[test]
    fn a_trait_takes_over_what_the_traits_it_extends_require() {
        let harbor = resolve(
            "harbor",
            &["
ontology: {id: harbor, version: 1.0.0}
traits:
  sourced: {requires: [citations, title]}
  checked: {extends: [sourced]}
  approved: {extends: [checked], requires: [summary, title]}
  unused: {requires: [tags]}
entity_types:
  - {name: berth, base: semantic, traits: [approved]}
  - {name: quay, base: semantic, traits: [checked]}
  - {name: buoy, base: semantic}
"],
        );
        let required =
            |name: &str| -> Vec<&str> { harbor.required_fields(name).into_iter().collect() };
        assert_eq!(required("berth"), ["citations", "summary", "title"]);
        assert_eq!(required("quay"), ["citations", "title"]);
        assert!(required("buoy").is_empty());
        assert!(required("no-such-type").is_empty());
    }

    #[test]
    fn two_overrides_that_differ_are_a_conflict_and_two_equal_ones_are_not() {
        let harbor = diamond("depth: {type: integer}", "depth: {type: string}");
        assert!(harbor.trait_fields("berth").definitions.is_empty());
        assert_eq!(
            places(&harbor),
            ["entity_types.berth.depth", "entity_types.quay.depth"]
        );
        assert_eq!(harbor.conflicts()[0].kind, ConflictKind::Trait);
        let definitions = &harbor.conflicts()[0].definitions;
        let texts: Vec<&str> = definitions.iter().map(|(_, text)| text.as_str()).collect();
        assert_eq!(texts, [r#"{"type":"integer"}"#, r#"{"type":"string"}"#]);

        let same = diamond("depth: {type: integer}", "depth: {type: integer}");
        assert!(same.conflicts().is_empty());
    }

    #[test]
    fn what_the_entity_type_defines_itself_is_no_trait_field_and_no_conflict() {
        let harbor = resolve(
            "harbor",
            &["
ontology: {id: harbor, version: 1.0.0}
traits:
  one: {fields: {depth: {type: number}, side: {type: string}}}
  two: {fields: {depth: {type: string}}}
entity_types:
  - name: berth
    base: semantic
    traits: [one, two, unheard-of]
    schema: {properties: {depth: {type: boolean}}}
"],
        );
        let fields = harbor.trait_fields("berth");
        assert_eq!(fields.definitions.keys().collect::<Vec<_>>(), ["side"]);
        assert!(harbor.conflicts().is_empty());
        assert!(harbor.trait_fields("no-such-type").definitions.is_empty());
    }

    #[test]
    fn traits_that_extend_each_other_do_not_loop() {
        let harbor = resolve(
            "harbor",
            &["
ontology: {id: harbor, version: 1.0.0}
traits:
  one: {extends: [two], fields: {depth: {type: number}}}
  two: {extends: [one], fields: {depth: {type: string}}}
  three: {extends: [one]}
entity_types: [{name: berth, base: semantic, traits: [three]}]
"],
        );
        assert_eq!(harbor.trait_cycles(), ["one", "two"]);
        assert!(harbor.trait_fields("berth").definitions.is_empty());
        assert!(harbor.conflicts().is_empty());
        assert!(resolve("coast", &[COAST]).trait_cycles().is_empty());
    }

    #[test]
    fn a_relationship_is_combined_field_by_field() {
        let harbor = "
ontology: {id: harbor, version: 1.0.0, extends: [coast]}
relationships: {moors-at: {to: [berth, buoy]}}
";
        let harbor = resolve("harbor", &[COAST, harbor]);
        assert_eq!(
            harbor.relationship("moors-at"),
            Some(&json!({"description": "One", "from": ["ferry"], "to": ["berth", "buoy"]}))
        );
        assert!(harbor.conflicts().is_empty());
    }

    /// `harbor` extends `east` and `west`, which both extend `sea`. Each gets the
    /// fields of the namespace `harbors`, under the root that is given for it.
    fn hinted(sea: &str, east: &str, west: &str, harbor: &str) -> ResolvedOntology {
        let one = |id: &str, extends: &str, fields: &str| {
            let root = if id == "west" {
                "semantic"
            } else {
                "_semantic"
            };
            format!(
                "
ontology: {{id: {id}, version: 1.0.0, extends: [{extends}]}}
namespaces: {{{root}: {{children: {{harbors: {{{fields}}}}}}}}}
"
            )
        };
        resolve(
            "harbor",
            &[
                &one("sea", "", sea),
                &one("east", "sea", east),
                &one("west", "sea", west),
                &one("harbor", "east, west, sea", harbor),
            ],
        )
    }

    #[test]
    fn unrelated_parents_with_another_type_hint_are_a_conflict() {
        let (semantic, episodic) = ("type_hint: semantic", "type_hint: episodic");
        let harbor = hinted("", semantic, episodic, "description: Ours");
        assert_eq!(places(&harbor), ["namespaces._semantic/harbors.type_hint"]);
        assert_eq!(harbor.conflicts()[0].kind, ConflictKind::Namespace);
        let definitions = [("east", "\"semantic\""), ("west", "\"episodic\"")];
        let definitions = definitions.map(|(id, hint)| (id.to_owned(), hint.to_owned()));
        assert_eq!(harbor.conflicts()[0].definitions, definitions);
        assert!(harbor.declares_namespace("semantic/harbors"));

        for (sea, east, west, harbor) in [
            ("", semantic, episodic, "type_hint: procedural"),
            ("", semantic, semantic, ""),
            // The nearest one holds, also over what another way leads to.
            (semantic, episodic, "", ""),
            ("", "description: East", "description: West", ""),
        ] {
            let resolved = hinted(sea, east, west, harbor);
            assert_eq!(
                places(&resolved),
                [""; 0],
                "{sea}, {east}, {west}, {harbor}"
            );
        }
    }

    #[test]
    fn a_number_is_the_same_as_a_whole_number_and_as_a_decimal() {
        let harbor = |other: &str| {
            let yaml = format!(
                "
ontology: {{id: harbor, version: 1.0.0}}
traits:
  moored: {{fields: {{depth: {{anyOf: [{{minimum: 0}}]}}}}}}
  rated: {{fields: {{depth: {{anyOf: [{{minimum: {other}}}]}}}}}}
entity_types: [{{name: berth, base: semantic, traits: [moored, rated]}}]
"
            );
            places(&resolve("harbor", &[&yaml]))
        };
        assert_eq!(harbor("0.0"), [""; 0]);
        assert_eq!(harbor("0.5"), ["entity_types.berth.depth"]);
    }

    #[test]
    fn true_is_not_the_number_one_and_a_definition_agrees_with_itself() {
        let harbor = |one: &str, other: &str| {
            let yaml = format!(
                "
ontology: {{id: harbor, version: 1.0.0}}
traits:
  moored: {{fields: {{depth: {one}}}}}
  rated: {{fields: {{depth: {other}}}}}
entity_types: [{{name: berth, base: semantic, traits: [moored, rated]}}]
"
            );
            places(&resolve("harbor", &[&yaml]))
        };
        let differs = ["entity_types.berth.depth"];
        for pair in [["true", "1"], ["true", "1.0"], ["false", "0"]] {
            for around in ["{const: @}", "{enum: [2, @]}", "{not: {enum: [{a: @}]}}"] {
                let [truth, number] = pair.map(|value| around.replace('@', value));
                assert_eq!(harbor(&truth, &number), differs, "{truth}, {number}");
                assert_eq!(harbor(&number, &truth), differs, "{number}, {truth}");
            }
        }
        for one in ["{enum: [true, 1]}", "{const: .nan}", "{enum: [{a: .nan}]}"] {
            assert_eq!(harbor(one, one), [""; 0], "{one}");
        }
    }

    #[test]
    fn a_name_that_a_definition_holds_twice_is_refused() {
        for twice in [
            "relationships: {moors-at: {from: [ferry]}, moors-at: {to: [berth]}}",
            "traits: {moored: {}, moored: {}}",
            "namespaces: {harbors: {}, harbors: {}}",
        ] {
            let yaml = format!("ontology: {{id: harbor, version: 1.0.0}}\n{twice}");
            let refused = parse_full_definition(&yaml, "harbor.yaml");
            assert!(
                matches!(refused, Err(OntologyError::Yaml { .. })),
                "{twice}"
            );
        }
    }

    #[test]
    fn an_empty_list_is_a_statement() {
        let emptied = between("to: []", "", "", "east, west");
        assert_eq!(emptied.relationship("moors-at").unwrap()["to"], json!([]));
        let harbor = between("to: []", "to: [quay]", "", "east, west");
        assert_eq!(places(&harbor), ["relationships.moors-at.to"]);
        let settled = between("to: [buoy]", "to: [quay]", "to: []", "east, west");
        assert_eq!(places(&settled), [""; 0]);
    }

    /// `harbor` extends two ontologies that both extend `coast`.
    fn between(east: &str, west: &str, harbor: &str, order: &str) -> ResolvedOntology {
        let child = |id: &str, extends: &str, relationship: &str| {
            format!(
                "
ontology: {{id: {id}, version: 1.0.0, extends: [{extends}]}}
relationships: {{moors-at: {{{relationship}}}}}
"
            )
        };
        resolve(
            "harbor",
            &[
                COAST,
                &child("east", "coast", east),
                &child("west", "coast", west),
                &child("harbor", order, harbor),
            ],
        )
    }

    #[test]
    fn the_nearest_statement_holds_whatever_the_order_of_extends() {
        for order in ["east, west, coast", "coast, west, east"] {
            let harbor = between("to: [buoy]", "", "", order);
            let moors_at = harbor.relationship("moors-at").unwrap();
            assert_eq!(moors_at["to"], json!(["buoy"]), "{order}");
            assert_eq!(moors_at["from"], json!(["ferry"]), "{order}");
        }
    }

    #[test]
    fn unrelated_parents_that_differ_are_a_conflict_and_the_field_is_not_stated() {
        for order in ["east, west", "west, east"] {
            let harbor = between("to: [buoy]", "to: [quay]", "", order);
            assert_eq!(places(&harbor), ["relationships.moors-at.to"]);
            assert_eq!(harbor.conflicts()[0].kind, ConflictKind::Relationship);
            assert_eq!(
                harbor.conflicts()[0].definitions,
                [
                    ("east".to_owned(), r#"["buoy"]"#.to_owned()),
                    ("west".to_owned(), r#"["quay"]"#.to_owned()),
                ]
            );
            let moors_at = harbor.relationship("moors-at").unwrap();
            assert_eq!(moors_at.get("to"), None);
            assert_eq!(moors_at["from"], json!(["ferry"]));
        }
        let settled = between("to: [buoy]", "to: [quay]", "to: [berth]", "east, west");
        assert!(settled.conflicts().is_empty());
        assert_eq!(
            settled.relationship("moors-at").unwrap()["to"],
            json!(["berth"])
        );
    }

    /// Matches to a term of an outside vocabulary (MIF specification, section 10.8.9).
    fn close_to(term: &str) -> String {
        format!("mappings: {{closeMatch: ['https://example.org/{term}']}}")
    }

    #[test]
    fn traits_that_map_a_field_differently_are_not_in_conflict() {
        let field = |kind: &str, term| format!("depth: {{type: {kind}, {}}}", close_to(term));
        let plain = || "depth: {type: integer}".to_owned();
        for (east, west) in [
            (field("integer", "depth"), field("integer", "draught")),
            (field("integer", "depth"), plain()),
            (plain(), field("integer", "depth")),
        ] {
            let harbor = diamond(&east, &west);
            assert!(harbor.conflicts().is_empty(), "{:?}", harbor.conflicts());
            let depth = &harbor.trait_fields("berth").definitions["depth"];
            assert_eq!(depth["type"], json!("integer"));
        }
        let harbor = diamond(&field("integer", "depth"), &field("string", "depth"));
        assert_eq!(
            places(&harbor),
            ["entity_types.berth.depth", "entity_types.quay.depth"]
        );
        // Only what differs is named.
        let definitions = &harbor.conflicts()[0].definitions;
        let texts: Vec<&str> = definitions.iter().map(|(_, text)| text.as_str()).collect();
        assert_eq!(texts, [r#"{"type":"integer"}"#, r#"{"type":"string"}"#]);
    }

    #[test]
    fn ontologies_that_map_a_relationship_differently_are_not_in_conflict() {
        let harbor = between(
            &format!("{}, to: [buoy]", close_to("mooring")),
            &format!("{}, to: [buoy]", close_to("berthing")),
            "",
            "east, west",
        );
        assert!(harbor.conflicts().is_empty(), "{:?}", harbor.conflicts());
        let moors_at = harbor.relationship("moors-at").unwrap();
        assert_eq!(moors_at["to"], json!(["buoy"]));
        assert!(moors_at["mappings"]["closeMatch"].is_array());
        let harbor = between(
            &format!("{}, to: [buoy]", close_to("mooring")),
            &format!("{}, to: [quay]", close_to("berthing")),
            "",
            "east, west",
        );
        assert_eq!(places(&harbor), ["relationships.moors-at.to"]);
    }

    #[test]
    fn the_order_of_the_ends_and_the_description_make_no_conflict() {
        let harbor = between(
            "description: East, to: [buoy, quay]",
            "description: West, to: [quay, buoy, quay]",
            "",
            "east, west",
        );
        assert!(harbor.conflicts().is_empty());
        let moors_at = harbor.relationship("moors-at").unwrap();
        assert!(
            moors_at["to"]
                .as_array()
                .is_some_and(|to| to.contains(&json!("quay")))
        );
        assert_ne!(moors_at["description"], Value::Null);
    }

    #[test]
    fn a_parent_that_is_not_there_is_left_out_and_named() {
        let harbor = "
ontology: {id: harbor, version: 1.0.0, extends: [reef, coast]}
";
        let definitions = definitions(&[COAST, harbor]);
        assert!(matches!(
            ResolvedOntology::resolve("harbor", &definitions),
            Err(OntologyError::NotFound(id)) if id == "reef"
        ));

        let harbor = ResolvedOntology::resolve_known("harbor", &definitions).unwrap();
        assert_eq!(harbor.missing(), ["reef"]);
        assert_eq!(harbor.chain().len(), 2);
        assert!(harbor.entity_type("ferry").is_some());
        let coast = ResolvedOntology::resolve_known("coast", &definitions).unwrap();
        assert!(coast.missing().is_empty());
        assert!(matches!(
            ResolvedOntology::resolve_known("reef", &definitions),
            Err(OntologyError::NotFound(id)) if id == "reef"
        ));
    }

    #[test]
    fn a_cycle_is_an_error_with_or_without_a_missing_parent() {
        let one = "ontology: {id: one, version: 1.0.0, extends: [reef, two]}";
        let two = "ontology: {id: two, version: 1.0.0, extends: [one]}";
        assert!(matches!(
            ResolvedOntology::resolve_known("one", &definitions(&[one, two])),
            Err(OntologyError::Cycle(_))
        ));
    }

    #[test]
    fn a_namespace_name_can_be_a_number() {
        let harbor = "
ontology: {id: harbor, version: 1.0.0}
namespaces: {_episodic: {children: {2024: {}}}}
";
        assert!(resolve("harbor", &[harbor]).declares_namespace("_episodic/2024"));
    }
}
