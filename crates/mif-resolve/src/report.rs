//! An answer in words and as JSON, the same for every program that gives one.

use std::fmt;

use serde_json::{Map, Value, json};

use crate::{Finding, Kind, Located, Outcome, Record, Resolution, Told};

impl Record {
    /// The kind as it is written.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Concept => "concept",
            Self::Entity => "entity",
            Self::ConceptOfEntity => "concept-of-entity",
        }
    }
}

impl Outcome {
    /// The outcome as it is written.
    #[must_use]
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::Found(_) => "found",
            Self::Ambiguous(_) => "ambiguous",
            Self::Unresolved => "unresolved",
            Self::NotDereferenceable(_) => "not-dereferenceable",
            Self::Malformed(_) => "malformed",
        }
    }

    /// Why no record was looked for, if none was.
    #[must_use]
    pub fn reason(&self) -> Option<String> {
        match self {
            Self::Found(_) | Self::Ambiguous(_) | Self::Unresolved => None,
            Self::NotDereferenceable(kind) => Some(kind.to_string()),
            Self::Malformed(reason) => Some(reason.to_string()),
        }
    }
}

impl fmt::Display for Kind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Reserved(space) => write!(
                f,
                "MIF reserves urn:mif:{}: and gives no rule to look it up",
                space.as_str()
            ),
            Self::OtherUrn => f.write_str("it is a URN of another namespace than urn:mif:"),
            Self::NotAUrn => f.write_str("it is no URN"),
        }
    }
}

impl fmt::Display for Told {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Holds(1) => f.write_str("holds 1 record"),
            Self::Holds(count) => write!(f, "holds {count} records"),
            Self::HoldsNone => f.write_str("holds none"),
            Self::NotAskedForEntities => {
                f.write_str("not asked: a linked bundle is asked for concepts only")
            },
            Self::Failed(error) => write!(f, "not asked: {error}"),
        }
    }
}

impl Located {
    fn to_json(&self) -> Value {
        let mut record = Map::new();
        record.insert("record".to_owned(), self.record.as_str().into());
        let mut add = |key: &str, value: Option<String>| {
            record.extend(value.map(|value| (key.to_owned(), value.into())));
        };
        add("id", self.id.urn());
        add("name", self.name.clone());
        add("entity_type", self.entity_type.clone());
        add("ontology", self.ontology.clone());
        add("source", Some(self.source.clone()));
        let place = self.place.as_ref();
        add("path", place.map(|place| place.display().to_string()));
        Value::Object(record)
    }
}

impl Resolution {
    /// The answer as JSON, with `findings` beside it. A list that is empty is
    /// left out, but for the trail.
    #[must_use]
    pub fn to_json(&self, findings: &[Finding]) -> Value {
        let mut answer = Map::new();
        let mut add = |key: &str, value: Value| {
            answer.insert(key.to_owned(), value);
        };
        add("asked", self.asked.as_str().into());
        add("outcome", self.outcome.as_str().into());
        if let Some(reason) = self.outcome.reason() {
            add("reason", reason.into());
        }
        match &self.outcome {
            Outcome::Found(record) => add("record", record.to_json()),
            Outcome::Ambiguous(records) => {
                add("records", records.iter().map(Located::to_json).collect());
            },
            Outcome::Unresolved | Outcome::NotDereferenceable(_) | Outcome::Malformed(_) => {},
        }
        let replaced = self.replaced_by.iter().filter_map(crate::Identifier::urn);
        let lists: [(&str, Vec<Value>); 4] = [
            (
                "also_in",
                self.also_in.iter().map(Located::to_json).collect(),
            ),
            ("replaced_by", replaced.map(Value::from).collect()),
            ("notes", texts(&self.notes)),
            ("findings", texts(findings)),
        ];
        for (key, list) in lists {
            if !list.is_empty() {
                add(key, list.into());
            }
        }
        if self.merge_cycle {
            add("merge_cycle", true.into());
        }
        let trail = self.trail.iter();
        let trail = trail.map(|step| json!({"source": step.source, "told": step.told.to_string()}));
        add("trail", trail.collect());
        Value::Object(answer)
    }
}

fn texts<T: fmt::Display>(items: &[T]) -> Vec<Value> {
    items.iter().map(|item| item.to_string().into()).collect()
}
