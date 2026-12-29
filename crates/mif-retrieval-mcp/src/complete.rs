//! Completing an argument that names a document.

use std::collections::BTreeMap;
use std::sync::{Mutex, PoisonError};
use std::time::Instant as Clock;

use mif_retrieval_graph::Graph;
use rmcp::model::{CompleteRequestParams, CompleteResult, CompletionInfo, Reference};

use crate::engine::{Engine, Watch};
use crate::envelope::Name;
use crate::resources::{BY_ID, BY_PATH};
use crate::{Refusal, ToolError, prompts};

/// Completions that are answered in a second.
const RATE: f64 = 20.0;

/// Lets [`RATE`] requests a second through, and as many at once.
pub struct Pace(Mutex<(Clock, f64)>);

impl Pace {
    pub fn new() -> Self {
        Self(Mutex::new((Clock::now(), RATE)))
    }

    /// Whether a request may go on.
    pub fn allows(&self) -> bool {
        let mut held = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let (then, left) = *held;
        let left = then.elapsed().as_secs_f64().mul_add(RATE, left).min(RATE);
        let allowed = left >= 1.0;
        *held = (Clock::now(), if allowed { left - 1.0 } else { left });
        drop(held);
        allowed
    }
}

/// How a document is named.
#[derive(Clone, Copy)]
enum By {
    Title,
    Path,
    Uuid,
}

impl Engine {
    /// Suggestions for the argument that is being typed.
    pub fn completions(
        &self,
        request: &CompleteRequestParams,
        watch: &dyn Watch,
    ) -> Result<CompleteResult, Refusal> {
        self.logged("completion/complete", watch, |work| {
            if !self.pace.allows() {
                return Err(ToolError::TooMany);
            }
            let Some(by) = named_by(request)? else {
                return Ok((CompleteResult::default(), 0));
            };
            let graph = self.graph(work, self.now())?;
            let mut values = suggestions(&graph, by, &request.argument.value);
            let total = values.len();
            values.truncate(CompletionInfo::MAX_VALUES);
            let count = values.len();
            let total = u32::try_from(total).unwrap_or(u32::MAX);
            let info = CompletionInfo::with_pagination(values, Some(total), total as usize > count);
            let info = info.map_err(ToolError::Argument)?;
            Ok((CompleteResult::new(info), count))
        })
    }
}

/// How the argument names a document; none when it names something else.
fn named_by(request: &CompleteRequestParams) -> Result<Option<By>, ToolError> {
    let argument = request.argument.name.as_str();
    let by = match &request.r#ref {
        Reference::Prompt(prompt) => prompts::names_a_document(&prompt.name, argument)
            .map(|document| document.then_some(By::Title)),
        Reference::Resource(template) => match (template.uri.as_str(), argument) {
            (BY_ID, "uuid") => Some(Some(By::Uuid)),
            (BY_PATH, "path") => Some(Some(By::Path)),
            _ => None,
        },
        _ => None,
    };
    by.ok_or_else(|| ToolError::Argument(format!("nothing has an argument `{argument}`")))
}

/// The names of documents that go with `typed`, the likeliest first.
fn suggestions(graph: &Graph, by: By, typed: &str) -> Vec<String> {
    let typed = typed.trim().to_lowercase();
    let mut titles: BTreeMap<String, usize> = BTreeMap::new();
    for doc in graph.docs() {
        *titles.entry(doc.name().trim().to_lowercase()).or_default() += 1;
    }
    let mut found: Vec<(usize, String)> = Vec::new();
    for doc in graph.docs() {
        let uuid = doc.id.as_str().trim_start_matches("urn:mif:");
        // An identifier is found by its title too, since nobody knows it.
        let names = match by {
            By::Title | By::Path => vec![doc.name(), &doc.source],
            By::Uuid => vec![uuid, doc.name(), &doc.source],
        };
        let rank = names.iter().filter_map(|name| rank(name, &typed)).min();
        let value = match by {
            By::Title if titles.get(&doc.name().trim().to_lowercase()) == Some(&1) => doc.name(),
            By::Title | By::Path => &doc.source,
            By::Uuid => uuid,
        };
        found.extend(rank.map(|rank| (rank, Name::from(value).to_string())));
    }
    // They are by path, and this keeps the order of equals.
    found.sort_by_key(|(rank, _)| *rank);
    found.into_iter().map(|(_, name)| name).collect()
}

/// How well `name` goes with `typed`: 0 when it starts with it, 1 when a word
/// does, 2 when it contains it.
fn rank(name: &str, typed: &str) -> Option<usize> {
    let name = name.to_lowercase();
    if name.starts_with(typed) {
        return Some(0);
    }
    let mut words = name.split(|c: char| !c.is_alphanumeric());
    if words.any(|word| word.starts_with(typed)) {
        return Some(1);
    }
    name.contains(typed).then_some(2)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_that_starts_alike_is_likelier() {
        let ranks = ["Seed List", "Old Seed List", "Reseeding", "Other"];
        let ranks = ranks.map(|name| rank(name, "seed"));
        assert_eq!(ranks, [Some(0), Some(1), Some(2), None]);
    }

    #[test]
    fn a_burst_is_cut() {
        let pace = Pace::new();
        let allowed = (0..60).filter(|_| pace.allows()).count();
        assert!((20..30).contains(&allowed), "{allowed}");
    }
}
