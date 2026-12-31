//! The check of one record, where the shared cases leave something open.

#[cfg(test)]
mod check {
    use mif_ontology::{
        OntologyCheck, OntologyDefinition, OntologyError, ProblemCode, Severity,
        parse_full_definition, record_id,
    };
    use mif_problem::ToProblem;
    use serde_json::{Value, json};

    fn check(yaml: &[&str]) -> Result<OntologyCheck, OntologyError> {
        let definitions = yaml.iter().map(|yaml| {
            let definition = parse_full_definition(yaml, "invented.yaml").unwrap();
            (definition.metadata.id.clone(), definition)
        });
        OntologyCheck::new(definitions.collect::<std::collections::HashMap<_, _>>())
    }

    const HARBOR: &str = "
ontology: {id: harbor, version: 1.0.0}
traits:
  logged:
    fields:
      logged_at: {type: string, format: date-time}
      logged_on: {type: string, format: date}
    requires: [content, type, id, citations]
entity_types:
  - name: berth
    base: semantic
    traits: [logged]
    schema:
      $defs: {side: {enum: [port, starboard]}}
      properties:
        side: {$ref: '#/$defs/side'}
        other/side: {$ref: '#/properties/side'}
        marks: {type: array, items: {type: string}}
";

    fn record(entity: &Value) -> Value {
        json!({
            "@id": "urn:mif:00000000-0000-4000-8000-000000000001",
            "conceptType": "semantic",
            "content": "Invented.",
            "citations": [],
            "ontology": {"id": "harbor"},
            "entity": entity,
        })
    }

    fn found(check: &mut OntologyCheck, record: &Value) -> Vec<String> {
        let problems = check.record(record);
        problems
            .iter()
            .map(|problem| format!("{} {}", problem.code, problem.place))
            .collect()
    }

    #[test]
    fn a_reference_leads_to_any_part_of_its_own_schema() {
        let mut check = check(&[HARBOR]).unwrap();
        let good = json!({"entity_type": "berth", "side": "port", "other/side": "starboard"});
        assert!(found(&mut check, &record(&good)).is_empty());
        let bad = json!({"entity_type": "berth", "side": "left", "other/side": "right"});
        assert_eq!(
            found(&mut check, &record(&bad)),
            ["wrong-value entity.other/side", "wrong-value entity.side"]
        );
    }

    #[test]
    fn a_value_with_several_faults_is_one_problem() {
        let mut check = check(&[HARBOR]).unwrap();
        let entity = json!({"entity_type": "berth", "marks": [1, 2, 3]});
        assert_eq!(
            found(&mut check, &record(&entity)),
            ["wrong-value entity.marks"]
        );
    }

    #[test]
    fn a_format_limits_a_value_as_it_does_in_the_mif_schema() {
        let mut check = check(&[HARBOR]).unwrap();
        for (logged_at, logged_on, wrong) in [
            ("2026-01-01T00:00:00Z", "2026-01-01", 0),
            ("2026-01-01", "2026-01-01", 0),
            ("soon", "2026-02-30", 2),
        ] {
            let entity =
                json!({"entity_type": "berth", "logged_at": logged_at, "logged_on": logged_on});
            assert_eq!(
                found(&mut check, &record(&entity)).len(),
                wrong,
                "{logged_at}"
            );
        }
    }

    #[test]
    fn a_trait_can_require_each_field_that_json_ld_names_differently() {
        let mut check = check(&[HARBOR]).unwrap();
        let entity = json!({"entity_type": "berth"});
        assert!(found(&mut check, &record(&entity)).is_empty());
        let bare = json!({
            "ontology": {"id": "harbor"},
            "entity": entity,
            "content": " \n",
            "citations": null,
        });
        assert_eq!(
            found(&mut check, &bare),
            [
                "missing-attribute citations",
                "missing-attribute content",
                "missing-attribute id",
                "missing-attribute type",
            ]
        );
    }

    #[test]
    fn a_record_must_have_what_an_extended_trait_requires() {
        let traits = "
ontology: {id: harbor, version: 1.0.0}
traits:
  sourced: {requires: [citations]}
  checked: {extends: [sourced]}
  approved: {extends: [checked], requires: [summary]}
entity_types: [{name: berth, base: semantic, traits: [approved]}]
";
        let mut check = check(&[traits]).unwrap();
        let mut record = record(&json!({"entity_type": "berth"}));
        assert_eq!(found(&mut check, &record), ["missing-attribute summary"]);
        record["citations"] = json!(null);
        assert_eq!(
            found(&mut check, &record),
            ["missing-attribute citations", "missing-attribute summary"]
        );
    }

    #[test]
    fn the_order_of_the_attributes_does_not_change_the_answer() {
        let mut check = check(&[HARBOR]).unwrap();
        let one = record(&json!({"entity_type": "berth", "b": 1, "a": 1, "side": 1}));
        let other = record(&json!({"side": 1, "a": 1, "b": 1, "entity_type": "berth"}));
        assert_eq!(check.record(&one), check.record(&other));
    }

    #[test]
    fn a_record_without_an_ontology_or_an_entity_has_no_entity_problem() {
        let mut check = check(&[HARBOR]).unwrap();
        for ontology in [json!(null), json!({"id": ""}), json!({"version": "1.0.0"})] {
            let mut record = record(&json!({"entity_type": "unheard-of"}));
            record["ontology"] = ontology;
            assert!(check.record(&record).is_empty());
        }
        for entity in [json!(null), json!("berth"), json!({"name": "North Quay"})] {
            assert!(check.record(&record(&entity)).is_empty());
        }
    }

    #[test]
    fn a_definition_that_cannot_be_used_is_named_and_hides_no_other_problem() {
        for reference in ["#/$defs/unheard-of", "https://harbor.example/side.json"] {
            let yaml = format!(
                "
ontology: {{id: harbor, version: 1.0.0}}
traits: {{logged: {{fields: {{side: {{$ref: '{reference}'}}, depth: {{type: number}}}}}}}}
entity_types: [{{name: berth, base: semantic, traits: [logged]}}]
"
            );
            let mut check = check(&[&yaml]).unwrap();
            assert_eq!(check.unusable("harbor").count(), 0);
            let entity = json!({"entity_type": "berth", "side": 1, "depth": "deep"});
            assert_eq!(
                found(&mut check, &record(&entity)),
                ["wrong-value entity.depth"]
            );
            let unusable: Vec<String> = check.unusable("harbor").collect();
            assert_eq!(unusable.len(), 1);
            assert!(
                unusable[0].starts_with(
                    "the attribute 'side' of the entity type 'berth' is not checked, because its \
                     definition cannot be used: "
                ),
                "{unusable:?}"
            );
        }
    }

    #[test]
    fn a_reference_that_leads_outside_stops_the_check_of_its_own_attribute_only() {
        let yaml = "
ontology: {id: harbor, version: 1.0.0}
entity_types:
  - name: berth
    base: semantic
    schema:
      $defs: {far: {$ref: 'https://harbor.example/far.json#/a'}}
      properties:
        side: {$ref: 'https://harbor.example/side.json'}
        colour: {$ref: '#/$defs/far'}
        depth: {type: number}
";
        let mut check = check(&[yaml]).unwrap();
        let entity = json!({"entity_type": "berth", "side": 1, "colour": 1, "depth": "deep"});
        assert_eq!(
            found(&mut check, &record(&entity)),
            ["wrong-value entity.depth"]
        );
        let unusable: Vec<String> = check.unusable("harbor").collect();
        assert_eq!(unusable.len(), 2, "{unusable:?}");
        assert!(
            unusable[1].contains("https://harbor.example/side.json"),
            "{unusable:?}"
        );
    }

    #[test]
    fn a_reference_that_is_no_address_stops_the_check_of_its_own_attribute_only() {
        let yaml = "
ontology: {id: harbor, version: 1.0.0}
entity_types:
  - name: berth
    base: semantic
    schema:
      properties: {plan: {$ref: 'berth plan.json'}, depth: {type: number}}
";
        let mut check = check(&[yaml]).unwrap();
        let entity = json!({"entity_type": "berth", "plan": 1, "depth": "deep"});
        assert_eq!(
            found(&mut check, &record(&entity)),
            ["wrong-value entity.depth"]
        );
        assert_eq!(check.unusable("harbor").count(), 1);
    }

    #[test]
    fn a_metadata_definition_that_cannot_be_used_hides_no_other_problem() {
        let yaml = "
ontology: {id: harbor, version: 1.0.0}
relationships:
  moors-at:
    metadata:
      season: {type: string, $ref: 'https://harbor.example/season.json'}
      lines: {type: integer}
      since: {type: string, format: date}
";
        let mut check = check(&[yaml]).unwrap();
        let metadata = json!({"since": "soon", "season": 1, "seson": 1, "lines": "four"});
        let mut record = record(&Value::Null);
        record["relationships"] = json!([
            {"type": "uses", "target": "/a.md", "metadata": {"any": 1}},
            {"type": "MoorsAt", "target": "/a.md", "metadata": metadata},
            {"type": "moors-at", "target": "/a.md", "metadata": null},
        ]);
        let problems =
            check.record_and_relationships(&record, None, &mut |_| mif_ontology::Target::Other);
        let problems: Vec<String> = problems
            .iter()
            .map(|problem| format!("{} {}", problem.code, problem.place))
            .collect();
        assert_eq!(
            problems,
            [
                "wrong-value relationships[1].metadata.lines",
                "undeclared-metadata relationships[1].metadata.seson",
                "wrong-value relationships[1].metadata.since",
            ]
        );
        let unusable: Vec<String> = check.unusable("harbor").collect();
        assert_eq!(unusable.len(), 1, "{unusable:?}");
        assert!(
            unusable[0].starts_with(
                "the metadata key 'season' of the relationship 'moors-at' is not checked, \
                 because its definition cannot be used: "
            ),
            "{unusable:?}"
        );
    }

    #[test]
    fn metadata_that_is_declared_in_a_wrong_form_is_named_where_a_record_uses_it() {
        let coast = "
ontology: {id: coast, version: 1.0.0}
relationships:
  berths-at: {metadata: }
  leaves: {metadata: [season]}
  moors-at: {metadata: [season, lines]}
  sails-to: {metadata: {lines: {typ: integer}, season: {type: string}}}
";
        let harbor = "
ontology: {id: harbor, version: 1.0.0, extends: [coast]}
relationships:
  berths-at: {metadata: {season: {type: string}}}
";
        // The schema refuses these forms since MIF 1.7.0, so they only reach the check
        // in a definition that was not loaded from a file.
        assert!(parse_full_definition(coast, "coast.yaml").is_err());
        let definitions = [coast, harbor].map(|yaml| {
            let definition: OntologyDefinition = serde_norway::from_str(yaml).unwrap();
            (definition.metadata.id.clone(), definition)
        });
        let mut check = OntologyCheck::new(definitions.into()).unwrap();
        let mut record = record(&Value::Null);
        let metadata = json!({"season": 1, "lines": "four"});
        record["relationships"] = ["berths-at", "moors-at", "sails-to"]
            .iter()
            .map(|kind| json!({"type": kind, "target": "/a.md", "metadata": metadata}))
            .collect();
        let problems =
            check.record_and_relationships(&record, None, &mut |_| mif_ontology::Target::Other);
        let places: Vec<&str> = problems.iter().map(|one| one.place.as_str()).collect();
        assert_eq!(
            places,
            [
                "relationships[0].metadata.lines",
                "relationships[0].metadata.season",
                "relationships[2].metadata.season",
            ]
        );
        let unusable: Vec<String> = check.unusable("harbor").collect();
        assert_eq!(
            unusable,
            [
                "the `metadata` of the relationship 'moors-at' is not checked, because its \
                 declaration is not a mapping of keys",
                "the metadata key 'lines' of the relationship 'sails-to' is not checked, because \
                 its definition cannot be used: it has no `type`",
            ]
        );
    }

    #[test]
    fn mappings_change_nothing_for_a_record() {
        let yaml = "
ontology: {id: harbor, version: 1.0.0}
traits:
  sided: {fields: {side: {type: string, mappings: {exactMatch: ['https://example.org/side']}}}}
entity_types:
  - name: berth
    base: semantic
    mappings: {closeMatch: ['https://example.org/berth']}
    traits: [sided]
    schema:
      properties:
        depth: {type: number, mappings: {broadMatch: ['https://example.org/size']}}
relationships:
  moors-at: {to: [berth], mappings: {relatedMatch: ['https://example.org/mooring']}}
";
        let mut check = check(&[yaml]).unwrap();
        assert!(check.ontology("harbor").is_empty());
        let mut good = record(&json!({"entity_type": "berth", "depth": 4, "side": "port"}));
        good["relationships"] = json!([{"type": "moors-at", "target": "/a.md"}]);
        let problems =
            check.record_and_relationships(&good, None, &mut |_| mif_ontology::Target::Other);
        assert!(problems.is_empty(), "{problems:?}");
        let bad = record(&json!({"entity_type": "berth", "depth": "deep", "side": 1}));
        assert_eq!(
            found(&mut check, &bad),
            ["wrong-value entity.depth", "wrong-value entity.side"]
        );
        assert_eq!(check.ignored("harbor").count(), 0);
        assert_eq!(check.unusable("harbor").count(), 0);
    }

    #[test]
    fn a_second_conflict_at_one_place_appears_once_the_first_is_settled() {
        let one = |id: &str, extends: &str, fields: &str| {
            format!("ontology: {{id: {id}, version: 1.0.0, extends: [{extends}]}}\n{fields}\n")
        };
        let ends = |to: &str| format!("relationships: {{moors-at: {{to: [{to}]}}}}");
        let hint = |hint: &str| format!("namespaces: {{harbors: {{type_hint: {hint}}}}}");
        let kinds = [
            (ends("berth"), ends("buoy"), ends("quay")),
            (hint("semantic"), hint("episodic"), hint("procedural")),
        ];
        for (east, west, south) in &kinds {
            // `harbor` adds a third definition to the two that `coast` brings together.
            let found = |settled: &str| {
                let set = [
                    one("east", "", east),
                    one("west", "", west),
                    one("south", "", south),
                    one("coast", "east, west", settled),
                    one("harbor", "coast, south", ""),
                ];
                let check = check(&set.each_ref().map(String::as_str)).unwrap();
                ["coast", "harbor"].map(|id| check.ontology(id).len())
            };
            assert_eq!(found(""), [1, 0], "{south}");
            assert_eq!(found(east), [0, 1], "{south}");
        }
    }

    #[test]
    fn only_a_conflict_of_an_ontology_that_is_named_in_extends_hides_a_second_one() {
        let berth = |traits: &str, own: &str| {
            format!(
                "entity_types: [{{name: berth, base: semantic, traits: [{traits}], \
                 schema: {{properties: {{{own}}}}}}}]"
            )
        };
        let side = |name: &str, value: &str| {
            format!("traits: {{{name}: {{fields: {{side: {{type: {value}}}}}}}}}")
        };
        let to = |to: &str| format!("relationships: {{moors-at: {{to: [{to}]}}}}");
        let hint = |hint: &str| format!("namespaces: {{harbors: {{type_hint: {hint}}}}}");
        // What `east`, `west`, `south`, `harbor`, `bay` and `pier` define.
        let one = |id: &str, extends: &str, fields: &str| {
            format!("ontology: {{id: {id}, version: 1.0.0, extends: [{extends}]}}\n{fields}")
        };
        let none = String::new;
        let kinds = [
            [
                to("berth"),
                to("buoy"),
                to("quay"),
                none(),
                to("berth"),
                none(),
            ],
            [
                hint("semantic"),
                hint("episodic"),
                hint("procedural"),
                none(),
                hint("semantic"),
                none(),
            ],
            [
                side("moored", "string"),
                side("rated", "number"),
                side("signed", "boolean"),
                berth("moored, rated", ""),
                berth("moored, rated", "side: {type: string}"),
                berth("moored, signed", ""),
            ],
        ];
        for [east, west, south, harbor, bay, pier] in kinds {
            // `harbor` has a conflict, `bay` extends it, and `pier` adds another value.
            let found = |bay: &str| {
                let set = [
                    one("east", "", &east),
                    one("west", "", &west),
                    one("south", "", &south),
                    one("harbor", "east, west", &harbor),
                    one("bay", "harbor", bay),
                    one("pier", "bay, south", &pier),
                ];
                let check = check(&set.each_ref().map(String::as_str)).unwrap();
                ["harbor", "bay", "pier"].map(|id| check.ontology(id).len())
            };
            assert_eq!(found(&bay), [1, 0, 1], "{south}");
            // Not stated again, the field is still in conflict in `bay`.
            assert_eq!(found(""), [1, 0, 0], "{south}");
        }
    }

    #[test]
    fn a_second_conflict_of_a_type_that_is_defined_again_waits_for_the_first_too() {
        let found = |settled: &str| {
            let coast = format!(
                "
ontology: {{id: coast, version: 1.0.0}}
traits:
  moored: {{fields: {{side: {{type: string}}}}}}
  rated: {{fields: {{side: {{type: number}}}}}}
entity_types:
  - {{name: berth, base: semantic, traits: [moored, rated], schema: {{properties: {{{settled}}}}}}}
"
            );
            let harbor = "
ontology: {id: harbor, version: 1.0.0, extends: [coast]}
traits: {signed: {fields: {side: {type: boolean}}}}
entity_types: [{name: berth, base: semantic, traits: [moored, signed]}]
";
            let check = check(&[&coast, harbor]).unwrap();
            ["coast", "harbor"].map(|id| check.ontology(id).len())
        };
        assert_eq!(found(""), [1, 0]);
        assert_eq!(found("side: {type: string}"), [0, 1]);
    }

    #[test]
    fn a_schema_can_have_an_id_of_its_own() {
        for id in ["berth", "/berth", "https://harbor.example/berth"] {
            let yaml = format!(
                "
ontology: {{id: harbor, version: 1.0.0}}
entity_types:
  - name: berth
    base: semantic
    schema:
      $id: '{id}'
      $defs: {{size: {{type: number}}}}
      properties: {{depth: {{$ref: '#/$defs/size'}}}}
"
            );
            let mut check = check(&[&yaml]).unwrap();
            let entity = json!({"entity_type": "berth", "depth": "deep"});
            assert_eq!(
                found(&mut check, &record(&entity)),
                ["wrong-value entity.depth"],
                "{id}"
            );
        }
    }

    #[test]
    fn a_trait_cycle_is_reported_for_the_ontology_that_has_it() {
        let parent = "
ontology: {id: zone, version: 1.0.0}
traits: {a: {extends: [b]}, b: {extends: [a]}}
";
        let child = "ontology: {id: harbor, version: 1.0.0, extends: [zone]}";
        let error = check(&[child, parent]).unwrap_err().to_string();
        assert_eq!(
            error,
            "trait 'a' of ontology 'zone' is part of an extends cycle"
        );
    }

    #[test]
    fn ontologies_or_traits_that_extend_themselves_are_refused() {
        let one = "ontology: {id: one, version: 1.0.0, extends: [one]}";
        assert!(matches!(check(&[one]), Err(OntologyError::Cycle(_))));

        let traits = "
ontology: {id: harbor, version: 1.0.0}
traits: {a: {extends: [b]}, b: {extends: [a]}}
";
        let problem = check(&[traits]).unwrap_err().to_problem();
        assert_eq!(problem.exit_code, Some(4));
        assert!(problem.problem_type.ends_with("/trait-extends-cycle/v1"));
        assert_eq!(
            problem.detail,
            "trait 'a' of ontology 'harbor' is part of an extends cycle"
        );
    }

    #[test]
    fn a_conflict_names_both_definitions_and_where_they_are() {
        let traits = "
ontology: {id: harbor, version: 1.0.0}
traits:
  moored: {fields: {side: {type: string}}}
  rated: {fields: {side: {type: number}}}
entity_types: [{name: berth, base: semantic, traits: [moored, rated]}]
";
        let problems = check(&[traits]).unwrap().ontology("harbor");
        assert_eq!(problems.len(), 1);
        assert_eq!(
            problems[0].message,
            "the traits of 'berth' define 'side' differently: 'moored' has {\"type\":\"string\"}, \
             'rated' has {\"type\":\"number\"}. Define it in the entity type"
        );
    }

    #[test]
    fn a_namespace_that_is_not_text_is_not_declared() {
        let mut check = check(&[HARBOR]).unwrap();
        let mut record = record(&json!(null));
        record["namespace"] = json!(7);
        assert_eq!(
            found(&mut check, &record),
            ["undeclared-namespace namespace"]
        );
        record["namespace"] = json!(null);
        assert!(found(&mut check, &record).is_empty());
    }

    #[test]
    fn codes_and_severities_have_one_spelling() {
        let code = ProblemCode::UndeclaredAttribute;
        assert_eq!(serde_json::to_value(code).unwrap(), code.to_string());
        for (strict, severity) in [(false, Severity::Warning), (true, Severity::Error)] {
            assert_eq!(code.severity(strict), severity);
            let written = serde_json::to_value(severity).unwrap();
            assert_eq!(written, severity.to_string());
        }
    }

    #[test]
    fn a_record_is_named_by_its_id_without_the_prefix() {
        let named = record(&json!({}));
        assert_eq!(
            record_id(&named),
            Some("00000000-0000-4000-8000-000000000001")
        );
        assert_eq!(record_id(&json!({"@id": "plain"})), Some("plain"));
        assert_eq!(record_id(&json!({})), None);
    }

    #[test]
    fn a_route_that_follows_an_inverse_is_told_which_type_to_use() {
        let yaml = "
ontology: {id: harbor, version: 1.0.0}
entity_types: [{name: berth, base: semantic}]
relationships:
  moors-at: {inverse: holds}
discovery:
  strategies:
    - {name: ships, start: berth, follow: [holds, {type: contains}, tows]}
";
        let check = check(&[yaml]).unwrap();
        let problems = check.ontology("harbor");
        let messages: Vec<&str> = problems.iter().map(|one| one.message.as_str()).collect();
        assert_eq!(messages.len(), 3, "{messages:?}");
        assert!(
            messages[0].contains("inverse of 'moors-at'"),
            "{messages:?}"
        );
        assert!(messages[1].contains("inverse of 'part-of'"), "{messages:?}");
        assert!(!messages[2].contains("inverse"), "{messages:?}");
    }

    #[test]
    fn several_declarations_of_one_type_are_judged_together() {
        let declared = |symmetric, inverse: Option<&str>| mif_core::DeclaredType {
            name: "passes".to_owned(),
            symmetric,
            inverse: inverse.map(str::to_owned),
            weight: None,
        };
        let check = check(&["ontology: {id: harbor, version: 1.0.0}"]).unwrap();
        let places = |types: Vec<mif_core::DeclaredType>| -> Vec<String> {
            let problems =
                check.declared_types(&types.into_iter().collect(), &["harbor".to_owned()].into());
            problems.into_iter().map(|one| one.place).collect()
        };
        let apart = vec![declared(Some(true), None), declared(None, Some("holds"))];
        assert_eq!(places(apart), ["relationship_types[1].inverse"]);
        let turned = vec![declared(None, Some("holds")), declared(Some(true), None)];
        assert_eq!(places(turned), ["relationship_types[0].inverse"]);
        let taken_back = vec![
            declared(Some(true), Some("holds")),
            declared(Some(false), None),
        ];
        assert!(places(taken_back).is_empty());
    }
}
