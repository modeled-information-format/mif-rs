//! Which `symmetric`, `inverse`, and `weight` hold for a relationship type (MIF
//! specification, section 8.2).

use serde_json::Value;

use crate::ResolvedOntology;
use crate::check::{CheckProblem, ProblemCode};

/// The core relationship types, each with its inverse. A symmetric one is its own.
/// No ontology and no bundle changes either.
const CORE: [(&str, &str); 9] = [
    ("relates-to", "relates-to"),
    ("derived-from", "derives"),
    ("supersedes", "superseded-by"),
    ("conflicts-with", "conflicts-with"),
    ("part-of", "contains"),
    ("implements", "implemented-by"),
    ("uses", "used-by"),
    ("created", "created-by"),
    ("mentioned-in", "mentions"),
];

/// The inverse of `kind`, if it is a core type.
pub(crate) fn core_inverse(kind: &str) -> Option<&'static str> {
    let of_kind = CORE.iter().find(|(name, _)| *name == kind);
    of_kind.map(|(_, inverse)| *inverse)
}

/// Whether a record can use `name` as the type of a relationship: lowercase
/// letters, digits, and hyphens, with or without a prefix (MIF specification,
/// section 8.1.1).
pub(crate) fn is_usable(name: &str) -> bool {
    let is_plain = |ch: char| ch.is_ascii_lowercase() || ch.is_ascii_digit();
    let is_part =
        |part: &str| part.starts_with(is_plain) && part.chars().all(|ch| is_plain(ch) || ch == '-');
    name.split_once(':').map_or_else(
        || is_part(name),
        |(prefix, name)| is_part(prefix) && is_part(name),
    )
}

/// What holds for a relationship type. See [`ResolvedOntology::type_fields`].
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct TypeFields {
    /// Whether it reads the same both ways.
    pub symmetric: bool,
    /// What it is called when it is read the other way, if it has a name for that.
    pub inverse: Option<String>,
    /// How much following it is worth, against other types.
    pub weight: f64,
}

/// The problems of what is stated for `kind` at `place`, if it is a core type:
/// each field that says something else than the specification.
pub(crate) fn fixed_problems(
    kind: &str,
    symmetric: Option<bool>,
    inverse: Option<&str>,
    place: &str,
) -> Vec<CheckProblem> {
    let Some(core) = core_inverse(kind) else {
        return Vec::new();
    };
    let problem = |field: &str, holds: &dyn std::fmt::Display| {
        let message = format!(
            "'{kind}' is a core type, so its '{field}' is {holds}, and the statement is not used"
        );
        CheckProblem::new(
            ProblemCode::FixedCoreType,
            format!("{place}.{field}"),
            message,
        )
    };
    let is_symmetric = core == kind;
    let symmetric = symmetric.filter(|stated| *stated != is_symmetric);
    let inverse = inverse.filter(|stated| *stated != core);
    let symmetric = symmetric.map(|_| problem("symmetric", &is_symmetric));
    let inverse = inverse.map(|_| problem("inverse", &format_args!("'{core}'")));
    symmetric.into_iter().chain(inverse).collect()
}

/// The text of `field` in `stated`, a relationship of an ontology.
fn text<'a>(stated: Option<&'a Value>, field: &str) -> Option<&'a str> {
    stated?.get(field)?.as_str()
}

impl ResolvedOntology {
    /// The `symmetric`, `inverse`, and `weight` that hold for the relationship type
    /// `kind` (MIF specification, section 8.2).
    ///
    /// The first two are fixed for a core type. A symmetric type is its own
    /// inverse, whatever is stated. A field in conflict counts as not stated.
    #[must_use]
    pub fn type_fields(&self, kind: &str) -> TypeFields {
        let stated = self.relationship(kind);
        let weight = stated.and_then(|one| one.get("weight")?.as_f64());
        let symmetric = self.is_symmetric(kind);
        let inverse = if symmetric {
            Some(kind)
        } else {
            core_inverse(kind).or_else(|| text(stated, "inverse"))
        };
        TypeFields {
            symmetric,
            inverse: inverse.map(str::to_owned),
            weight: weight.unwrap_or(1.0),
        }
    }

    /// Whether the relationship type `name` reads the same both ways.
    #[must_use]
    pub fn is_symmetric(&self, name: &str) -> bool {
        let stated = self.relationship(name).and_then(|one| one.get("symmetric"));
        core_inverse(name).map_or_else(
            || stated.and_then(Value::as_bool) == Some(true),
            |inverse| inverse == name,
        )
    }

    /// Whether what is stated in `field` of the relationship `name` does not count,
    /// so that two statements that differ are no conflict.
    pub(crate) fn is_settled(&self, name: &str, field: &str) -> bool {
        match field {
            "symmetric" => core_inverse(name).is_some(),
            "inverse" => core_inverse(name).is_some() || self.is_symmetric(name),
            _ => false,
        }
    }

    /// Whether the type `kind`, which is no core type, is symmetric and has another
    /// inverse stated. Two that differ cannot both be the type itself.
    pub(crate) fn contradicts_symmetric(&self, kind: &str) -> bool {
        core_inverse(kind).is_none() && self.is_symmetric(kind) && self.has_other_inverse(kind)
    }

    /// Whether the chain states an inverse for `kind` that is not `kind` itself.
    fn has_other_inverse(&self, kind: &str) -> bool {
        let stated = text(self.relationship(kind), "inverse");
        self.has_inverses_that_differ(kind) || stated.is_some_and(|inverse| inverse != kind)
    }

    /// The problems of what this ontology itself states of its relationship types,
    /// and those that arise in it with what it inherits. `parents` are the
    /// ontologies that it extends.
    pub(crate) fn statement_problems(&self, parents: &[&Self]) -> Vec<CheckProblem> {
        let mut problems = Vec::new();
        for (name, own) in self.own_relationships() {
            let place = format!("relationships.{name}");
            if !is_usable(name) {
                let message = format!(
                    "no record can use the name '{name}', because the type of a relationship is \
                     in lowercase with hyphens"
                );
                let code = ProblemCode::UnusableName;
                problems.push(CheckProblem::new(code, place.as_str(), message));
            }
            let symmetric = own.get("symmetric").and_then(Value::as_bool);
            let inverse = text(Some(own), "inverse");
            problems.extend(fixed_problems(name, symmetric, inverse, &place));
        }
        let names = self.relationships().keys();
        let contradicted = names.filter(|name| {
            let own = self.own_relationships().get(*name);
            let is_stated = own.is_some_and(|own| {
                ["symmetric", "inverse"]
                    .iter()
                    .any(|f| own.get(f).is_some())
            });
            self.contradicts_symmetric(name)
                && (is_stated || !parents.iter().any(|one| one.contradicts_symmetric(name)))
        });
        problems.extend(contradicted.map(|name| {
            CheckProblem::new(
                ProblemCode::InverseOfSymmetric,
                format!("relationships.{name}.inverse"),
                format!("'{name}' is symmetric, so it is its own inverse, and no other is used"),
            )
        }));
        problems
    }
}

#[cfg(test)]
mod tests {
    use super::is_usable;

    #[test]
    fn a_usable_name_is_in_lowercase_with_hyphens() {
        for name in ["moors-at", "farm:breeds-with", "2nd", "a--b"] {
            assert!(is_usable(name), "{name}");
        }
        for name in [
            "part_of", "MoorsAt", "-a", "", "farm:", ":a", "a:b:c", "a b",
        ] {
            assert!(!is_usable(name), "{name}");
        }
    }
}
