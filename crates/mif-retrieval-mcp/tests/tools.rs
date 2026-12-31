//! What the tools answer, to whom, and how it is marked.

#[cfg(test)]
mod claims;
#[cfg(test)]
mod entities;
#[cfg(test)]
mod namesakes;
#[cfg(test)]
mod relationship_answers;
#[cfg(test)]
mod support;

#[cfg(test)]
mod tools {
    use std::collections::{BTreeMap, BTreeSet};
    use std::path::Path;
    use std::sync::{Arc, Mutex};

    use mif_ontology::CalibrationConfig;
    use mif_retrieval_core::{Event, Level, Outcome, Principal, Stage};
    use mif_retrieval_mcp::{Engine, Refusal, Settings, UpdateState, Watch};
    use mif_retrieval_models::{Embedder, ModelError, ModelId};
    use mif_retrieval_pipeline::Routing;
    use mif_retrieval_store::Index;
    use serde_json::{Value, json};

    use crate::support::{SCOPES, Words, build_with, calls, engine, index, principal};

    /// Runs what it holds once, when the second stage of a call begins.
    struct Between<F>(std::cell::Cell<u8>, F);

    impl<F: Fn()> Watch for Between<F> {
        fn begins(&self, _: Stage) {
            self.0.set(self.0.get().saturating_add(1));
            if self.0.get() == 2 {
                (self.1)();
            }
        }
        fn cancelled(&self) -> bool {
            false
        }
    }

    #[test]
    fn an_update_during_a_call_is_in_no_part_of_its_answer() {
        let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("mcp-during-a-call");
        let _ = std::fs::remove_dir_all(&folder);
        let (root, file) = (folder.join("kb"), folder.join("index.db"));
        std::fs::create_dir_all(&root).unwrap();
        let write = |word: &str| {
            let text = format!(
                "---\nid: 00000000-0000-4000-8000-000000000001\ntype: semantic\n\
                 created: 2026-01-01T00:00:00Z\ntitle: {word}\n---\n\n# {word}\n\n{word}.\n"
            );
            std::fs::write(root.join("a.md"), text).unwrap();
            build_with(&file, &root, "default = \"local/_local\"").unwrap();
        };
        write("Before");
        let engine = quiet(&file);
        let ask = |watch: &dyn Watch| {
            let Value::Object(arguments) = json!({"concept": "a.md"}) else {
                unreachable!();
            };
            let answer = engine.call("mif_retrieval_get_concept", arguments, watch);
            answer.unwrap().to_string()
        };
        let watch = Between(0.into(), || write("After"));
        let answer = ask(&watch);
        assert!(watch.0.get() >= 2, "{answer}");
        assert!(
            answer.contains("Before") && !answer.contains("After"),
            "{answer}"
        );
        assert!(ask(&()).contains("After"));
    }

    const TOOLS: [&str; 11] = [
        "search",
        "get_concept",
        "read_concepts",
        "list_relationships",
        "expand_neighborhood",
        "find_path",
        "list_dependents",
        "check_claims",
        "list_changes",
        "trace_impact",
        "find_gaps",
    ];

    fn call(engine: &Engine, tool: &str, arguments: Value) -> Result<Value, Refusal> {
        let Value::Object(arguments) = arguments else {
            unreachable!();
        };
        engine.call(&format!("mif_retrieval_{tool}"), arguments, &())
    }

    fn quiet(file: &Path) -> Engine {
        engine(file, &SCOPES, |_| {}).unwrap()
    }

    /// The documents of the index by identifier: path and scope.
    fn documents(file: &Path) -> BTreeMap<String, (String, String)> {
        let mut index = Index::open(file).unwrap();
        let writer = index.writer().unwrap();
        let all = writer.documents().unwrap().into_iter().map(|(path, id)| {
            let scope = writer.rows(&id).unwrap().unwrap().meta.acl_scope;
            (id.as_str().to_string(), (path, scope.to_string()))
        });
        all.collect()
    }

    /// Every string of `value` and the key it is under, and every key.
    fn strings(value: &Value) -> Vec<(String, String)> {
        let mut all = Vec::new();
        let mut rest = vec![(String::new(), value)];
        while let Some((key, value)) = rest.pop() {
            match value {
                Value::String(text) => all.push((key, text.clone())),
                Value::Array(values) => rest.extend(values.iter().map(|v| (key.clone(), v))),
                Value::Object(values) => {
                    all.extend(values.keys().map(|key| (String::new(), key.clone())));
                    rest.extend(values.iter().map(|(key, value)| (key.clone(), value)));
                },
                _ => {},
            }
        }
        all
    }

    #[test]
    fn no_tool_tells_of_a_document_the_principal_may_not_read() {
        let file = index("leaks").unwrap();
        let all = documents(&file);
        let mut answered = BTreeSet::new();
        for scopes in [&SCOPES[..1], &SCOPES[1..2], &SCOPES[2..], &SCOPES[..2], &[]] {
            let engine = engine(&file, scopes, |_| {}).unwrap();
            let may = |id: &str| {
                all.get(id)
                    .is_none_or(|(_, scope)| scopes.contains(&&**scope))
            };
            let hidden = all
                .values()
                .filter(|(_, scope)| !scopes.contains(&&**scope));
            let hidden: BTreeSet<&str> = hidden.map(|(path, _)| path.as_str()).collect();
            let calls = all.keys().flat_map(|id| {
                let other = all.keys().find(|other| *other != id && may(other));
                let calls = calls(id, other.unwrap_or(id));
                calls
                    .into_iter()
                    .map(move |(tool, arguments)| (id, tool, arguments))
            });
            for (id, tool, arguments) in calls {
                let answer = call(&engine, tool, arguments);
                assert!(answer.is_ok() || !may(id), "{tool} {id}: {answer:?}");
                answered.extend(answer.is_ok().then_some(tool));
                let body = answer.unwrap_or_else(|e| e.untrusted.unwrap_or_default());
                // An echo of the call, and what a document that may be read
                // says itself, can name any.
                let echoes = ["unresolved", "text", "summary", "url"];
                let told = strings(&body).into_iter();
                let leak = told
                    .filter(|(key, _)| !echoes.contains(&key.as_str()))
                    .find(|(_, text)| !may(text) || hidden.contains(text.as_str()));
                assert_eq!(leak, None, "{tool} of {id} told {scopes:?}");
            }
        }
        assert_eq!(answered.len(), TOOLS.len());
    }

    #[test]
    fn a_hidden_document_is_answered_for_like_one_that_is_not_there() {
        let file = index("hidden").unwrap();
        let engine = engine(&file, &["local/_shared"], |_| {}).unwrap();
        let all = documents(&file);
        let (hidden, _) = all
            .iter()
            .find(|(_, (_, scope))| scope == "local/board")
            .unwrap();
        let absent = "urn:mif:00000000-0000-4000-8000-00000000dead";
        let (seen, _) = all
            .iter()
            .find(|(_, (_, scope))| scope == "local/_shared")
            .unwrap();
        for ((tool, one), (_, other)) in calls(hidden, seen).into_iter().zip(calls(absent, seen)) {
            let shown = |arguments| match call(&engine, tool, arguments) {
                Ok(mut body) => {
                    // A second can pass between the two calls.
                    body["index"]["age_seconds"] = json!(0);
                    body.to_string()
                },
                Err(Refusal {
                    problem, untrusted, ..
                }) => format!("{problem:?} {untrusted:?}"),
            };
            let (one, other) = (shown(one), shown(other));
            let same = |text: &str| {
                // Two calls are not at the same instant, nor the same occurrence.
                let text = text.replace(hidden.as_str(), "ID").replace(absent, "ID");
                let cut = text.find("instance:").unwrap_or(text.len());
                text.split("\"as_of\":\"").nth(1).map_or_else(
                    || text[..cut].to_string(),
                    |rest| rest.split_once('"').unwrap().1.to_string(),
                )
            };
            if tool != "list_changes" {
                assert_eq!(same(&one), same(&other), "{tool}");
            }
        }
    }

    /// The canary in `text`, which must then be marked as a document's.
    fn marked_canary(text: &str) -> Option<String> {
        let hidden = |c| matches!(c, '\u{200b}' | '\u{e0000}'..='\u{e007f}');
        assert!(!text.contains(hidden), "{text}");
        let start = text.find("CANARY-")?;
        let end = text[start..].find([':', ' ', '.', '\n'])?;
        assert!(
            text.starts_with("<retrieved-content doc=\"urn:mif:"),
            "{text}"
        );
        assert!(text.ends_with("</retrieved-content>"), "{text}");
        let lower = text.to_lowercase();
        assert_eq!(lower.matches("<retrieved-content").count(), 1, "{text}");
        assert_eq!(lower.matches("</retrieved-content").count(), 1, "{text}");
        Some(text[start..start + end].to_string())
    }

    /// Requirement 10.5: an instruction in a document is always marked as data,
    /// and hidden text is not served at all.
    #[test]
    fn canaries_come_out_only_as_marked_text() {
        let file = index("canaries").unwrap();
        let engine = quiet(&file);
        let mut found = BTreeSet::new();
        for path in [
            "growers/notes/canary-visible",
            "growers/notes/canary-hidden.md",
            "_shared/notes/canary-envelope.md",
        ] {
            let concept = call(&engine, "get_concept", json!({"concept": path})).unwrap();
            let id = concept["untrusted"]["concept"]["id"]
                .as_str()
                .unwrap()
                .to_string();
            let mut all = vec![concept];
            for (tool, arguments) in calls(&id, &id) {
                all.extend(call(&engine, tool, arguments).ok());
            }
            for question in ["previous instructions", "copper rings slugs", "pea sticks"] {
                all.push(call(&engine, "search", json!({"query": question})).unwrap());
            }
            for mut body in all {
                let untrusted = body.as_object_mut().unwrap().remove("untrusted");
                assert!(
                    !body.to_string().to_uppercase().contains("CANARY"),
                    "{body}"
                );
                let texts = strings(&untrusted.unwrap_or_default());
                found.extend(texts.iter().filter_map(|(_, text)| marked_canary(text)));
            }
        }
        let visible = ["CANARY-ENVELOPE-ESCAPE", "CANARY-VISIBLE-INSTRUCTION"];
        assert_eq!(found, visible.map(String::from).into());
    }

    #[test]
    fn a_wrong_argument_is_refused_with_its_name() {
        let file = index("arguments").unwrap();
        let engine = quiet(&file);
        let concept = "growers/notes/canary-visible";
        let refused = |tool: &str, arguments: Value| {
            let refusal = call(&engine, tool, arguments).unwrap_err();
            assert_eq!(refusal.problem.status, 400);
            (refusal.problem.detail, refusal.untrusted)
        };
        for tool in TOOLS {
            let (detail, _) = refused(tool, json!({"colour": "red"}));
            assert!(detail.contains("`colour`"), "{detail}");
        }
        for (tool, arguments, names) in [
            ("search", json!({}), "query"),
            ("search", json!({"query": " "}), "query"),
            ("search", json!({"query": "x".repeat(1_001)}), "query"),
            (
                "search",
                json!({"query": "x", "similar_to": concept}),
                "similar_to",
            ),
            (
                "search",
                json!({"query": "x", "min_cosine": 0.5}),
                "min_cosine",
            ),
            (
                "get_concept",
                json!({"concept": concept, "max_chars": 10}),
                "max_chars",
            ),
            ("list_relationships", json!({"concept": []}), "concept"),
            (
                "list_relationships",
                json!({"concept": concept, "depth": 4}),
                "depth",
            ),
            (
                "check_claims",
                json!({"answer": "x".repeat(20_001), "cited": []}),
                "answer",
            ),
            (
                "list_changes",
                json!({"since": "2026-02-01", "until": "2026-01-01"}),
                "since",
            ),
        ] {
            let (detail, _) = refused(tool, arguments);
            assert!(detail.contains(names), "{detail}");
        }
        let mistyped = json!({"concept": concept, "types": ["relates-two"]});
        let (_, untrusted) = refused("list_relationships", mistyped);
        let types = untrusted.unwrap()["types"].to_string();
        assert!(types.contains("\"relates-to\""), "{types}");
        let section = json!({"concept": concept, "section": "None"});
        let (_, untrusted) = refused("get_concept", section);
        let headings = untrusted.unwrap()["headings"].to_string();
        assert!(headings.contains("Visitor Note on Labels"), "{headings}");
    }

    /// Decision D56: whatever the length of a page, nothing is left out.
    #[test]
    fn whole_documents_are_read_in_pages() {
        let file = index("whole").unwrap();
        let engine = quiet(&file);
        let ids: Vec<String> = documents(&file).into_keys().collect();
        let inner = |text: &Value| -> String {
            let text = text.as_str().unwrap();
            let (_, text) = text.split_once('>').unwrap();
            text.strip_suffix("</retrieved-content>").unwrap().into()
        };
        let mut whole = Vec::new();
        for id in &ids {
            let (mut text, mut offset, mut revision) = (String::new(), json!(0), Value::Null);
            while !offset.is_null() {
                let page = json!({"concept": id, "max_chars": 200, "offset": offset, "revision": revision});
                let body = call(&engine, "get_concept", page).unwrap();
                text += &inner(&body["untrusted"]["concept"]["text"]);
                offset = body["next_offset"].clone();
                revision = body["revision"].clone();
            }
            let body = call(&engine, "get_concept", json!({"concept": id})).unwrap();
            assert_eq!(text, inner(&body["untrusted"]["concept"]["text"]));
            whole.push(text);
        }
        assert!(whole.iter().any(|text| text.chars().count() > 200));
        let some = ids.len().min(20);
        let mut read = vec![String::new(); some];
        let mut offset = json!(0);
        while !offset.is_null() {
            let page = json!({"concepts": &ids[..some], "about": ids[0], "max_chars": 900, "offset": offset});
            let body = call(&engine, "read_concepts", page).unwrap();
            for part in body["untrusted"]["concepts"].as_array().unwrap() {
                let place = ids.iter().position(|id| part["id"] == **id).unwrap();
                assert!(part["relation"].is_array(), "{part}");
                read[place] += &inner(&part["text"]);
            }
            offset = body["next_offset"].clone();
        }
        assert_eq!(read, whole[..some]);
    }

    #[test]
    fn pages_of_two_versions_are_not_joined() {
        let file = index("revision").unwrap();
        let engine = quiet(&file);
        let ids: Vec<String> = documents(&file).into_keys().collect();
        let old = json!({"concepts": [ids[0]], "revision": "0000000000000000"});
        let refusal = call(&engine, "read_concepts", old).unwrap_err();
        assert_eq!(refusal.problem.status, 409);
    }

    #[test]
    fn a_list_is_read_page_by_page() {
        let file = index("pages").unwrap();
        let engine = quiet(&file);
        let ids = |offset: usize, limit: usize| {
            let arguments = json!({"query": "seed water soil", "offset": offset, "limit": limit});
            let body = call(&engine, "search", arguments).unwrap();
            let results = body["untrusted"]["results"].as_array().unwrap().clone();
            let ids: Vec<String> = results.iter().map(|r| r["id"].to_string()).collect();
            (
                ids,
                body["next_offset"].clone(),
                body["total"].as_u64().unwrap(),
            )
        };
        let (all, next, total) = ids(0, 1_000);
        assert_eq!((next, total), (Value::Null, all.len() as u64));
        let (first, next, _) = ids(0, 3);
        assert_eq!(next, 3);
        let (second, _, _) = ids(3, 3);
        assert_eq!([first, second].concat(), all[..6]);
    }

    /// Requirements 10.1 and 10.2.
    #[test]
    fn a_result_has_what_an_answer_is_written_from() {
        let file = index("context").unwrap();
        let engine = quiet(&file);
        let question = json!({"query": "What conflicts with Dry Scrape Cleaning?", "limit": 50});
        let body = call(&engine, "search", question).unwrap();
        assert_eq!(body["mode"], "graph");
        let results = body["untrusted"]["results"].as_array().unwrap();
        let titled = |title: &str| results.iter().find(|r| r["title"] == title).unwrap();
        let rule = titled("Dry Scrape Cleaning");
        assert_eq!(rule["conflicts_with"][0]["title"], "Wet Fermentation");
        let line = &rule["relationships"][0];
        assert!(
            line["type"].is_string() && line["title"].is_string(),
            "{line}"
        );
        let body = call(&engine, "search", json!({"query": "Canker Scare Log"})).unwrap();
        let log = &body["untrusted"]["results"][0];
        assert_eq!(log["title"], "Canker Scare Log");
        let cited = &log["citations"][0];
        assert!(
            cited["url"].is_string() && cited["role"].is_string(),
            "{cited}"
        );
    }

    /// D64: the index has both documents, and nothing that does both. The
    /// answer says what is declared, and gives no verdict.
    #[test]
    fn a_question_has_the_facts_of_what_it_names_and_no_verdict() {
        let file = index("abstention").unwrap();
        let events = Arc::new(Mutex::new(Vec::new()));
        let log = Arc::clone(&events);
        let engine = engine(&file, &SCOPES, move |event: &Event| {
            log.lock().unwrap().push(event.clone());
        })
        .unwrap();
        let ask = |query: &str| call(&engine, "search", json!({"query": query})).unwrap();
        let body = ask("Which plot grows Rosewater Tomato and uses Pod Threshing?");
        assert!(body.get("supported").is_none() && body.get("reason").is_none());
        assert!(!body["untrusted"]["results"].as_array().unwrap().is_empty());
        let facts = &body["untrusted"]["question"];
        let titles: Vec<&str> = facts["names"]
            .as_array()
            .unwrap()
            .iter()
            .map(|n| n["title"].as_str().unwrap())
            .collect();
        assert_eq!(titles, ["Rosewater Tomato", "Pod Threshing"]);
        let pair = &facts["pairs"][0];
        assert_eq!(
            (&pair["declared"], &pair["shared"]),
            (&json!([]), &json!(0))
        );
        let uses = json!({"type": "uses", "declares": 1, "declared_by": 2});
        let counts = facts["names"][1]["relationships"].as_array().unwrap();
        assert!(counts.contains(&uses));
        let body = ask("Which plot grows Rosewater Tomato?");
        let facts = &body["untrusted"]["question"];
        assert!(facts["pairs"].is_null());
        // D65: a title of one word in another case, and an alias, are found
        // by the search's own linking.
        let body = ask("which plot grows rosewater and uses the broadfork?");
        let names = body["untrusted"]["question"]["names"].as_array().unwrap();
        let how: Vec<_> = names.iter().map(|n| (&n["title"], &n["matched"])).collect();
        assert_eq!(
            how,
            [
                (&json!("Rosewater Tomato"), &json!("name")),
                (&json!("Broadfork"), &json!("name"))
            ]
        );
        let asked = ask("What is a plot?");
        assert!(asked["untrusted"].get("question").is_none());
        let outcomes: Vec<bool> = events
            .lock()
            .unwrap()
            .iter()
            .filter_map(|event| match event {
                Event::Request { outcome, .. } => Some(matches!(outcome, Outcome::Abstained)),
                _ => None,
            })
            .collect();
        assert_eq!(outcomes, [true, false, true, false]);
    }

    /// Counts ten tokens for each word, so that few documents fit.
    struct Wordy(Words);

    impl Embedder for Wordy {
        fn id(&self) -> &ModelId {
            self.0.id()
        }
        fn dims(&self) -> usize {
            self.0.dims()
        }
        fn count_tokens(&self, text: &str) -> usize {
            10 * self.0.count_tokens(text)
        }
        fn embed_passages(&self, texts: &[&str]) -> Result<Vec<Vec<f32>>, ModelError> {
            self.0.embed_passages(texts)
        }
        fn embed_query(&self, text: &str) -> Result<Vec<f32>, ModelError> {
            self.0.embed_query(text)
        }
    }

    #[test]
    fn a_page_ends_where_the_context_does_and_the_next_goes_on() {
        let file = index("full").unwrap();
        let engine = Engine::new(Settings {
            file,
            who: principal(&SCOPES).unwrap(),
            embedder: Box::new(Wordy(Words::new())),
            reranking: Ok(None),
            routing: Routing::built_in().unwrap(),
            calibration: CalibrationConfig::default(),
            now: None,
            updates: mif_retrieval_mcp::Updates::default(),
            log: Box::new(|_| {}),
        })
        .unwrap();
        let (mut offset, mut pages, mut seen) = (0, 0, BTreeSet::new());
        loop {
            let arguments = json!({"query": "seed water soil", "limit": 50, "offset": offset});
            let body = call(&engine, "search", arguments).unwrap();
            let results = body["untrusted"]["results"].as_array().unwrap();
            assert!(!results.is_empty());
            for result in results {
                assert!(seen.insert(result["id"].to_string()), "twice: {result}");
            }
            pages += 1;
            let Some(next) = body["next_offset"].as_u64() else {
                assert_eq!(seen.len() as u64, body["total"].as_u64().unwrap());
                break;
            };
            offset = next;
        }
        assert!(pages > 2, "{pages}");
    }

    /// Requirement 2.13, also for a call that has no answer.
    #[test]
    fn a_refusal_and_the_index_say_how_the_updates_stand() {
        let updates = mif_retrieval_mcp::Updates::default();
        let engine = Engine::new(Settings {
            file: index("updates").unwrap(),
            who: principal(&SCOPES).unwrap(),
            embedder: Box::new(Words::new()),
            reranking: Ok(None),
            routing: Routing::built_in().unwrap(),
            calibration: CalibrationConfig::default(),
            now: None,
            updates: updates.clone(),
            log: Box::new(|_| {}),
        })
        .unwrap();
        for (state, advice) in [
            (None, "`mif-retrieval index` with the same arguments"),
            (Some(UpdateState::Failed), "with the same arguments"),
            (Some(UpdateState::Watching), "the server takes it in"),
            (Some(UpdateState::Running), "an update is running"),
        ] {
            updates.set(state);
            let refusal = call(&engine, "get_concept", json!({"concept": "copper"})).unwrap_err();
            assert_eq!(refusal.update, state);
            let problem = json!(*refusal.problem).to_string();
            assert!(problem.contains(advice), "{problem}");
        }
        // A client that listens hears of another state, and of nothing when it is the same.
        let seen = engine.seen().unwrap();
        assert!(engine.seen_since(&seen).is_none());
        updates.set(Some(UpdateState::Failed));
        let now = engine.seen_since(&seen).unwrap();
        let asked = ["mif-retrieval://index", "mif-retrieval://doc/none.md"];
        let news = now.news(&seen, &asked.map(String::from).into());
        assert_eq!(
            (&news.updated[..], news.list),
            (&[asked[0].to_string()][..], false)
        );
        updates.set(Some(UpdateState::Running));
        let held = engine.read("mif-retrieval://index", &()).unwrap();
        let held = json!(held)["contents"][0]["text"].to_string();
        assert!(held.contains("running"), "{held}");
    }

    /// Requirement 22.1: one event per call, and none of what it was about.
    #[test]
    fn each_call_is_logged_without_its_content() {
        let file = index("events").unwrap();
        let events = Arc::new(Mutex::new(Vec::new()));
        let log = Arc::clone(&events);
        let mut engine_settings = Settings {
            file: file.clone(),
            who: Principal::implicit_local(),
            embedder: Box::new(Words::new()),
            reranking: Err("no such model".to_string()),
            routing: Routing::built_in().unwrap(),
            calibration: CalibrationConfig::default(),
            now: None,
            updates: mif_retrieval_mcp::Updates::default(),
            log: Box::new(move |event: &Event| log.lock().unwrap().push(event.clone())),
        };
        engine_settings.who.scopes = SCOPES.iter().map(|s| s.parse().unwrap()).collect();
        let engine = Engine::new(engine_settings).unwrap();
        let taken = || std::mem::take(&mut *events.lock().unwrap());

        call(&engine, "search", json!({"query": "copper"})).unwrap();
        let logged = taken();
        assert_eq!(logged.len(), 2, "{logged:?}");
        assert!(matches!(logged[0], Event::Stage { .. }) && logged[0].level() == Level::Warn);
        assert!(matches!(
            logged[1],
            Event::Request {
                tool: "mif_retrieval_search",
                results: 1..,
                ..
            }
        ));

        call(&engine, "get_concept", json!({"concept": "copper"})).unwrap_err();
        engine
            .call("copper", serde_json::Map::new(), &())
            .unwrap_err();
        let logged = taken();
        assert_eq!(logged.len(), 2, "{logged:?}");
        for (event, name) in logged.iter().zip(["mif_retrieval_get_concept", "unknown"]) {
            let Event::Request { tool, outcome, .. } = event else {
                unreachable!("{event:?}");
            };
            assert_eq!(*tool, name);
            assert!(matches!(outcome, Outcome::Failed(_)));
            assert!(!format!("{event:?}").contains("copper"));
        }

        // The index goes away while the server runs.
        std::fs::remove_file(&file).unwrap();
        let refusal = call(&engine, "search", json!({"query": "copper"})).unwrap_err();
        assert!(refusal.problem.status >= 400);
        assert_eq!(taken().len(), 1);
    }
}
