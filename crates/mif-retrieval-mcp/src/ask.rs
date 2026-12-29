//! Asking the user which of several documents a name means.

use std::collections::BTreeMap;

use mif_retrieval_core::DocId;
use mif_retrieval_graph::Graph;
use rmcp::model::{
    ClientCapabilities, ConstTitle, ElicitRequestParams, ElicitResult, ElicitationAction,
    ElicitationSchema, EnumSchema, LegacyEnumSchema, PrimitiveSchemaDefinition, ProtocolVersion,
    SingleSelectEnumSchema, TitledSingleSelectEnumSchema,
};
use serde_json::{Map, Value};

use crate::engine::{Engine, resolve};
use crate::envelope::Name;
use crate::{Refusal, ToolError};

/// The arguments that name a document, or several.
const NAMES: [&str; 9] = [
    "concept",
    "path_to",
    "similar_to",
    "id",
    "from",
    "to",
    "cited",
    "first",
    "second",
];

/// Which of `candidates` the argument at `place` means.
pub struct Question {
    /// Where the name is among the arguments: `/concept/0`.
    place: String,
    /// What the answer is called.
    key: String,
    title: String,
    candidates: Vec<(DocId, String)>,
}

impl Engine {
    /// What to ask about `arguments`.
    pub fn questions(&self, arguments: &Map<String, Value>) -> Result<Vec<Question>, Refusal> {
        self.logged("elicitation/create", &(), |work| {
            let graph = self.graph(work, self.now())?;
            let named = NAMES
                .iter()
                .filter_map(|name| Some((*name, arguments.get(*name)?)));
            let places = named.flat_map(|(name, value)| places(name, value));
            let questions = places.filter_map(|(place, title)| question(&graph, place, title));
            let questions: Vec<Question> = questions.collect();
            let count = questions.len();
            Ok((questions, count))
        })
    }
}

/// Where the argument `name` has titles, and which.
fn places<'a>(name: &str, value: &'a Value) -> Vec<(String, &'a str)> {
    match value {
        Value::String(title) => vec![(format!("/{name}"), title)],
        Value::Array(titles) => {
            let titles = titles.iter().enumerate();
            let title =
                |(n, title): (usize, &'a Value)| Some((format!("/{name}/{n}"), title.as_str()?));
            titles.filter_map(title).collect()
        },
        _ => Vec::new(),
    }
}

fn question(graph: &Graph, place: String, title: &str) -> Option<Question> {
    let Err(ToolError::Ambiguous { title, ids }) = resolve(graph, title) else {
        return None;
    };
    let described = |id: &DocId| {
        let doc = graph.doc(id)?;
        Some(format!("{} ({})", doc.name(), doc.source))
    };
    let candidates = ids
        .iter()
        .filter_map(|id| Some((id.clone(), described(id)?)));
    Some(Question {
        key: place.trim_start_matches('/').replace('/', "_"),
        candidates: candidates.collect(),
        place,
        title,
    })
}

/// Whether the client can put a form to its user.
pub fn can_ask(client: Option<ClientCapabilities>) -> bool {
    let form = client.and_then(|client| client.elicitation);
    // A client that names neither mode has the form.
    form.is_some_and(|modes| modes.form.is_some() || modes.url.is_none())
}

/// The form with `questions`, as clients of `revision` read it.
pub fn form(questions: &[Question], revision: Option<&ProtocolVersion>) -> ElicitRequestParams {
    // Titles of choices came with the revision of November 2025.
    let old = revision.is_some_and(|it| it.as_str() < ProtocolVersion::V_2025_11_25.as_str());
    let fields = questions.iter().map(|question| {
        let choices = question
            .candidates
            .iter()
            .map(|(id, described)| (id.to_string(), Name::from(described.as_str()).to_string()));
        let label = format!("Which '{}'?", Name::from(question.title.as_str()));
        let schema = if old {
            let (ids, names): (Vec<_>, Vec<_>) = choices.unzip();
            let mut schema = LegacyEnumSchema::new(ids);
            schema.enum_names = Some(names);
            schema.title = Some(label.into());
            EnumSchema::Legacy(schema)
        } else {
            let choices = choices.map(|(id, name)| ConstTitle::new(id, name));
            let mut schema = TitledSingleSelectEnumSchema::new(choices.collect());
            schema.title = Some(label.into());
            EnumSchema::Single(SingleSelectEnumSchema::Titled(schema))
        };
        (
            question.key.clone(),
            PrimitiveSchemaDefinition::Enum(schema),
        )
    });
    let fields: BTreeMap<_, _> = fields.collect();
    let required = questions.iter().map(|question| question.key.clone());
    let schema = ElicitationSchema::new(fields).with_required(required.collect());
    ElicitRequestParams::FormElicitationParams {
        meta: None,
        message: "Several documents have this title. Which one is meant?".to_string(),
        requested_schema: schema,
    }
}

/// Puts the documents that the user chose in the place of their names; false
/// when the user chose none, or one that was not offered.
pub fn choose(
    questions: &[Question],
    answer: &ElicitResult,
    arguments: &mut Map<String, Value>,
) -> bool {
    if answer.action != ElicitationAction::Accept {
        return false;
    }
    let mut all = Value::Object(std::mem::take(arguments));
    let chosen = questions.iter().all(|question| {
        let content = answer.content.as_ref();
        let id = content.and_then(|content| content.get(&question.key)?.as_str());
        let offered = question.candidates.iter().map(|(id, _)| id.as_str());
        let id = id.filter(|id| offered.clone().any(|offered| offered == *id));
        let place = all.pointer_mut(&question.place);
        id.zip(place)
            .map(|(id, place)| *place = Value::from(id))
            .is_some()
    });
    if let Value::Object(all) = all {
        *arguments = all;
    }
    chosen
}
