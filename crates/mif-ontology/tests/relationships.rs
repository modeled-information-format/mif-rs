//! What an ontology allows for a relationship and its two ends.

#[cfg(test)]
mod relationships {
    use std::collections::HashMap;

    use mif_core::{DeclaredType, DeclaredTypes};
    use mif_ontology::{End, OntologyCheck, ProblemCode, ResolvedOntology, Target};
    use serde_json::json;

    const HARBOR: &str = "
ontology: {id: harbor, version: 1.0.0}
entity_types:
  - {name: berth, base: semantic}
  - {name: ferry, base: semantic}
  - {name: car-ferry, base: semantic, subtype_of: [ferry]}
relationships:
  moors-at: {from: [ferry], to: [berth]}
  next-to: {from: [ferry], to: [berth], symmetric: true}
  relates-to: {from: [ferry], to: [berth]}
  Sails_To: {}
";

    fn harbor() -> ResolvedOntology {
        let harbor = mif_ontology::parse_full_definition(HARBOR, "harbor.yaml").unwrap();
        ResolvedOntology::resolve("harbor", &HashMap::from([("harbor".to_owned(), harbor)]))
            .unwrap()
    }

    fn end(entity_type: &str) -> End {
        End::new(Some(entity_type.to_owned()), Some("harbor".to_owned()))
    }

    fn check(kind: &str, from: &str, to: Option<&str>) -> Vec<ProblemCode> {
        let harbor = harbor();
        let to = to.map(end);
        let declared = DeclaredTypes::from_iter([DeclaredType {
            name: "farm:breeds-with".to_owned(),
            ..DeclaredType::default()
        }]);
        let named = |id: &str| (id == "harbor").then_some(&harbor);
        let found =
            harbor.check_relationship(kind, Some(&declared), &end(from), to.as_ref(), &named);
        found.iter().map(mif_ontology::LinkProblem::code).collect()
    }

    #[test]
    fn both_ends_are_judged_with_subtypes_and_in_one_direction() {
        use ProblemCode::{ForbiddenSource, ForbiddenTarget};
        assert_eq!(check("moors-at", "car-ferry", Some("berth")), []);
        assert_eq!(
            check("moors-at", "berth", Some("ferry")),
            [ForbiddenSource, ForbiddenTarget]
        );
        // An end that is not known is not judged, and the other one is.
        assert_eq!(check("moors-at", "berth", None), [ForbiddenSource]);
    }

    #[test]
    fn a_symmetric_relationship_runs_both_ways_and_so_does_a_symmetric_core_type() {
        assert_eq!(check("next-to", "berth", Some("ferry")), []);
        assert_eq!(check("relates-to", "berth", Some("ferry")), []);
        assert_eq!(check("next-to", "berth", Some("berth")).len(), 1);
    }

    #[test]
    fn a_type_that_nothing_declares_is_a_problem() {
        let undeclared = [ProblemCode::UndeclaredRelationship];
        assert_eq!(check("sails-to", "ferry", None), undeclared);
        assert_eq!(check("derived-from", "ferry", None), []);
        assert_eq!(check("farm:breeds-with", "ferry", None), []);
    }

    #[test]
    fn a_record_is_checked_with_what_its_targets_lead_to() {
        let harbor = mif_ontology::parse_full_definition(HARBOR, "harbor.yaml").unwrap();
        let mut check = OntologyCheck::new(HashMap::from([("harbor".to_owned(), harbor)])).unwrap();
        let record = json!({
            "conceptType": "semantic",
            "ontology": {"id": "harbor"},
            "entity": {"name": "Ada", "entity_type": "ferry"},
            "relationships": [
                {"type": "MoorsAt", "target": "a"},
                {"type": "moors-at", "target": "b"},
                {"type": "sails-to", "target": "c"},
            ],
        });
        let mut find = |target: &str| match target {
            "a" => Target::Record(end("ferry")),
            "b" => Target::Missing,
            _ => Target::Other,
        };
        let found =
            check.record_and_relationships(&record, Some(&DeclaredTypes::default()), &mut find);
        let found: Vec<String> = found
            .iter()
            .map(|one| format!("{} {}: {}", one.code, one.place, one.message))
            .collect();
        assert_eq!(
            found,
            [
                "forbidden-target relationships[0]: 'moors-at' cannot lead to the entity type \
                 'ferry' of a",
                "missing-target relationships[1]: the target 'b' cannot be found",
                "undeclared-relationship relationships[2]: nothing declares the relationship type \
                 'sails-to': the chain of 'harbor' has 'Sails_To', which no record can use. Write it in \
                 lowercase with hyphens where it is defined",
            ]
        );
    }
}
