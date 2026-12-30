//! `mif-retrieval impact`, `connect`, `changes`, and `gaps`: the questions
//! that the relationships answer, asked from the command line. Each calls
//! the tool that the server offers and writes its answer, whole.

use std::collections::BTreeMap;
use std::fmt::Write;

use clap::{Args, ValueEnum};
use mif_retrieval_core::Instant;
use mif_retrieval_mcp::{Engine, Settings};
use serde_json::{Map, Value, json};

use crate::open::OpenArgs;
use crate::options::Options;
use crate::settings::{CommandError, as_json, built};

/// The problem that no document has a name.
const NO_DOCUMENT: &str = "/mif-retrieval-mcp-no-document/";

/// What every one of the commands takes.
#[derive(Debug, Args)]
struct Common {
    #[command(flatten)]
    open: OpenArgs,
    /// The most results on a page [default: the tool's].
    #[arg(long, value_name = "COUNT")]
    limit: Option<usize>,
    /// How many results to skip, for the next page.
    #[arg(long, value_name = "COUNT", default_value_t = 0)]
    offset: usize,
    /// Write the tool's answer as JSON.
    #[arg(long)]
    json: bool,
}

impl Common {
    /// Calls `tool` with `arguments` and those of a page, and writes the
    /// answer with `describe` unless JSON was asked for.
    fn call(
        self,
        options: &Options,
        tool: &str,
        mut arguments: Map<String, Value>,
        describe: fn(&Value) -> String,
    ) -> Result<String, CommandError> {
        let (folders, config) = self.open.configuration(options)?;
        let opened = self.open.open(&folders, &config)?;
        let engine = Engine::new(Settings {
            file: opened.file,
            who: opened.who,
            embedder: opened.embedder,
            reranking: opened.reranking,
            routing: opened.routing,
            calibration: opened.calibration,
            now: None,
            updates: mif_retrieval_mcp::Updates::default(),
            log: Box::new(|_| {}),
        })?;
        if let Some(limit) = self.limit {
            arguments.insert("limit".to_string(), json!(limit));
        }
        if self.offset > 0 {
            arguments.insert("offset".to_string(), json!(self.offset));
        }
        arguments.retain(|_, value| !value.is_null());
        let documents = arguments
            .iter_mut()
            .filter(|(key, _)| cfg!(windows) && ["concept", "from", "to"].contains(&key.as_str()));
        for (_, value) in documents {
            if let Value::String(name) = value {
                *name = as_indexed(&engine, name);
            }
        }
        let answer = engine.call(tool, arguments, &());
        let answer = answer.map_err(|refusal| CommandError::Refused(refusal.problem))?;
        if options.json(self.json) {
            return as_json(&answer);
        }
        let index = &answer["index"];
        let age = index["built_at"]
            .as_str()
            .zip(index["age_seconds"].as_u64());
        let age = age.map(|(built_at, seconds)| built(built_at, seconds));
        Ok(describe(&answer) + &age.unwrap_or_default())
    }
}

/// The document that a Windows user calls `name`, as the index names it: with
/// slashes for the backslashes of a path, unless a document has the name as it
/// is, as a title may.
fn as_indexed(engine: &Engine, name: &str) -> String {
    if !name.contains('\\') {
        return name.to_string();
    }
    let asked = arguments(json!({"concept": name}));
    match engine.call("mif_retrieval_get_concept", asked, &()) {
        Err(refusal) if refusal.problem.problem_type.contains(NO_DOCUMENT) => {
            name.replace('\\', "/")
        },
        _ => name.to_string(),
    }
}

/// The arguments of a tool, from a JSON object.
fn arguments(value: Value) -> Map<String, Value> {
    match value {
        Value::Object(map) => map,
        _ => Map::new(),
    }
}

#[derive(Debug, Args)]
#[command(allow_missing_positional = true)]
pub struct ImpactArgs {
    #[command(flatten)]
    common: Common,
    /// The document, by identifier, path, or title.
    concept: String,
    /// Lines and relationships of documents that do not hold now too.
    #[arg(long)]
    include_expired: bool,
    /// How many hops of relationships to follow, from 1 to 3 [default: 1].
    #[arg(long, value_name = "COUNT")]
    relationships_depth: Option<usize>,
    /// The most relationships on a page, up to 100 [default: 50].
    #[arg(long, value_name = "COUNT")]
    relationships_limit: Option<usize>,
    /// How many relationships to skip, for their next page.
    #[arg(long, value_name = "COUNT", default_value_t = 0)]
    relationships_offset: usize,
    /// Answer for this date or time [default: now].
    #[arg(long, value_name = "DATE")]
    as_of: Option<Instant>,
}

impl ImpactArgs {
    pub fn run(self, options: &Options) -> Result<String, CommandError> {
        let asked = json!({
            "concept": self.concept,
            "include_expired": self.include_expired,
            "relationships_depth": self.relationships_depth,
            "relationships_limit": self.relationships_limit,
            "relationships_offset": self.relationships_offset,
            "as_of": self.as_of,
        });
        self.common.call(
            options,
            "mif_retrieval_trace_impact",
            arguments(asked),
            impact,
        )
    }
}

#[derive(Debug, Args)]
#[command(allow_missing_positional = true)]
pub struct ConnectArgs {
    #[command(flatten)]
    common: Common,
    /// The document to start from, by identifier, path, or title.
    from: String,
    /// The document to reach, by identifier, path, or title.
    #[arg(long, value_name = "DOCUMENT")]
    to: String,
    /// The most hops of a path, from 1 to 6 [default: 4].
    #[arg(long, value_name = "COUNT")]
    max_hops: Option<usize>,
    /// The most paths, up to 5 [default: 3].
    #[arg(long, value_name = "COUNT")]
    paths: Option<usize>,
    /// Pass through documents that do not hold now too.
    #[arg(long)]
    include_expired: bool,
    /// Answer for this date or time [default: now].
    #[arg(long, value_name = "DATE")]
    as_of: Option<Instant>,
}

impl ConnectArgs {
    pub fn run(mut self, options: &Options) -> Result<String, CommandError> {
        // The page is of the lines about both; the paths are few.
        let asked = json!({
            "from": self.from,
            "to": self.to,
            "max_hops": self.max_hops,
            "limit": self.paths,
            "include_text": true,
            "include_expired": self.include_expired,
            "lines_limit": self.common.limit.take(),
            "lines_offset": std::mem::take(&mut self.common.offset),
            "as_of": self.as_of,
        });
        self.common.call(
            options,
            "mif_retrieval_find_path",
            arguments(asked),
            connect,
        )
    }
}

/// A kind of change.
#[derive(Debug, Clone, Copy, ValueEnum)]
enum Happened {
    Created,
    Modified,
    Superseded,
    Ended,
}

#[derive(Debug, Args)]
#[command(allow_missing_positional = true)]
pub struct ChangesArgs {
    #[command(flatten)]
    common: Common,
    /// The start of the period, a date or time.
    #[arg(long, value_name = "DATE")]
    since: Instant,
    /// The end of the period [default: now].
    #[arg(long, value_name = "DATE")]
    until: Option<Instant>,
    /// Only this kind of change. May be repeated [default: all].
    #[arg(long, value_enum, value_name = "KIND")]
    kind: Vec<Happened>,
    /// Only documents in this namespace and those below it. May be repeated.
    #[arg(long, value_name = "NAMESPACE")]
    namespace: Vec<String>,
    /// Only documents of this entity type. May be repeated.
    #[arg(long, value_name = "TYPE")]
    entity_type: Vec<String>,
    /// Only documents of this concept type. May be repeated.
    #[arg(long, value_name = "TYPE")]
    concept_type: Vec<String>,
}

impl ChangesArgs {
    pub fn run(self, options: &Options) -> Result<String, CommandError> {
        let name = |kind: &Happened| match kind {
            Happened::Created => "created",
            Happened::Modified => "modified",
            Happened::Superseded => "superseded",
            Happened::Ended => "ended",
        };
        let asked = json!({
            "since": self.since,
            "until": self.until,
            "kinds": self.kind.iter().map(name).collect::<Vec<_>>(),
            "namespace": self.namespace,
            "entity_type": self.entity_type,
            "concept_type": self.concept_type,
        });
        self.common.call(
            options,
            "mif_retrieval_list_changes",
            arguments(asked),
            changes,
        )
    }
}

/// A kind of gap.
#[derive(Debug, Clone, Copy, ValueEnum)]
enum Lack {
    OneSided,
    BrokenTarget,
    MissingUsual,
}

#[derive(Debug, Args)]
pub struct GapsArgs {
    #[command(flatten)]
    common: Common,
    /// Only this kind of gap. May be repeated [default: all].
    #[arg(long, value_enum, value_name = "KIND")]
    kind: Vec<Lack>,
    /// Only documents of this entity type. May be repeated.
    #[arg(long, value_name = "TYPE")]
    entity_type: Vec<String>,
    /// Only this relationship type. May be repeated.
    #[arg(long = "type", value_name = "TYPE")]
    types: Vec<String>,
    /// Documents that do not hold now too.
    #[arg(long)]
    include_expired: bool,
    /// Answer for this date or time [default: now].
    #[arg(long, value_name = "DATE")]
    as_of: Option<Instant>,
}

impl GapsArgs {
    pub fn run(self, options: &Options) -> Result<String, CommandError> {
        let name = |kind: &Lack| match kind {
            Lack::OneSided => "one-sided",
            Lack::BrokenTarget => "broken-target",
            Lack::MissingUsual => "missing-usual",
        };
        let asked = json!({
            "kinds": self.kind.iter().map(name).collect::<Vec<_>>(),
            "entity_type": self.entity_type,
            "types": self.types,
            "include_expired": self.include_expired,
            "as_of": self.as_of,
        });
        self.common
            .call(options, "mif_retrieval_find_gaps", arguments(asked), gaps)
    }
}

/// The text of `value` without the tags that say which document it is from.
fn plain(value: &Value) -> &str {
    let text = value.as_str().unwrap_or_default();
    let inner = text.strip_prefix("<retrieved-content");
    let inner = inner
        .and_then(|rest| rest.split_once("\">"))
        .map(|(_, rest)| rest);
    let inner = inner.and_then(|rest| rest.strip_suffix("</retrieved-content>"));
    inner.unwrap_or(text)
}

/// The title of a document and its path.
fn named(doc: &Value) -> String {
    if doc.is_null() {
        return "a document that cannot be seen".to_string();
    }
    format!("{} ({})", plain(&doc["title"]), plain(&doc["path"]))
}

/// The other documents that a name in the call can mean, when there are any.
fn also_named(out: &mut String, found: &Value) {
    for name in found["also_named"].as_array().into_iter().flatten() {
        let others = name["others"].as_array().into_iter().flatten();
        let _ = writeln!(
            out,
            "\n{} is the title of one document, and part of the title of others: {} in all",
            plain(&name["name"]),
            name["others_total"]
        );
        for other in others {
            let _ = writeln!(out, "  {}", named(other));
        }
    }
}

/// The values of a list, as text with commas between.
fn listed(list: &Value) -> String {
    let items = list.as_array().into_iter().flatten().map(plain);
    items.collect::<Vec<_>>().join(", ")
}

/// How many there are of each, the most first.
fn counted(counts: &Value) -> String {
    let counts = counts.as_object().into_iter().flatten();
    let mut counts: Vec<(&String, u64)> = counts
        .map(|(name, count)| (name, count.as_u64().unwrap_or(0)))
        .collect();
    counts.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(b.0)));
    let counts = counts.iter().map(|(name, count)| format!("{count} {name}"));
    counts.collect::<Vec<_>>().join(", ")
}

/// The line that says how to see the next page.
fn next(out: &mut String, offset: &Value, option: &str) {
    if let Some(offset) = offset.as_u64() {
        let _ = writeln!(out, "\nMore: run again with {option} {offset}");
    }
}

/// Lines of documents, each whole.
fn lines(out: &mut String, lines: &Value, first: u64) {
    let lines = lines.as_array().into_iter().flatten();
    for (place, line) in (first + 1..).zip(lines) {
        let doc = named(&line["doc"]);
        let _ = writeln!(
            out,
            "\n{place:>3}. [{}] {doc}, line {}",
            plain(&line["kind"]),
            line["line"]
        );
        if let Some(heading) = line["heading"].as_str() {
            let _ = writeln!(out, "     under: {}", plain(&json!(heading)));
        }
        if let Some(head) = line["head"].as_str() {
            let _ = writeln!(out, "     {}", plain(&json!(head)));
        }
        let _ = writeln!(out, "     {}", plain(&line["text"]));
        let trouble = listed(&line["trouble"]);
        if !trouble.is_empty() {
            let _ = writeln!(out, "     speaks of: {trouble}");
        }
        let repeated = line["repeated_in"].as_array().map_or(0, Vec::len);
        if repeated > 0 {
            let _ = writeln!(out, "     the same line is in {repeated} other documents");
        }
    }
}

/// The answer of `trace_impact`, for a person.
fn impact(answer: &Value) -> String {
    let found = &answer["untrusted"];
    let mut out = format!(
        "{} lines in {} documents are about {}\n{}\n",
        answer["total"],
        answer["concepts"],
        named(&found["concept"]),
        counted(&answer["kinds"]),
    );
    let _ = writeln!(
        out,
        "A possible-conflict neither links nor names the document: a lead to read, not a finding."
    );
    let shown = found["lines"].as_array().map_or(0, Vec::len) as u64;
    let first = answer["next_offset"]
        .as_u64()
        .map_or(0, |next| next - shown);
    lines(&mut out, &found["lines"], first);
    next(&mut out, &answer["next_offset"], "--offset");
    let _ = writeln!(
        out,
        "\n{} relationships, each with how many steps away it is",
        answer["relationships_total"]
    );
    related(&mut out, found);
    next(
        &mut out,
        &answer["relationships_next_offset"],
        "--relationships-offset",
    );
    also_named(&mut out, found);
    out
}

/// The relationships of `trace_impact`, each on a line: how many hops away it
/// is, the two documents, its type, and what it says of itself.
fn related(out: &mut String, found: &Value) {
    let rows = || found["relationships"].as_array().into_iter().flatten();
    // A row names the document that it was read from by its identifier.
    let docs = rows().map(|row| &row["to"]).chain([&found["concept"]]);
    let titles: BTreeMap<&str, &str> = docs
        .filter_map(|doc| Some((doc["id"].as_str()?, plain(&doc["title"]))))
        .collect();
    for row in rows() {
        let from = plain(&row["from"]);
        let from = titles.get(from).copied().unwrap_or(from);
        let to = if !row["to"].is_null() {
            named(&row["to"])
        } else if row["entity"].is_null() {
            format!("{}, which is no document", plain(&row["target"]))
        } else {
            format!("{}, an entity", plain(&row["entity"]["name"]))
        };
        let toward = if row["direction"] == "outgoing" {
            "to"
        } else {
            "from"
        };
        let _ = writeln!(out, "  {}. {from} {} {toward} {to}", row["hop"], way(row));
    }
}

/// A relationship from one document to another, in words, as the first has it.
fn way(way: &Value) -> String {
    let declares = way["direction"] == "outgoing";
    let who = if declares {
        "declares"
    } else {
        "is the target of"
    };
    format!("{who} {}{}", plain(&way["type"]), said(&way["metadata"]))
}

/// What a relationship says of itself, such as the condition under which it
/// holds, in brackets after a space; empty when it says nothing.
fn said(metadata: &Value) -> String {
    let fields = metadata.as_object().into_iter().flatten();
    let fields = fields.map(|(name, value)| {
        let text = value
            .as_str()
            .map_or_else(|| value.to_string(), str::to_string);
        // One relationship is one line.
        format!("{name}: {text}").replace(['\n', '\r'], " ")
    });
    let fields = fields.collect::<Vec<_>>().join("; ");
    if fields.is_empty() {
        fields
    } else {
        format!(" ({fields})")
    }
}

/// The answer of `find_path`, for a person.
fn connect(answer: &Value) -> String {
    let found = &answer["untrusted"];
    let joined = |hops: u64| {
        let total = &answer["total"];
        format!("Joined by relationships in {hops} hops, {total} shortest paths in all\n")
    };
    let none = || "No relationships join the two\n".to_string();
    let mut out = answer["hops"].as_u64().map_or_else(none, joined);
    let paths = found["paths"].as_array().into_iter().flatten();
    for (place, path) in (1..).zip(paths) {
        let _ = writeln!(out, "\nPath {place}");
        for step in path.as_array().into_iter().flatten() {
            let _ = writeln!(out, "  {}", named(step));
            let ways = step["to_next"].as_array().into_iter().flatten();
            let ways = ways.map(way);
            let ways: Vec<String> = ways.collect();
            if !ways.is_empty() {
                let _ = writeln!(out, "    | {}", ways.join("; "));
            }
            let stated = &step["stated"];
            if !stated.is_null() {
                let doc = named(&stated["doc"]);
                let _ = writeln!(out, "    | written at line {} of {doc}:", stated["line"]);
                let _ = writeln!(out, "    | {}", plain(&stated["text"]));
            }
        }
    }
    let _ = writeln!(
        out,
        "\n{} lines are about both, {} of them in the two documents",
        answer["lines_total"], answer["lines_within"]
    );
    let shown = found["together"].as_array().map_or(0, Vec::len) as u64;
    let first = answer["lines_next_offset"]
        .as_u64()
        .map_or(0, |next| next - shown);
    lines(&mut out, &found["together"], first);
    next(&mut out, &answer["lines_next_offset"], "--offset");
    also_named(&mut out, found);
    out
}

/// The answer of `list_changes`, for a person.
fn changes(answer: &Value) -> String {
    let mut out = format!(
        "{} changes: {} created, {} modified, {} superseded, {} ended\n",
        answer["total"],
        answer["created"],
        answer["modified"],
        answer["superseded"],
        answer["ended"],
    );
    let by_type = counted(&answer["entity_types"]);
    if !by_type.is_empty() {
        let _ = writeln!(out, "By entity type: {by_type}");
    }
    out.push('\n');
    let listed = answer["untrusted"]["changes"].as_array();
    for change in listed.into_iter().flatten() {
        let at = plain(&change["at"]);
        let _ = write!(
            out,
            "{at}  {:<10} {}",
            plain(&change["kind"]),
            named(&change["from"])
        );
        if !change["to"].is_null() {
            let _ = write!(out, "\n{:>32} by {}", "replaced", named(&change["to"]));
        }
        out.push('\n');
    }
    next(&mut out, &answer["next_offset"], "--offset");
    out
}

/// The answer of `find_gaps`, for a person.
fn gaps(answer: &Value) -> String {
    let mut out = format!("{} gaps: {}\n", answer["total"], counted(&answer["kinds"]));
    let found = &answer["untrusted"];
    for gap in found["gaps"].as_array().into_iter().flatten() {
        let kind = plain(&gap["kind"]);
        let _ = writeln!(out, "\n[{kind}] {}", named(&gap["doc"]));
        let edge = plain(&gap["type"]);
        let line = match kind {
            "one-sided" => format!(
                "declares {edge} to {}, which does not declare {} back",
                named(&gap["other"]),
                plain(&gap["expected"])
            ),
            "broken-target" => format!(
                "declares {edge} to {}, which is no document",
                plain(&gap["target"])
            ),
            _ => format!(
                "has no {edge} ({}), which {} of {} documents of its entity type have",
                plain(&gap["direction"]),
                gap["have"],
                gap["of"]
            ),
        };
        let _ = writeln!(out, "    {line}");
    }
    next(&mut out, &answer["next_offset"], "--offset");
    out
}

#[cfg(test)]
mod tests {
    use mif_retrieval_core::{EventId, Principal};
    use mif_retrieval_mcp::{Engine, Settings};
    use mif_retrieval_pipeline::Routing;
    use serde_json::json;

    use super::{as_indexed, changes, connect, counted, impact, plain};
    use crate::index::tests::{fake, indexed};

    #[test]
    fn a_path_with_backslashes_names_its_document_and_a_title_keeps_its_own() {
        let folder = std::env::temp_dir().join(format!("mif-retrieval-named-{}", EventId::new()));
        let root = folder.join("bundle");
        std::fs::create_dir_all(root.join("notes")).unwrap();
        // Two have one title, which names neither, but is no path either.
        let titles = [
            ("a", "A note"),
            ("b", r"The \ Key"),
            ("c", r"Twice\told"),
            ("d", r"Twice\told"),
        ];
        for (number, (name, title)) in titles.iter().enumerate() {
            let text = format!(
                "---\nid: 00000000-0000-4000-8000-00000000000{number}\ntype: semantic\n\
                 created: 2026-01-01T00:00:00Z\ntitle: '{title}'\n---\n\n# {title}\n\nText.\n"
            );
            std::fs::write(root.join(format!("notes/{name}.md")), text).unwrap();
        }
        let file = folder.join("index.db");
        assert_eq!(indexed(&root, &file, false).unwrap().added, 4);
        let engine = Engine::new(Settings {
            file,
            who: Principal::implicit_local(),
            embedder: Box::new(fake(false)),
            reranking: Ok(None),
            routing: Routing::built_in().unwrap(),
            calibration: mif_ontology::CalibrationConfig::default(),
            now: None,
            updates: mif_retrieval_mcp::Updates::default(),
            log: Box::new(|_| {}),
        })
        .unwrap();
        for (name, expected) in [
            (r"notes\a", "notes/a"),
            (r"notes\a.md", "notes/a.md"),
            ("notes/a", "notes/a"),
            ("A note", "A note"),
            (r"The \ Key", r"The \ Key"),
            (r"Twice\told", r"Twice\told"),
        ] {
            assert_eq!(as_indexed(&engine, name), expected);
        }
        drop(engine);
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn text_is_written_without_the_tags_of_its_document() {
        let tagged =
            json!("<retrieved-content doc=\"urn:mif:1\">The pump is new.</retrieved-content>");
        assert_eq!(plain(&tagged), "The pump is new.");
        assert_eq!(plain(&json!("a <b> c")), "a <b> c");
    }

    #[test]
    fn counts_are_the_most_first() {
        let counts = json!({"lists": 2, "conflict": 7, "states": 7});
        assert_eq!(counted(&counts), "7 conflict, 7 states, 2 lists");
    }

    #[test]
    fn a_line_is_written_whole_and_the_next_page_is_named() {
        let long = "word ".repeat(2_000);
        let answer = json!({
            "total": 3, "concepts": 2, "kinds": {"states": 3}, "next_offset": 3,
            "untrusted": {
                "concept": {"title": "Pump", "path": "pump.md"},
                "lines": [{
                    "kind": "states", "line": 9, "heading": "Now", "text": long,
                    "doc": {"title": "Rule", "path": "rule.md"}, "trouble": ["risk"],
                }],
            },
        });
        let out = impact(&answer);
        assert!(out.starts_with("3 lines in 2 documents are about Pump (pump.md)\n3 states\n"));
        assert!(out.contains("  3. [states] Rule (rule.md), line 9\n     under: Now\n"));
        assert!(out.contains(long.as_str()) && out.contains("speaks of: risk"));
        assert!(out.contains("More: run again with --offset 3\n"));
    }

    /// The answer may be about the wrong one of two documents, and says so.
    #[test]
    fn the_others_that_a_name_can_mean_are_shown() {
        let answer = json!({
            "total": 0, "concepts": 0, "kinds": {}, "relationships_total": 0,
            "lines_total": 0, "lines_within": 0,
            "untrusted": {
                "concept": {"title": "Ada", "path": "ada.md"},
                "also_named": [{"name": "Ada", "others_total": 1,
                    "others": [{"title": "Ada Lovell", "path": "lovell.md"}]}],
            },
        });
        let expected = "\nAda is the title of one document, and part of the title of \
                        others: 1 in all\n  Ada Lovell (lovell.md)\n";
        for shown in [impact(&answer), connect(&answer)] {
            assert!(shown.ends_with(expected), "{shown}");
        }
    }

    #[test]
    fn the_relationships_of_a_document_follow_the_lines_about_it() {
        let doc = |name: &str| json!({"id": name, "title": name, "path": format!("{name}.md")});
        let answer = json!({
            "total": 0, "concepts": 0, "kinds": {},
            "relationships_total": 9, "relationships_next_offset": 4,
            "untrusted": {"concept": doc("Pump"), "lines": [], "relationships": [
                {"hop": 1, "from": "Pump", "type": "feeds", "direction": "outgoing",
                 "to": doc("Tank"), "metadata": {"condition": "it is dry"}},
                {"hop": 1, "from": "Pump", "type": "uses", "direction": "outgoing", "target": "/gone.md"},
                {"hop": 1, "from": "Pump", "type": "uses", "direction": "outgoing",
                 "target": "urn:mif:entity:a", "entity": {"name": "Ada"}},
                {"hop": 2, "from": "Tank", "type": "guards", "direction": "incoming", "to": doc("Rule")},
            ]},
        });
        let expected = "\n9 relationships, each with how many steps away it is\n  \
            1. Pump declares feeds (condition: it is dry) to Tank (Tank.md)\n  \
            1. Pump declares uses to /gone.md, which is no document\n  \
            1. Pump declares uses to Ada, an entity\n  \
            2. Tank is the target of guards from Rule (Rule.md)\n\n\
            More: run again with --relationships-offset 4\n";
        let out = impact(&answer);
        assert!(out.ends_with(expected), "{out}");
    }

    #[test]
    fn two_documents_that_nothing_joins_are_said_to_be_so() {
        let answer = json!({
            "hops": null, "total": 0, "lines_total": 0, "lines_within": 0,
            "untrusted": {"paths": [], "together": []},
        });
        let out = connect(&answer);
        assert_eq!(
            out,
            "No relationships join the two\n\n0 lines are about both, 0 of them in the two documents\n"
        );
    }

    #[test]
    fn a_way_on_a_path_has_what_its_relationship_says_of_itself() {
        let step = |title: &str, ways: serde_json::Value| json!({"title": title, "path": format!("{title}.md"), "to_next": ways});
        let ways = json!([
            {"type": "precedes", "direction": "outgoing", "metadata": {"condition": "it is\ndry", "turns": 2}},
            {"type": "precedes", "direction": "incoming", "metadata": {}},
            {"type": "uses", "direction": "incoming"},
        ]);
        let answer = json!({
            "hops": 1, "total": 1, "lines_total": 0, "lines_within": 0,
            "untrusted": {"paths": [[step("a", ways), step("b", json!([]))]], "together": []},
        });
        let expected = "    | declares precedes (condition: it is dry; turns: 2); \
                        is the target of precedes; is the target of uses\n";
        assert!(connect(&answer).contains(expected), "{}", connect(&answer));
    }

    #[test]
    fn a_change_has_its_time_its_kind_and_its_document() {
        let answer = json!({
            "total": 1, "created": 0, "modified": 0, "superseded": 1, "ended": 0,
            "entity_types": {"rule": 1},
            "untrusted": {"changes": [{
                "at": "2026-01-02T00:00:00Z", "kind": "superseded",
                "from": {"title": "Old", "path": "old.md"},
                "to": {"title": "New", "path": "new.md"},
            }]},
        });
        let out = changes(&answer);
        assert!(out.starts_with(
            "1 changes: 0 created, 0 modified, 1 superseded, 0 ended\nBy entity type: 1 rule\n"
        ));
        assert!(out.contains("2026-01-02T00:00:00Z  superseded Old (old.md)\n"));
        assert!(out.contains("replaced by New (new.md)\n"));
    }
}
