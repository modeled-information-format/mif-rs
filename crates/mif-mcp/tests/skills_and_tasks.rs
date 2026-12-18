//! The skills, the batch tools, and tasks, over the protocol.
// Helper functions in an integration test are outside the test-only
// exemptions of clippy.toml, which cover `#[test]` functions alone.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::time::Duration;

use serde_json::{Value, json};

const TASKS: &str = "io.modelcontextprotocol/tasks";
const SKILLS: &str = "io.modelcontextprotocol/skills";

const VALID: &str = "---\nid: 4b6f1c9e-2d3a-4e5f-8a7b-9c0d1e2f3a4b\ntype: semantic\n\
     created: 2026-01-01T00:00:00Z\n---\n\n# A Title\n\nBody text.\n";

/// A running server and the session with it.
struct Session {
    server: Child,
    requests: Option<ChildStdin>,
    answers: BufReader<ChildStdout>,
    next: u64,
    /// What `initialize` answered.
    hello: Value,
}

impl Session {
    /// Starts the server in `base` with `arguments`, as a client with
    /// `capabilities`.
    fn start(base: &Path, arguments: &[&str], capabilities: &Value) -> Self {
        Self::start_with(base, arguments, capabilities, &[])
    }

    /// As [`Self::start`], with `environment` set for the server.
    fn start_with(
        base: &Path,
        arguments: &[&str],
        capabilities: &Value,
        environment: &[(&str, &str)],
    ) -> Self {
        let mut server = Command::new(env!("CARGO_BIN_EXE_mif-mcp"))
            .args(arguments)
            .current_dir(base)
            .env("XDG_DATA_HOME", base.join("data"))
            .env("XDG_CONFIG_HOME", base.join("config"))
            .envs(environment.iter().copied())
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
            hello: Value::Null,
        };
        session.hello = session.call(
            "initialize",
            &json!({"protocolVersion": "2025-11-25", "capabilities": capabilities,
                "clientInfo": {"name": "test-client", "version": "0"}}),
        );
        session.send(&json!({"jsonrpc": "2.0", "method": "notifications/initialized"}));
        session
    }

    fn send(&mut self, message: &Value) {
        writeln!(self.requests.as_mut().unwrap(), "{message}").unwrap();
    }

    /// The whole answer to one request: its `result` or its `error`.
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

    /// The JSON a tool answered with as its text.
    fn tool(&mut self, name: &str, arguments: &Value) -> Value {
        let answer = self.call("tools/call", &json!({"name": name, "arguments": arguments}));
        text_of(&answer["result"])
    }

    /// Polls a task until it is no longer working, for up to half a minute.
    fn settle(&mut self, task_id: &str) -> Value {
        for _ in 0..600 {
            let answer = self.call("tasks/get", &json!({"taskId": task_id}));
            if answer["result"]["status"] != "working" {
                return answer["result"].clone();
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        // Still working after half a minute: the caller's assertion on the
        // status says so.
        json!({"status": "working"})
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        drop(self.requests.take());
        let _ = self.server.wait();
    }
}

fn text_of(result: &Value) -> Value {
    let text = result["content"][0]["text"]
        .as_str()
        .expect("a text result");
    serde_json::from_str(text).unwrap()
}

fn corpus(base: &Path) {
    let dir = base.join("corpus");
    std::fs::create_dir(&dir).unwrap();
    std::fs::write(dir.join("good.md"), VALID).unwrap();
    std::fs::write(dir.join("bad.md"), "---\ntitle: no id\n---\n\n# Bad\n").unwrap();
}

#[test]
fn the_tools_are_listed_once_each_in_a_fixed_order() {
    let dir = tempfile::tempdir().unwrap();
    let mut session = Session::start(dir.path(), &[], &json!({}));
    let list = |session: &mut Session| -> Vec<String> {
        session.call("tools/list", &json!({}))["result"]["tools"]
            .as_array()
            .unwrap()
            .iter()
            .map(|tool| tool["name"].as_str().unwrap().to_owned())
            .collect()
    };
    let names = list(&mut session);
    assert_eq!(names.len(), 14, "{names:?}");
    let mut sorted = names.clone();
    sorted.sort();
    sorted.dedup();
    assert_eq!(names, sorted, "not sorted, or a name collides");
    assert_eq!(names, list(&mut session), "the order changed between calls");
    for name in [
        "validate_mif_corpus",
        "ingest_mif_corpus",
        "check_document_set",
    ] {
        assert!(
            names.iter().any(|have| have == name),
            "{name} is not listed"
        );
    }
}

#[test]
fn every_tool_says_when_to_use_it_and_carries_all_four_annotations() {
    let dir = tempfile::tempdir().unwrap();
    let mut session = Session::start(dir.path(), &["--no-skills"], &json!({}));
    let listed = session.call("tools/list", &json!({}));
    for tool in listed["result"]["tools"].as_array().unwrap() {
        let name = tool["name"].as_str().unwrap();
        for hint in [
            "readOnlyHint",
            "destructiveHint",
            "idempotentHint",
            "openWorldHint",
        ] {
            assert!(
                tool["annotations"][hint].is_boolean(),
                "{name} lacks {hint}"
            );
        }
        let description = tool["description"].as_str().unwrap();
        assert!(
            description.contains("Use it"),
            "{name} does not say when to use it"
        );
        assert!(
            description.chars().count() <= 800,
            "{name}: description too long"
        );
    }
    let hint = |name: &str, hint: &str| {
        listed["result"]["tools"]
            .as_array()
            .unwrap()
            .iter()
            .find(|tool| tool["name"] == name)
            .unwrap()["annotations"][hint]
            .clone()
    };
    assert_eq!(hint("search_documents", "readOnlyHint"), true);
    assert_eq!(hint("ingest_mif_document", "readOnlyHint"), false);
    assert_eq!(hint("ingest_mif_document", "destructiveHint"), false);
    assert_eq!(hint("remove_document", "destructiveHint"), true);
}

#[test]
fn the_built_in_skills_are_listed_and_their_files_are_read() {
    let dir = tempfile::tempdir().unwrap();
    let mut session = Session::start(dir.path(), &[], &json!({}));
    let capabilities = &session.hello["result"]["capabilities"];
    assert_eq!(capabilities["extensions"][SKILLS]["directoryRead"], true);
    assert!(capabilities["resources"].is_object());

    let listed = session.call("skills/list", &json!({}));
    let skills = listed["result"]["skills"].as_array().unwrap();
    assert_eq!(skills.len(), 43, "{}", listed["result"]);
    let adr = skills
        .iter()
        .find(|skill| skill["uri"] == "skill://adr/SKILL.md")
        .unwrap();
    assert_eq!(adr["frontmatter"]["name"], "adr");
    let manifest = adr["resources"].as_array().unwrap();
    assert!(
        manifest
            .iter()
            .all(|file| file["digest"].as_str().unwrap().starts_with("sha256:"))
    );
    for excluded in ["mif-to-pdf", "svg-charts", "mif-provenance", "audit-docs"] {
        let uri = format!("skill://{excluded}/SKILL.md");
        assert!(skills.iter().all(|skill| skill["uri"] != uri.as_str()));
    }

    let got = session.call("skills/get", &json!({"uri": "skill://adr/SKILL.md"}));
    assert_eq!(&got["result"]["skill"], adr);
    let unknown = session.call("skills/get", &json!({"uri": "skill://nope/SKILL.md"}));
    assert_eq!(unknown["error"]["code"], -32602, "{unknown}");

    let recipe = "skill://doc-set-planner/recipes/kiro.json";
    let read = session.call("resources/read", &json!({"uri": recipe}));
    let text = read["result"]["contents"][0]["text"].as_str().unwrap();
    assert!(text.contains("kiro-requirements"), "{read}");

    let folder = session.call(
        "resources/directory/read",
        &json!({"uri": "skill://adr/templates"}),
    );
    let children = folder["result"]["resources"].as_array().unwrap();
    assert!(children.iter().any(|child| child["name"] == "good.md"));
}

#[test]
fn no_skills_are_declared_or_served_when_they_are_turned_off() {
    let dir = tempfile::tempdir().unwrap();
    let mut session = Session::start(dir.path(), &["--no-skills"], &json!({}));
    let capabilities = &session.hello["result"]["capabilities"];
    assert!(
        capabilities["extensions"].get(SKILLS).is_none(),
        "{capabilities}"
    );
    assert!(capabilities.get("resources").is_none(), "{capabilities}");
    let listed = session.call("skills/list", &json!({}));
    assert!(listed.get("error").is_some(), "{listed}");
    // The tools are unaffected.
    let report = session.tool("check_document_set", &json!({}));
    assert_eq!(report["documents"], 0);
}

#[test]
fn a_named_skills_folder_replaces_the_built_in_skills() {
    let dir = tempfile::tempdir().unwrap();
    let skill = dir.path().join("mine").join("only");
    std::fs::create_dir_all(&skill).unwrap();
    std::fs::write(
        skill.join("SKILL.md"),
        "---\nname: only\ndescription: The one skill here.\n---\n# Only\n",
    )
    .unwrap();
    let mut session = Session::start(dir.path(), &["--skills-dir", "mine"], &json!({}));
    let listed = session.call("skills/list", &json!({}));
    let skills = listed["result"]["skills"].as_array().unwrap();
    assert_eq!(skills.len(), 1);
    assert_eq!(skills[0]["uri"], "skill://only/SKILL.md");
}

#[test]
fn a_client_without_tasks_gets_the_batch_report_from_the_call_itself() {
    let dir = tempfile::tempdir().unwrap();
    corpus(dir.path());
    let mut session = Session::start(dir.path(), &["--no-skills"], &json!({}));
    let report = session.tool("validate_mif_corpus", &json!({"dir": "corpus"}));
    assert_eq!(report["total"], 2, "{report}");
    assert_eq!(report["succeeded"], 1);
    assert_eq!(report["failed"], 1);
    assert!(
        report["failures"][0]["file"]
            .as_str()
            .unwrap()
            .ends_with("bad.md")
    );

    // Nor may it use the task methods.
    let refused = session.call("tasks/get", &json!({"taskId": "x"}));
    assert!(refused.get("error").is_some(), "{refused}");
}

#[test]
fn a_client_with_tasks_gets_a_task_that_completes_with_the_same_report() {
    let dir = tempfile::tempdir().unwrap();
    corpus(dir.path());
    let capabilities = json!({"extensions": {TASKS: {}}});
    let mut session = Session::start(dir.path(), &["--no-skills"], &capabilities);
    assert!(session.hello["result"]["capabilities"]["extensions"][TASKS].is_object());

    let created = session.call(
        "tools/call",
        &json!({"name": "validate_mif_corpus", "arguments": {"dir": "corpus"}}),
    );
    assert_eq!(created["result"]["resultType"], "task", "{created}");
    let task_id = created["result"]["taskId"].as_str().unwrap().to_owned();

    let settled = session.settle(&task_id);
    assert_eq!(settled["status"], "completed", "{settled}");
    assert_eq!(settled["statusMessage"], "2 of 2 done");
    let report = text_of(&settled["result"]);
    assert_eq!(report["succeeded"], 1);
    assert_eq!(report["failed"], 1);

    // A tool that is not a batch job still answers at once.
    let report = session.tool("check_document_set", &json!({"dir": "corpus"}));
    assert_eq!(report["documents"], 2);

    let unknown = session.call("tasks/get", &json!({"taskId": "no-such-task"}));
    assert_eq!(unknown["error"]["code"], -32602, "{unknown}");
}

#[test]
fn a_batch_tool_refuses_an_argument_it_does_not_have_and_names_it() {
    let dir = tempfile::tempdir().unwrap();
    let mut session = Session::start(dir.path(), &["--no-skills"], &json!({}));
    for (tool, arguments) in [
        (
            "validate_mif_corpus",
            json!({"dir": ".", "recursive": true}),
        ),
        ("ingest_mif_corpus", json!({"dir": ".", "recursive": true})),
        ("check_document_set", json!({"recursive": true})),
    ] {
        let answer = session.call("tools/call", &json!({"name": tool, "arguments": arguments}));
        assert_eq!(answer["result"]["isError"], true, "{tool}: {answer}");
        let message = answer["result"]["content"][0]["text"].as_str().unwrap();
        assert!(message.contains("recursive"), "{tool}: {message}");
    }
}

#[test]
fn a_directory_that_is_not_there_is_reported_as_a_problem() {
    let dir = tempfile::tempdir().unwrap();
    let mut session = Session::start(dir.path(), &["--no-skills"], &json!({}));
    let problem = session.tool("validate_mif_corpus", &json!({"dir": "missing"}));
    assert_eq!(problem["status"], 404, "{problem}");
}

#[cfg(unix)]
#[test]
fn the_tools_are_served_when_the_built_in_skills_cannot_be_unpacked() {
    let base = tempfile::tempdir().unwrap();
    let nowhere = [("TMPDIR", "/nonexistent/mif-mcp-tmp")];
    let mut session = Session::start_with(base.path(), &[], &json!({}), &nowhere);

    let capabilities = &session.hello["result"]["capabilities"];
    assert!(capabilities["tools"].is_object(), "{}", session.hello);
    assert!(capabilities["extensions"][SKILLS].is_null());
    let instructions = session.hello["result"]["instructions"].as_str().unwrap();
    assert!(instructions.contains("not being served"), "{instructions}");
    let tools = session.call("tools/list", &json!({}));
    assert_eq!(tools["result"]["tools"].as_array().unwrap().len(), 14);
}

#[test]
fn a_cancelled_task_keeps_its_counts_as_its_status_message() {
    let dir = tempfile::tempdir().unwrap();
    let corpus = dir.path().join("corpus");
    std::fs::create_dir(&corpus).unwrap();
    for n in 0..4000 {
        std::fs::write(corpus.join(format!("{n:04}.md")), VALID).unwrap();
    }
    let capabilities = json!({"extensions": {TASKS: {}}});
    let mut session = Session::start(dir.path(), &["--no-skills"], &capabilities);
    let created = session.call(
        "tools/call",
        &json!({"name": "validate_mif_corpus", "arguments": {"dir": "corpus"}}),
    );
    let task_id = created["result"]["taskId"].as_str().unwrap().to_owned();
    session.call("tasks/cancel", &json!({"taskId": task_id}));

    let settled = session.settle(&task_id);
    // Cancelling is cooperative: a job that finished first is `completed`.
    if settled["status"] == "cancelled" {
        let message = settled["statusMessage"].as_str().unwrap();
        assert!(message.starts_with("cancelled: "), "{message}");
        assert!(message.ends_with("not reached"), "{message}");
    } else {
        assert_eq!(settled["status"], "completed", "{settled}");
    }
}
