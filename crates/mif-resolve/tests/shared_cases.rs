//! The shared cases of the ontology check (`fixtures/ontology-check/`), which come from the
//! MIF repository.
//!
//! A case that the check does not pass yet is in `ontology-check-pending.txt`. A case on
//! that list that passes is a failure, so that the list gets shorter with the work.

#[cfg(test)]
mod shared_cases {
    use std::collections::BTreeSet;
    use std::fmt::Write as _;
    use std::path::{Path, PathBuf};

    use mif_core::declared_relationship_types;
    use mif_ontology::{Direction, OntologyCheck, ResolvedOntology, load_definitions_from_dir};
    use mif_resolve::RecordSetCheck;
    use serde_json::{Map, Value, json};
    use sha2::{Digest as _, Sha256};

    /// The cases that the check does not pass yet, one name on each line.
    const PENDING: &str = include_str!("ontology-check-pending.txt");

    /// One problem, as a case states it: code, record or ontology, place, severity.
    type Problem = (String, String, String, String);

    fn suite() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/ontology-check")
    }

    fn yaml(path: &Path) -> Value {
        serde_norway::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
    }

    fn text(value: &Value, key: &str) -> String {
        value[key].as_str().unwrap_or_default().to_owned()
    }

    fn names() -> Vec<String> {
        let entries = std::fs::read_dir(suite().join("cases")).unwrap();
        let mut names: Vec<String> = entries
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }

    /// Every file under `folder`.
    fn files(folder: &Path) -> Vec<PathBuf> {
        let mut found = Vec::new();
        for entry in std::fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                found.extend(files(&path));
            } else {
                found.push(path);
            }
        }
        found
    }

    /// What the case says a tool must report.
    fn expected(case: &Path, strict: bool) -> Vec<Problem> {
        let stated = yaml(&case.join("expected.yaml"));
        let mut problems: Vec<Problem> = stated["problems"]
            .as_array()
            .unwrap()
            .iter()
            .map(|problem| {
                let in_strict = problem.get("strict").filter(|_| strict);
                let severity = in_strict.unwrap_or_else(|| &problem["severity"]);
                (
                    text(problem, "code"),
                    text(problem, "record") + &text(problem, "ontology"),
                    text(problem, "place"),
                    severity.as_str().unwrap().to_owned(),
                )
            })
            .collect();
        problems.sort();
        problems
    }

    /// The record in a file, as the JSON-LD that the check reads. This crate reads no
    /// markdown, and the records of the cases need no more than this.
    fn record(path: &Path) -> Value {
        let text = std::fs::read_to_string(path).unwrap();
        let (frontmatter, body) = text[4..].split_once("\n---\n").unwrap();
        let mut record: Map<String, Value> = serde_norway::from_str(frontmatter).unwrap();
        let id = format!("urn:mif:{}", record["id"].as_str().unwrap());
        record.insert("@id".to_owned(), id.into());
        for (name, in_jsonld) in [("type", "conceptType"), ("content", "content")] {
            let value = record.remove(name).unwrap_or_else(|| body.into());
            record.insert(in_jsonld.to_owned(), value);
        }
        Value::Object(record)
    }

    /// What the check reports.
    fn reported(case: &Path, strict: bool) -> Vec<Problem> {
        let check = OntologyCheck::load(&case.join("ontologies")).unwrap();
        let mut set = RecordSetCheck::new(check, strict, |file| Ok(Some(record(file))));
        let folder = case.join("records");
        set.give(std::slice::from_ref(&folder));
        for file in files(&folder) {
            if file.extension().is_some_and(|ext| ext == "md") {
                set.record(&file, &record(&file)).unwrap();
            }
        }
        let mut problems: Vec<Problem> = set
            .finish()
            .problems
            .into_iter()
            .map(|found| {
                (
                    found.code.to_string(),
                    found.record.or(found.ontology).unwrap_or_default(),
                    found.place,
                    found.severity.to_string(),
                )
            })
            .collect();
        problems.sort();
        problems
    }

    /// Why a case does not pass, or `None` if it does.
    fn fault(name: &str) -> Option<String> {
        let case = suite().join("cases").join(name);
        for strict in [false, true] {
            let expected = expected(&case, strict);
            let reported = reported(&case, strict);
            if reported != expected {
                return Some(format!(
                    "{name} (strict: {strict}):\n  expected {expected:?}\n  reported {reported:?}"
                ));
            }
        }
        None
    }

    #[test]
    fn every_case_that_is_not_pending_passes_and_no_pending_one_does() {
        let pending: BTreeSet<&str> = PENDING.lines().collect();
        let names = names();
        let mut faults = Vec::new();
        for name in &names {
            match (fault(name), pending.contains(name.as_str())) {
                (Some(fault), false) => faults.push(fault),
                (None, true) => faults.push(format!("{name} passes: take it off the list")),
                _ => {},
            }
        }
        let unknown = pending
            .iter()
            .filter(|name| !names.iter().any(|n| n == *name));
        faults.extend(unknown.map(|name| format!("{name} is on the list and is no case")));
        assert!(faults.is_empty(), "{}", faults.join("\n"));
    }

    /// What the cases state under `key`, by case and ontology.
    fn stated(key: &str) -> Vec<(PathBuf, String, Map<String, Value>)> {
        let cases = names()
            .into_iter()
            .map(|name| suite().join("cases").join(name));
        let of_case = |case: PathBuf| {
            let expected = yaml(&case.join("expected.yaml"));
            let ontologies = expected[key].as_object().cloned().unwrap_or_default();
            let each = ontologies.into_iter();
            each.map(move |(id, stated)| (case.clone(), id, stated.as_object().unwrap().clone()))
        };
        cases.flat_map(of_case).collect()
    }

    fn ontology(case: &Path, id: &str) -> ResolvedOntology {
        let definitions = load_definitions_from_dir(&case.join("ontologies")).unwrap();
        ResolvedOntology::resolve_known(id, &definitions).unwrap()
    }

    #[test]
    fn the_fields_that_hold_for_a_type_are_those_of_the_cases() {
        let cases = stated("types");
        assert!(cases.len() >= 15, "{}", cases.len());
        for (case, id, types) in cases {
            let ontology = ontology(&case, &id);
            let declared = declared_relationship_types(&case.join("records")).unwrap();
            for (kind, expected) in types {
                let holds = ontology.type_fields(&kind, Some(&declared));
                let place = format!("{} {id} {kind}", case.display());
                assert_eq!(expected["symmetric"], holds.symmetric, "{place}");
                assert_eq!(
                    expected["inverse"].as_str(),
                    holds.inverse.as_deref(),
                    "{place}"
                );
                assert_eq!(expected["weight"].as_f64(), Some(holds.weight), "{place}");
            }
        }
    }

    fn written(direction: Direction) -> Value {
        Value::from(match direction {
            Direction::Outgoing => "outgoing",
            Direction::Incoming => "incoming",
            Direction::Either => "either",
        })
    }

    #[test]
    fn the_strategies_that_a_tool_uses_are_those_of_the_cases() {
        let cases = stated("strategies");
        assert!(cases.len() >= 5, "{}", cases.len());
        for (case, id, expected) in cases {
            let ontology = ontology(&case, &id);
            let routes = ontology.routes().iter().map(|(name, route)| {
                let follow = route.follow.iter();
                let follow = follow.map(|(kind, way)| (kind.clone(), written(*way)));
                let follow: Map<String, Value> = follow.collect();
                (
                    name.clone(),
                    json!({"start": route.start, "follow": follow}),
                )
            });
            let routes: Map<String, Value> = routes.collect();
            assert_eq!(routes, expected, "{} {id}", case.display());
        }
    }

    #[test]
    fn each_ontology_that_breaks_the_schema_is_refused() {
        let invalid = files(&suite().join("invalid"));
        assert_eq!(invalid.len(), 17);
        for file in invalid {
            let text = std::fs::read_to_string(&file).unwrap();
            let read = mif_ontology::parse_full_definition(&text, "harbor.yaml");
            let is_refused = matches!(read, Err(mif_ontology::OntologyError::Invalid { .. }));
            assert!(is_refused, "{}", file.display());
        }
    }

    #[test]
    fn the_cases_are_the_ones_of_the_recorded_commit() {
        let suite = suite();
        let source = yaml(&suite.join("SOURCE.json"));
        assert_eq!(text(&source, "commit").len(), 40);

        let mut lines: Vec<(String, String)> = files(&suite)
            .iter()
            .filter(|file| !file.ends_with("SOURCE.json"))
            .map(|file| {
                let name = file.strip_prefix(&suite).unwrap().to_str().unwrap();
                let digest = hex(&Sha256::digest(std::fs::read(file).unwrap()));
                (name.replace('\\', "/"), digest)
            })
            .collect();
        lines.sort();
        let listing = lines.iter().fold(String::new(), |mut all, (name, digest)| {
            writeln!(all, "{digest}  {name}").unwrap();
            all
        });
        assert_eq!(
            hex(&Sha256::digest(listing)),
            text(&source, "sha256"),
            "the cases are changed in the MIF repository, and copied with \
             .github/scripts/copy-ontology-cases.sh"
        );
    }

    fn hex(bytes: &[u8]) -> String {
        bytes.iter().fold(String::new(), |mut all, byte| {
            write!(all, "{byte:02x}").unwrap();
            all
        })
    }

    #[test]
    fn every_problem_of_a_case_has_a_code_and_severity_of_the_list() {
        let codes = yaml(&suite().join("codes.yaml"));
        let names = names();
        let runs = names.iter().flat_map(|name| [(name, false), (name, true)]);
        let problems = runs.flat_map(|(name, strict)| {
            let problems = expected(&suite().join("cases").join(name), strict);
            problems.into_iter().map(move |found| (name, strict, found))
        });
        for (name, strict, (code, _, _, severity)) in problems {
            let known = &codes[&code];
            let stated = known.get("strict").filter(|_| strict);
            let stated = stated.unwrap_or_else(|| &known["severity"]).as_str();
            assert_eq!(stated, Some(severity.as_str()), "{name}: {code}");
        }
    }
}
