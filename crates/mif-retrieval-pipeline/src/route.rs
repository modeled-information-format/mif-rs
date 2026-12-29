//! Which path a question takes (design, "Pipeline and routing").

use std::ops::Range;

use serde::{Deserialize, Serialize};

use crate::links::{Word, words};
use crate::support::stems;
use crate::{Factors, PipelineError};

/// What kind of question it is, as far as its words say.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Route {
    /// About an instant, or about what was before or after.
    Temporal,
    /// For a set or a number.
    Aggregate,
    /// About how things are related.
    Relational,
    /// Any other.
    Factual,
}

/// How the graph takes part in a search.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Walk {
    /// Documents are ranked by how near they are to the entities that the
    /// question names and to the best passages, as a third ranking.
    Rank,
    /// The documents one relationship away from the best are a ranking of
    /// their own.
    Neighbors,
    /// Documents are ranked by how near they are to the entities that the
    /// question names, and by nothing else.
    Names,
}

/// What happens on a route.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Plan {
    /// How the graph takes part; not at all when none.
    pub graph: Option<Walk>,
    /// Whether a document that has decayed ranks lower.
    pub freshness: bool,
    /// Whether a less trusted document ranks lower, and its relationships count
    /// less.
    pub trust: bool,
}

impl Plan {
    pub(crate) const fn factors(self) -> Factors {
        Factors {
            freshness: self.freshness,
            trust: self.trust,
        }
    }
}

/// What was decided for each route from measurements, as `routing.toml` has it.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Routing {
    /// How often a walk over the graph follows an edge rather than start again.
    pub damping: f64,
    /// Whether a relationship counts by its type; all count the same otherwise.
    pub typed_weights: bool,
    /// Whether the documents that are related to what a question names, and of
    /// the kind that it asks for, come first.
    #[serde(default)]
    pub linked_first: bool,
    /// Where the graph takes part and the best documents are reranked: the
    /// score that the best must have for the question to count as answered.
    #[serde(default)]
    pub abstain_threshold: Option<f64>,
    /// What happens with each kind of question.
    #[serde(default)]
    temporal: Plan,
    #[serde(default)]
    aggregate: Plan,
    #[serde(default)]
    relational: Plan,
    #[serde(default)]
    factual: Plan,
}

/// What was measured for this version.
const BUILT_IN: &str = include_str!("../routing.toml");

impl Routing {
    /// The routing that this version was measured to be best with.
    ///
    /// # Errors
    ///
    /// Never, as a test reads it.
    pub fn built_in() -> Result<Self, PipelineError> {
        Self::parse(BUILT_IN)
    }

    /// The routing in `text`, which is TOML.
    ///
    /// # Errors
    ///
    /// Fails when a setting is unknown or out of its range.
    pub fn parse(text: &str) -> Result<Self, PipelineError> {
        let routing: Self =
            toml::from_str(text).map_err(|e| PipelineError::Routing(e.to_string()))?;
        if (0.0..1.0).contains(&routing.damping) {
            return Ok(routing);
        }
        Err(PipelineError::Routing(format!(
            "`damping` is {}, and must be at least 0 and below 1",
            routing.damping
        )))
    }

    /// What happens on `route`.
    #[must_use]
    pub const fn plan(&self, route: Route) -> Plan {
        match route {
            Route::Temporal => self.temporal,
            Route::Aggregate => self.aggregate,
            Route::Relational => self.relational,
            Route::Factual => self.factual,
        }
    }

    /// Whether every question is searched for in the same way, so that its kind
    /// does not matter.
    pub(crate) fn is_plain(&self) -> bool {
        let plans = [self.temporal, self.aggregate, self.relational];
        !self.linked_first
            && plans.iter().all(|plan| *plan == self.factual)
            && self.factual.graph.is_none()
    }
}

/// The words of a question about an instant or an order of events.
const TEMPORAL: [&str; 10] = [
    "when",
    "before",
    "after",
    "as of",
    "current",
    "previous",
    "replaced",
    "superseded",
    "latest",
    "still",
];
/// The words of a question for a set or a number.
const AGGREGATE: [&str; 4] = ["how many", "list all", "every", "all of"];
/// The words of a question about a relationship, besides those of the types.
const RELATION: [&str; 7] = [
    "depends",
    "related",
    "connected",
    "between",
    "path",
    "causes",
    "leads to",
];

/// The route of the question `text`, which is about an instant if `dated`.
/// `linked` is how many entities it names, at `places`, whose words say nothing
/// of the question's kind, and `types` are the relationship types in use.
pub fn route<'t>(
    text: &str,
    dated: bool,
    linked: usize,
    places: &[Range<usize>],
    types: impl IntoIterator<Item = &'t str>,
) -> Route {
    let named = |word: &Word| places.iter().any(|place| place.contains(&word.place.start));
    // A name leaves a gap, so that no phrase goes across it.
    let said: Vec<String> = words(text)
        .into_iter()
        .map(|word| {
            if named(&word) {
                String::new()
            } else {
                word.text
            }
        })
        .collect();
    let says = |phrase: &str| {
        let phrase: Vec<String> = words(phrase).into_iter().map(|w| w.text).collect();
        !phrase.is_empty() && said.windows(phrase.len()).any(|part| part == phrase)
    };
    if dated || TEMPORAL.iter().any(|phrase| says(phrase)) {
        return Route::Temporal;
    }
    let which = said.iter().position(|word| word == "which");
    let most = which.is_some_and(|at| said[at..].iter().any(|word| word == "most"));
    if most || AGGREGATE.iter().any(|phrase| says(phrase)) {
        return Route::Aggregate;
    }
    let related = || {
        let rest: Vec<String> = said.iter().flat_map(|word| stems(word)).collect();
        let is_said = |name: &str| {
            let stems = stems(name.rsplit(':').next().unwrap_or(name));
            !stems.is_empty() && rest.windows(stems.len()).any(|part| part == stems)
        };
        RELATION.iter().any(|phrase| says(phrase)) || types.into_iter().any(is_said)
    };
    if linked >= 2 || (linked == 1 && related()) {
        return Route::Relational;
    }
    Route::Factual
}

#[cfg(test)]
mod tests {
    use super::*;

    fn routed(text: &str, names: &[&str]) -> Route {
        let place = |name: &&str| text.find(name).map(|at| at..at + name.len());
        let places: Vec<Range<usize>> = names.iter().filter_map(place).collect();
        route(text, false, names.len(), &places, ["ferry:led-by", "uses"])
    }

    #[test]
    fn the_first_route_that_fits_is_taken() {
        for (text, names, expected) in [
            ("What was before the gale rule?", vec![], Route::Temporal),
            (
                "How many does Holm list, as of now?",
                vec!["Holm"],
                Route::Temporal,
            ),
            (
                "How many boats does Holm supply?",
                vec!["Holm"],
                Route::Aggregate,
            ),
            ("Which jetty has the most boats?", vec![], Route::Aggregate),
            ("What most boats have", vec![], Route::Factual),
            (
                "Is Skua led by Holm?",
                vec!["Skua", "Holm"],
                Route::Relational,
            ),
            ("What is led by Holm?", vec!["Holm"], Route::Relational),
            ("What is led by someone?", vec![], Route::Factual),
            ("What is Holm?", vec!["Holm"], Route::Factual),
            // What a name says is no question.
            (
                "What is Confirm Before Uses?",
                vec!["Confirm Before Uses"],
                Route::Factual,
            ),
            (
                "Who leads Holm, and uses it?",
                vec!["Holm"],
                Route::Relational,
            ),
        ] {
            assert_eq!(routed(text, &names), expected, "{text}");
        }
        assert_eq!(route("Who?", true, 0, &[], []), Route::Temporal);
    }

    #[test]
    fn the_built_in_routing_can_be_read_and_mistakes_cannot() {
        Routing::built_in().unwrap();
        let text = "damping = 0.5\ntyped_weights = true\n";
        assert!(Routing::parse(text).unwrap().is_plain());
        let graph = Routing::parse(&format!("{text}[relational]\ngraph = \"rank\"")).unwrap();
        assert!(!graph.is_plain());
        assert_eq!(graph.plan(Route::Relational).graph, Some(Walk::Rank));
        assert_eq!(graph.plan(Route::Factual), Plan::default());
        for wrong in ["damping = 1.0\ntyped_weights = true", "[factual]\nrank = 1"] {
            Routing::parse(wrong).unwrap_err();
        }
    }
}
