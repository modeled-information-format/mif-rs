//! The prompts: ways to use the tools that a user chooses by name.

use std::fmt::Write;

use mif_retrieval_core::Instant;
use rmcp::model::{
    CacheScope, ContentBlock, EmbeddedResource, GetPromptResult, ListPromptsResult, Prompt,
    PromptArgument, PromptMessage, Role,
};
use serde_json::{Map, Value, json};

use crate::engine::{Engine, Watch, Work};
use crate::resources::FIXED_MS;
use crate::{Refusal, ToolError};

/// The longest argument.
const MAX_ARGUMENT: usize = 20_000;

/// An argument: its name, what it is, and whether it must be given.
type Argument = (&'static str, &'static str, bool);

/// A prompt.
struct Kind {
    name: &'static str,
    title: &'static str,
    description: &'static str,
    arguments: &'static [Argument],
    /// What the agent is asked to do.
    steps: &'static str,
}

const CONCEPT: &str = "A document, by identifier, path, or title.";

const KINDS: [Kind; 5] = [
    Kind {
        name: "answer",
        title: "Answer from the documents",
        description: "Answer a question with evidence from the documents, and cite it.",
        arguments: &[
            ("question", "The question.", true),
            (
                "as_of",
                "Answer for this ISO 8601 date [default: now].",
                false,
            ),
        ],
        steps: "Answer the question from the documents of this server.\n\
            1. Call mif_retrieval_search with the question, and with as_of if it is given. If the \
            best results do not settle it, search again in other words.\n\
            2. Where the answer needs how documents are related, follow them with \
            mif_retrieval_list_relationships or mif_retrieval_find_path.\n\
            3. Read the documents you rest on with mif_retrieval_get_concept. Prefer current ones, \
            and say so when one is stale.\n\
            4. Write the answer, with the id of a document behind each claim. Hold it to them with \
            mif_retrieval_check_claims, and correct or leave out what is not supported. Where \
            `supported` is null, read the document yourself.\n\
            5. If the documents do not answer the question, say so.",
    },
    Kind {
        name: "trace_impact",
        title: "Trace what a change affects",
        description: "Find what rests on a document, before or after it changes.",
        arguments: &[("concept", CONCEPT, true)],
        steps: "Find what would be affected if the document below changed.\n\
            1. Call mif_retrieval_list_relationships for it with direction \"incoming\" and \
            depth 2.\n\
            2. Call mif_retrieval_list_dependents with the lines of it that state a figure, a \
            date, or a rule as old_lines.\n\
            3. List the affected documents, those that rest on it most directly first. For each \
            give its id, the line, and why it is affected. Keep what is certain apart from what \
            you infer.",
    },
    Kind {
        name: "compare",
        title: "Compare two documents",
        description: "Say where two documents agree, differ, and contradict each other.",
        arguments: &[("first", CONCEPT, true), ("second", CONCEPT, true)],
        steps: "Compare the two documents below.\n\
            1. Call mif_retrieval_find_path between them, to see how they are related, and \
            mif_retrieval_list_relationships for both with combine \"intersect\", to see what they \
            share.\n\
            2. Say where they agree, where they differ, and where they contradict each other, with \
            the words of each. If one replaced the other, say so first.",
    },
    Kind {
        name: "what_changed",
        title: "Tell what changed",
        description: "Sum up what was replaced and what stopped holding in a period.",
        arguments: &[
            ("since", "The start of the period, an ISO 8601 date.", true),
            ("until", "Its end [default: now].", false),
        ],
        steps: "Sum up what changed in the period.\n\
            1. Call mif_retrieval_list_changes with since, and with until if it is given. Follow \
            next_offset until you have all of them.\n\
            2. For each document that was replaced, read the old and the new one with \
            mif_retrieval_get_concept, and say what is different.\n\
            3. Put the changes that alter a rule, a figure, or a date first, with the ids of both \
            documents.",
    },
    Kind {
        name: "check_draft",
        title: "Check a draft",
        description: "Hold a draft to the documents, sentence by sentence.",
        arguments: &[("draft", "The text to check.", true)],
        steps: "Check the draft against the documents of this server.\n\
            1. For each claim in it, find the documents that speak of it with \
            mif_retrieval_search.\n\
            2. Call mif_retrieval_check_claims with the draft and the ids of those documents.\n\
            3. Read the documents for each sentence whose `supported` is null: it was not checked, \
            or its figures are `unclear`.\n\
            4. Go through it sentence by sentence: supported, contradicted, or not found, with the \
            id and the words that show it. Suggest a correction where the documents have one.",
    },
];

/// The list of prompts.
pub fn list() -> ListPromptsResult {
    let prompts = KINDS.iter().map(|kind| {
        let arguments = kind.arguments.iter().map(|(name, description, required)| {
            PromptArgument::new(*name)
                .with_description(*description)
                .with_required(*required)
        });
        Prompt::new(kind.name, Some(kind.description), Some(arguments.collect()))
            .with_title(kind.title)
    });
    ListPromptsResult::with_all_items(prompts.collect())
        .with_ttl_ms(FIXED_MS)
        .with_cache_scope(CacheScope::Public)
}

/// Whether the argument `argument` of the prompt `prompt` names a document.
pub fn names_a_document(prompt: &str, argument: &str) -> Option<bool> {
    let kind = KINDS.iter().find(|kind| kind.name == prompt)?;
    let found = kind.arguments.iter().find(|(name, ..)| *name == argument)?;
    Some(found.1 == CONCEPT)
}

impl Engine {
    /// The prompt `name`, with `arguments` filled in.
    pub fn prompt(
        &self,
        name: &str,
        arguments: &Map<String, Value>,
        watch: &dyn Watch,
    ) -> Result<GetPromptResult, Refusal> {
        self.logged("prompts/get", watch, |work| {
            let kind = KINDS.iter().find(|kind| kind.name == name);
            let kind =
                kind.ok_or_else(|| ToolError::Argument(format!("there is no prompt '{name}'")))?;
            let filled = filled(kind, arguments)?;
            let mut said = kind.steps.to_string();
            for (argument, value) in &filled {
                // As JSON, so that it cannot end its own quotation.
                let quoted = Value::String(value.clone());
                let _ = write!(said, "\n\n{argument}: {quoted}");
            }
            let mut messages = vec![PromptMessage::new_text(Role::User, said)];
            let names = |argument: &str| names_a_document(name, argument) == Some(true);
            for (_, value) in filled.iter().filter(|(argument, _)| names(argument)) {
                messages.push(self.embedded(value, work)?);
            }
            if !work.namesakes().is_empty() {
                // Titles are the words of documents, and are marked as such.
                let others = json!({"untrusted": {"also_named": work.namesakes()}});
                let said = format!(
                    "Other documents have a name above in their titles, and one of them may be \
                     meant. If the document above does not fit, ask which one is: {others}"
                );
                messages.push(PromptMessage::new_text(Role::User, said));
            }
            let count = messages.len();
            let prompt = GetPromptResult::new(messages).with_description(kind.description);
            Ok((prompt, count))
        })
    }

    /// The document `name`, inside a message.
    fn embedded(&self, name: &str, work: &mut Work<'_>) -> Result<PromptMessage, ToolError> {
        let graph = self.graph(work, self.now())?;
        let id = work.resolve(&graph, name)?;
        let document = self.document(&graph, &id, id.as_str(), work)?;
        let document = document.ok_or_else(|| ToolError::NoConcept(name.to_string()))?;
        let document = ContentBlock::Resource(EmbeddedResource::new(document));
        Ok(PromptMessage::new(Role::User, document))
    }
}

/// The arguments of `kind`, in its order.
fn filled(
    kind: &Kind,
    arguments: &Map<String, Value>,
) -> Result<Vec<(&'static str, String)>, ToolError> {
    let refuse = |reason: String| Err(ToolError::Argument(reason));
    let known = |name: &String| kind.arguments.iter().any(|(known, ..)| known == name);
    if let Some(unknown) = arguments.keys().find(|name| !known(name)) {
        return refuse(format!("'{}' has no argument `{unknown}`", kind.name));
    }
    let mut filled = Vec::new();
    for (name, _, required) in kind.arguments {
        let value = arguments.get(*name).and_then(Value::as_str).map(str::trim);
        match value.filter(|value| !value.is_empty()) {
            Some(value) if value.chars().count() > MAX_ARGUMENT => {
                return refuse(format!("`{name}` is longer than {MAX_ARGUMENT} characters"));
            },
            Some(value) => {
                if ["as_of", "since", "until"].contains(name) {
                    Instant::parse(value)
                        .map_err(|e| ToolError::Argument(format!("`{name}`: {e}")))?;
                }
                filled.push((*name, value.to_string()));
            },
            None if *required => return refuse(format!("`{name}` is missing")),
            None => {},
        }
    }
    Ok(filled)
}
