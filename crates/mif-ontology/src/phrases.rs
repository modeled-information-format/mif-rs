//! The ordinary words for a relationship (MIF specification, section 10.8.8).

use std::collections::{BTreeMap, BTreeSet};

use serde_json::Value;

use crate::ResolvedOntology;
use crate::relationships::SYMMETRIC_CORE;

/// Words that stand in almost every question, so that a phrase of these alone
/// says no relationship.
const SMALL: [&str; 21] = [
    "a", "am", "an", "are", "be", "been", "being", "did", "do", "does", "doing", "done", "had",
    "has", "have", "having", "is", "the", "was", "were", "",
];

/// The phrases of a relationship that a tool uses, in the order of the
/// ontology.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct Phrases {
    /// Those that read from the record with the relationship to its target:
    /// "Ada *looks after* Low Light".
    pub forward: Vec<String>,
    /// Those that read the other way: "Low Light *is looked after by* Ada".
    pub backward: Vec<String>,
}

impl Phrases {
    /// Whether there are none.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.forward.is_empty() && self.backward.is_empty()
    }
}

/// What a statement of phrases comes to: those to use, and the reason for each
/// other one, by its place in the statement.
fn read(stated: &Value, symmetric: bool) -> (Phrases, BTreeMap<String, String>) {
    let mut used = Phrases::default();
    let mut unused = BTreeMap::new();
    for (way, into) in [
        ("forward", &mut used.forward),
        ("backward", &mut used.backward),
    ] {
        let Some(texts) = stated.get(way).and_then(Value::as_array) else {
            continue;
        };
        if way == "backward" && symmetric {
            let reason = "a symmetric relationship has only 'forward'";
            unused.insert(way.to_owned(), reason.to_owned());
            continue;
        }
        for (at, text) in texts.iter().enumerate() {
            let Some(text) = text.as_str() else {
                continue;
            };
            if is_small(text) {
                let reason = format!("the phrase '{text}' has no word that says a relationship");
                unused.insert(format!("{way}[{at}]"), reason);
            } else {
                into.push(text.to_owned());
            }
        }
    }
    (used, unused)
}

fn is_small(text: &str) -> bool {
    let text = text.to_lowercase();
    text.split(|c: char| !c.is_alphanumeric())
        .all(|word| SMALL.contains(&word))
}

/// Whether two statements have the same phrases. Their order, upper case, and
/// the number of spaces make no difference.
pub(crate) fn same_phrases(one: &Value, other: &Value) -> bool {
    let plain = |value: &Value| -> Option<BTreeMap<String, BTreeSet<String>>> {
        let ways = value.as_object()?.iter();
        let each = ways.map(|(way, texts)| {
            let texts = texts.as_array()?.iter().map(|text| {
                let text = text.as_str()?.to_lowercase();
                Some(text.split_whitespace().collect::<Vec<_>>().join(" "))
            });
            Some((way.clone(), texts.collect::<Option<_>>()?))
        });
        each.collect()
    };
    match (plain(one), plain(other)) {
        (Some(one), Some(other)) => one == other,
        _ => one == other,
    }
}

impl ResolvedOntology {
    /// The ordinary words for the relationship `name`: those of the nearest
    /// ontology of the chain that states any. None where unrelated ontologies
    /// state different ones, which is a conflict (see [`Self::conflicts`]).
    #[must_use]
    pub fn phrases(&self, name: &str) -> Phrases {
        self.read_phrases(name).0
    }

    /// Whether the relationship `name` reads the same both ways.
    #[must_use]
    pub fn is_symmetric(&self, name: &str) -> bool {
        let stated = self.relationship(name).and_then(|one| one.get("symmetric"));
        SYMMETRIC_CORE.contains(&name) || stated.and_then(Value::as_bool) == Some(true)
    }

    /// The reason why each phrase of the relationship `name` that is not used
    /// is not, by its place, such as `forward[0]` or `backward`.
    pub(crate) fn unused_phrases(&self, name: &str) -> BTreeMap<String, String> {
        self.read_phrases(name).1
    }

    fn read_phrases(&self, name: &str) -> (Phrases, BTreeMap<String, String>) {
        let stated = self.relationship(name).and_then(|one| one.get("phrases"));
        stated
            .map(|stated| read(stated, self.is_symmetric(name)))
            .unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use super::*;
    use crate::load_definitions_from_dir;

    fn cases() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/ontology-check/cases")
    }

    fn texts(stated: &Value, way: &str) -> Vec<String> {
        let texts = stated.get(way).and_then(Value::as_array);
        let texts = texts.into_iter().flatten();
        texts.map(|t| t.as_str().unwrap().to_owned()).collect()
    }

    /// The phrases that `case` expects, by ontology and relationship.
    fn expected(case: &Path) -> Vec<(String, String, Phrases)> {
        let text = std::fs::read_to_string(case.join("expected.yaml")).unwrap();
        let text: Value = serde_norway::from_str(&text).unwrap();
        let mut all = Vec::new();
        let ontologies = text.get("phrases").and_then(Value::as_object);
        for (id, relationships) in ontologies.into_iter().flatten() {
            for (name, stated) in relationships.as_object().unwrap() {
                let phrases = Phrases {
                    forward: texts(stated, "forward"),
                    backward: texts(stated, "backward"),
                };
                all.push((id.clone(), name.clone(), phrases));
            }
        }
        all
    }

    #[test]
    fn the_shared_cases_give_the_phrases_that_a_tool_uses() {
        let mut compared = 0;
        for case in std::fs::read_dir(cases()).unwrap() {
            let case = case.unwrap().path();
            for (id, name, phrases) in expected(&case) {
                let definitions = load_definitions_from_dir(&case.join("ontologies")).unwrap();
                let ontology = ResolvedOntology::resolve(&id, &definitions).unwrap();
                assert_eq!(ontology.phrases(&name), phrases, "{}", case.display());
                compared += 1;
            }
        }
        assert!(compared >= 9, "{compared}");
    }
}
