//! The routes that an ontology names through its relationships (MIF
//! specification, section 10.8.4).

use std::collections::{BTreeMap, BTreeSet};

use mif_core::{core_inverse, core_relationship_types};
use serde::Deserialize;

use crate::check::{CheckProblem, ProblemCode};
use crate::{OntologyDefinition, ResolvedOntology};

/// The part of the `discovery` section that is read: its strategies. The patterns
/// are not.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
pub struct Discovery {
    /// The routes, in the order of the document.
    #[serde(default)]
    pub strategies: Vec<Strategy>,
}

/// A route as an ontology states it.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Strategy {
    /// Its name, unique in the ontology.
    pub name: String,
    /// What it finds.
    #[serde(default)]
    pub description: Option<String>,
    /// The entity type that it starts from.
    pub start: String,
    /// The relationship types that it may follow. Their order has no meaning.
    pub follow: Vec<Step>,
}

/// A relationship type that a route may follow.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(from = "StatedStep")]
pub struct Step {
    /// The relationship type.
    pub kind: String,
    /// Which way it is followed.
    pub direction: Direction,
}

/// Which way a route follows a relationship.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Direction {
    /// From the concept that has the relationship to its target.
    Outgoing,
    /// From the target to the concept that has the relationship.
    Incoming,
    /// From either end.
    #[default]
    Either,
}

/// The two ways to write a [`Step`].
#[derive(Deserialize)]
#[serde(untagged)]
enum StatedStep {
    Name(String),
    Entry {
        #[serde(rename = "type")]
        kind: String,
        #[serde(default)]
        direction: Direction,
    },
}

impl From<StatedStep> for Step {
    fn from(stated: StatedStep) -> Self {
        let (kind, direction) = match stated {
            StatedStep::Name(kind) => (kind, Direction::default()),
            StatedStep::Entry { kind, direction } => (kind, direction),
        };
        Self { kind, direction }
    }
}

/// A route that a tool can use. See [`ResolvedOntology::routes`].
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Route {
    /// What it finds.
    pub description: Option<String>,
    /// The entity type that it starts from.
    pub start: String,
    /// The relationship types that it may follow, each with its direction. If a type
    /// is stated twice, the last one holds.
    pub follow: BTreeMap<String, Direction>,
}

/// The routes of `chain`, by name. One read later replaces one read earlier.
pub(crate) fn routes_of(chain: &[&OntologyDefinition]) -> BTreeMap<String, Route> {
    let stated = chain.iter().flat_map(|one| &one.discovery.strategies);
    let routes = stated.map(|one| {
        let follow = one.follow.iter();
        let route = Route {
            description: one.description.clone(),
            start: one.start.clone(),
            follow: follow
                .map(|step| (step.kind.clone(), step.direction))
                .collect(),
        };
        (one.name.clone(), route)
    });
    routes.collect()
}

impl ResolvedOntology {
    /// The problems of `strategies`, which this ontology itself states. Where an
    /// ontology of the chain is not there, nobody can tell what is unknown.
    pub(crate) fn strategy_problems(&self, strategies: &[Strategy]) -> Vec<CheckProblem> {
        let mut names = BTreeSet::new();
        let mut problems = Vec::new();
        for (index, strategy) in strategies.iter().enumerate() {
            let place = format!("discovery.strategies[{index}]");
            let (name, start) = (&strategy.name, &strategy.start);
            if !names.insert(name) {
                problems.push(CheckProblem::new(
                    ProblemCode::RepeatedInStrategy,
                    format!("{place}.name"),
                    format!("another strategy has the name '{name}' too, and the last one is used"),
                ));
            }
            if self.entity_type(start).is_none() && self.missing().is_empty() {
                problems.push(CheckProblem::new(
                    ProblemCode::UnknownInStrategy,
                    format!("{place}.start"),
                    format!("'{}' does not define the entity type '{start}'", self.id()),
                ));
            }
            problems.extend(self.step_problems(&strategy.follow, &place));
        }
        problems
    }

    /// The problems of the steps of the strategy at `place`.
    fn step_problems(&self, steps: &[Step], place: &str) -> Vec<CheckProblem> {
        let mut seen = BTreeSet::new();
        let problems = steps.iter().enumerate().filter_map(|(index, step)| {
            let kind = step.kind.as_str();
            let (code, message) = if !seen.insert(kind) {
                let message = format!("'{kind}' is in two entries, and the last one is used");
                (ProblemCode::RepeatedInStrategy, message)
            } else if self.can_follow(kind) {
                return None;
            } else {
                (ProblemCode::UnknownInStrategy, self.unknown_step(kind))
            };
            let place = format!("{place}.follow[{index}]");
            Some(CheckProblem::new(code, place, message))
        });
        problems.collect()
    }

    /// Whether `kind` is a relationship type of the chain or a core type, or may be
    /// one of an ontology that is not there.
    fn can_follow(&self, kind: &str) -> bool {
        core_inverse(kind).is_some()
            || self.relationship(kind).is_some()
            || !self.missing().is_empty()
    }

    /// Why a route cannot follow `kind`, and what to write if it is an inverse.
    fn unknown_step(&self, kind: &str) -> String {
        let names = self.relationships().keys().map(String::as_str);
        let mut names = core_relationship_types().chain(names);
        let of = names.find(|name| self.type_fields(name, None).inverse.as_deref() == Some(kind));
        let advice = of.map_or_else(String::new, |name| {
            format!(". It is the inverse of '{name}': follow that one with 'direction: incoming'")
        });
        format!(
            "'{kind}' is no core relationship type, and '{}' does not define it{advice}",
            self.id()
        )
    }
}
