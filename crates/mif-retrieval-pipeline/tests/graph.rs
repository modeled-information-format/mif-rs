//! What relationships add to a search, and for which questions.

#[cfg(test)]
mod graph {
    use std::cell::RefCell;
    use std::path::Path;
    use std::sync::Arc;

    use mif_retrieval_core::{DocId, Instant, Principal, Stage, StageTimes};
    use mif_retrieval_models::{Embedder, ModelError, ModelId, Reranker};
    use mif_retrieval_pipeline::{
        Found, Graphs, Mode, PipelineError, Query, Reranking, Route, Routing, Searcher, Walk,
    };
    use mif_retrieval_store::Index;
    use rusqlite::{Connection, params};

    struct Fixed(ModelId);

    impl Embedder for Fixed {
        fn id(&self) -> &ModelId {
            &self.0
        }
        fn dims(&self) -> usize {
            2
        }
        fn count_tokens(&self, text: &str) -> usize {
            text.len()
        }
        fn embed_passages(&self, _: &[&str]) -> Result<Vec<Vec<f32>>, ModelError> {
            Ok(Vec::new())
        }
        fn embed_query(&self, _: &str) -> Result<Vec<f32>, ModelError> {
            Ok(vec![1.0, 0.0])
        }
    }

    /// Finds that the last passage is worth this much, and the others nothing.
    struct Rising(ModelId, f32);

    impl Reranker for Rising {
        fn id(&self) -> &ModelId {
            &self.0
        }
        fn score(&self, _: &str, passages: &[&str]) -> Result<Vec<f32>, ModelError> {
            let last = passages.len();
            let worth = |n| if n == last { self.1 } else { 0.0 };
            Ok((1..=last).map(worth).collect())
        }
    }

    fn model() -> ModelId {
        ModelId {
            repository: "a/b".to_string(),
            revision: "0".repeat(40),
        }
    }

    fn id(n: usize) -> DocId {
        DocId::parse(&format!("00000000-0000-4000-8000-{n:012}")).unwrap()
    }

    /// The documents "Document 1" to "Document 60", each farther from every
    /// question than the one before, and edges as source, type, and target.
    fn index(name: &str, edges: &[(usize, &str, usize)]) -> Index {
        let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("graph-{name}.db"));
        for suffix in ["", "-wal", "-shm"] {
            let _ = std::fs::remove_file(format!("{}{suffix}", path.display()));
        }
        let index = Index::open(&path).unwrap();
        let mut db = Connection::open(&path).unwrap();
        let db = db.transaction().unwrap();
        for (key, value) in [
            ("embedder", model().repository),
            ("embedder_revision", model().revision),
            ("dims", "2".to_string()),
        ] {
            db.execute("INSERT INTO index_meta VALUES (?1, ?2)", [key, &value])
                .unwrap();
        }
        let bytes = |a: f32, b: f32| [a.to_le_bytes(), b.to_le_bytes()].concat();
        for (n, away) in (1_usize..=60).zip(1_u16..) {
            let (id, title) = (id(n).to_string(), format!("Document {n}"));
            db.execute(
                "INSERT INTO doc_meta (id, acl_scope, source, title, content_hash, indexed_at) \
                 VALUES (?1, 'local/_local', ?1, ?2, 'h', '2026-01-01T00:00:00.000000Z')",
                [&id, &title],
            )
            .unwrap();
            db.execute(
                "INSERT INTO passages (doc_id, ord, header, body, dim, vector) \
                 VALUES (?1, 0, '', 'text', 2, ?2)",
                params![id, bytes(1.0, f32::from(away) / 10.0)],
            )
            .unwrap();
            db.execute(
                "INSERT INTO aliases (alias, target, kind, source_doc) VALUES (?1, ?2, 'title', ?2)",
                [&title, &id],
            )
            .unwrap();
        }
        for (ord, (src, edge_type, dst)) in edges.iter().enumerate() {
            db.execute(
                "INSERT INTO edges (origin_doc, origin, ord, derived, src_id, dst_id, dst_raw, \
                 type, strength, indexed_at) \
                 VALUES (?1, 'relationship', ?2, 0, ?1, ?3, 'x', ?4, 1.0, '2026-01-01')",
                params![id(*src).as_str(), ord, id(*dst).as_str(), edge_type],
            )
            .unwrap();
        }
        db.commit().unwrap();
        index
    }

    const ROUTING: &str = "damping = 0.5\ntyped_weights = false\n[relational]\ngraph = \"rank\"\n";

    fn search(index: &Index, text: &str, mode: Mode, walk: Walk) -> Found {
        let embedder = Fixed(model());
        let searcher = Searcher::new(index, &embedder)
            .unwrap()
            .with_routing(Routing::parse(ROUTING).unwrap())
            .with_walk(walk);
        let query = Query {
            text: text.to_string(),
            mode,
            ..Query::default()
        };
        let now = Instant::parse("2026-06-01").unwrap();
        searcher
            .search(&query, &Principal::implicit_local(), now)
            .unwrap()
    }

    fn place(found: &Found, n: usize) -> Option<usize> {
        found.documents.iter().position(|c| c.doc == id(n))
    }

    const EDGES: [(usize, &str, usize); 2] = [(58, "uses", 59), (59, "uses", 60)];

    #[test]
    fn a_document_that_only_a_relationship_leads_to_is_found() {
        let index = index("found", &EDGES);
        let text = "What uses Document 60?";
        let plain = search(&index, text, Mode::Hybrid, Walk::Rank);
        assert_eq!((place(&plain, 59), plain.graph.is_none()), (None, true));

        let found = search(&index, text, Mode::Graph, Walk::Rank);
        assert!(place(&found, 59).is_some());
        let trace = found.graph.unwrap();
        assert_eq!(trace.links[0].mention.as_deref(), Some("Document 60"));
        assert_eq!(trace.reached[&id(58)], 2);
        assert!(trace.seeds.contains(&id(60)));
        assert_eq!(trace.ties.len(), 2);

        let only = search(&index, text, Mode::Graph, Walk::Names);
        let found: Vec<DocId> = only.documents.iter().map(|c| c.doc.clone()).collect();
        assert_eq!(found, [id(60), id(59), id(58)]);
        let nothing = search(&index, "What is it?", Mode::Graph, Walk::Names);
        assert!(nothing.documents.is_empty());
    }

    /// The question's words are in every document but the one that answers it, which only the
    /// relationships lead to.
    #[test]
    fn the_end_of_a_path_is_found_among_many_documents_with_the_words_of_the_question() {
        let index = index("path-end", &EDGES);
        let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join("graph-path-end.db");
        let db = Connection::open(path).unwrap();
        let sql = "UPDATE passages SET body = 'other' WHERE doc_id = ?1";
        db.execute(sql, [id(58).as_str()]).unwrap();

        let text = "Which text uses the text that uses Document 60?";
        let found = search(&index, text, Mode::Graph, Walk::Rank);
        assert_eq!(found.documents.len(), 50);
        for n in 58..=60 {
            assert!(place(&found, n).is_some(), "Document {n}");
        }
        assert_eq!(found.graph.unwrap().ties.len(), 2);
    }

    #[test]
    fn neighbors_of_the_best_are_found() {
        let index = index("neighbors", &[(2, "uses", 60), (40, "uses", 59)]);
        let found = search(&index, "text", Mode::Graph, Walk::Neighbors);
        assert!(place(&found, 60).is_some());
        // Only the first ten lead on.
        assert!(place(&found, 59).is_none());
    }

    #[test]
    fn the_routing_says_when_the_graph_takes_part() {
        let index = index("routing", &EDGES);
        for (text, route, graph) in [
            ("What uses Document 60?", Route::Relational, true),
            ("What is Document 60?", Route::Factual, false),
            ("What used Document 60 in 2025?", Route::Temporal, false),
            ("How many use Document 60?", Route::Aggregate, false),
        ] {
            let found = search(&index, text, Mode::Auto, Walk::Rank);
            let took_part = found.graph.is_some();
            assert_eq!((found.route, took_part), (Some(route), graph), "{text}");
        }
    }

    #[test]
    fn a_relationship_that_is_not_there_is_told() {
        let index = index("unsupported", &EDGES);
        let unsupported = |text: &str| search(&index, text, Mode::Auto, Walk::Rank).unsupported;
        assert!(!unsupported("What uses Document 60?"));
        assert!(unsupported("What uses Document 1?"));
        assert!(!unsupported("What uses Document 60 and uses Document 60?"));
        assert!(unsupported("What uses Document 59 and uses Document 60?"));
    }

    /// The ontology's own words for a relationship also say which way it leads.
    #[test]
    fn the_words_of_an_ontology_state_a_relationship() {
        let edges = [(58, "big:tended-by", 60), (57, "uses", 59)];
        let asked = |index: &Index| {
            let texts = [
                "What is looked after by Document 60?",
                "Who looks after Document 60?",
                "Who looks after the pond Document 58?",
                "What is looked after by Document 58?",
            ];
            texts.map(|text| {
                let found = search(index, text, Mode::Auto, Walk::Rank);
                (found.route == Some(Route::Relational), found.unsupported)
            })
        };
        let without = index("no-words", &edges);
        assert_eq!(asked(&without), [(false, false); 4]);
        let index = index("words", &edges);
        let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join("graph-words.db");
        let words = r#"{"tended-by": [["is looked after by"], ["looks after"]]}"#;
        Connection::open(&path)
            .unwrap()
            .execute("INSERT INTO index_meta VALUES ('phrases', ?1)", [words])
            .unwrap();
        let expected = [(true, false), (true, true), (true, false), (true, true)];
        assert_eq!(asked(&index), expected);
        // A name that no document defines is one too.
        let mention = "INSERT INTO aliases (alias, target, kind, source_doc) \
                       VALUES ('Ada', 'urn:mif:entity:person:ada', 'name', ?1)";
        let db = Connection::open(&path).unwrap();
        db.execute(mention, [id(58).to_string()]).unwrap();
        let found = search(&index, "Who looks after Ada?", Mode::Auto, Walk::Rank);
        assert_eq!(found.route, Some(Route::Relational));
    }

    /// The words of a core type that no document uses may stand for another type.
    #[test]
    fn a_core_type_that_nothing_uses_is_not_stated() {
        let said = ["What is used by Document 60?", "What uses Document 60?"];
        let unsupported = |index: &Index| {
            said.map(|text| search(index, text, Mode::Auto, Walk::Rank).unsupported)
        };
        let other = [(58, "big:executed-by", 59), (59, "big:executed-by", 60)];
        assert_eq!(unsupported(&index("not-in-use", &other)), [false, false]);
        // The words of the type in use still state it, and it is not there.
        let index_of = index("in-use", &[(58, "big:executed-by", 60), (58, "uses", 59)]);
        assert_eq!(unsupported(&index_of), [true, true]);
        // The words of any type by which one thing is the source of another
        // state all of these types.
        let source = [(58, "was-derived-from", 59), (57, "uses", 60)];
        let source = index("source", &source);
        let derived = |n| {
            let text = format!("What is derived from Document {n}?");
            search(&source, &text, Mode::Auto, Walk::Rank).unsupported
        };
        assert_eq!([59, 60].map(derived), [false, true]);
        // Without any relationship there is nothing to find.
        let alone = index("no-tie", &[(58, "big:executed-by", 59)]);
        let text = "What is Document 60 executed by, and what is Document 58?";
        assert!(search(&alone, text, Mode::Graph, Walk::Rank).unsupported);
    }

    /// The threshold is for the best score, wherever the best one was before.
    #[test]
    fn a_question_is_answered_when_any_reranked_document_scores_enough() {
        let index = index("threshold", &EDGES);
        let embedder = Fixed(model());
        let routing = format!("abstain_threshold = 0.5\n{ROUTING}");
        let unsupported = |best: f32| {
            let reranking = Reranking::new(Box::new(Rising(model(), best)), 3);
            let searcher = Searcher::new(&index, &embedder).unwrap();
            let searcher = searcher
                .with_routing(Routing::parse(&routing).unwrap())
                .with_reranking(Some(&reranking));
            let query = Query {
                text: "What uses Document 60?".to_string(),
                ..Query::default()
            };
            let now = Instant::parse("2026-06-01").unwrap();
            let found = searcher.search(&query, &Principal::implicit_local(), now);
            found.unwrap().unsupported
        };
        assert!(!unsupported(0.9));
        assert!(unsupported(0.4));
    }

    #[test]
    fn a_search_tells_its_stages_and_can_be_stopped() {
        let index = index("watched", &EDGES);
        let embedder = Fixed(model());
        let told = |last: Option<Stage>| {
            let stages = RefCell::new(Vec::new());
            let watch = |stage| {
                stages.borrow_mut().push(stage);
                Some(stage) != last
            };
            let searcher = Searcher::new(&index, &embedder).unwrap().with_watch(&watch);
            let query = Query {
                text: "What uses Document 60?".to_string(),
                mode: Mode::Graph,
                ..Query::default()
            };
            let now = Instant::parse("2026-06-01").unwrap();
            let found = searcher.search(&query, &Principal::implicit_local(), now);
            (found.map(|_| ()), stages.take())
        };
        let all = [
            Stage::Embed,
            Stage::Understand,
            Stage::Dense,
            Stage::Lexical,
            Stage::Graph,
        ];
        let (found, stages) = told(None);
        assert!(found.is_ok());
        assert_eq!(stages, all);
        let (stopped, stages) = told(Some(Stage::Dense));
        assert!(matches!(stopped, Err(PipelineError::Stopped(Stage::Dense))));
        assert_eq!(stages, all[..3]);
    }

    fn at(index: &str) -> Connection {
        let file = format!("graph-{index}.db");
        Connection::open(Path::new(env!("CARGO_TARGET_TMPDIR")).join(file)).unwrap()
    }

    fn asked(searcher: &Searcher<'_>, text: &str, who: &Principal, day: &str) -> Found {
        let query = Query {
            text: text.to_string(),
            mode: Mode::Graph,
            ..Query::default()
        };
        let mut found = searcher
            .search(&query, who, Instant::parse(day).unwrap())
            .unwrap();
        found.stages = StageTimes::default();
        found
    }

    #[test]
    fn the_graph_is_kept_until_the_index_has_another_build() {
        let index = index("kept", &[57, 58, 59].map(|n| (n, "uses", 60)));
        let db = at("kept");
        let embedder = Fixed(model());
        let graphs = Arc::new(Graphs::default());
        // A new searcher each time, as the server has for each call.
        let ties = || {
            let searcher = Searcher::new(&index, &embedder).unwrap();
            let searcher = searcher.with_graphs(Arc::clone(&graphs));
            let who = Principal::implicit_local();
            let found = asked(&searcher, "What uses Document 60?", &who, "2026-06-01");
            found.graph.unwrap().ties.len()
        };
        let remove = |n: usize| {
            let sql = "DELETE FROM edges WHERE src_id = ?1";
            assert_eq!(db.execute(sql, [id(n).as_str()]).unwrap(), 1);
        };
        assert_eq!(ties(), 3);
        remove(57);
        // No build was counted, so the graph is not read again.
        assert_eq!(ties(), 3);
        let count = "UPDATE index_meta SET value = value + 1 WHERE key = 'build'";
        db.execute(count, []).unwrap();
        assert_eq!(ties(), 2);
        // A copy that was put back and indexed again may have the same number.
        remove(58);
        let time = "INSERT INTO index_meta VALUES ('built_at', '2026-05-01T00:00:00.000000Z')";
        db.execute(time, []).unwrap();
        assert_eq!(ties(), 1);
        // Then only the merges may differ, but each write leaves a mark of its own.
        db.execute("INSERT INTO index_meta VALUES ('written', 'a')", [])
            .unwrap();
        assert_eq!(ties(), 1);
        remove(59);
        assert_eq!(ties(), 1);
        db.execute(
            "UPDATE index_meta SET value = 'b' WHERE key = 'written'",
            [],
        )
        .unwrap();
        assert_eq!(ties(), 0);
        // Another file may have the same number too, but has another log.
        let back = "INSERT INTO edges (origin_doc, origin, ord, derived, src_id, dst_id, dst_raw, \
                    type, strength, indexed_at) \
                    VALUES (?1, 'relationship', 9, 0, ?1, ?2, 'x', 'uses', 1.0, '2026-01-01')";
        db.execute(back, [id(59).as_str(), id(60).as_str()])
            .unwrap();
        assert_eq!(ties(), 0);
        let log = "UPDATE index_meta SET value = 'other' WHERE key = 'change_log'";
        db.execute(log, []).unwrap();
        assert_eq!(ties(), 1);
    }

    /// The graph that is kept gives what a new one does, whatever was asked before.
    #[test]
    fn a_kept_graph_answers_as_a_new_one() {
        let edges = [
            (58, "uses", 59),
            (59, "uses", 60),
            (57, "uses", 60),
            (56, "supersedes", 55),
            (55, "supersedes", 54),
            (53, "uses", 54),
        ];
        let index = index("alike", &edges);
        let db = at("alike");
        for (set, n) in [
            (
                "edges SET valid_from = '2026-03-01T00:00:00.000000Z' WHERE src_id",
                58,
            ),
            (
                "edges SET valid_until = '2026-05-01T00:00:00.000000Z' WHERE src_id",
                57,
            ),
            (
                "doc_meta SET valid_until = '2026-04-01T00:00:00.000000Z' WHERE id",
                55,
            ),
            (
                "doc_meta SET lapses_at = '2026-02-01T00:00:00.000000Z' WHERE id",
                54,
            ),
            ("doc_meta SET acl_scope = 'o/p' WHERE id", 59),
        ] {
            let sql = format!("UPDATE {set} = ?1");
            assert_eq!(db.execute(&sql, [id(n).as_str()]).unwrap(), 1, "{sql}");
        }
        let embedder = Fixed(model());
        let new = || Searcher::new(&index, &embedder).unwrap();
        let kept = new().with_graphs(Arc::default());
        let local = Principal::implicit_local();
        let mut both = local.clone();
        both.scopes.insert("o/p".parse().unwrap());
        let days = [
            "2026-01-15",
            "2026-02-01",
            "2026-02-15",
            "2026-03-01",
            "2026-03-15",
            "2026-04-01",
            "2026-04-15",
            "2026-05-01",
            "2026-06-01",
        ];
        let texts = [
            "What uses Document 60?",
            "What of Document 56?",
            "And Document 53?",
        ];
        let mut answers: Vec<Found> = Vec::new();
        let mut hold = |found: Found| {
            if !answers.contains(&found) {
                answers.push(found);
            }
        };
        // Each day a second time, when other graphs have come between.
        for day in days.into_iter().chain(days) {
            for (text, who) in texts
                .iter()
                .flat_map(|text| [(text, &local), (text, &both)])
            {
                let mut found = asked(&kept, text, who, day);
                assert_eq!(found, asked(&new(), text, who, day), "{text} {day}");
                found.as_of = Instant::parse(days[0]).unwrap();
                hold(found);
            }
        }
        // The day, the name, and who asks do make a difference.
        assert!(answers.len() > 10, "{}", answers.len());
    }

    /// What has a relationship with what is named comes first where it is of
    /// the kind asked for, with more names before fewer, and nothing else moves.
    #[test]
    fn what_is_linked_and_of_the_kind_asked_for_comes_first() {
        let edges = [
            (30, "uses", 20),
            (31, "uses", 20),
            (31, "helps", 21),
            (32, "uses", 20),
        ];
        let index = index("linked", &edges);
        let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join("graph-linked.db");
        let db = Connection::open(path).unwrap();
        for (n, kind) in [
            (30, "big-tool"),
            (31, "big-tool"),
            (32, "rule"),
            (5, "big-tool"),
        ] {
            db.execute(
                "UPDATE doc_meta SET entity_type = ?1 WHERE id = ?2",
                [kind, id(n).as_str()],
            )
            .unwrap();
        }
        let embedder = Fixed(model());
        let first = |text: &str, mode: Mode, on: bool| -> Vec<DocId> {
            let routing = format!("linked_first = {on}\ndamping = 0.5\ntyped_weights = false\n");
            let searcher = Searcher::new(&index, &embedder).unwrap();
            let searcher = searcher.with_routing(Routing::parse(&routing).unwrap());
            let query = Query {
                text: text.to_string(),
                mode,
                ..Query::default()
            };
            let now = Instant::parse("2026-06-01").unwrap();
            let found = searcher.search(&query, &Principal::implicit_local(), now);
            let found = found.unwrap().documents.into_iter().map(|c| c.doc);
            found.take(5).collect()
        };
        let plain: Vec<DocId> = [1, 2, 3, 4, 5].map(id).to_vec();
        let asked = "Which tools has Document 20?";
        assert_eq!(first(asked, Mode::Auto, true), [20, 30, 31, 1, 2].map(id));
        let both = "Which tool has Document 20 and Document 21?";
        assert_eq!(first(both, Mode::Auto, true), [20, 21, 31, 30, 1].map(id));
        // The relationship by its own words, without a kind, and before the kind.
        assert_eq!(
            first("What helps Document 21?", Mode::Auto, true),
            [21, 31, 1, 2, 3].map(id)
        );
        // 32 uses Document 20 and is no tool: after the tool that does.
        let both = "Which tools help Document 21 and use Document 20?";
        assert_eq!(first(both, Mode::Auto, true), [20, 21, 31, 30, 32].map(id));
        // Or by what it means, where the index knows that.
        let meanings = |vector: &str| {
            let sql = "INSERT OR REPLACE INTO index_meta VALUES ('meanings', ?1)";
            db.execute(sql, [format!("{{\"helps\": {{\"helps\": {vector}}}}}")])
                .unwrap();
        };
        meanings("[1.0, 0.0]");
        let close = "Who stands by Document 21?";
        assert_eq!(first(close, Mode::Auto, true), [21, 31, 1, 2, 3].map(id));
        // But not when the question says nothing of what it names.
        let nothing = "Can you tell us about Document 21?";
        assert_eq!(first(nothing, Mode::Auto, true), plain);
        // "us" is not "uses", and a part is not a "part of".
        let us = "Can you tell us about Document 20?";
        assert_eq!(first(us, Mode::Auto, true), plain);
        meanings("[0.0, 1.0]");
        assert_eq!(first(close, Mode::Auto, true), plain);
        // Neither, no name, switched off, and another mode.
        assert_eq!(first("What has Document 20?", Mode::Auto, true), plain);
        assert_eq!(first("Which tools are there?", Mode::Auto, true), plain);
        assert_eq!(first(asked, Mode::Auto, false), plain);
        assert_eq!(first(asked, Mode::Hybrid, true), plain);

        // What was merged into what is named counts as it.
        db.execute(
            "INSERT INTO entity_merges (merge_id, merged, kept, evidence, tier, status, proposed_at) \
             VALUES ('m', ?1, ?2, '{}', 't', 'accepted', '2026-01-01T00:00:00.000000Z')",
            [id(20).as_str(), id(22).as_str()],
        )
        .unwrap();
        let asked = "Which tools has Document 22?";
        assert_eq!(first(asked, Mode::Auto, true), [22, 30, 31, 1, 2].map(id));
        // A name that may mean two documents puts neither first.
        db.execute(
            "INSERT INTO aliases (alias, target, kind, source_doc) \
             VALUES ('Document 22', ?1, 'title', ?1)",
            [id(23).as_str()],
        )
        .unwrap();
        assert_eq!(first(asked, Mode::Auto, true), [30, 31, 1, 2, 3].map(id));
    }

    /// What is linked comes up from below the cut, whatever the route walks, and
    /// a reranker gets it.
    #[test]
    fn what_is_linked_is_found_on_every_route() {
        let index = index("deep", &[(55, "helps", 21)]);
        let embedder = Fixed(model());
        for graph in [
            "",
            "graph = \"rank\"",
            "graph = \"names\"",
            "graph = \"neighbors\"",
        ] {
            let routing = format!(
                "linked_first = true\ndamping = 0.5\ntyped_weights = false\n[factual]\n{graph}\n\
                 [relational]\n{graph}\n"
            );
            let reranking = Reranking::new(Box::new(Rising(model(), 0.9)), 2);
            for reranking in [None, Some(&reranking)] {
                let searcher = Searcher::new(&index, &embedder).unwrap();
                let searcher = searcher
                    .with_routing(Routing::parse(&routing).unwrap())
                    .with_reranking(reranking);
                let query = Query {
                    text: "What helps Document 21?".to_string(),
                    ..Query::default()
                };
                let now = Instant::parse("2026-06-01").unwrap();
                let found = searcher.search(&query, &Principal::implicit_local(), now);
                let found = found.unwrap().documents.into_iter().map(|c| c.doc);
                let mut first: Vec<DocId> = found.take(2).collect();
                first.sort();
                assert_eq!(first, [21, 55].map(id), "{graph} {}", reranking.is_some());
            }
        }
    }

    /// A relationship to or from what the principal may not see, or that such a
    /// document states, moves nothing.
    #[test]
    fn a_hidden_relationship_moves_nothing() {
        let index = index("hidden", &[(31, "helps", 21)]);
        let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join("graph-hidden.db");
        let db = Connection::open(path).unwrap();
        let embedder = Fixed(model());
        let first = || -> Vec<DocId> {
            let searcher = Searcher::new(&index, &embedder).unwrap();
            let query = Query {
                text: "What helps Document 21?".to_string(),
                ..Query::default()
            };
            let now = Instant::parse("2026-06-01").unwrap();
            let found = searcher.search(&query, &Principal::implicit_local(), now);
            let found = found.unwrap().documents.into_iter().map(|c| c.doc);
            found.take(2).collect()
        };
        assert_eq!(first(), [21, 31].map(id));
        db.execute("UPDATE edges SET origin_doc = ?1", [id(40).as_str()])
            .unwrap();
        assert_eq!(first(), [21, 31].map(id));
        let hide = "UPDATE doc_meta SET acl_scope = 'other/_x' WHERE id = ?1";
        db.execute(hide, [id(40).as_str()]).unwrap();
        assert!(!first().contains(&id(31)));
    }

    /// The date in a name is no date of the question.
    #[test]
    fn a_date_in_a_name_is_not_the_questions() {
        let index = index("dated", &[]);
        let db = Connection::open(Path::new(env!("CARGO_TARGET_TMPDIR")).join("graph-dated.db"))
            .unwrap();
        db.execute(
            "INSERT INTO aliases (alias, target, kind, source_doc) \
             VALUES ('Fire of March 2020', ?1, 'name', ?1)",
            [id(1).as_str()],
        )
        .unwrap();
        let at = |text: &str| {
            let found = search(&index, text, Mode::Hybrid, Walk::Rank);
            found.as_of.to_string()[..7].to_string()
        };
        assert_eq!(at("What was the Fire of March 2020?"), "2026-06");
        assert_eq!(at("What was the Fire of March 2020 in 2024?"), "2024-01");
        assert_eq!(at("What burned in March 2020?"), "2020-03");
    }
}
