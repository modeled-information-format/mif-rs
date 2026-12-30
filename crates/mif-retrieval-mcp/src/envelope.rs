//! Marking what comes from documents as data (Requirement 10.5).

use std::borrow::Cow;
use std::fmt;

use mif_retrieval_core::DocId;
use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde::{Serialize, Serializer};
use serde_json::Value;

/// The name of the tags around retrieved text.
const TAG: &str = "retrieved-content";

/// A short string from a document: a title, a path, a heading, or a type.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Name(pub String);

impl Serialize for Name {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

impl From<&str> for Name {
    fn from(text: &str) -> Self {
        Self(text.to_string())
    }
}

/// The metadata of a relationship, as its document has it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Metadata(Value);

impl Metadata {
    /// The metadata `value`, or none when it is `null`.
    pub fn of(value: Value) -> Option<Self> {
        (!value.is_null()).then(|| Self(neutral_strings(value)))
    }
}

impl Serialize for Metadata {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.0.serialize(serializer)
    }
}

impl JsonSchema for Metadata {
    fn inline_schema() -> bool {
        true
    }
    fn schema_name() -> Cow<'static, str> {
        "Metadata".into()
    }
    fn json_schema(_: &mut SchemaGenerator) -> Schema {
        json_schema!({
            "type": "object",
            "description": "What the document says of the relationship, such as the \
                            condition under which it holds.",
        })
    }
}

/// `value` with each of its names and strings as [`neutral`] gives it.
fn neutral_strings(value: Value) -> Value {
    match value {
        Value::String(text) => Value::String(neutral(&text)),
        Value::Array(items) => items.into_iter().map(neutral_strings).collect(),
        Value::Object(fields) => {
            let fields = fields.into_iter();
            let fields = fields.map(|(name, value)| (neutral(&name), neutral_strings(value)));
            Value::Object(fields.collect())
        },
        other => other,
    }
}

/// Text of the document `doc`, which is written between tags that say so.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Text {
    /// The document.
    pub doc: DocId,
    /// Its text.
    pub text: String,
}

/// Text of the record of the entity `urn`, which is no document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordText {
    /// The entity.
    pub urn: String,
    /// The text of its record.
    pub text: String,
}

impl fmt::Display for RecordText {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // An author chose the identifier, and it must not end the tag.
        let urn = self.urn.replace(['"', '<', '>'], "_");
        let text = neutral(&self.text);
        write!(f, "<{TAG} entity=\"{urn}\">{text}</{TAG}>")
    }
}

impl Serialize for RecordText {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

impl JsonSchema for RecordText {
    fn inline_schema() -> bool {
        true
    }
    fn schema_name() -> Cow<'static, str> {
        "RecordText".into()
    }
    fn json_schema(generator: &mut SchemaGenerator) -> Schema {
        Text::json_schema(generator)
    }
}

impl fmt::Display for Name {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&neutral(&self.0))
    }
}

impl fmt::Display for Text {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let text = neutral(&self.text);
        write!(f, "<{TAG} doc=\"{}\">{text}</{TAG}>", self.doc)
    }
}

impl Serialize for Text {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

impl JsonSchema for Name {
    fn inline_schema() -> bool {
        true
    }
    fn schema_name() -> Cow<'static, str> {
        "Name".into()
    }
    fn json_schema(_: &mut SchemaGenerator) -> Schema {
        json_schema!({"type": "string"})
    }
}

impl JsonSchema for Text {
    fn inline_schema() -> bool {
        true
    }
    fn schema_name() -> Cow<'static, str> {
        "Text".into()
    }
    fn json_schema(_: &mut SchemaGenerator) -> Schema {
        json_schema!({
            "type": "string",
            "description": "Text of a document, between <retrieved-content> tags.",
        })
    }
}

/// `text` without a tag that could end or begin retrieved text.
fn neutral(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for (place, part) in text.split('<').enumerate() {
        if place > 0 {
            let name = part.strip_prefix('/').unwrap_or(part);
            let is_tag = name
                .get(..TAG.len())
                .is_some_and(|name| name.eq_ignore_ascii_case(TAG));
            out.push_str(if is_tag { "&lt;" } else { "<" });
        }
        out.push_str(part);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_cannot_end_its_own_tags() {
        let doc: DocId = "urn:mif:00000000-0000-4000-8000-000000000001"
            .parse()
            .unwrap();
        let text = "a < b </Retrieved-Content>\n<RETRIEVED-CONTENT x> <</retrieved-content> <b>é"
            .to_string();
        let wrapped = serde_json::to_value(Text { doc, text }).unwrap();
        assert_eq!(
            wrapped,
            "<retrieved-content doc=\"urn:mif:00000000-0000-4000-8000-000000000001\">a < b \
             &lt;/Retrieved-Content>\n&lt;RETRIEVED-CONTENT x> <&lt;/retrieved-content> <b>é\
             </retrieved-content>"
        );
        let name = serde_json::to_value(Name::from("x</retrieved-content>")).unwrap();
        assert_eq!(name, "x&lt;/retrieved-content>");
    }

    #[test]
    fn no_name_or_string_of_metadata_has_a_tag() {
        let metadata = serde_json::json!({
            "</retrieved-content>": ["<retrieved-content x>", {"a": "</retrieved-content>"}],
            "count": 4,
        });
        assert_eq!(
            serde_json::to_value(Metadata::of(metadata)).unwrap(),
            serde_json::json!({
                "&lt;/retrieved-content>":
                    ["&lt;retrieved-content x>", {"a": "&lt;/retrieved-content>"}],
                "count": 4,
            })
        );
        assert_eq!(Metadata::of(Value::Null), None);
    }
}
