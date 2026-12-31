//! Checks of an identifier and a relationship against an ontology.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::path::Path;

use mif_core::DeclaredTypes;
use mif_ontology::{End, LinkProblem, ResolvedOntology, type_token};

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
    /// The ontology does not allow the relationship, or not at that end.
    Link(LinkProblem),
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
            Self::Link(problem) => write!(f, "{problem}"),
        }
    }
}

/// The entity types and relationships that hold for one document.
#[derive(Debug, Clone, Default)]
pub struct Vocabulary<'a> {
    ontology: Option<&'a ResolvedOntology>,
    bundle: BTreeSet<String>,
    /// The relationship types that the bundle declares, if they are known.
    relationships: Option<DeclaredTypes>,
    /// The ontologies that the record at the other end can name.
    others: Option<&'a BTreeMap<String, ResolvedOntology>>,
}

impl<'a> Vocabulary<'a> {
    /// What holds for a document whose `ontology` resolves to `ontology`.
    /// With `None`, no type can be called undeclared.
    #[must_use]
    pub const fn new(ontology: Option<&'a ResolvedOntology>) -> Self {
        Self {
            ontology,
            bundle: BTreeSet::new(),
            relationships: None,
            others: None,
        }
    }

    /// With the relationship types that the bundle declares
    /// ([`mif_core::declared_relationship_types`]). Without them, no type of a
    /// relationship can be called undeclared.
    #[must_use]
    pub fn with_relationship_types(mut self, declared: DeclaredTypes) -> Self {
        self.relationships = Some(declared);
        self
    }

    /// With all ontologies that are there ([`Ontologies::all`]), for a target that
    /// names another ontology than the document does.
    ///
    /// [`Ontologies::all`]: crate::Ontologies::all
    #[must_use]
    pub const fn with_ontologies(mut self, all: &'a BTreeMap<String, ResolvedOntology>) -> Self {
        self.others = Some(all);
        self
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

    /// What the ontology does not allow of `relationship` between records of the
    /// types `from` and `to`, where these are known
    /// ([`ResolvedOntology::check_relationship`]).
    #[must_use]
    pub fn check_ends(
        &self,
        relationship: &str,
        from: Option<&str>,
        to: Option<&str>,
    ) -> Vec<Finding> {
        let to = to.map(|to| End::new(Some(to.to_owned()), None));
        self.check_relationship(relationship, from, to.as_ref())
    }

    /// [`Self::check_ends`], with the end that the target is: its type counts by
    /// the ontology that it names as well.
    #[must_use]
    pub fn check_relationship(
        &self,
        relationship: &str,
        from: Option<&str>,
        to: Option<&End>,
    ) -> Vec<Finding> {
        let Some(ontology) = self.ontology else {
            return Vec::new();
        };
        let kind = mif_core::relationship_token(relationship);
        let from = End::new(from.map(str::to_owned), None);
        let named = |id: &str| {
            if id == ontology.id() {
                return Some(ontology);
            }
            self.others?.get(id)
        };
        let declared = self.relationships.as_ref();
        let problems = ontology.check_relationship(&kind, declared, &from, to, &named);
        problems.into_iter().map(Finding::Link).collect()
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
        findings.extend(self.check_relationship(
            relationship,
            from,
            found.map(Located::end).as_ref(),
        ));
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
                .is_some_and(|o| o.entity_type(entity_type).is_some() || !o.missing().is_empty())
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
