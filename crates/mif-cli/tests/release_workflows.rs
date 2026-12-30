//! Only the push of a version tag publishes. A run that somebody starts by hand is a
//! rehearsal, on a branch and on a tag: it pushes no image, signs nothing, and
//! publishes no crate, release, or formula.
//!
//! No workflow is started. The test reads the conditions of the workflows that a tag
//! starts, and evaluates them as GitHub does for each event.

// Helpers outside a `#[test]` function are not covered by this workspace's
// allow-unwrap-in-tests setting.
#![allow(clippy::unwrap_used, clippy::panic)]

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde_norway::Value;

/// What an expression gives: GitHub tells `false` from `'false'`.
#[derive(Clone, Debug, PartialEq)]
enum Term {
    Flag(bool),
    Text(String),
}

impl Term {
    const fn holds(&self) -> bool {
        match self {
            Self::Flag(flag) => *flag,
            Self::Text(text) => !text.is_empty(),
        }
    }

    fn text(&self) -> String {
        match self {
            Self::Flag(flag) => flag.to_string(),
            Self::Text(text) => text.clone(),
        }
    }
}

type Context = BTreeMap<&'static str, Term>;

/// Splits an expression into quoted texts, operators, and names.
fn tokens(expression: &str) -> Vec<String> {
    let mut rest = expression.trim();
    let mut found = Vec::new();
    while !rest.is_empty() {
        let length = if rest.starts_with('\'') {
            rest.match_indices('\'').nth(1).unwrap().0 + 1
        } else if ["&&", "||", "==", "!="].iter().any(|o| rest.starts_with(o)) {
            2
        } else if rest.starts_with(['!', '(', ')', ',']) {
            1
        } else {
            let end = |c: char| !(c.is_alphanumeric() || "._-".contains(c));
            rest.find(end).unwrap_or(rest.len())
        };
        assert!(length > 0, "cannot read {rest:?}");
        let (token, after) = rest.split_at(length);
        found.push(token.to_owned());
        rest = after.trim_start();
    }
    found.reverse();
    found
}

/// Reads an expression, whose tokens are in reverse order, from its start.
struct Reader<'a> {
    left: Vec<String>,
    context: &'a Context,
}

impl Reader<'_> {
    fn next_is(&mut self, token: &str) -> bool {
        let is = self.left.last().is_some_and(|next| next == token);
        if is {
            self.left.pop();
        }
        is
    }

    fn either(&mut self) -> Term {
        let mut value = self.both();
        while self.next_is("||") {
            let other = self.both();
            value = if value.holds() { value } else { other };
        }
        value
    }

    fn both(&mut self) -> Term {
        let mut value = self.compared();
        while self.next_is("&&") {
            let other = self.compared();
            value = if value.holds() { other } else { value };
        }
        value
    }

    fn compared(&mut self) -> Term {
        let value = self.single();
        if self.next_is("==") {
            Term::Flag(value == self.single())
        } else if self.next_is("!=") {
            Term::Flag(value != self.single())
        } else {
            value
        }
    }

    fn single(&mut self) -> Term {
        let token = self.left.pop().unwrap();
        if token == "!" {
            return Term::Flag(!self.single().holds());
        }
        if token == "(" {
            let value = self.either();
            assert!(self.next_is(")"));
            return value;
        }
        if let Some(text) = token.strip_prefix('\'') {
            return Term::Text(text.trim_end_matches('\'').to_owned());
        }
        if self.next_is("(") {
            assert_eq!(token, "startsWith", "a function this test does not know");
            let text = self.either().text();
            assert!(self.next_is(","));
            let start = self.either().text();
            assert!(self.next_is(")"));
            return Term::Flag(text.starts_with(&start));
        }
        match token.as_str() {
            "true" | "false" => Term::Flag(token == "true"),
            // What earlier jobs and steps found out does not stop a run here.
            name if name.starts_with("needs.") || name.starts_with("steps.") => {
                Term::Text("true".to_owned())
            },
            name => {
                let known = self.context.get(name).cloned();
                known.unwrap_or_else(|| Term::Text(String::new()))
            },
        }
    }
}

/// The value of an expression, written with or without `${{ }}`.
fn evaluate(expression: &str, context: &Context) -> Term {
    let inner = expression
        .trim()
        .strip_prefix("${{")
        .map_or(expression, |e| e.strip_suffix("}}").unwrap());
    let left = tokens(inner);
    let mut reader = Reader { left, context };
    let value = reader.either();
    assert!(
        reader.left.is_empty(),
        "cannot read the end of {expression:?}"
    );
    value
}

/// Whether the `if` of a job or step, when it has one, holds.
fn passes(item: &Value, context: &Context) -> bool {
    match item.get("if") {
        None => true,
        Some(Value::Bool(flag)) => *flag,
        Some(condition) => evaluate(condition.as_str().unwrap(), context).holds(),
    }
}

fn workflow(name: &str) -> Value {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.github/workflows");
    let text = std::fs::read_to_string(root.join(name)).unwrap();
    serde_norway::from_str(&text).unwrap()
}

/// Whether a job runs: its own condition holds and every job that it needs runs.
fn job_runs(jobs: &Value, name: &str, context: &Context) -> bool {
    let job = jobs.get(name).unwrap();
    let needs = match job.get("needs") {
        None => Vec::new(),
        Some(Value::String(one)) => vec![one.as_str()],
        Some(several) => several
            .as_sequence()
            .unwrap()
            .iter()
            .filter_map(Value::as_str)
            .collect(),
    };
    passes(job, context) && needs.iter().all(|need| job_runs(jobs, need, context))
}

fn text<'a>(item: &'a Value, key: &str) -> &'a str {
    item.get(key).and_then(Value::as_str).unwrap_or("")
}

/// Whether a step signs, gets the right to publish, or publishes.
fn step_publishes(step: &Value, context: &Context) -> Option<bool> {
    const ACTIONS: [&str; 4] = [
        "actions/attest",
        "crates-io-auth-action",
        "action-gh-release",
        "login-action",
    ];
    // The checkout of the tap has the token that may push to it.
    if step
        .get("with")
        .is_some_and(|with| text(with, "token").contains("HOMEBREW_TAP_TOKEN"))
    {
        return Some(true);
    }
    let (uses, run) = (text(step, "uses"), text(step, "run"));
    let publishes_crates = run.contains("cargo publish") && !run.contains("--dry-run");
    let commands = [
        "gh release create",
        "gh release edit",
        "gh release upload",
        "gh workflow run",
        "docker push",
        "cosign sign",
        "git push",
    ];
    if publishes_crates
        || ACTIONS.iter().any(|action| uses.contains(action))
        || commands.iter().any(|command| run.contains(command))
    {
        return Some(true);
    }
    let push = step.get("with").and_then(|with| with.get("push"))?;
    Some(
        push.as_str()
            .is_none_or(|push| evaluate(push, context).holds()),
    )
}

/// Every place in a workflow that can publish, and whether it does in this context.
///
/// With `alone`, the jobs that a job needs do not count: each place then has to be
/// stopped by its own guard, and a guard that is missing shows even when an earlier
/// job is skipped.
fn publishing(name: &str, context: &Context, alone: bool) -> BTreeMap<String, bool> {
    let workflow = workflow(name);
    let jobs = workflow.get("jobs").unwrap();
    let mut found = BTreeMap::new();
    for (job_name, job) in jobs.as_mapping().unwrap() {
        let job_name = job_name.as_str().unwrap();
        let runs = passes(job, context) && (alone || job_runs(jobs, job_name, context));
        let called = text(job, "uses");
        if called.contains("release-docker.yml") {
            // The called workflow sees the event of its caller.
            let push = job
                .get("with")
                .unwrap()
                .get("push")
                .unwrap()
                .as_str()
                .unwrap();
            let mut inner = context.clone();
            let push = evaluate(push, context);
            // Its own place: the called workflow has a guard too, which would hide it.
            found.insert(format!("{job_name}/push"), runs && push.holds());
            inner.insert("inputs.push", push);
            for (place, publishes) in publishing("release-docker.yml", &inner, alone) {
                found.insert(format!("{job_name}/{place}"), runs && publishes);
            }
        } else if ["attest", "vex"].iter().any(|kind| called.contains(kind)) {
            found.insert(job_name.to_owned(), runs);
        }
        for step in job
            .get("steps")
            .and_then(Value::as_sequence)
            .into_iter()
            .flatten()
        {
            if let Some(publishes) = step_publishes(step, context) {
                let place = format!("{job_name}/{}", text(step, "name"));
                found.insert(place, runs && passes(step, context) && publishes);
            }
        }
    }
    found
}

/// The context of a run: the event, `tags` or `heads`, and the name of the ref.
fn run(event: &str, kind: &str, name: &str) -> Context {
    let ref_type = if kind == "tags" { "tag" } else { "branch" };
    [
        ("github.event_name", event.to_owned()),
        ("github.ref", format!("refs/{kind}/{name}")),
        ("github.ref_name", name.to_owned()),
        ("github.ref_type", ref_type.to_owned()),
    ]
    .into_iter()
    .map(|(name, value)| (name, Term::Text(value)))
    .collect()
}

const STARTED_BY_A_TAG: [&str; 3] = ["release.yml", "publish.yml", "pipeline.yml"];

#[test]
fn a_pushed_tag_publishes_everything() {
    let expected = [("release.yml", 8), ("publish.yml", 3), ("pipeline.yml", 8)];
    for (name, least) in expected {
        let found = publishing(name, &run("push", "tags", "v1.2.3"), false);
        assert!(found.len() >= least, "{name}: {found:?}");
        let missing: Vec<_> = found.iter().filter(|(_, publishes)| !**publishes).collect();
        assert!(missing.is_empty(), "{name}: {missing:?}");
    }
}

#[test]
fn a_run_by_hand_publishes_nothing_on_any_ref() {
    let mut wrong = BTreeSet::new();
    for (kind, name) in [("tags", "v1.2.3"), ("heads", "main")] {
        for file in STARTED_BY_A_TAG.iter().chain(&["release-docker.yml"]) {
            for stage in ["all", "ci", "docker"] {
                let mut context = run("workflow_dispatch", kind, name);
                context.insert("inputs.stage", Term::Text(stage.to_owned()));
                // Also with the input that `release-docker.yml` once had.
                context.insert("inputs.push", Term::Flag(true));
                let places = publishing(file, &context, true).into_iter();
                wrong.extend(
                    places
                        .filter(|(_, publishes)| *publishes)
                        .map(|(place, _)| format!("{kind} {file} {place}")),
                );
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// The jobs and steps around the publishing ones, such as the check of the tag's
/// version: in these two workflows every condition on the event or the ref holds for a
/// pushed tag, and for no run by hand.
#[test]
fn every_condition_on_the_event_tells_a_pushed_tag_from_a_run_by_hand() {
    let tag = run("push", "tags", "v1.2.3");
    let by_hand = run("workflow_dispatch", "tags", "v1.2.3");
    for (file, least) in [("release.yml", 9), ("publish.yml", 8)] {
        let workflow = workflow(file);
        let jobs = workflow.get("jobs").unwrap().as_mapping().unwrap();
        let steps = jobs
            .values()
            .filter_map(|job| job.get("steps").and_then(Value::as_sequence))
            .flatten();
        let guarded: Vec<_> = jobs
            .values()
            .chain(steps)
            .filter(|item| text(item, "if").contains("github."))
            .collect();
        assert!(guarded.len() >= least, "{file}: {}", guarded.len());
        for item in guarded {
            let name = text(item, "name");
            assert!(passes(item, &tag), "{file}: {name} skips a pushed tag");
            assert!(!passes(item, &by_hand), "{file}: {name} runs by hand");
        }
    }
}

#[test]
fn a_run_by_hand_still_builds_the_images() {
    let mut context = run("workflow_dispatch", "heads", "main");
    context.insert("inputs.stage", Term::Text("docker".to_owned()));
    let pipeline = workflow("pipeline.yml");
    assert!(job_runs(pipeline.get("jobs").unwrap(), "docker", &context));
}

/// What `package-homebrew.yml` does: whether each place in it that can push does, and
/// whether the run is in the group of the runs that push.
fn formula(context: &Context) -> (BTreeMap<String, bool>, bool) {
    let homebrew = workflow("package-homebrew.yml");
    let group = homebrew.get("concurrency").unwrap().get("group").unwrap();
    let (_, group) = group.as_str().unwrap().rsplit_once("${{").unwrap();
    let pushes = evaluate(&format!("${{{{{group}"), context) == Term::Text("push".to_owned());
    (publishing("package-homebrew.yml", context, true), pushes)
}

#[test]
fn the_formula_follows_only_the_release_of_a_pushed_tag() {
    for (event, starts) in [("push", true), ("workflow_dispatch", false)] {
        let mut context = run("workflow_run", "heads", "main");
        for (name, value) in [
            ("github.event.workflow_run.event", event),
            ("github.event.workflow_run.conclusion", "success"),
            ("github.event.workflow_run.head_branch", "v1.2.3"),
            ("github.run_id", "7"),
        ] {
            context.insert(name, Term::Text(value.to_owned()));
        }
        let (places, group) = formula(&context);
        assert_eq!(places.len(), 2, "{places:?}");
        assert!(places.values().all(|p| *p == starts), "{event}: {places:?}");
        assert_eq!(group, starts, "the group of {event}");
    }
}

#[test]
fn a_run_by_hand_pushes_no_formula() {
    for (kind, name) in [("tags", "v1.2.3"), ("heads", "main")] {
        let mut context = run("workflow_dispatch", kind, name);
        // Also with the input that the workflow once had.
        context.insert("github.event.inputs.dry_run", Term::Text("false".into()));
        context.insert("github.run_id", Term::Text("7".to_owned()));
        let (places, group) = formula(&context);
        assert_eq!(places.len(), 2, "{places:?}");
        assert!(places.values().all(|p| !p), "{kind}: {places:?}");
        assert!(!group, "{kind}: a run by hand is in the group that pushes");
    }
}
