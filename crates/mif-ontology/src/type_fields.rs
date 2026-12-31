//! Which `symmetric`, `inverse`, and `weight` hold for a relationship type (MIF
//! specification, section 8.2).

use std::collections::{BTreeMap, BTreeSet};

use mif_core::{
    DeclaredType, DeclaredTypes, core_inverse, core_relationship_types, relationship_token,
};
use serde_json::Value;

use crate::ResolvedOntology;
use crate::check::{CheckProblem, OntologyCheck, ProblemCode};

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

/// What holds for a relationship type. See [`TypeFields::of`].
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

impl TypeFields {
    /// The `symmetric`, `inverse`, and `weight` that hold for the relationship type
    /// `kind` (MIF specification, section 8.2), in a record that names `ontology`, if it
    /// names one, in a bundle that declares `declared`.
    ///
    /// This is the one place for this rule. The first two are fixed for a core type. For
    /// all else, what the bundle states comes before what the ontology states. A
    /// symmetric type is its own inverse, whatever is stated. A field in conflict counts
    /// as not stated, and so does a `weight` of the ontology that is not from 0 to 1.
    ///
    /// # Examples
    ///
    /// ```
    /// use mif_ontology::TypeFields;
    ///
    /// let uses = TypeFields::of("uses", None, None);
    /// assert_eq!(uses.inverse.as_deref(), Some("used-by"));
    /// ```
    #[must_use]
    pub fn of(
        kind: &str,
        declared: Option<&DeclaredTypes>,
        ontology: Option<&ResolvedOntology>,
    ) -> Self {
        let declared = declared.map(|all| all.stated(kind)).unwrap_or_default();
        let stated = ontology.and_then(|one| one.relationship(kind));
        let weight = || stated.and_then(|one| one.get("weight")?.as_f64());
        let weight = || weight().filter(|weight| (0.0..=1.0).contains(weight));
        let symmetric = is_symmetric(kind, &declared, stated);
        let inverse = if symmetric {
            Some(kind)
        } else {
            let inverse = declared.inverse.as_deref();
            core_inverse(kind)
                .or(inverse)
                .or_else(|| text(stated, "inverse"))
        };
        Self {
            symmetric,
            inverse: inverse.map(str::to_owned),
            weight: declared.weight.or_else(weight).unwrap_or(1.0),
        }
    }

    /// Every relationship type that a record can use where it names `ontology`, if it
    /// names one, in a bundle that declares `declared`: the core types, those of the
    /// bundle, and those of the ontology, each with what holds for it.
    ///
    /// Each inverse is written as a record writes a type. The inverse of a type leads back
    /// to it, unless something else is stated for it: a name that is only an inverse is
    /// there too, with the default weight. Of several types with one inverse, that is the
    /// core type, or else the first by name.
    ///
    /// # Examples
    ///
    /// ```
    /// let harbor = mif_ontology::parse_full_definition(
    ///     "
    /// ontology: {id: harbor, version: 1.0.0}
    /// relationships:
    ///   moors-at: {inverse: holds}
    /// ",
    ///     "harbor.yaml",
    /// )?;
    /// let all = [("harbor".to_owned(), harbor)].into();
    /// let harbor = mif_ontology::ResolvedOntology::resolve("harbor", &all)?;
    /// let types = mif_ontology::TypeFields::of_all(None, Some(&harbor));
    /// assert_eq!(types["holds"].inverse.as_deref(), Some("moors-at"));
    /// # Ok::<(), mif_ontology::OntologyError>(())
    /// ```
    #[must_use]
    pub fn of_all(
        declared: Option<&DeclaredTypes>,
        ontology: Option<&ResolvedOntology>,
    ) -> BTreeMap<String, Self> {
        let of_bundle = declared.into_iter().flatten().map(|one| one.name.as_str());
        let of_ontology = ontology
            .into_iter()
            .flat_map(|one| one.relationships().keys());
        let of_ontology = of_ontology
            .map(String::as_str)
            .filter(|name| is_usable(name));
        let names = core_relationship_types()
            .chain(of_bundle)
            .chain(of_ontology);
        let mut all: BTreeMap<String, Self> = names
            .map(|name| {
                let mut fields = Self::of(name, declared, ontology);
                fields.inverse = fields.inverse.as_deref().map(relationship_token);
                (name.to_owned(), fields)
            })
            .collect();
        let mut others: Vec<(String, String)> = all
            .iter()
            .filter_map(|(name, fields)| Some((fields.inverse.clone()?, name.clone())))
            .collect();
        others.sort_by_key(|(_, name)| core_inverse(name).is_none());
        for (inverse, name) in others {
            let back = all.entry(inverse).or_insert(Self {
                symmetric: false,
                inverse: None,
                weight: 1.0,
            });
            back.inverse.get_or_insert(name);
        }
        all
    }
}

/// Whether `kind` reads the same both ways, by what a bundle declares for it and what an
/// ontology states of it.
fn is_symmetric(kind: &str, declared: &DeclaredType, stated: Option<&Value>) -> bool {
    if let Some(inverse) = core_inverse(kind) {
        return inverse == kind;
    }
    let by_ontology = || stated?.get("symmetric")?.as_bool();
    declared.symmetric.or_else(by_ontology) == Some(true)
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

/// The number of the entry of `declared` that has the problem if what is declared for
/// `kind` contradicts itself or an ontology: the one with the `inverse` that holds, or
/// else with the `symmetric`.
fn deciding_entry(declared: &DeclaredTypes, kind: &str) -> usize {
    let last = |states: fn(&DeclaredType) -> bool| {
        let entries: Vec<&DeclaredType> = declared.iter().collect();
        entries
            .iter()
            .rposition(|one| one.name == kind && states(one))
    };
    last(|one| one.inverse.is_some())
        .or_else(|| last(|one| one.symmetric.is_some()))
        .unwrap_or_default()
}

/// The text of `field` in `stated`, a relationship of an ontology.
fn text<'a>(stated: Option<&'a Value>, field: &str) -> Option<&'a str> {
    stated?.get(field)?.as_str()
}

impl ResolvedOntology {
    /// [`TypeFields::of`] the relationship type `kind`, for a record that names this
    /// ontology in a bundle that declares `declared`.
    ///
    /// # Examples
    ///
    /// ```
    /// let harbor = mif_ontology::parse_full_definition(
    ///     "
    /// ontology: {id: harbor, version: 1.0.0}
    /// relationships:
    ///   moors-at: {inverse: holds, weight: 0.5}
    /// ",
    ///     "harbor.yaml",
    /// )?;
    /// let all = [("harbor".to_owned(), harbor)].into();
    /// let harbor = mif_ontology::ResolvedOntology::resolve("harbor", &all)?;
    /// let moors_at = harbor.type_fields("moors-at", None);
    /// assert_eq!(moors_at.inverse.as_deref(), Some("holds"));
    /// assert_eq!((moors_at.symmetric, moors_at.weight), (false, 0.5));
    /// # Ok::<(), mif_ontology::OntologyError>(())
    /// ```
    #[must_use]
    pub fn type_fields(&self, kind: &str, declared: Option<&DeclaredTypes>) -> TypeFields {
        TypeFields::of(kind, declared, Some(self))
    }

    /// Whether the relationship type `name` reads the same both ways, by the ontology
    /// alone. A bundle can state something else: see [`Self::type_fields`].
    #[must_use]
    pub fn is_symmetric(&self, name: &str) -> bool {
        self.is_symmetric_with(name, &DeclaredType::default())
    }

    /// [`Self::is_symmetric`], with what a bundle states for the type.
    fn is_symmetric_with(&self, name: &str, declared: &DeclaredType) -> bool {
        is_symmetric(name, declared, self.relationship(name))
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
    /// inverse stated, with what a bundle states for it in `declared`. Two that differ
    /// cannot both be the type itself.
    fn contradicts_symmetric(&self, kind: &str, declared: &DeclaredType) -> bool {
        let inverse = declared.inverse.as_deref();
        core_inverse(kind).is_none()
            && self.is_symmetric_with(kind, declared)
            && inverse.map_or_else(|| self.has_other_inverse(kind), |inverse| inverse != kind)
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
            let nothing = DeclaredType::default();
            let is_wrong_in = |one: &Self| one.contradicts_symmetric(name, &nothing);
            is_wrong_in(self) && (is_stated || !parents.iter().any(|one| is_wrong_in(one)))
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

impl OntologyCheck {
    /// The problems of `declared`, the relationship types that a bundle declares:
    /// each statement that is not used, because the type is a core type, or because
    /// a symmetric type is its own inverse. That can also come from a declaration
    /// together with one of the ontologies `named`, those that the records of the
    /// bundle name. What is wrong in such an ontology alone is no problem of the bundle.
    ///
    /// The place of each starts with the number of the declaration, such as
    /// `relationship_types[0].inverse`.
    ///
    /// # Examples
    ///
    /// ```
    /// use mif_core::{DeclaredType, DeclaredTypes};
    ///
    /// let check = mif_ontology::OntologyCheck::new(std::collections::HashMap::new())?;
    /// let declared: DeclaredTypes = [DeclaredType {
    ///     name: "uses".to_owned(),
    ///     symmetric: Some(true),
    ///     ..DeclaredType::default()
    /// }]
    /// .into_iter()
    /// .collect();
    /// let problems = check.declared_types(&declared, &std::collections::BTreeSet::new());
    /// assert_eq!(problems[0].place, "relationship_types[0].symmetric");
    /// # Ok::<(), mif_ontology::OntologyError>(())
    /// ```
    #[must_use]
    pub fn declared_types(
        &self,
        declared: &DeclaredTypes,
        named: &BTreeSet<String>,
    ) -> Vec<CheckProblem> {
        let mut problems = Vec::new();
        for (index, one) in declared.iter().enumerate() {
            let place = format!("relationship_types[{index}]");
            let inverse = one.inverse.as_deref();
            problems.extend(fixed_problems(&one.name, one.symmetric, inverse, &place));
            // Several entries can declare one type: what they state together counts.
            if index == deciding_entry(declared, &one.name) {
                let whole = declared.stated(&one.name);
                problems.extend(self.contradiction(&whole, &place, named));
            }
        }
        problems
    }

    /// The problem of what is declared for a type, `one`, at `place`, if it makes a type symmetric
    /// that has another inverse, or the other way round.
    fn contradiction(
        &self,
        one: &DeclaredType,
        place: &str,
        named: &BTreeSet<String>,
    ) -> Option<CheckProblem> {
        let kind = one.name.as_str();
        let inverse = one.inverse.as_deref();
        let is_other = inverse.is_some_and(|inverse| inverse != kind);
        let is_alone = core_inverse(kind).is_none() && one.symmetric == Some(true) && is_other;
        let nothing = DeclaredType::default();
        let mut others = named.iter().filter_map(|id| self.ontologies().get(id));
        let mut with = || {
            others.find(|ontology| {
                !ontology.contradicts_symmetric(kind, &nothing)
                    && ontology.contradicts_symmetric(kind, one)
            })
        };
        let because = if is_alone {
            String::new()
        } else {
            format!(
                ", and the ontology '{}' states the other field",
                with()?.id()
            )
        };
        let field = if inverse.is_some() {
            "inverse"
        } else {
            "symmetric"
        };
        Some(CheckProblem::new(
            ProblemCode::InverseOfSymmetric,
            format!("{place}.{field}"),
            format!(
                "'{kind}' is symmetric, so it is its own inverse, and no other is used{because}"
            ),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::{TypeFields, is_usable};
    use crate::{ResolvedOntology, parse_full_definition};

    #[test]
    fn a_weight_outside_its_range_counts_as_not_stated() {
        let yaml = "
ontology: {id: harbor, version: 1.0.0}
relationships:
  moors-at: {weight: 5}
  tows: {weight: -0.5}
  guides: {weight: 0}
";
        let harbor = parse_full_definition(yaml, "harbor.yaml").unwrap();
        let all = [("harbor".to_owned(), harbor)].into();
        let harbor = ResolvedOntology::resolve("harbor", &all).unwrap();
        let below_one = |name: &&str| TypeFields::of(name, None, Some(&harbor)).weight < 1.0;
        let lighter: Vec<&str> = ["moors-at", "tows", "guides"]
            .into_iter()
            .filter(below_one)
            .collect();
        assert_eq!(lighter, ["guides"]);
    }

    #[test]
    fn a_name_that_is_only_an_inverse_leads_back_to_its_type() {
        let yaml = "
ontology: {id: harbor, version: 1.0.0}
relationships:
  moors-at: {inverse: holds, weight: 0.5}
  tows: {inverse: used-by}
  part_of: {}
  superseded-by: {description: Something newer holds}
  guides: {inverse: LedBy}
  led-by: {weight: 0.5}
";
        let harbor = parse_full_definition(yaml, "harbor.yaml").unwrap();
        let all = [("harbor".to_owned(), harbor)].into();
        let harbor = ResolvedOntology::resolve("harbor", &all).unwrap();
        let types = TypeFields::of_all(None, Some(&harbor));
        let inverse = |name: &str| types.get(name).and_then(|one| one.inverse.as_deref());
        assert_eq!(inverse("holds"), Some("moors-at"));
        assert_eq!(inverse("superseded-by"), Some("supersedes"));
        // A type that is defined by itself, too, and an inverse in another spelling.
        assert_eq!(inverse("guides"), Some("led-by"));
        assert_eq!(inverse("led-by"), Some("guides"));
        // Of two types with this inverse, the core type.
        assert_eq!(inverse("used-by"), Some("uses"));
        assert!(!types.contains_key("part_of"));
        assert!(!TypeFields::of_all(None, None).contains_key("moors-at"));
    }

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
