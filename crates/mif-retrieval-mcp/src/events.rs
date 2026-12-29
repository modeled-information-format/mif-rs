//! The Events extension: telling what changed, by poll and by push.

use std::collections::VecDeque;
use std::str::FromStr;
use std::time::Duration;

use mif_retrieval_core::{Instant, Stage};
use mif_retrieval_store::{ChangeKind, ChangeLog, DocChange, is_below};
use schemars::{JsonSchema, schema_for};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::engine::{Engine, Watch, Work};
use crate::envelope::Name;
use crate::{Refusal, ToolError};

/// The extension's identifier.
pub const EXTENSION: &str = "io.modelcontextprotocol/events";
/// The one type of event.
pub const CHANGED: &str = "document.changed";
/// The streams a client may have.
pub const STREAMS: usize = 16;

/// Events in an answer, unless the client asks for fewer.
const PAGE: usize = 100;
/// How soon a client should poll again.
const NEXT_POLL_MS: u64 = 10_000;

/// Which changes a client wants to hear of.
#[derive(Debug, Clone, Default, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Wanted {
    /// Only documents in this namespace or below it.
    namespace: Option<String>,
    /// Only documents of this entity type.
    entity_type: Option<String>,
    /// Only documents of this concept type.
    concept_type: Option<String>,
    /// Only changes of this kind.
    change: Option<Kind>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
enum Kind {
    Added,
    Updated,
    Removed,
}

/// What an event says.
#[derive(Serialize, JsonSchema)]
struct Data {
    /// What happened to the document.
    change: Kind,
    /// The document's identifier, which is also the address of its text.
    id: String,
    /// What the document says of itself; absent when it is gone.
    #[serde(skip_serializing_if = "Option::is_none")]
    untrusted: Option<About>,
}

/// What a document says of itself.
#[derive(Serialize, JsonSchema)]
struct About {
    title: Option<Name>,
    path: Name,
    entity_type: Option<Name>,
}

/// The request for events, of `events/poll` and of `events/stream`.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Subscription {
    name: String,
    #[serde(default)]
    arguments: Option<Wanted>,
    /// Where to go on from; from now when there is none.
    #[serde(default)]
    pub cursor: Option<String>,
    #[serde(default)]
    max_age_ms: Option<i64>,
    #[serde(default)]
    max_events: Option<usize>,
    #[serde(default)]
    heartbeat_ms: Option<u64>,
}

/// The events after a cursor.
pub struct Batch {
    /// The events, each with the cursor after it.
    pub events: Vec<(Value, String)>,
    /// The position after all that was looked at.
    pub cursor: String,
    /// Whether events were skipped.
    pub truncated: bool,
    /// Whether there are more.
    pub more: bool,
}

/// A place in the log: after the `n`th change that the principal may see of a
/// build, or after the whole build.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Cursor {
    log: String,
    build: i64,
    n: Option<i64>,
}

impl std::fmt::Display for Cursor {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}.{}", self.log, self.build)?;
        self.n.map_or(Ok(()), |n| write!(f, ".{n}"))
    }
}

impl FromStr for Cursor {
    type Err = ToolError;

    fn from_str(cursor: &str) -> Result<Self, ToolError> {
        let wrong = || ToolError::Argument("the cursor is not one of this server".to_string());
        let mut parts = cursor.split('.');
        let log = parts.next().unwrap_or_default().to_string();
        let build = parts.next().ok_or_else(wrong)?;
        let n = parts.next().map(str::parse).transpose();
        let (Ok(build), Ok(n), None) = (build.parse(), n, parts.next()) else {
            return Err(wrong());
        };
        Ok(Self { log, build, n })
    }
}

impl Cursor {
    /// After everything in `log`.
    fn now(log: &ChangeLog) -> Self {
        Self {
            log: log.id.clone(),
            build: log.build,
            n: None,
        }
    }
}

impl Subscription {
    /// Whether it is for an event that there is.
    pub fn exists(&self) -> bool {
        self.name == CHANGED
    }

    /// How often a stream must say something: every 30 seconds, or as often as
    /// the client asks from 5 seconds to 5 minutes.
    pub fn heartbeat(&self) -> Duration {
        let asked = self.heartbeat_ms.unwrap_or(30_000);
        Duration::from_millis(asked.clamp(5_000, 300_000))
    }
}

/// The types of events.
pub fn list() -> Value {
    json!({
        "resultType": "complete",
        "events": [{
            "name": CHANGED,
            "title": "Document changed",
            "description": "A build of the index added, updated, or removed a document.",
            "delivery": ["poll", "push"],
            "inputSchema": schema_for!(Wanted),
            "payloadSchema": schema_for!(Data),
        }],
    })
}

impl Batch {
    /// The answer to a poll.
    pub fn result(self) -> Value {
        let events: Vec<Value> = self.events.into_iter().map(|(event, _)| event).collect();
        json!({
            "resultType": "complete",
            "events": events,
            "cursor": self.cursor,
            "truncated": self.truncated,
            "hasMore": self.more,
            "nextPollMs": NEXT_POLL_MS,
        })
    }
}

impl Engine {
    /// The events that `asked` is for, logged as the request `method`.
    pub fn poll(
        &self,
        method: &'static str,
        asked: &Subscription,
        watch: &dyn Watch,
    ) -> Result<Batch, Refusal> {
        self.logged(method, watch, |work| {
            let batch = self.batch(asked, work)?;
            let count = batch.events.len();
            Ok((batch, count))
        })
    }

    /// The events that `asked` is for, without a line in the log: a stream
    /// asks all the time.
    pub fn more_events(&self, asked: &Subscription) -> Result<Batch, ToolError> {
        self.unlogged(|work| self.batch(asked, work))
    }

    fn batch(&self, asked: &Subscription, work: &mut Work<'_>) -> Result<Batch, ToolError> {
        let log = work.index.change_log()?;
        let log =
            log.ok_or_else(|| ToolError::Argument("the index logs no changes".to_string()))?;
        let mut batch = Batch {
            events: Vec::new(),
            cursor: Cursor::now(&log).to_string(),
            truncated: false,
            more: false,
        };
        let Some(cursor) = &asked.cursor else {
            return Ok(batch);
        };
        let mut at: Cursor = cursor.parse()?;
        let dropped = at.build < log.dropped || (at.build == log.dropped && at.n.is_some());
        if at.log != log.id || dropped || at.build > log.build {
            batch.truncated = true;
            return Ok(batch);
        }
        let most = asked.max_events.unwrap_or(PAGE).clamp(1, PAGE);
        let wanted = asked.arguments.clone().unwrap_or_default();
        let mut changes = VecDeque::new();
        loop {
            if changes.is_empty() {
                let from = (at.build, at.n.unwrap_or(i64::MAX));
                let who = &self.settings.who;
                let next = work.step(Stage::Assemble, |i| i.changes_after(who, from, PAGE));
                changes.extend(next?);
            }
            let Some(change) = changes.pop_front() else {
                return Ok(batch);
            };
            if batch.events.len() == most {
                batch.more = true;
                batch.cursor = at.to_string();
                return Ok(batch);
            }
            (at.build, at.n) = (change.build, Some(change.n));
            let age = (Instant::now().0 - change.at.0).num_milliseconds();
            if asked.max_age_ms.is_some_and(|most| age > most) {
                batch.truncated = true;
                continue;
            }
            let data = self.data(&change, &wanted, work)?;
            let event = data.map(|data| (event(&log, &change, &data), at.to_string()));
            batch.events.extend(event);
        }
    }

    /// What to say of `change`; none when it is not `wanted`. Of a document
    /// that is gone by now only the identifier is known, and it passes every
    /// filter but the one for the kind of change.
    fn data(
        &self,
        change: &DocChange,
        wanted: &Wanted,
        work: &Work<'_>,
    ) -> Result<Option<Data>, ToolError> {
        let kind = match change.change {
            ChangeKind::Added => Kind::Added,
            ChangeKind::Updated => Kind::Updated,
            ChangeKind::Removed => Kind::Removed,
        };
        if wanted.change.is_some_and(|wanted| wanted != kind) {
            return Ok(None);
        }
        let meta = match kind {
            Kind::Removed => None,
            _ => work.index.doc(&change.id, &self.settings.who)?,
        };
        if let Some(meta) = &meta {
            let is = |wanted: &Option<String>, value: &Option<String>| {
                wanted.is_none() || wanted == value
            };
            let space = wanted.namespace.as_ref();
            let passes = space.is_none_or(|space| is_below(meta.namespace.as_deref(), space))
                && is(&wanted.entity_type, &meta.entity_type)
                && is(&wanted.concept_type, &meta.concept_type);
            if !passes {
                return Ok(None);
            }
        }
        Ok(Some(Data {
            change: kind,
            id: change.id.to_string(),
            untrusted: meta.map(|meta| About {
                title: meta.title.map(Name),
                path: Name(meta.source),
                entity_type: meta.entity_type.map(Name),
            }),
        }))
    }
}

/// The occurrence that a client gets.
fn event(log: &ChangeLog, change: &DocChange, data: &Data) -> Value {
    json!({
        "eventId": event_id(log, change),
        "name": CHANGED,
        "timestamp": change.at,
        "data": data,
    })
}

/// The identifier of an event, which is the same however it is delivered. The
/// kind is in it, since a document that moves is removed and added at once.
fn event_id(log: &ChangeLog, change: &DocChange) -> String {
    let id = change.id.as_str().trim_start_matches("urn:mif:");
    let kind = change.change.as_str();
    format!("{}.{}.{id}.{kind}", log.id, change.build)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cursor_is_read_as_it_was_written() {
        for text in ["ab.3", "ab.3.17"] {
            assert_eq!(text.parse::<Cursor>().unwrap().to_string(), text);
        }
        for text in ["", "ab", "ab.x", "ab.1.x", "ab.1.2.3"] {
            assert!(text.parse::<Cursor>().is_err(), "{text}");
        }
    }
}
