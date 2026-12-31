//! `mif_retrieval_check_claims`.

use mif_retrieval_core::{DocId, Instant, Stage};
use mif_retrieval_graph::{CheckedSentence, Evidence, check_answer};
use mif_retrieval_store::DocRows;
use schemars::JsonSchema;
use serde::Serialize;
use serde_json::{Map, Value};

use crate::answer::Answer;
use crate::engine::{Engine, Work};
use crate::{ToolError, args};

/// The longest draft answer.
const MAX_ANSWER: usize = 20_000;

/// The result. All of it is from the caller or the server's own, so nothing is
/// under `untrusted`.
#[derive(Serialize, JsonSchema)]
pub struct Checked {
    /// What is checked, which is not whether the answer is true.
    checks: &'static str,
    /// Whether the documents state the figures and dates of every sentence that
    /// has some: false when one is not stated, and null when none is known to be
    /// missing but one is `unclear`, or when no sentence has any.
    supported: Option<bool>,
    /// How many sentences got no verdict: no figure or date was found in them, or
    /// none is known to be missing but one is `unclear`.
    without_verdict: usize,
    sentences: Vec<Sentence>,
    /// The cited documents that are not there, or not for the caller.
    unresolved: Vec<String>,
}

#[derive(Serialize, JsonSchema)]
struct Sentence {
    #[serde(flatten)]
    #[schemars(with = "Verdict")]
    sentence: CheckedSentence,
    /// The cited documents that state its figures and dates.
    #[schemars(with = "Vec<String>")]
    stated_by: Vec<DocId>,
}

/// How a [`CheckedSentence`] is written.
#[derive(JsonSchema)]
#[expect(dead_code, reason = "only its schema is used")]
struct Verdict {
    /// The sentence.
    text: String,
    /// Whether it got a verdict. It gets none without a figure or a date, or when
    /// none is known to be missing but one is `unclear`.
    checked: bool,
    /// Whether the documents state all its figures and dates; null without a
    /// verdict.
    supported: Option<bool>,
    /// The figures of which it cannot be told whether a document states them,
    /// because it, or a number in the document, is in words other than those from
    /// one to ninety-nine, or because the document does not say what it is of.
    unclear: Vec<String>,
    /// The figures and dates that no document states; empty when they
    /// state all of them.
    missing: Vec<String>,
}

impl Engine {
    pub(crate) fn claims(
        &self,
        arguments: Map<String, Value>,
        work: &mut Work<'_>,
    ) -> Result<Answer, ToolError> {
        let asked: args::CheckClaims = args::read(arguments)?;
        args::within(
            "the length of answer",
            asked.answer.chars().count(),
            1,
            MAX_ANSWER,
        )?;
        args::within("the number of cited", asked.cited.len(), 0, 50)?;
        let (mut ids, mut evidence, mut unresolved) = (Vec::new(), Vec::new(), Vec::new());
        for cited in asked.cited {
            let rows = match cited.parse() {
                Ok(id) => self.rows(work, &id)?,
                Err(_) => None,
            };
            match rows {
                None => unresolved.push(cited),
                Some(rows) if !ids.contains(&rows.meta.id) => {
                    evidence.push(stated(&rows));
                    ids.push(rows.meta.id);
                },
                Some(_) => {},
            }
        }
        let checked = work
            .stages
            .time(Stage::Assemble, || check_answer(&asked.answer, &evidence));
        let sentences: Vec<Sentence> = checked
            .into_iter()
            .map(|sentence| Sentence {
                stated_by: sentence.stated_by.iter().map(|&n| ids[n].clone()).collect(),
                sentence,
            })
            .collect();
        let verdicts = sentences.iter().filter_map(|s| s.sentence.supported);
        let all = verdicts.reduce(|all, one| all && one);
        let is_unclear = sentences.iter().any(|s| !s.sentence.unclear.is_empty());
        let checked = Checked {
            checks: "figures-and-dates",
            supported: all.filter(|all| !*all || !is_unclear),
            without_verdict: sentences.iter().filter(|s| !s.sentence.checked).count(),
            sentences,
            unresolved,
        };
        Answer::of(checked.sentences.len(), &checked)
    }
}

/// What a document states: its text, and its metadata, each field by itself.
fn stated(rows: &DocRows) -> Evidence {
    let meta = &rows.meta;
    let dates = [
        ("created", meta.created),
        ("modified", meta.modified),
        ("valid from", meta.valid_from),
        ("valid until", meta.valid_until),
        ("recorded", meta.recorded_at),
    ];
    let mut fields: Vec<String> = dates
        .into_iter()
        .filter_map(|(name, date)| Some(format!("{name}: {}", date?)))
        .collect();
    fields.extend(meta.title.clone());
    fields.extend(meta.summary.clone());
    fields.extend(rows.names.citations.iter().filter_map(|c| c.title.clone()));
    let texts = rows.sections.iter().map(|section| section.text.as_str());
    let texts = texts.chain(fields.iter().map(String::as_str));
    // The date in the name of its file comes first, as in a meeting note.
    let name = meta.source.rsplit('/').next().unwrap_or_default();
    let named = name.get(..10).and_then(|date| Instant::parse(date).ok());
    Evidence::new(texts, named.or(meta.valid_from).or(meta.created))
}
