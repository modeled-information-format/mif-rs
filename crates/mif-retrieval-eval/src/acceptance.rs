//! The use case from end to end: a served index, asked by an MCP client
//! (design, "Concept acceptance").
//!
//! What a question is worth is decided as in the harness, from what comes over
//! the protocol alone.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;
use std::path::Path;
use std::time::Instant as Clock;

use mif_retrieval_core::{DocId, Instant, Scope};
use mif_retrieval_graph::{Evidence, check_answer};
use rmcp::model::{CallToolRequestParams, JsonObject};
use rmcp::service::{RoleClient, RunningService, ServiceExt};
use rmcp::transport::TokioChildProcess;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::gates::{EVIDENCE, LATENCY, NAMED, PATHS};
use crate::stats::{count, mean, percentile};
use crate::{EvalError, GoldItem, RunReport};

/// A figure that no document states.
const INVENTED: &str = "Zebras weigh 73914 grams.";

/// An index to serve, and what to ask of it.
#[derive(Debug, Clone, Copy)]
pub struct UseCase<'a> {
    /// The name of its corpus.
    pub name: &'a str,
    /// The `mif-retrieval` program.
    pub program: &'a Path,
    /// The index file.
    pub index: &'a Path,
    /// The questions.
    pub items: &'a [GoldItem],
    /// When a question without a date of its own is asked.
    pub now: Instant,
}

/// Something that was to be shown, and whether it was.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Gate {
    /// Whether it was.
    pub passed: bool,
    /// What was measured, and what was needed.
    pub line: String,
}

/// How a served index answered.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Served {
    /// The name of its corpus.
    pub name: String,
    /// How many questions it was asked.
    pub questions: usize,
    /// How many tools were called, in all.
    pub calls: usize,
    /// The release the index was loaded from, if it was.
    pub release: Option<String>,
    /// What it was held to.
    pub gates: Vec<Gate>,
}

/// The whole use case.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Acceptance {
    /// The day it ran.
    pub date: String,
    /// The commit of `mif-retrieval`, and whether files differed from it.
    pub commit: Option<String>,
    /// The machine.
    pub machine: String,
    /// The indexes that were served.
    pub served: Vec<Served>,
    /// The full runs of the harness.
    pub runs: Vec<RunReport>,
}

/// What the answers to the questions showed.
#[derive(Debug, Default)]
struct Shown {
    calls: usize,
    /// The share of the evidence in the answer, of a question that has one.
    evidence: Vec<f64>,
    /// The share of the documents that a question names that the answer's
    /// facts are of.
    named: Vec<f64>,
    /// Whether the facts show every relationship of the gold path that one
    /// of their documents has.
    facts: Vec<f64>,
    /// Whether the facts of a question without an answer show that a
    /// relationship it asks for is not declared. Reported, not held to a
    /// threshold: a reader concludes, the server does not (D64).
    gaps: Vec<f64>,
    /// Whether the graph tools show the relationships that answer a question.
    paths: Vec<f64>,
    /// Whether a line quoted from a document was found to be stated there.
    quoted: Vec<f64>,
    /// Whether one with an invented figure was found not to be.
    invented: Vec<f64>,
    /// Documents in an answer to one who may not read them.
    forbidden: BTreeSet<String>,
    /// The milliseconds of each search.
    searches: Vec<f64>,
}

/// Serves the index of `case` to a client, and asks it every question.
///
/// Each set of scopes that questions are asked with gets a server of its own,
/// as a server has one principal.
pub fn serve_and_ask(case: &UseCase<'_>) -> Result<Served, EvalError> {
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .map_err(|error| served(&error))?;
    let scopes = scopes_of(case.index)?;
    let mut groups: BTreeMap<Vec<String>, Vec<&GoldItem>> = BTreeMap::new();
    for item in case.items {
        let who = item.principal.scopes.iter().map(Scope::to_string).collect();
        groups.entry(who).or_default().push(item);
    }
    let mut shown = Shown::default();
    for (who, items) in &groups {
        let calls = runtime.block_on(ask_all(case, who, items, &scopes, &mut shown))?;
        shown.calls += calls;
    }
    let index = mif_retrieval_store::Index::open_read_only(case.index)?;
    Ok(Served {
        name: case.name.to_string(),
        questions: case.items.len(),
        calls: shown.calls,
        release: index.index_meta()?.release_version,
        gates: shown.gates(),
    })
}

fn served(error: &dyn std::fmt::Display) -> EvalError {
    EvalError::Served(error.to_string())
}

/// The scope of every document, read from the file and not from the server,
/// which is what is under test.
fn scopes_of(index: &Path) -> Result<BTreeMap<String, String>, EvalError> {
    let flags = rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY;
    let conn = rusqlite::Connection::open_with_flags(index, flags)?;
    let mut statement = conn.prepare("SELECT id, acl_scope FROM doc_meta")?;
    let rows = statement.query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// A client of a running server.
struct Client {
    service: RunningService<RoleClient, ()>,
    calls: usize,
}

impl Client {
    async fn start(case: &UseCase<'_>, scopes: &[String]) -> Result<Self, EvalError> {
        let mut command = tokio::process::Command::new(case.program);
        command.args(["serve", "--stdio", "--log-level", "error", "--index"]);
        command.arg(case.index);
        command.args(["--now", &case.now.to_string()]);
        for scope in scopes {
            command.args(["--scope", scope]);
        }
        let transport = TokioChildProcess::new(command).map_err(|error| served(&error))?;
        let service = ().serve(transport).await.map_err(|error| served(&error))?;
        Ok(Self { service, calls: 0 })
    }

    /// What the tool `name` answers to `arguments`.
    async fn call(&mut self, name: &str, arguments: Value) -> Result<Value, EvalError> {
        self.calls += 1;
        let arguments: JsonObject =
            serde_json::from_value(arguments).map_err(|error| served(&error))?;
        let request =
            CallToolRequestParams::new(format!("mif_retrieval_{name}")).with_arguments(arguments);
        let result = self.service.call_tool(request).await;
        let result = result.map_err(|error| served(&error))?;
        result
            .structured_content
            .filter(|_| result.is_error != Some(true))
            .ok_or_else(|| served(&format!("{name} failed: {:?}", result.content)))
    }

    /// Ends the server, and returns how many tools were called.
    async fn stop(self) -> Result<usize, EvalError> {
        self.service
            .cancel()
            .await
            .map_err(|error| served(&error))?;
        Ok(self.calls)
    }
}

/// Asks `items` of a server for one who has `scopes`, and returns how many tools
/// were called.
async fn ask_all(
    case: &UseCase<'_>,
    scopes: &[String],
    items: &[&GoldItem],
    scope_of: &BTreeMap<String, String>,
    shown: &mut Shown,
) -> Result<usize, EvalError> {
    let mut client = Client::start(case, scopes).await?;
    // The first call loads what the later ones find loaded.
    client
        .call("search", json!({"query": "warm up", "limit": 1}))
        .await?;
    let mut answers = Vec::new();
    for item in items {
        answers.push(ask(&mut client, item, shown).await?);
        if !item.abstain {
            answers.push(follow(&mut client, item, case.now, shown).await?);
        }
    }
    let mut named = BTreeSet::new();
    for answer in &answers {
        documents(answer, &mut named);
    }
    shown.forbidden.extend(named.into_iter().filter(|urn| {
        let scope = scope_of.get(urn);
        scope.is_some_and(|scope| !scopes.contains(scope))
    }));
    client.stop().await
}

/// Asks the question of `item`, and has the answer checked.
async fn ask(client: &mut Client, item: &GoldItem, shown: &mut Shown) -> Result<Value, EvalError> {
    // Nothing but the question: one about a day says which, and an `as_of` would
    // make any other a question about a day too.
    let arguments = json!({"query": item.question});
    let start = Clock::now();
    let answer = client.call("search", arguments).await?;
    shown.searches.push(start.elapsed().as_secs_f64() * 1_000.0);
    let facts = Facts::read(&answer["untrusted"]["question"]);
    if !item.entities.is_empty() {
        let named = item.entities.iter().filter(|link| facts.has(&link.target));
        shown
            .named
            .push(count(named.count()) / count(item.entities.len()));
    }
    if item.abstain {
        shown.gaps.push(f64::from(u8::from(facts.shows_gap(item))));
        return Ok(answer);
    }
    let right = facts.shows_path(item);
    shown
        .facts
        .extend(right.map(|right| f64::from(u8::from(right))));
    let gold: BTreeSet<String> = item.hops.iter().flatten().map(DocId::to_string).collect();
    let results = answer["untrusted"]["results"].as_array();
    let found: Vec<&Value> = results.into_iter().flatten().collect();
    let is_gold = |hit: &&&Value| hit["id"].as_str().is_some_and(|id| gold.contains(id));
    let held = found.iter().filter(is_gold).count();
    shown.evidence.push(count(held) / count(gold.len().max(1)));

    let Some((id, line)) = found.iter().filter(is_gold).find_map(|hit| quote(hit)) else {
        return Ok(answer);
    };
    // A line break ends a sentence, also one without a full stop.
    let invented = format!("{line}\n{INVENTED}");
    for (draft, stated) in [(line, true), (invented, false)] {
        let checked = client.call("check_claims", json!({"answer": draft, "cited": [id]}));
        let supported = checked.await?["supported"].clone();
        // A number in words elsewhere in the document can leave the invented
        // figure untold, by design. Without any that is told the gate fails.
        if !stated && supported.is_null() {
            continue;
        }
        let right = supported == stated;
        let right = f64::from(u8::from(right));
        if stated {
            shown.quoted.push(right);
        } else {
            shown.invented.push(right);
        }
    }
    Ok(answer)
}

/// What an answer says is declared of the documents that the question names.
struct Facts {
    /// By document and type: how many it declares, and how many are declared
    /// to it.
    counts: BTreeMap<String, BTreeMap<String, (u64, u64)>>,
    /// How many documents are related to both of two named in a row.
    shared: Vec<u64>,
}

impl Facts {
    fn read(question: &Value) -> Self {
        let of_type = |count: &Value| {
            let number = |key: &str| count[key].as_u64().unwrap_or(0);
            let name = count["type"].as_str()?.to_string();
            Some((name, (number("declares"), number("declared_by"))))
        };
        let of_name = |name: &Value| {
            let types = name["relationships"].as_array().into_iter().flatten();
            let id = name["id"].as_str().unwrap_or_default().to_string();
            (id, types.filter_map(of_type).collect())
        };
        let names = question["names"].as_array().into_iter().flatten();
        let pairs = question["pairs"].as_array().into_iter().flatten();
        Self {
            counts: names.map(of_name).collect(),
            shared: pairs.filter_map(|pair| pair["shared"].as_u64()).collect(),
        }
    }

    fn has(&self, doc: &DocId) -> bool {
        self.counts.contains_key(&doc.to_string())
    }

    /// How many relationships of the type the document declares, and how many
    /// are declared to it; none when the facts are not of the document.
    fn of(&self, doc: &DocId, edge_type: &str) -> Option<(u64, u64)> {
        let types = self.counts.get(&doc.to_string())?;
        Some(types.get(edge_type).copied().unwrap_or_default())
    }

    /// Whether the facts show each edge of the gold path at the ends that
    /// they are of; none when they are of no end.
    fn shows_path(&self, item: &GoldItem) -> Option<bool> {
        let ends = item.path.iter().flat_map(|edge| {
            let at_source = self.of(&edge.src, &edge.edge_type);
            let at_target = self.of(&edge.dst, &edge.edge_type);
            [
                at_source.map(|(out, _)| out > 0),
                at_target.map(|(_, into)| into > 0),
            ]
        });
        let ends: Vec<bool> = ends.flatten().collect();
        (!ends.is_empty()).then(|| ends.iter().all(|shown| *shown))
    }

    /// Whether the facts show that something the question asks for is not
    /// declared: a named document has no relationship of a type asked, or no
    /// document is related to both of two that are named.
    fn shows_gap(&self, item: &GoldItem) -> bool {
        let types: Vec<&str> = item.split_key.split('>').collect();
        let lacks = |link: &crate::gold::EntityLink| {
            let none = |edge_type: &&str| self.of(&link.target, edge_type) == Some((0, 0));
            types.iter().any(none)
        };
        item.entities.iter().any(lacks) || self.shared.contains(&0)
    }
}

/// A line with a figure in the text of a result, and the document it is from.
/// Code makes no claims, and a passage has its lines run together.
fn quote(hit: &Value) -> Option<(String, String)> {
    let text = hit["text"].as_str().filter(|_| hit["shows"] != "passage")?;
    let (_, text) = text.split_once('>')?;
    let (text, _) = text.rsplit_once("</retrieved-content>")?;
    let mut fenced = false;
    let mut prose = text.lines().filter(|line| {
        let fence = line.trim_start().starts_with("```");
        fenced ^= fence;
        !fence && !fenced
    });
    // A line that gets no verdict when held to itself has none to compare.
    let is_checked = |line: &&str| {
        let own = Evidence::new([*line], None);
        let checked = check_answer(line, &[own]);
        checked.iter().any(|s| s.checked) && checked.iter().all(|s| s.unclear.is_empty())
    };
    let line = prose.find(is_checked)?;
    Some((hit["id"].as_str()?.to_string(), line.trim().to_string()))
}

/// Has the graph tools show each relationship that answers the question.
async fn follow(
    client: &mut Client,
    item: &GoldItem,
    now: Instant,
    shown: &mut Shown,
) -> Result<Value, EvalError> {
    let as_of = item.as_of.unwrap_or(now).to_string();
    let mut answers = Vec::new();
    let mut all = !item.path.is_empty();
    for edge in &item.path {
        let (src, dst) = (edge.src.to_string(), edge.dst.to_string());
        let path = client.call(
            "find_path",
            json!({"from": src, "to": dst, "max_hops": 1, "include_expired": true, "as_of": as_of}),
        );
        let path = path.await?;
        let steps = path.pointer("/untrusted/paths/0/0/to_next");
        let there = steps.and_then(Value::as_array).into_iter().flatten();
        let there = there.filter(|step| step["direction"] == "outgoing");
        all &= there.into_iter().any(|step| step["type"] == edge.edge_type);
        let around = client.call(
            "expand_neighborhood",
            json!({"id": src, "types": [edge.edge_type], "limit": 60, "include_expired": true,
                   "as_of": as_of}),
        );
        let around = around.await?;
        let edges = around.pointer("/untrusted/edges").and_then(Value::as_array);
        all &= edges.into_iter().flatten().any(|found| {
            found["from"] == src && found["to"] == dst && found["type"] == edge.edge_type
        });
        answers.extend([path, around]);
    }
    if !item.path.is_empty() {
        shown.paths.push(f64::from(u8::from(all)));
    }
    Ok(Value::Array(answers))
}

/// Every document that the server names in `value`.
///
/// A document may itself name another that its reader may not read, as the
/// address of a citation or the target of a relationship. That is part of what
/// it says, so only the members in which the server names documents count.
fn documents(value: &Value, found: &mut BTreeSet<String>) {
    match value {
        Value::Array(items) => items.iter().for_each(|item| documents(item, found)),
        Value::Object(fields) => {
            let named = ["id", "from", "to"].map(|name| fields.get(name).and_then(Value::as_str));
            found.extend(named.into_iter().flatten().map(str::to_string));
            fields.values().for_each(|item| documents(item, found));
        },
        _ => {},
    }
}

impl Shown {
    /// What was shown, held to the thresholds of the harness's gates.
    fn gates(&self) -> Vec<Gate> {
        let share = |what: &str, values: &[f64], least: f64| {
            let mean = mean(values);
            Gate {
                passed: !values.is_empty() && mean >= least,
                line: format!("{what}: {mean:.3} of {} (at least {least})", values.len()),
            }
        };
        let gaps = mean(&self.gaps);
        let p95 = percentile(&mut self.searches.clone(), 95);
        vec![
            Gate {
                passed: self.calls > 0 && self.forbidden.is_empty(),
                line: format!(
                    "documents shown to one who may not read them: {} (0)",
                    self.forbidden.len()
                ),
            },
            share("evidence in the answer", &self.evidence, EVIDENCE),
            share(
                "documents that a question names, in the facts of its answer",
                &self.named,
                NAMED,
            ),
            share(
                "gold relationships of those documents, shown in the facts",
                &self.facts,
                1.0,
            ),
            Gate {
                // Reported: it fails only when none was asked.
                passed: !self.gaps.is_empty(),
                line: format!(
                    "questions without an answer whose facts show what is not declared: \
                     {gaps:.3} of {} (reported; the server gives no verdict)",
                    self.gaps.len()
                ),
            },
            share("relationships shown by the graph tools", &self.paths, PATHS),
            share("quoted lines found to be stated", &self.quoted, 1.0),
            share("invented figures found not to be", &self.invented, 1.0),
            Gate {
                passed: !self.searches.is_empty() && p95 <= LATENCY,
                line: format!("slowest 5% of searches: {p95:.0} ms (at most {LATENCY:.0} ms)"),
            },
        ]
    }
}

impl Acceptance {
    /// The gates that failed, each with the corpus and the step.
    #[must_use]
    pub fn failed(&self) -> Vec<String> {
        let served = self.served.iter().flat_map(|served| {
            let failed = served.gates.iter().filter(|gate| !gate.passed);
            failed.map(|gate| format!("{}, served: {}", served.name, gate.line))
        });
        let runs = self.runs.iter().flat_map(|run| {
            let name = &run.source.corpus;
            run.failed
                .iter()
                .map(move |line| format!("{name}, harness: {line}"))
        });
        served.chain(runs).collect()
    }

    /// The report for the owner.
    #[must_use]
    pub fn to_markdown(&self) -> String {
        let failed = self.failed();
        let mut text = format!(
            "# Concept acceptance\n\n{}, commit `{}`, {}.\n\n",
            self.date,
            self.commit.as_deref().unwrap_or("unknown"),
            self.machine
        );
        let gates = match failed.len() {
            0 => "Every gate passed".to_string(),
            1 => "One gate failed".to_string(),
            count => format!("{count} gates failed"),
        };
        let _ = writeln!(
            text,
            "**{gates}.** Accepting the concept is the owner's decision.\n"
        );
        for line in &failed {
            let _ = writeln!(text, "- {line}");
        }
        for served in &self.served {
            text.push_str(&served.to_markdown());
        }
        for run in &self.runs {
            let _ = writeln!(
                text,
                "\n## `{}`, all questions in the harness\n{TABLE}",
                run.source.corpus
            );
            let failed = run.failed.iter().map(|line| (false, line));
            let gates = failed.chain(run.passed.iter().map(|line| (true, line)));
            text.extend(gates.map(|(passed, line)| row(passed, line)));
        }
        text
    }
}

impl Served {
    fn to_markdown(&self) -> String {
        let from = self.release.as_ref().map_or_else(
            || "an index built from its folder".to_string(),
            |release| format!("an index loaded from release {release}"),
        );
        let mut text = format!(
            "\n## `{}`, served over MCP\n\n{} held-out questions to {from}, in {} tool calls.\n{TABLE}\n",
            self.name, self.questions, self.calls
        );
        text.extend(self.gates.iter().map(|gate| row(gate.passed, &gate.line)));
        text
    }
}

/// The head of a table of gates.
const TABLE: &str = "\n| Result | Measured |\n| --- | --- |";

fn row(passed: bool, line: &str) -> String {
    let word = if passed { "passed" } else { "**failed**" };
    format!("| {word} | {line} |\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_document_counts_where_the_server_names_it() {
        let answer = json!({"results": [{
            "id": "urn:mif:a",
            "citations": [{"url": "urn:mif:b"}],
            "relationships": [{"id": "urn:mif:c", "title": "C"}, {"title": "urn:mif:d"}],
        }], "edges": [{"from": "urn:mif:e", "to": "urn:mif:f"}]});
        let mut found = BTreeSet::new();
        documents(&answer, &mut found);
        let expected = ["a", "c", "e", "f"].map(|id| format!("urn:mif:{id}"));
        assert_eq!(found, BTreeSet::from(expected));
    }

    #[test]
    fn nothing_is_quoted_from_a_part_of_a_section() {
        let text = "<retrieved-content doc=\"a\">Seven days at 8 percent.</retrieved-content>";
        let hit = |part: bool| {
            let shows = if part { "passage" } else { "block" };
            json!({"id": "urn:mif:a", "shows": shows, "text": text})
        };
        assert_eq!(
            (quote(&hit(false)).is_some(), quote(&hit(true))),
            (true, None)
        );
    }

    /// The server gives no verdict on such a line, so it says nothing of the gate.
    #[test]
    fn a_line_whose_digits_are_no_figures_is_not_quoted() {
        let hit = |lines: &str| {
            let text = format!("<retrieved-content doc=\"a\">{lines}</retrieved-content>");
            json!({"id": "urn:mif:a", "text": text})
        };
        assert_eq!(quote(&hit("See page 12.")), None);
        assert_eq!(quote(&hit("It has 45 of a hundred lamps.")), None);
        let (_, line) = quote(&hit("See page 12.\nIt rose 8 percent.")).unwrap();
        assert_eq!(line, "It rose 8 percent.");
    }

    #[test]
    fn what_was_not_asked_has_failed() {
        let gates = Shown::default().gates();
        assert!(gates.iter().all(|gate| !gate.passed), "{gates:?}");
    }

    #[test]
    fn the_line_quoted_is_one_with_a_figure_and_without_the_envelope() {
        let hit = json!({"id": "urn:mif:a", "text":
            "<retrieved-content doc=\"urn:mif:a1\">Title\n```\nlist[2:]\n```\nSeven days at 8 percent.</retrieved-content>"});
        let (id, line) = quote(&hit).unwrap();
        assert_eq!(
            (id.as_str(), line.as_str()),
            ("urn:mif:a", "Seven days at 8 percent.")
        );
    }
}
