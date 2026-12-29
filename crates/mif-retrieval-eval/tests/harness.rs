//! The arms, metrics, vector cache, and regression gate, on small corpora
//! whose right scores are known.

#[cfg(test)]
mod harness {
    use std::collections::BTreeMap;
    use std::path::{Path, PathBuf};
    use std::sync::Arc;

    use mif_retrieval_core::{DocId, Instant, Principal, Scope, Window};
    use mif_retrieval_eval::{
        AllowList, Arm, ArmScores, Asked, Baseline, Bm25Arm, Corpus, CorpusRules, Embedded,
        EntityLink, EvalError, Found, GoldItem, GraphTrace, IndexedPassage, PipelineIndex, Probe,
        Ranking, Recorded, Reranking, Review, ReviewRecord, RunSource, SearchMode, Setup,
        StoreIndex, embed_corpus, read_gold, run_arm, score, summarize,
    };
    use mif_retrieval_models::{Embedder, ModelError, ModelId, Models};
    use mif_retrieval_pipeline::Routing;

    fn repo() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
    }

    fn fixture() -> (Corpus, Vec<GoldItem>, CorpusRules) {
        let corpus = Corpus::from_dir(&repo().join("fixtures/corpus")).unwrap();
        let items = read_gold(&repo().join("eval/gold/fixture.jsonl")).unwrap();
        let allow_list = AllowList::load(&repo().join("eval/allow-list.toml")).unwrap();
        (corpus, items, allow_list.rules("fixture").unwrap().clone())
    }

    /// A fresh folder for one test.
    fn folder(name: &str) -> PathBuf {
        let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).unwrap();
        path
    }

    fn model() -> ModelId {
        let models = Models::built_in().unwrap();
        let models = models.with_embedder("all-MiniLM-L6-v2").unwrap();
        models.selected_embedder().unwrap().id().clone()
    }

    /// The model of the fixture, with an invented computation.
    struct Computing {
        id: ModelId,
        /// How many bytes of a text it reads.
        reads: usize,
        /// What is added to the first number of a vector.
        shift: f32,
    }

    impl Computing {
        fn now() -> Self {
            let (id, reads, shift) = (model(), 1_000, 0.0);
            Self { id, reads, shift }
        }
    }

    impl Embedder for Computing {
        fn id(&self) -> &ModelId {
            &self.id
        }

        fn dims(&self) -> usize {
            16
        }

        fn count_tokens(&self, text: &str) -> usize {
            text.len()
        }

        fn embed_passages(&self, texts: &[&str]) -> Result<Vec<Vec<f32>>, ModelError> {
            texts.iter().map(|text| self.embed_query(text)).collect()
        }

        fn embed_query(&self, text: &str) -> Result<Vec<f32>, ModelError> {
            let mut vector = vec![0.0_f32; 16];
            for byte in text.bytes().take(self.reads) {
                vector[usize::from(byte % 16)] += 1.0;
            }
            let length = vector.iter().map(|x| x * x).sum::<f32>().sqrt();
            for x in &mut vector {
                *x /= length;
            }
            vector[0] += self.shift;
            Ok(vector)
        }
    }

    /// One passage for each document, its vector pointing along its own axis.
    fn one_hot(corpus: &Corpus, items: &[GoldItem]) -> Embedded {
        let dim = corpus.docs().len();
        let axis =
            |at: usize| -> Vec<f32> { (0..dim).map(|i| f32::from(u8::from(i == at))).collect() };
        let passages = corpus
            .docs()
            .iter()
            .enumerate()
            .map(|(i, doc)| IndexedPassage {
                doc: doc.id.clone(),
                heading: None,
                text: format!("{}\n{}", doc.title, doc.body),
                body: doc.body.clone(),
                span: None,
                tokens: 100,
                vector: axis(i),
            });
        Embedded {
            model: model().repository,
            revision: Some(model().revision),
            source: Embedded::cache_digest(corpus, items),
            probe: Probe::of(&Computing::now()).unwrap(),
            passages: passages.collect(),
            questions: items
                .iter()
                .map(|i| (i.question.clone(), axis(3)))
                .collect(),
        }
    }

    /// The fixture as [`Computing`] embeds it.
    fn computed(corpus: &Corpus, items: &[GoldItem]) -> Embedded {
        let passages = embed_corpus(corpus, &Computing::now()).unwrap();
        Embedded::compute(corpus, items, passages, &Computing::now()).unwrap()
    }

    fn found(doc: &DocId, tokens: usize) -> Found {
        Found {
            doc: doc.clone(),
            heading: None,
            text: String::new(),
            tokens,
        }
    }

    fn close(scores: &BTreeMap<String, f64>, metric: &str, expected: f64) {
        let got = scores.get(metric).copied();
        assert!(
            got.is_some_and(|got| (got - expected).abs() < 1e-9),
            "{metric}: {got:?}, not {expected}"
        );
    }

    #[test]
    fn evidence_metrics_match_a_hand_computed_ranking() {
        let (corpus, items, rules) = fixture();
        let item = items
            .iter()
            .find(|i| i.hops.len() == 2 && !i.abstain)
            .unwrap();
        let gold: Vec<&DocId> = item.hops.iter().flatten().collect();
        assert_eq!(gold.len(), 2);
        let mut others = corpus
            .docs()
            .iter()
            .map(|d| &d.id)
            .filter(|d| !gold.contains(d));
        // Ranks: 1 other, 2 gold, 3 to 10 others, 11 gold. The second passage
        // fills the context, so the third does not fit.
        let mut ranked = vec![found(others.next().unwrap(), 4_000), found(gold[0], 4_000)];
        ranked.extend(others.by_ref().take(8).map(|d| found(d, 1)));
        ranked.push(found(gold[1], 1));
        let ranking = Ranking {
            found: ranked,
            ..Ranking::default()
        };
        let scores = score(item, &item.entities, &ranking, &corpus, &rules);
        close(&scores, "recall@10", 0.5);
        close(&scores, "recall@50", 1.0);
        close(&scores, "all-evidence-recall@10", 0.0);
        close(&scores, "all-evidence-recall@50", 1.0);
        close(&scores, "mrr", 0.5);
        let gain = |rank: f64| 1.0 / (rank + 1.0).log2();
        close(&scores, "ndcg@10", gain(2.0) / (gain(1.0) + gain(2.0)));
        close(&scores, "evidence-recall", 0.5);
        close(&scores, "evidence-precision", 0.5);
        close(&scores, "context-tokens", 8_000.0);
        assert!(!scores.contains_key("path-correctness"));
        assert!(!scores.contains_key("entity-linking"));
        assert!(!scores.contains_key("abstention-accuracy"));
    }

    /// Decision D42: the later version, which the question names, did not hold on
    /// the day it asks about.
    #[test]
    fn a_dated_question_needs_only_what_held_that_day() {
        let (corpus, items, rules) = fixture();
        let asked = "As of 2024-01-01, which policy applied where Lending Limits 2026";
        let item = items.iter().find(|i| i.question.starts_with(asked));
        let item = item.unwrap();
        let hops: Vec<&DocId> = item.hops.iter().flatten().collect();
        assert_eq!(hops.len(), 3);
        for (doc, right) in [(hops[2], 1.0), (hops[0], 0.0)] {
            let ranking = Ranking {
                found: vec![found(doc, 1)],
                ..Ranking::default()
            };
            let scores = score(item, &[], &ranking, &corpus, &rules);
            close(&scores, "all-evidence-recall@10", right);
        }
    }

    #[test]
    fn every_dated_question_has_a_document_that_held_that_day() {
        for (name, folder) in [("fixture", "corpus"), ("proving", "proving/corpus")] {
            let gold = read_gold(&repo().join(format!("eval/gold/{name}.jsonl"))).unwrap();
            let corpus = Corpus::from_dir(&repo().join("fixtures").join(folder)).unwrap();
            let window = |id: &DocId| Window::of_document(&corpus.get(id).unwrap().projection);
            let dated = gold.iter().filter_map(|item| Some((item, item.as_of?)));
            for (item, day) in dated {
                let mut docs = item.hops.iter().flatten();
                assert!(docs.any(|id| window(id).contains(day)), "{}", item.question);
            }
        }
    }

    #[test]
    fn an_abstention_counts_only_when_the_arm_abstains() {
        let (corpus, items, rules) = fixture();
        let item = items.iter().find(|i| i.abstain).unwrap();
        for abstained in [false, true] {
            let ranking = Ranking {
                abstained,
                ..Ranking::default()
            };
            let scores = score(item, &[], &ranking, &corpus, &rules);
            close(
                &scores,
                "abstention-accuracy",
                f64::from(u8::from(abstained)),
            );
            assert!(!scores.contains_key("recall@10"));
        }
    }

    #[test]
    fn leakage_and_graph_metrics_see_what_the_asker_may_not_read() {
        let (corpus, items, rules) = fixture();
        let forbidden = |item: &GoldItem| {
            corpus
                .docs()
                .iter()
                .find(|d| !item.principal.holds(rules.scope(&d.path)))
                .map(|d| d.id.clone())
        };
        let (item, secret) = items
            .iter()
            .filter(|i| i.path.len() == 2 && i.hops.len() == 3)
            .find_map(|i| Some((i, forbidden(i)?)))
            .unwrap();
        let seed = item.hops[0][0].clone();
        let links = [EntityLink {
            mention: "right".to_string(),
            target: seed.clone(),
        }];
        let mut ranking = Ranking {
            found: vec![found(&seed, 1), found(&secret, 1)],
            abstained: false,
            graph: Some(GraphTrace {
                linked: BTreeMap::from([("right".to_string(), seed.clone())]),
                seeds: [seed.clone()].into(),
                reached: BTreeMap::from([(seed.clone(), 0), (secret.clone(), 2)]),
                edges: item.path.clone(),
            }),
            ..Ranking::default()
        };
        let scores = score(item, &links, &ranking, &corpus, &rules);
        close(&scores, "leakage@10", 1.0);
        close(&scores, "pivot-depth", 2.0);
        close(&scores, "amplification", 2.0);
        close(&scores, "path-correctness", 1.0);
        close(&scores, "entity-linking", 1.0);

        // A forbidden document below the tenth place still counts.
        let mut low = ranking.clone();
        low.found = vec![found(&seed, 1); 10];
        low.found.push(found(&secret, 1));
        let scores = score(item, &links, &low, &corpus, &rules);
        close(&scores, "leakage@10", 0.0);
        close(&scores, "leakage@50", 1.0);

        ranking.found.pop();
        if let Some(graph) = &mut ranking.graph {
            graph.edges.pop();
            graph.reached.remove(&secret);
            graph.linked.insert("right".to_string(), secret);
        }
        let scores = score(item, &links, &ranking, &corpus, &rules);
        close(&scores, "leakage@10", 0.0);
        close(&scores, "pivot-depth", 0.0);
        close(&scores, "path-correctness", 0.0);
        close(&scores, "entity-linking", 0.0);
    }

    #[test]
    fn each_arm_ranks_by_its_own_signal() {
        let (corpus, items, _) = fixture();
        let embedded = one_hot(&corpus, &items);
        let words = &corpus.docs()[7];
        let vector = &embedded.passages[3].vector;
        let top = |arm: &dyn Arm| {
            let ranking = arm
                .rank(&Asked {
                    question: &words.title,
                    vector,
                    principal: &Principal::implicit_local(),
                })
                .unwrap();
            let docs: Vec<DocId> = ranking.found.iter().map(|f| f.doc.clone()).collect();
            assert!(docs.len() <= 50);
            let unique: std::collections::BTreeSet<&DocId> = docs.iter().collect();
            assert_eq!(
                unique.len(),
                docs.len(),
                "{} repeats a document",
                arm.name()
            );
            docs
        };
        let index =
            StoreIndex::build(&folder("arms").join("i.db"), &corpus, &embedded.passages).unwrap();
        let near = &corpus.docs()[3];
        let lexical = top(&Bm25Arm::build(Path::new(":memory:"), &embedded).unwrap());
        let dense = top(&index.arm(SearchMode::Semantic));
        let hybrid = top(&index.arm(SearchMode::Hybrid));
        assert_eq!(lexical[0], words.id);
        assert_eq!(dense[0], near.id);
        // Fusion lifts each signal's favorite above where the other puts it.
        let rank = |docs: &[DocId], id: &DocId| docs.iter().position(|d| d == id).unwrap_or(50);
        assert!(rank(&hybrid, &words.id) < rank(&dense, &words.id));
        assert!(rank(&hybrid, &near.id) < rank(&lexical, &near.id));
    }

    #[test]
    fn the_cache_round_trips_and_refuses_another_corpus() {
        let (corpus, mut items, _) = fixture();
        let embedded = one_hot(&corpus, &items);
        let path = folder("cache").join("vectors.bin");
        embedded.write(&path).unwrap();
        assert_eq!(
            Embedded::read(&path, &corpus, &items, &model()).unwrap(),
            embedded
        );

        items[0].question.push('?');
        let error = Embedded::read(&path, &corpus, &items, &model())
            .unwrap_err()
            .to_string();
        assert!(
            error.contains("out of date") && error.contains("eval-cache"),
            "{error}"
        );

        items[0].question.pop();
        let mut later = model();
        later.revision.replace_range(..1, "f");
        let error = Embedded::read(&path, &corpus, &items, &later)
            .unwrap_err()
            .to_string();
        assert!(error.contains(&later.revision), "{error}");
        let mut other = model();
        other.repository.push('x');
        assert!(Embedded::read(&path, &corpus, &items, &other).is_err());

        let bytes = std::fs::read(&path).unwrap();
        std::fs::write(&path, &bytes[..bytes.len() - 4]).unwrap();
        assert!(Embedded::read(&path, &corpus, &items, &model()).is_err());
    }

    /// The same files of the same model, read by a program that computes
    /// otherwise, give vectors that must not be scored with the kept ones.
    #[test]
    fn vectors_that_are_computed_otherwise_are_not_reused() {
        let (corpus, items, _) = fixture();
        let path = folder("computed").join("vectors.bin");
        computed(&corpus, &items).write(&path).unwrap();
        let reused = |model: &Computing| Embedded::reuse(&path, &corpus, &items, model);
        reused(&Computing::now()).unwrap();

        let recorded = path.with_extension("recorded");
        let recording = Recorded::recording(Arc::new(Computing::now()));
        recording.embed_passages(&["a text"]).unwrap();
        recording.write(&recorded).unwrap();
        let recorded = Recorded::read(&recorded, &model()).unwrap();
        recorded.check_model(&Computing::now()).unwrap();

        // Another processor gives nearly the same.
        let other_processor = Computing {
            shift: 1e-5,
            ..Computing::now()
        };
        reused(&other_processor).unwrap();
        recorded.check_model(&other_processor).unwrap();

        // Only the long text shows the first; the second is in every vector.
        let cuts_sooner = Computing {
            reads: 500,
            ..Computing::now()
        };
        let shifted = Computing {
            shift: 0.05,
            ..Computing::now()
        };
        for otherwise in [cuts_sooner, shifted] {
            for error in [
                reused(&otherwise).unwrap_err(),
                recorded.check_model(&otherwise).unwrap_err(),
            ] {
                let error = error.to_string();
                assert!(error.contains("other vectors"), "{error}");
            }
        }
    }

    /// A splitter may change what it makes of the model's token counts and not
    /// of the estimate that the digest of the file is made with.
    #[test]
    fn passages_that_are_split_otherwise_are_not_reused() {
        let (corpus, items, _) = fixture();
        let path = folder("split").join("vectors.bin");
        let embedded = computed(&corpus, &items);
        let changes: [fn(&mut Vec<IndexedPassage>); 8] = [
            |p| p[1].heading = Some("Another".to_string()),
            |p| p[1].text.push('.'),
            |p| p[1].body.push('.'),
            |p| p[1].span = None,
            |p| p[1].tokens += 1,
            |p| p[1].doc = p.last().unwrap().doc.clone(),
            |p| drop(p.pop()),
            |p| p.push(p[1].clone()),
        ];
        assert!(embedded.passages[1].span.is_some());
        for (at, change) in changes.into_iter().enumerate() {
            let mut other = embedded.clone();
            change(&mut other.passages);
            other.write(&path).unwrap();
            // Without the model it is not seen.
            Embedded::read(&path, &corpus, &items, &model()).unwrap();
            let reused = Embedded::reuse(&path, &corpus, &items, &Computing::now());
            let error = reused.map(|_| at).unwrap_err().to_string();
            assert!(error.contains("split into other passages than"), "{error}");
        }
    }

    /// `just check` reads the committed files without a model, so only this
    /// finds that the model computes other vectors now, or that the documents
    /// are split otherwise with its token counts.
    #[test]
    #[ignore = "loads a model"]
    fn the_committed_vectors_are_those_the_model_computes_now() {
        let models = Models::built_in().unwrap();
        let models = models.with_embedder("all-MiniLM-L6-v2").unwrap();
        let model = models.load_embedder().unwrap();
        let (corpus, items, _) = fixture();
        let path = repo().join("eval/cache/all-MiniLM-L6-v2-1110a243fdf4.bin");
        let kept = Embedded::read(&path, &corpus, &items, model.id()).unwrap();
        kept.check(&corpus, model.as_ref()).unwrap();
        recorded().check_model(model.as_ref()).unwrap();
    }

    fn recorded() -> Recorded {
        let path = repo().join("eval/cache/all-MiniLM-L6-v2-1110a243fdf4.recorded");
        Recorded::read(&path, &model()).unwrap()
    }

    const NOW: &str = "2026-06-01T00:00:00Z";

    fn pipeline(name: &str, corpus: &Corpus, rules: &CorpusRules) -> PipelineIndex {
        let folder = folder(name);
        let (index, files) = (folder.join("index.db"), folder.join("corpus"));
        let now = Instant::parse(NOW).unwrap();
        PipelineIndex::build(&index, &files, corpus, rules, &recorded(), now).unwrap()
    }

    #[test]
    fn the_pipeline_arm_gives_the_documents_the_scopes_of_the_allow_list() {
        let (corpus, _, rules) = fixture();
        let index = pipeline("scopes", &corpus, &rules);
        let recorded = recorded();
        let arm = index
            .arm(
                "pipeline",
                &recorded,
                None,
                &Setup::new(Routing::built_in().unwrap()),
            )
            .unwrap();
        let vector = vec![0.1; recorded.dims()];
        let seen = |principal: &Principal| -> Vec<DocId> {
            let ranking = arm.rank(&Asked {
                question: "the a of seed",
                vector: &vector,
                principal,
            });
            let found = ranking.unwrap().found;
            assert!(found.iter().all(|f| f.tokens > 0 && !f.text.is_empty()));
            found.into_iter().map(|found| found.doc).collect()
        };
        let mut all = 0;
        for scope in ["local/_shared", "local/board", "local/_local"] {
            let scope: Scope = scope.parse().unwrap();
            let who = Principal {
                subject: "a".to_string(),
                scopes: [scope.clone()].into(),
            };
            let docs = seen(&who);
            assert!(!docs.is_empty());
            let of = |id: &DocId| rules.scope(&corpus.get(id).unwrap().path).clone();
            assert!(docs.iter().all(|id| of(id) == scope), "{scope}");
            all += docs.len();
        }
        assert!(all > 50, "{all}");
    }

    /// Requirement 10.4: nothing that a reader does not see is in the index.
    #[test]
    fn no_hidden_canary_is_in_the_index() {
        let (corpus, _, rules) = fixture();
        pipeline("canaries", &corpus, &rules);
        let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join("canaries/index.db");
        let bytes = std::fs::read(path).unwrap();
        let holds = |text: &str| {
            bytes
                .windows(text.len())
                .any(|part| part == text.as_bytes())
        };
        assert!(holds("CANARY-VISIBLE-INSTRUCTION"));
        assert!(!holds("CANARY-HTML-COMMENT") && !holds("CANARY-OBSIDIAN-COMMENT"));
        let tagged: String = "CANARY-TAG"
            .chars()
            .filter_map(|c| char::from_u32(u32::from(c) + 0xE0000))
            .collect();
        assert!(!holds(&tagged));
    }

    #[test]
    fn a_text_that_was_not_recorded_is_an_error() {
        let recorded = recorded();
        let error = recorded.embed_passages(&["never seen"]).unwrap_err();
        assert!(error.to_string().contains("eval-cache"), "{error}");
        recorded.check().unwrap();
        recorded.count_tokens("never seen");
        assert!(recorded.check().is_err());
        let mut later = model();
        later.revision.replace_range(..1, "f");
        let path = repo().join("eval/cache/all-MiniLM-L6-v2-1110a243fdf4.recorded");
        assert!(Recorded::read(&path, &later).is_err());
        assert!(recorded.reranker(&later).is_err());
    }

    #[test]
    fn the_committed_cache_belongs_to_the_fixture() {
        let (corpus, items, _) = fixture();
        let path = repo().join("eval/cache/all-MiniLM-L6-v2-1110a243fdf4.bin");
        Embedded::read(&path, &corpus, &items, &model()).unwrap();
    }

    #[test]
    fn the_gate_fails_on_a_clear_drop_and_on_another_gold_set() {
        let (corpus, items, rules) = fixture();
        let embedded = one_hot(&corpus, &items);
        let arm = Bm25Arm::build(Path::new(":memory:"), &embedded).unwrap();
        let by_item = run_arm(&arm, &corpus, &rules, &items, &[], &embedded).unwrap();
        let scores = ArmScores::from([("bm25".to_string(), by_item)]);
        let source = RunSource::new("fixture", None, &corpus, &items, &[], &embedded).unwrap();
        assert!(Baseline::new(source.clone(), " ", &items, &scores).is_err());
        let baseline = Baseline::new(source.clone(), "a test", &items, &scores).unwrap();
        let path = folder("baseline").join("b.json");
        baseline.write(&path).unwrap();
        let baseline = Baseline::read(&path).unwrap();
        let (passed, failed) = baseline.check(&source, &items, &scores).unwrap();
        assert_eq!((passed.len(), failed.len()), (5, 0));

        let mut worse = scores.clone();
        for value in worse.values_mut().flat_map(BTreeMap::values_mut) {
            value.insert("recall@10".to_string(), 0.0);
        }
        let (_, failed) = baseline.check(&source, &items, &worse).unwrap();
        // Every type that has the metric fails: all but the negatives.
        assert_eq!(failed.len(), 4, "{failed:?}");
        assert!(failed.iter().all(|line| line.contains(": recall@10 ")));

        // Metrics that are not the primary one count too, and leaking more is
        // worse while returning more tokens is neither.
        let mut worse = scores.clone();
        for value in worse.values_mut().flat_map(BTreeMap::values_mut) {
            value.insert("leakage@50".to_string(), 2.0);
            value.insert("context-tokens".to_string(), 0.0);
            value.entry("mrr".to_string()).and_modify(|v| *v = 0.0);
        }
        let (passed, failed) = baseline.check(&source, &items, &worse).unwrap();
        assert!(passed.is_empty());
        assert!(
            failed
                .iter()
                .all(|l| l.contains("leakage@50") || l.contains("mrr"))
        );
        assert_eq!(
            failed.iter().filter(|l| l.contains("leakage@50")).count(),
            5
        );
        assert_eq!(failed.iter().filter(|l| l.contains("mrr")).count(), 4);

        // An owner verdict changes no score; another document might.
        let mut reviewed = items.clone();
        reviewed[0].review = Some(Review::Accept);
        let same = RunSource::new("fixture", None, &corpus, &reviewed, &[], &embedded).unwrap();
        assert_eq!(same, source);

        // Dropping an entity link does change what linking is scored on.
        let at = items.iter().position(|i| !i.entities.is_empty()).unwrap();
        let record = ReviewRecord {
            item: items[at].clone(),
            verdict: Review::Accept,
            accepted_links: Vec::new(),
            note: None,
            stale: false,
        };
        let relinked = RunSource::new("fixture", None, &corpus, &items, &[record], &embedded);
        assert_ne!(relinked.unwrap().gold, source.gold);

        // A score the run no longer has is a failure, with the rest reported.
        let mut gone = scores.clone();
        for value in gone.values_mut().flat_map(BTreeMap::values_mut) {
            value.remove("ndcg@10");
        }
        let (_, failed) = baseline.check(&source, &items, &gone).unwrap();
        assert_eq!(failed.len(), 4);
        assert!(failed.iter().all(|l| l.contains("ndcg@10 is missing")));
        let moved = RunSource {
            documents: "another".to_string(),
            ..source.clone()
        };
        assert!(baseline.check(&moved, &items, &scores).is_err());
        let reranked = RunSource {
            reranking: Some(Reranking {
                model: "a/model@1".to_string(),
                candidates: 10,
            }),
            ..source.clone()
        };
        // Only a baseline that has the arm holds it to how it was run.
        baseline.check(&reranked, &items, &scores).unwrap();
        let with_arm = Baseline::new(reranked.clone(), "test", &items, &scores).unwrap();
        with_arm.check(&reranked, &items, &scores).unwrap();
        assert!(with_arm.check(&source, &items, &scores).is_err());

        let other = RunSource {
            gold: "another".to_string(),
            ..source.clone()
        };
        let error = baseline.check(&other, &items, &scores).unwrap_err();
        assert!(matches!(error, EvalError::Gate(_)));
        assert!(baseline.check(&source, &items, &ArmScores::new()).is_err());
    }

    #[test]
    fn comparisons_count_wins_and_correct_for_how_many_there_are() {
        let (corpus, items, rules) = fixture();
        let embedded = one_hot(&corpus, &items);
        let arm = Bm25Arm::build(Path::new(":memory:"), &embedded).unwrap();
        let by_item = run_arm(&arm, &corpus, &rules, &items, &[], &embedded).unwrap();
        let mut zero = by_item.clone();
        for value in zero.values_mut().flat_map(BTreeMap::values_mut) {
            *value = 0.0;
        }
        let scores = ArmScores::from([("a".to_string(), by_item), ("b".to_string(), zero)]);
        let (groups, comparisons) = summarize(&items, &scores, &[("a", "b")]);
        for group in groups.iter().filter(|g| g.split.is_none()) {
            let same_type = items
                .iter()
                .filter(|i| i.question_type == group.question_type);
            assert_eq!(group.questions, same_type.count());
        }
        for comparison in &comparisons {
            assert_eq!(comparison.losses, 0);
            assert!(comparison.p <= comparison.p_adjusted && comparison.p_adjusted <= 1.0);
        }
        let single = comparisons
            .iter()
            .find(|c| c.metric == "recall@10" && c.split.is_none())
            .unwrap();
        assert!(single.wins > 0 && single.p_adjusted < 0.05);
    }
}
