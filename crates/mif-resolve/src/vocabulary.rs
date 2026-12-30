//! Checks of an identifier and a relationship against an ontology.

use std::collections::BTreeSet;
use std::fmt;
use std::path::Path;

use mif_ontology::{End, ResolvedOntology};
use serde_json::Value;

use crate::{Identifier, Located, Record, Resolution};

/// The core entity types (§7.2), which need no ontology.
const CORE: [&str; 5] = ["person", "organization", "technology", "concept", "file"];

/// A fault that a check found. It is told beside an answer, and never
/// changes one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Finding {
    /// The ontology's chain does not declare the entity type.
    UndeclaredType {
        /// The type.
        entity_type: String,
        /// The ontology.
        ontology: String,
    },
    /// The type in the identifier is not the one that the record states.
    TypeDisagrees {
        /// The type part of the identifier.
        identifier: String,
        /// The type of the record.
        record: String,
    },
    /// The relationship does not admit the type at that end.
    Endpoint {
        /// The relationship.
        relationship: String,
        /// `from` or `to`.
        end: &'static str,
        /// The type at that end.
        entity_type: String,
    },
}

impl fmt::Display for Finding {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UndeclaredType {
                entity_type,
                ontology,
            } => write!(
                f,
                "the ontology '{ontology}' does not declare the entity type '{entity_type}'"
            ),
            Self::TypeDisagrees { identifier, record } => write!(
                f,
                "the identifier says the entity type '{identifier}', and the record '{record}'"
            ),
            Self::Endpoint {
                relationship,
                end: "from",
                entity_type,
            } => write!(
                f,
                "'{relationship}' cannot start from the entity type '{entity_type}'"
            ),
            Self::Endpoint {
                relationship,
                entity_type,
                ..
            } => write!(
                f,
                "'{relationship}' cannot lead to the entity type '{entity_type}'"
            ),
        }
    }
}

/// The entity types and relationships that hold for one document.
#[derive(Debug, Clone, Default)]
pub struct Vocabulary<'a> {
    ontology: Option<&'a ResolvedOntology>,
    bundle: BTreeSet<String>,
}

impl<'a> Vocabulary<'a> {
    /// What holds for a document whose `ontology` resolves to `ontology`.
    /// With `None`, no type can be called undeclared.
    #[must_use]
    pub const fn new(ontology: Option<&'a ResolvedOntology>) -> Self {
        Self {
            ontology,
            bundle: BTreeSet::new(),
        }
    }

    /// With the entity types that the bundle at `root` declares in its
    /// configuration (§7.1). A configuration that cannot be read adds none.
    #[must_use]
    pub fn with_bundle_types(mut self, root: &Path) -> Self {
        let text = std::fs::read_to_string(root.join(mif_core::BUNDLE_CONFIG)).unwrap_or_default();
        let config: serde_norway::Value = serde_norway::from_str(&text).unwrap_or_default();
        let types = config.get("entity_types").and_then(|t| t.as_sequence());
        let names = types
            .into_iter()
            .flatten()
            .filter_map(|t| t.get("name")?.as_str());
        self.bundle.extend(names.map(type_token));
        self
    }

    /// The faults in the type of the entity `id`, whose record states the type
    /// `stated`, if there is a record and it states one.
    #[must_use]
    pub fn check_type(&self, id: &Identifier, stated: Option<&str>) -> Vec<Finding> {
        let Identifier::Entity { kind, .. } = id else {
            return Vec::new();
        };
        // Another way to write the type is no other type.
        let token = type_token(kind);
        let mut findings = Vec::new();
        let declared = self.declares(kind) || self.declares(&token);
        if let Some(ontology) = self.ontology.filter(|_| !declared) {
            findings.push(Finding::UndeclaredType {
                entity_type: kind.clone(),
                ontology: ontology.id().to_owned(),
            });
        }
        if let Some(record) = stated.map(type_token).filter(|stated| *stated != token) {
            findings.push(Finding::TypeDisagrees {
                identifier: kind.clone(),
                record,
            });
        }
        findings
    }

    /// The ends of `relationship` that do not admit the type there. An end is
    /// not judged when its type is unknown or undeclared, and nor is a
    /// relationship that the ontology does not define.
    #[must_use]
    pub fn check_ends(
        &self,
        relationship: &str,
        from: Option<&str>,
        to: Option<&str>,
    ) -> Vec<Finding> {
        let Some(rule) = self.ontology.and_then(|o| o.relationship(relationship)) else {
            return Vec::new();
        };
        let ends = [("from", from), ("to", to)];
        let refused = |rule_from: &str, rule_to: &str| -> Vec<Finding> {
            let rules = [rule_from, rule_to];
            ends.iter()
                .zip(rules)
                .filter_map(|((end, entity_type), key)| {
                    let entity_type = type_token((*entity_type)?);
                    (!self.admits(rule.get(key), &entity_type)).then(|| Finding::Endpoint {
                        relationship: relationship.to_owned(),
                        end,
                        entity_type,
                    })
                })
                .collect()
        };
        let findings = refused("from", "to");
        let symmetric = rule.get("symmetric").and_then(Value::as_bool) == Some(true);
        if symmetric && refused("to", "from").is_empty() {
            return Vec::new();
        }
        findings
    }

    /// The faults of a relationship of the type `relationship` from a record of
    /// the type `from` to what `answer` found: in the type of the target, and at
    /// both ends.
    #[must_use]
    pub fn check_link(
        &self,
        relationship: &str,
        from: Option<&str>,
        answer: &Resolution,
    ) -> Vec<Finding> {
        let found = answer.found();
        let mut findings = self.check_identifier(answer);
        let to = found.and_then(|record| record.entity_type.as_deref());
        findings.extend(self.check_ends(relationship, from, to));
        findings
    }

    /// The faults in the type of the identifier that `answer` is the answer to.
    #[must_use]
    pub fn check_identifier(&self, answer: &Resolution) -> Vec<Finding> {
        let id = answer.identifier.as_ref();
        let stated = answer
            .found()
            .and_then(|record| record.entity_type.as_deref());
        id.map_or_else(Vec::new, |id| self.check_type(id, stated))
    }

    fn declares(&self, entity_type: &str) -> bool {
        CORE.contains(&entity_type)
            || self.bundle.contains(entity_type)
            || self
                .ontology
                .is_some_and(|o| o.entity_type(entity_type).is_some())
    }

    /// Whether an end with the types `allowed` admits `entity_type`, itself
    /// or as a subtype (§7.3.1). An end with none listed admits all.
    fn admits(&self, allowed: Option<&Value>, entity_type: &str) -> bool {
        let allowed: Vec<&str> = allowed
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .collect();
        if allowed.is_empty() || !self.declares(entity_type) {
            return true;
        }
        let mut waiting = vec![entity_type];
        let mut seen = BTreeSet::new();
        while let Some(name) = waiting.pop() {
            if allowed.contains(&name) {
                return true;
            }
            let declared = self.ontology.and_then(|o| o.entity_type(name));
            if let Some(declared) = declared.filter(|_| seen.insert(name)) {
                waiting.extend(declared.subtype_of.iter().map(String::as_str));
            }
        }
        false
    }
}

impl Located {
    /// The record as the end of a relationship. The record of an entity writes its
    /// type as a display name, and a concept as its ontology does.
    #[must_use]
    pub fn end(&self) -> End {
        let end = End::new(self.entity_type.clone(), self.ontology.clone());
        if self.record == Record::Entity {
            end.map_type(|name| type_token(&name))
        } else {
            end
        }
    }
}

/// The form in which entity types are compared: `LearningPolicy`, the display
/// name of an entity record, is `learning-policy` in an ontology and in an
/// identifier (§7.1).
#[must_use]
pub fn type_token(name: &str) -> String {
    let chars: Vec<char> = name.chars().collect();
    let mut token = String::with_capacity(name.len() + 2);
    for (at, &ch) in chars.iter().enumerate() {
        if matches!(ch, '_' | ' ' | '-') {
            token.push('-');
            continue;
        }
        let before = at.checked_sub(1).map(|before| chars[before]);
        let after = chars.get(at + 1);
        let starts_word = ch.is_uppercase()
            && before.is_some_and(|before| {
                before.is_lowercase()
                    || before.is_ascii_digit()
                    || (before.is_uppercase() && after.is_some_and(|after| after.is_lowercase()))
            });
        if starts_word {
            token.push('-');
        }
        token.extend(ch.to_lowercase());
    }
    token
}
