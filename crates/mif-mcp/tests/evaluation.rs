//! The evaluation in `evals/evaluation.xml`: the file is well formed, and
//! every answer in it is still what the tools say about `evals/corpus`.
//!
//! Each answer is worked out here from tool calls alone, as a model would
//! have to, so a change to a tool or to the corpus that moves an answer
//! fails this test instead of leaving a stale answer in the file.
// Helper functions in an integration test are outside the test-only
// exemptions of clippy.toml, which cover `#[test]` functions alone.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

use serde_json::{Value, json};

/// How many question and answer pairs the evaluation guide asks for.
const PAIRS: usize = 10;

fn evals() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("evals")
}

/// A server whose project folder is the evaluation corpus.
struct Session {
    server: Child,
    requests: Option<ChildStdin>,
    answers: BufReader<ChildStdout>,
    next: u64,
    /// Holds the data folder, so no call touches the user's own.
    _base: tempfile::TempDir,
}

impl Session {
    fn start() -> Self {
        let base = tempfile::tempdir().unwrap();
        let mut server = Command::new(env!("CARGO_BIN_EXE_mif-mcp"))
            .args(["--no-skills", "--no-apps"])
            .current_dir(evals().join("corpus"))
            .env_remove("MIF_PROJECT_DIR")
            .env("XDG_DATA_HOME", base.path().join("data"))
            .env("XDG_CONFIG_HOME", base.path().join("config"))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let requests = server.stdin.take();
        let answers = BufReader::new(server.stdout.take().unwrap());
        let mut session = Self {
            server,
            requests,
            answers,
            next: 0,
            _base: base,
        };
        session.call(
            "initialize",
            &json!({"protocolVersion": "2025-11-25", "capabilities": {},
                "clientInfo": {"name": "test-client", "version": "0"}}),
        );
        session.send(&json!({"jsonrpc": "2.0", "method": "notifications/initialized"}));
        session
    }

    fn send(&mut self, message: &Value) {
        writeln!(self.requests.as_mut().unwrap(), "{message}").unwrap();
    }

    fn call(&mut self, method: &str, params: &Value) -> Value {
        self.next += 1;
        let id = self.next;
        self.send(&json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}));
        loop {
            let mut line = String::new();
            assert_ne!(
                self.answers.read_line(&mut line).unwrap(),
                0,
                "server exited"
            );
            let answer: Value = serde_json::from_str(&line).unwrap();
            if answer["id"] == id {
                return answer;
            }
        }
    }

    /// The text a tool answered with.
    fn text(&mut self, name: &str, arguments: &Value) -> String {
        let answer = self.call("tools/call", &json!({"name": name, "arguments": arguments}));
        let text = answer["result"]["content"][0]["text"].as_str();
        assert!(text.is_some(), "{name} gave no text: {answer}");
        text.unwrap().to_owned()
    }

    /// The JSON a tool answered with as its text.
    fn json(&mut self, name: &str, arguments: &Value) -> Value {
        let text = self.text(name, arguments);
        let json = serde_json::from_str(&text);
        assert!(json.is_ok(), "{name} gave no JSON: {text}");
        json.unwrap()
    }

    /// The JSON-LD of the document at `file`.
    fn jsonld(&mut self, file: &str) -> Value {
        self.json("emit_jsonld_document", &json!({"file": file}))
    }

    /// The highest level floor the document at `file` satisfies.
    fn highest_level(&mut self, file: &str) -> u8 {
        (1..=3)
            .rev()
            .find(|level| {
                self.text(
                    "validate_mif_document",
                    &json!({"file": file, "level": level}),
                )
                .ends_with(": valid")
            })
            .unwrap_or(0)
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        drop(self.requests.take());
        let _ = self.server.wait();
    }
}

/// The text between `<name>` and `</name>`, which must each occur once in
/// `within`, and must hold no markup of its own.
fn element<'a>(within: &'a str, name: &str) -> &'a str {
    let (open, close) = (format!("<{name}>"), format!("</{name}>"));
    assert_eq!(within.matches(&open).count(), 1, "{open} in {within}");
    assert_eq!(within.matches(&close).count(), 1, "{close} in {within}");
    let start = within.find(&open).unwrap() + open.len();
    let end = within.find(&close).unwrap();
    assert!(start <= end, "{close} before {open} in {within}");
    let text = within[start..end].trim();
    assert!(!text.is_empty(), "{open} is empty");
    assert!(
        !text.contains(['<', '>', '&']),
        "{open} holds markup or an entity: {text}"
    );
    text
}

/// The question and answer pairs of the evaluation file, in order.
fn pairs() -> Vec<(String, String)> {
    let xml = std::fs::read_to_string(evals().join("evaluation.xml")).unwrap();
    let body = xml
        .trim()
        .strip_prefix("<evaluation>")
        .and_then(|rest| rest.strip_suffix("</evaluation>"))
        .expect("the root element is <evaluation>");
    let mut found = Vec::new();
    let mut rest = body.trim();
    while !rest.is_empty() {
        assert!(
            rest.starts_with("<qa_pair>"),
            "expected <qa_pair> at: {rest}"
        );
        let inner = rest.strip_prefix("<qa_pair>").unwrap();
        let (pair, after) = inner
            .split_once("</qa_pair>")
            .expect("an unclosed <qa_pair>");
        let question = element(pair, "question");
        let answer = element(pair, "answer");
        let trimmed = pair.trim();
        assert!(
            trimmed.starts_with("<question>"),
            "text before <question>: {pair}"
        );
        assert!(
            trimmed.ends_with("</answer>"),
            "text after </answer>: {pair}"
        );
        let (_, middle) = pair.split_once("</question>").unwrap();
        let (middle, _) = middle.split_once("<answer>").unwrap();
        assert!(middle.trim().is_empty(), "text between the two: {pair}");
        found.push((question.to_owned(), answer.to_owned()));
        rest = after.trim();
    }
    found
}

/// The files of the failures a whole-directory validation lists.
fn failed(report: &Value) -> Vec<(String, String)> {
    report["failures"]
        .as_array()
        .unwrap()
        .iter()
        .map(|failure| {
            (
                failure["file"].as_str().unwrap().to_owned(),
                failure["detail"].as_str().unwrap().to_owned(),
            )
        })
        .collect()
}

/// The answers, worked out from the tools, in the order of the file.
#[allow(clippy::too_many_lines)]
fn derived(session: &mut Session) -> Vec<String> {
    let mut answers = Vec::new();

    // 1. The logbook entry that passes level 2 and lacks one nested
    //    temporal field at level 3.
    let at = |session: &mut Session, level: u8| {
        failed(&session.json(
            "validate_mif_corpus",
            &json!({"dir": "logbook", "level": level}),
        ))
    };
    let below_two: Vec<String> = at(session, 2).into_iter().map(|(file, _)| file).collect();
    let only_three: Vec<String> = at(session, 3)
        .into_iter()
        .filter(|(file, detail)| {
            !below_two.contains(file) && detail.ends_with("missing temporal.validFrom")
        })
        .map(|(file, _)| file)
        .collect();
    assert_eq!(only_three.len(), 1, "{only_three:?}");
    answers.push(
        session.jsonld(&only_three[0])["title"]
            .as_str()
            .unwrap()
            .to_owned(),
    );

    // 2. The highest level of each of two JSON-LD documents.
    answers.push(format!(
        "{}{}",
        session.highest_level("jsonld/night-watch.json"),
        session.highest_level("jsonld/tide-gauge.json")
    ));

    // 3. The archived document a station document points at by id.
    let stations = session.json(
        "check_document_set",
        &json!({"dir": "stations", "links": true}),
    );
    let by_id: Vec<&str> = stations["unresolved"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|unresolved| unresolved["target"].as_str())
        .filter(|target| target.starts_with("urn:mif:"))
        .collect();
    assert_eq!(by_id.len(), 1, "{stations}");
    let archive = session.json(
        "check_document_set",
        &json!({"dir": "archive", "links": true}),
    );
    let archived = archive["members"]
        .as_array()
        .unwrap()
        .iter()
        .find(|member| member["id"] == by_id[0])
        .expect("the target is in the archive");
    answers.push(archived["title"].as_str().unwrap().to_owned());

    // 4. The station document most other members point at.
    let members = stations["members"].as_array().unwrap();
    let links = stations["links"].as_array().unwrap();
    let pointed_at = |member: &Value| {
        let mut from: Vec<&Value> = links
            .iter()
            .filter(|link| link["to"] == member["file"] && link["from"] != member["file"])
            .map(|link| &link["from"])
            .collect();
        from.sort_by_key(ToString::to_string);
        from.dedup();
        from.len()
    };
    let most = members.iter().map(pointed_at).max().unwrap();
    let top: Vec<&Value> = members
        .iter()
        .filter(|member| pointed_at(member) == most)
        .collect();
    assert_eq!(top.len(), 1, "a tie for the most pointed at");
    answers.push(top[0]["title"].as_str().unwrap().to_owned());

    // 5. The archive file that shares an id with a station document.
    let both = session.json(
        "check_document_set",
        &json!({"dir": "stations", "files": [
            "archive/overview-draft.md", "archive/relief-rota-2018.md"]}),
    );
    assert!(
        both["unresolved"].as_array().unwrap().len()
            < stations["unresolved"].as_array().unwrap().len(),
        "{both}"
    );
    let shared = both["duplicate_ids"].as_object().unwrap();
    assert_eq!(shared.len(), 1, "{both}");
    let from_archive: Vec<&str> = shared
        .values()
        .flat_map(|files| files.as_array().unwrap())
        .filter_map(Value::as_str)
        .filter_map(|file| file.strip_prefix("archive/"))
        .collect();
    assert_eq!(from_archive.len(), 1, "{both}");
    answers.push(from_archive[0].to_owned());

    // 6. How long the storm entry is valid for, in hours.
    let storm = members
        .iter()
        .find(|member| member["title"].as_str().unwrap().contains("Gale"))
        .unwrap();
    let temporal = session.jsonld(storm["file"].as_str().unwrap())["temporal"].clone();
    let time =
        |key: &str| chrono::DateTime::parse_from_rfc3339(temporal[key].as_str().unwrap()).unwrap();
    answers.push(
        (time("validUntil") - time("validFrom"))
            .num_hours()
            .to_string(),
    );

    // 7. How many more frontmatter keys the pre-projected shape has.
    let keys = |session: &mut Session, shape: &str| {
        let markdown = session.text(
            "emit_markdown_document",
            &json!({"file": "jsonld/tide-gauge.json", "shape": shape}),
        );
        let frontmatter = markdown.split("---\n").nth(1).unwrap().to_owned();
        frontmatter
            .lines()
            .filter(|line| !line.starts_with([' ', '-']) && line.contains(':'))
            .count()
    };
    answers.push((keys(session, "pre-projected") - keys(session, "v1-canonical")).to_string());

    // 8. The field that drifts in the one JSON-LD document that does.
    let drifted: Vec<String> = ["christmas-watch", "night-watch", "tide-gauge"]
        .iter()
        .map(|name| {
            session.text(
                "roundtrip_mif_document",
                &json!({"file": format!("jsonld/{name}.json")}),
            )
        })
        .filter(|verdict| !verdict.ends_with("roundtrip lossless"))
        .collect();
    assert_eq!(drifted.len(), 1, "{drifted:?}");
    let field = drifted[0]
        .split("missing or changed: ")
        .nth(1)
        .and_then(|rest| rest.split(')').next())
        .expect("the drift names a field");
    answers.push(field.to_owned());

    // 9. The version of the base of the lamp room's ontology chain.
    let ontology = session.jsonld("stations/lamp-room.md")["ontology"]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let chain = session.text(
        "resolve_ontology_reference",
        &json!({"id": ontology, "ontologies_dir": "ontologies"}),
    );
    let base = chain.split(" -> ").next().unwrap();
    let version = base
        .split_once('(')
        .and_then(|(_, rest)| rest.strip_suffix(')'))
        .expect("the chain gives a version");
    answers.push(version.to_owned());

    // 10. The ontology the server cannot find for a station document.
    let mut missing = Vec::new();
    for member in members {
        let declared = session.jsonld(member["file"].as_str().unwrap())["ontology"]["id"]
            .as_str()
            .expect("every station document declares an ontology")
            .to_owned();
        let answer = session.text(
            "resolve_ontology_reference",
            &json!({"id": declared, "ontologies_dir": "ontologies"}),
        );
        if let Ok(problem) = serde_json::from_str::<Value>(&answer) {
            let detail = problem["detail"].as_str().unwrap();
            missing.push(detail.split('\'').nth(1).unwrap().to_owned());
        }
    }
    assert_eq!(missing.len(), 1, "{missing:?}");
    answers.push(missing.remove(0));

    answers
}

#[test]
fn the_evaluation_file_is_well_formed_and_has_ten_distinct_questions() {
    let pairs = pairs();
    assert_eq!(pairs.len(), PAIRS);
    let mut questions: Vec<&str> = pairs
        .iter()
        .map(|(question, _)| question.as_str())
        .collect();
    questions.sort_unstable();
    questions.dedup();
    assert_eq!(questions.len(), PAIRS, "a question is repeated");
}

#[test]
fn every_answer_in_the_evaluation_file_is_what_the_tools_say() {
    let expected: Vec<String> = pairs().into_iter().map(|(_, answer)| answer).collect();
    let mut session = Session::start();
    assert_eq!(derived(&mut session), expected);
}

#[test]
fn the_evaluation_corpus_is_as_the_readme_describes_it() {
    let mut session = Session::start();
    let report = session.json("validate_mif_corpus", &json!({"dir": "."}));
    assert_eq!(report["total"], 16, "{report}");
    assert_eq!(report["failed"], 3, "{report}");
}
