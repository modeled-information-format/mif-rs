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
            .env_remove("MIF_PROJECT_DIR")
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

/// How many skills are vendored, by the list that pins them.
fn vendored() -> usize {
    let list: Value = serde_json::from_str(include_str!("../skills/VENDOR.json")).unwrap();
    let files = list["files"].as_object().unwrap();
    files
        .keys()
        .filter(|file| file.ends_with("/SKILL.md"))
        .count()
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
    assert_eq!(names.len(), 15, "{names:?}");
    let mut sorted = names.clone();
    sorted.sort();
    sorted.dedup();
    assert_eq!(names, sorted, "not sorted, or a name collides");
    assert_eq!(names, list(&mut session), "the order changed between calls");
    for name in [
        "validate_mif_corpus",
        "ingest_mif_corpus",
        "check_document_set",
        "resolve_identifier",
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
    // It takes the place of what the store holds under the same id.
    assert_eq!(hint("ingest_mif_document", "destructiveHint"), true);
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
    assert_eq!(skills.len(), vendored(), "{}", listed["result"]);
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
    let mut session = Session::start(dir.path(), &["--no-skills", "--no-apps"], &json!({}));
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
    // A job may take long, and one that outlives its task counts as failed.
    let lifetime = created["result"]["ttlMs"].as_u64().unwrap();
    assert!(lifetime >= 24 * 60 * 60 * 1000, "{created}");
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
    assert_eq!(tools["result"]["tools"].as_array().unwrap().len(), 15);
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
        // It may be stopped before it has found every document, or after.
        let stopped = ["not reached", "none reached"];
        assert!(
            stopped.iter().any(|end| message.ends_with(end)),
            "{message}"
        );
    } else {
        assert_eq!(settled["status"], "completed", "{settled}");
    }
}

/// The request metadata of protocol revision 2026-07-28, which has no
/// `initialize` handshake: every request names the revision and the client.
fn modern_meta(capabilities: &Value) -> Value {
    json!({
        "io.modelcontextprotocol/protocolVersion": "2026-07-28",
        "io.modelcontextprotocol/clientInfo": {"name": "test-client", "version": "0"},
        "io.modelcontextprotocol/clientCapabilities": capabilities,
    })
}

/// Sends `requests` to a fresh server as a client of revision 2026-07-28,
/// with no `initialize`, and returns each answer in request order.
fn modern(base: &Path, requests: &[(&str, Value)]) -> Vec<Value> {
    let mut server = Command::new(env!("CARGO_BIN_EXE_mif-mcp"))
        .env_remove("MIF_PROJECT_DIR")
        .current_dir(base)
        .env("XDG_DATA_HOME", base.join("data"))
        .env("XDG_CONFIG_HOME", base.join("config"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut input = server.stdin.take().unwrap();
    let mut answers = BufReader::new(server.stdout.take().unwrap());
    let mut out = Vec::new();
    for (id, (method, params)) in requests.iter().enumerate() {
        let mut params = params.clone();
        params["_meta"] = modern_meta(&json!({"extensions": {SKILLS: {}}}));
        let request = json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params});
        writeln!(input, "{request}").unwrap();
        loop {
            let mut line = String::new();
            assert_ne!(answers.read_line(&mut line).unwrap(), 0, "server exited");
            let answer: Value = serde_json::from_str(&line).unwrap();
            if answer["id"] == id {
                out.push(answer);
                break;
            }
        }
    }
    drop(input);
    let _ = server.wait();
    out
}

#[test]
fn a_client_of_revision_2026_07_28_is_served_the_skills_without_a_handshake() {
    let dir = tempfile::tempdir().unwrap();
    let answers = modern(
        dir.path(),
        &[
            ("server/discover", json!({})),
            ("skills/list", json!({})),
            ("skills/get", json!({"uri": "skill://adr/SKILL.md"})),
            (
                "resources/read",
                json!({"uri": "skill://adr/templates/good.md"}),
            ),
            (
                "skills/get",
                json!({"uri": "skill://no-such-skill/SKILL.md"}),
            ),
        ],
    );

    // The revision is offered, with the extension and the resources it needs.
    let discovered = &answers[0]["result"];
    let versions = discovered["supportedVersions"].as_array().unwrap();
    assert!(versions.contains(&json!("2026-07-28")), "{discovered}");
    assert_eq!(
        discovered["capabilities"]["extensions"][SKILLS]["directoryRead"],
        true
    );
    assert!(discovered["capabilities"]["resources"].is_object());

    // A list carries the revision's caching fields, and a complete manifest
    // for each skill: every file once, with its digest and size.
    let listed = &answers[1]["result"];
    assert_eq!(listed["resultType"], "complete", "{}", answers[1]);
    assert!(listed["ttlMs"].is_number());
    assert!(listed["cacheScope"].is_string());
    let skills = listed["skills"].as_array().unwrap();
    assert_eq!(skills.len(), vendored());
    let adr = skills
        .iter()
        .find(|skill| skill["frontmatter"]["name"] == "adr")
        .unwrap();
    assert_eq!(adr["uri"], "skill://adr/SKILL.md");
    let files = adr["resources"].as_array().unwrap();
    assert!(files.iter().any(|file| file["uri"] == adr["uri"]));
    for file in files {
        let digest = file["digest"].as_str().unwrap();
        assert!(
            digest.starts_with("sha256:") && digest.len() == 71,
            "{file}"
        );
        assert!(file["size"].as_u64().unwrap() > 0, "{file}");
    }

    // A skill is fetched by the URI of its SKILL.md, as the extension says.
    let got = &answers[2]["result"];
    assert_eq!(got["resultType"], "complete");
    assert_eq!(got["skill"]["frontmatter"]["name"], "adr");
    assert_eq!(got["skill"]["resources"], adr["resources"]);

    // A supporting file is read as a resource, and is the bytes the
    // manifest counted.
    let read = &answers[3]["result"]["contents"][0];
    let good = files
        .iter()
        .find(|file| file["uri"] == "skill://adr/templates/good.md")
        .unwrap();
    assert_eq!(
        read["text"].as_str().unwrap().len() as u64,
        good["size"].as_u64().unwrap()
    );

    assert_eq!(answers[4]["error"]["code"], -32602, "{}", answers[4]);
}

#[test]
fn arguments_a_tool_does_not_have_are_a_problem_like_any_other_failure() {
    let dir = tempfile::tempdir().unwrap();
    let mut session = Session::start(dir.path(), &[], &json!({}));
    for (name, arguments) in [
        (
            "validate_mif_corpus",
            json!({"dir": ".", "recursive": true}),
        ),
        ("validate_mif_document", json!({"path": "a.md"})),
        ("get_job_progress", json!({"tool": "x"})),
    ] {
        let call = json!({"name": name, "arguments": arguments});
        let result = &session.call("tools/call", &call)["result"];
        assert_eq!(result["isError"], true, "{name}: {result}");
        let problem = text_of(result);
        let uri = problem["type"].as_str().unwrap();
        assert!(uri.ends_with("/mif-mcp-invalid-arguments/v1"), "{problem}");
    }
}

#[cfg(unix)]
#[test]
fn nothing_is_written_while_the_project_folder_is_the_root() {
    let dir = tempfile::tempdir().unwrap();
    corpus(dir.path());
    let mut session = Session::start(dir.path(), &["--project", "/"], &json!({}));
    let instructions = session.hello["result"]["instructions"].as_str().unwrap();
    assert!(instructions.contains("are refused until"), "{instructions}");
    let file = dir.path().join("corpus").join("good.md");
    let out = dir.path().join("out.json");
    let call = json!({"name": "emit_jsonld_document", "arguments": {"file": file, "out": out}});
    let answer = text_of(&session.call("tools/call", &call)["result"]);
    let uri = answer["type"].as_str().unwrap();
    assert!(uri.ends_with("/mif-mcp-no-project/v1"), "{answer}");
    assert!(!out.exists());
}

#[test]
fn the_audit_log_names_a_client_that_made_no_handshake() {
    let dir = tempfile::tempdir().unwrap();
    corpus(dir.path());
    std::fs::remove_file(dir.path().join("corpus").join("good.md")).unwrap();
    // As an earlier release left it: open to others.
    let logs = dir.path().join("data").join("mif");
    std::fs::create_dir_all(&logs).unwrap();
    std::fs::write(logs.join("audit.log"), "").unwrap();
    let call = json!({"name": "ingest_mif_corpus", "arguments": {"dir": "corpus"}});
    let answers = modern(dir.path(), &[("tools/call", call)]);
    assert_eq!(text_of(&answers[0]["result"])["failed"], 1, "{answers:?}");

    let log = dir.path().join("data").join("mif").join("audit.log");
    let line: Value = serde_json::from_str(std::fs::read_to_string(&log).unwrap().trim()).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(&log).unwrap().permissions().mode();
        assert_eq!(mode & 0o077, 0, "others may read the log");
    }
    assert_eq!(line["client"], "test-client", "{line}");
    assert_eq!(line["outcome"], "failed", "{line}");
    // The log is one for every project, so it names the file and the store.
    for (field, end) in [("target", "corpus/bad.md"), ("store", "vectors.db")] {
        let path = Path::new(line[field].as_str().unwrap());
        assert!(path.is_absolute() && path.ends_with(end), "{line}");
    }
}

#[test]
fn a_revision_the_server_does_not_know_is_refused_with_those_it_does() {
    let dir = tempfile::tempdir().unwrap();
    let mut server = Command::new(env!("CARGO_BIN_EXE_mif-mcp"))
        .env_remove("MIF_PROJECT_DIR")
        .current_dir(dir.path())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut meta = modern_meta(&json!({}));
    meta["io.modelcontextprotocol/protocolVersion"] = json!("2030-01-01");
    let request = json!({"jsonrpc": "2.0", "id": 1, "method": "skills/list",
        "params": {"_meta": meta}});
    writeln!(server.stdin.as_mut().unwrap(), "{request}").unwrap();
    let mut line = String::new();
    BufReader::new(server.stdout.take().unwrap())
        .read_line(&mut line)
        .unwrap();
    drop(server.stdin.take());
    let _ = server.wait();
    let answer: Value = serde_json::from_str(&line).unwrap();
    let supported = answer["error"]["data"]["supported"].as_array().unwrap();
    assert!(supported.contains(&json!("2026-07-28")), "{answer}");
}

#[test]
fn a_markdown_file_with_no_frontmatter_is_told_what_it_lacks() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(
        dir.path().join("plain.md"),
        "# Just a heading\n\nNo frontmatter.\n",
    )
    .unwrap();
    let mut session = Session::start(dir.path(), &["--no-skills"], &json!({}));
    let answer = session.call(
        "tools/call",
        &json!({"name": "validate_mif_document", "arguments": {"file": "plain.md"}}),
    );
    let text = answer["result"]["content"][0]["text"].as_str().unwrap();
    assert!(text.contains("frontmatter"), "{text}");
    assert!(text.contains("`id`, `type` and `created`"), "{text}");
}

/// A valid Level 1 document, for a tool that needs one to get as far as
/// writing.
const DOCUMENT: &str = "---\nid: 6f1d2c3a-4b5e-4f70-8a91-b2c3d4e5f607\ntype: semantic\n\
                        created: '2026-01-01T00:00:00Z'\n---\n\n# A title\n\nSome text.\n";

/// The text of a tool call's first content block.
fn said(answer: &Value) -> String {
    answer["result"]["content"][0]["text"]
        .as_str()
        .unwrap()
        .to_string()
}

#[test]
fn the_project_folder_is_the_one_named_and_not_where_the_server_started() {
    let started = tempfile::tempdir().unwrap();
    let project = tempfile::tempdir().unwrap();
    std::fs::write(project.path().join("doc.md"), DOCUMENT).unwrap();
    let named = project.path().to_str().unwrap();

    for environment in [true, false] {
        let arguments: Vec<&str> = if environment {
            vec!["--no-skills"]
        } else {
            vec!["--no-skills", "--project", named]
        };
        let variables: Vec<(&str, &str)> = if environment {
            vec![("MIF_PROJECT_DIR", named)]
        } else {
            vec![]
        };
        let mut session = Session::start_with(started.path(), &arguments, &json!({}), &variables);
        let real = project.path().canonicalize().unwrap();
        let instructions = session.hello["result"]["instructions"]
            .as_str()
            .unwrap()
            .to_string();
        assert!(
            instructions.contains(real.to_str().unwrap()),
            "{instructions}"
        );

        // A relative path is read from the project, not from where the
        // server was started, which holds no such file.
        let answer = session.call(
            "tools/call",
            &json!({"name": "validate_mif_document", "arguments": {"file": "doc.md"}}),
        );
        assert!(said(&answer).ends_with("valid"), "{answer}");
    }
}

#[test]
fn a_write_outside_the_project_folder_is_refused_and_a_read_is_not() {
    let project = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    std::fs::write(project.path().join("doc.md"), DOCUMENT).unwrap();
    std::fs::write(outside.path().join("doc.md"), DOCUMENT).unwrap();
    let elsewhere = outside.path().join("doc.md");
    let target = outside.path().join("out.json");
    let mut session = Session::start(project.path(), &["--no-skills"], &json!({}));

    // Reading a document that is elsewhere is allowed.
    let read = session.call(
        "tools/call",
        &json!({"name": "validate_mif_document", "arguments": {"file": elsewhere}}),
    );
    assert!(said(&read).ends_with("valid"), "{read}");

    // Writing a file elsewhere is not, and nothing is written.
    let write = session.call(
        "tools/call",
        &json!({"name": "emit_jsonld_document", "arguments": {"file": "doc.md", "out": target}}),
    );
    assert!(said(&write).contains("mif-mcp-outside-project"), "{write}");
    assert!(!target.exists());

    // A link to nothing is neither inside nor outside, and is named.
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink("absent", project.path().join("gone")).unwrap();
        let lost = session.call(
            "tools/call",
            &json!({"name": "emit_jsonld_document", "arguments": {"file": "doc.md", "out": "gone/a.json"}}),
        );
        assert!(said(&lost).contains("mif-mcp-io"), "{lost}");
    }

    // Neither is ingesting a document from elsewhere.
    let ingest = session.call(
        "tools/call",
        &json!({"name": "ingest_mif_document", "arguments": {"file": elsewhere}}),
    );
    assert!(
        said(&ingest).contains("mif-mcp-outside-project"),
        "{ingest}"
    );

    // Unless the store to put it in is named: that is the caller's say. A
    // folder with no documents keeps the embedding model out of the test.
    let corpus = tempfile::tempdir().unwrap();
    let store = corpus.path().join("named.db");
    let unnamed = session.call(
        "tools/call",
        &json!({"name": "ingest_mif_corpus", "arguments": {"dir": corpus.path()}}),
    );
    assert!(
        said(&unnamed).contains("mif-mcp-outside-project"),
        "{unnamed}"
    );
    let named = session.call(
        "tools/call",
        &json!({"name": "ingest_mif_corpus",
            "arguments": {"dir": corpus.path(), "db_path": store}}),
    );
    let report: Value = serde_json::from_str(&said(&named)).unwrap();
    assert_eq!(report["action"], "ingest", "{named}");
    assert_eq!(report["total"], 0, "{named}");

    // Inside the project the same write goes through.
    let inside = session.call(
        "tools/call",
        &json!({"name": "emit_jsonld_document", "arguments": {"file": "doc.md", "out": "out.json"}}),
    );
    assert!(!said(&inside).contains("outside-project"), "{inside}");
    assert!(project.path().join("out.json").exists());
}

#[test]
fn a_project_folder_that_does_not_exist_stops_the_server_with_the_reason() {
    let dir = tempfile::tempdir().unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_mif-mcp"))
        .env_remove("MIF_PROJECT_DIR")
        .current_dir(dir.path())
        .args(["--project", "no-such-folder"])
        .stdin(Stdio::null())
        .output()
        .unwrap();
    assert!(!output.status.success());
    let said = String::from_utf8_lossy(&output.stderr);
    assert!(
        said.contains("no-such-folder") && said.contains("--project"),
        "{said}"
    );
}

#[test]
fn a_relative_folder_argument_is_read_from_where_the_server_started() {
    let started = tempfile::tempdir().unwrap();
    let project = tempfile::tempdir().unwrap();
    let skill = started.path().join("sk").join("one");
    std::fs::create_dir_all(&skill).unwrap();
    std::fs::write(
        skill.join("SKILL.md"),
        "---\nname: one\ndescription: The one skill.\n---\n\n# One\n",
    )
    .unwrap();
    let mut session = Session::start(
        started.path(),
        &[
            "--skills-dir",
            "sk",
            "--project",
            project.path().to_str().unwrap(),
        ],
        &json!({"extensions": {SKILLS: {}}}),
    );
    let listed = session.call("skills/list", &json!({}));
    assert_eq!(
        listed["result"]["skills"][0]["frontmatter"]["name"], "one",
        "{listed}"
    );
}

const VIEW: &str = "ui://mif-mcp/app.html";

fn tool_named<'a>(tools: &'a Value, name: &str) -> &'a Value {
    tools["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .find(|tool| tool["name"] == name)
        .unwrap()
}

#[test]
fn the_view_is_served_and_the_batch_tools_point_at_it() {
    let dir = tempfile::tempdir().unwrap();
    // With the skills off, the view is still a resource.
    let mut session = Session::start(dir.path(), &["--no-skills"], &json!({}));
    assert!(session.hello["result"]["capabilities"]["resources"].is_object());

    let tools = session.call("tools/list", &json!({}));
    for name in [
        "validate_mif_corpus",
        "ingest_mif_corpus",
        "check_document_set",
        "search_documents",
        "find_similar_documents",
    ] {
        let meta = &tool_named(&tools, name)["_meta"];
        assert_eq!(meta["ui"]["resourceUri"], VIEW, "{name}");
        assert_eq!(meta["ui/resourceUri"], VIEW, "{name}");
    }
    // A view may call what reads, and nothing that writes.
    for name in [
        "ingest_mif_corpus",
        "ingest_mif_document",
        "remove_document",
    ] {
        let visibility = &tool_named(&tools, name)["_meta"]["ui"]["visibility"];
        assert_eq!(visibility, &json!(["model"]), "{name}");
    }
    assert!(tool_named(&tools, "validate_mif_document")["_meta"].is_null());

    let listed = session.call("resources/list", &json!({}));
    let resources = listed["result"]["resources"].as_array().unwrap();
    assert_eq!(resources.len(), 1, "{listed}");
    assert_eq!(resources[0]["uri"], VIEW);
    assert_eq!(resources[0]["mimeType"], "text/html;profile=mcp-app");

    let read = session.call("resources/read", &json!({"uri": VIEW}));
    let page = &read["result"]["contents"][0];
    assert_eq!(page["mimeType"], "text/html;profile=mcp-app");
    assert!(
        page["text"]
            .as_str()
            .unwrap()
            .starts_with("<!doctype html>")
    );
    assert_eq!(page["_meta"]["ui"]["prefersBorder"], true);

    // The tool answers in text as before: the view adds, and replaces nothing.
    corpus(dir.path());
    let report = session.tool("validate_mif_corpus", &json!({"dir": "corpus"}));
    assert_eq!(report["total"], 2);
}

#[test]
fn no_view_is_served_or_named_when_views_are_turned_off() {
    let dir = tempfile::tempdir().unwrap();
    let mut session = Session::start(dir.path(), &["--no-apps"], &json!({}));
    let tools = session.call("tools/list", &json!({}));
    for tool in tools["result"]["tools"].as_array().unwrap() {
        assert!(tool["_meta"].is_null(), "{tool}");
    }
    let listed = session.call("resources/list", &json!({}));
    let resources = listed["result"]["resources"].as_array().unwrap();
    assert!(resources.iter().all(|resource| resource["uri"] != VIEW));
    let read = session.call("resources/read", &json!({"uri": VIEW}));
    assert!(read.get("error").is_some(), "{read}");
}

#[test]
fn a_client_that_shows_views_can_read_a_jobs_progress_and_no_other_is_offered_it() {
    let dir = tempfile::tempdir().unwrap();
    corpus(dir.path());

    let mut plain = Session::start(dir.path(), &["--no-skills"], &json!({}));
    let tools = plain.call("tools/list", &json!({}));
    let names: Vec<&str> = tools["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|tool| tool["name"].as_str())
        .collect();
    assert!(!names.contains(&"get_job_progress"), "{names:?}");
    drop(plain);

    let shows_views = json!({"extensions": {"io.modelcontextprotocol/ui":
        {"mimeTypes": ["text/html;profile=mcp-app"]}}});
    let mut session = Session::start(dir.path(), &["--no-skills"], &shows_views);
    let tools = session.call("tools/list", &json!({}));
    assert_eq!(tools["result"]["tools"].as_array().unwrap().len(), 16);
    let progress = tool_named(&tools, "get_job_progress");
    assert_eq!(progress["_meta"]["ui"]["visibility"], json!(["app"]));
    assert_eq!(progress["annotations"]["readOnlyHint"], true);

    let asked = json!({"tool": "validate_mif_corpus", "dir": "corpus"});
    let before = session.tool("get_job_progress", &asked);
    assert_eq!(before["state"], "unknown");

    session.tool("validate_mif_corpus", &json!({"dir": "corpus"}));
    let after = session.tool("get_job_progress", &asked);
    assert_eq!(after["state"], "finished", "{after}");
    assert_eq!(after["done"], 2);
    assert_eq!(after["total"], 2);

    session.tool("validate_mif_corpus", &json!({"dir": "nowhere"}));
    let failed = session.tool(
        "get_job_progress",
        &json!({"tool": "validate_mif_corpus", "dir": "nowhere"}),
    );
    assert_eq!(failed["state"], "failed", "{failed}");

    let refused = session.call(
        "tools/call",
        &json!({"name": "get_job_progress", "arguments": {"tool": "x", "dir": "y", "extra": 1}}),
    );
    assert_eq!(refused["result"]["isError"], true, "{refused}");
}

#[test]
fn a_problem_is_an_error_and_a_verdict_is_not() {
    let project = tempfile::tempdir().unwrap();
    std::fs::write(project.path().join("doc.md"), DOCUMENT).unwrap();
    let mut session = Session::start(project.path(), &["--no-skills"], &json!({}));

    let fine = session.call(
        "tools/call",
        &json!({"name": "validate_mif_document", "arguments": {"file": "doc.md"}}),
    );
    assert_ne!(fine["result"]["isError"], true, "{fine}");

    let missing = session.call(
        "tools/call",
        &json!({"name": "validate_mif_document", "arguments": {"file": "absent.md"}}),
    );
    assert_eq!(missing["result"]["isError"], true, "{missing}");
    assert!(said(&missing).contains("mif-mcp-io"), "{missing}");

    // A batch report lists problems and is not one: the job itself ran.
    std::fs::write(
        project.path().join("bad.md"),
        "---\ntype: semantic\n---\n\n# No id\n",
    )
    .unwrap();
    let report = session.call(
        "tools/call",
        &json!({"name": "validate_mif_corpus", "arguments": {"dir": "."}}),
    );
    assert_ne!(report["result"]["isError"], true, "{report}");
    assert!(said(&report).contains("\"failed\":1"), "{report}");

    // A document's own JSON-LD is an answer, whatever its keys are called.
    let shaped = "---\n'@context': https://mif-spec.dev/schema/context.jsonld\n\
                  '@type': Concept\n'@id': urn:mif:6f1d2c3a-4b5e-4f70-8a91-b2c3d4e5f607\n\
                  conceptType: semantic\ncreated: '2026-01-01T00:00:00Z'\ntype: incident\n\
                  title: Outage\nstatus: 503\nexit_code: 1\n---\n\n# Outage\n\nText.\n";
    std::fs::write(project.path().join("shaped.md"), shaped).unwrap();
    let emitted = session.call(
        "tools/call",
        &json!({"name": "emit_jsonld_document",
                "arguments": {"file": "shaped.md", "shape": "pre-projected"}}),
    );
    assert_ne!(emitted["result"]["isError"], true, "{emitted}");
    assert!(said(&emitted).contains("\"exit_code\""), "{emitted}");
    // A job that could not run answers with a problem.
    let none = session.call(
        "tools/call",
        &json!({"name": "validate_mif_corpus", "arguments": {"dir": "no-such-dir"}}),
    );
    assert_eq!(none["result"]["isError"], true, "{none}");
}

#[test]
fn every_tool_refuses_an_argument_it_does_not_have_and_names_it() {
    let project = tempfile::tempdir().unwrap();
    let mut session = Session::start(project.path(), &["--no-skills"], &json!({}));
    let listed = session.call("tools/list", &json!({}));
    let tools = listed["result"]["tools"].as_array().unwrap();
    assert!(tools.len() >= 14, "{listed}");
    for tool in tools {
        let name = tool["name"].as_str().unwrap();
        // Each tool's schema says so, and the call is refused by name.
        assert_eq!(
            tool["inputSchema"]["additionalProperties"], false,
            "{name} accepts arguments it does not have"
        );
        let answer = session.call(
            "tools/call",
            &json!({"name": name, "arguments": {"no_such_argument": 1}}),
        );
        let refused = answer["result"]["isError"] == true || answer.get("error").is_some();
        assert!(refused, "{name}: {answer}");
        assert!(
            answer.to_string().contains("no_such_argument"),
            "{name}: {answer}"
        );
    }
}
