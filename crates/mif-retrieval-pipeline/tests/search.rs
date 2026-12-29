//! What a reranker and the factors do to a search.

#[cfg(test)]
mod search {
    use std::path::Path;

    use mif_retrieval_core::{Instant, Principal};
    use mif_retrieval_models::{Embedder, ModelError, ModelId, Reranker};
    use mif_retrieval_pipeline::{Factors, Found, Mode, Query, Reranked, Reranking, Searcher};
    use mif_retrieval_store::Index;
    use rusqlite::Connection;

    fn model() -> ModelId {
        ModelId {
            repository: "a/b".to_string(),
            revision: "0".repeat(40),
        }
    }

    /// The same vector for every question.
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

    /// Scores a passage by the number it ends with, in tenths.
    struct Last(ModelId);

    impl Reranker for Last {
        fn id(&self) -> &ModelId {
            &self.0
        }
        fn score(&self, question: &str, passages: &[&str]) -> Result<Vec<f32>, ModelError> {
            let tenths = |text: &&str| {
                let digit = text.chars().last().and_then(|c| c.to_digit(10));
                digit
                    .and_then(|digit| u8::try_from(digit).ok())
                    .map(|digit| f32::from(digit) / 10.0)
                    .ok_or_else(|| ModelError::Config("no number".to_string()))
            };
            if question == "fail" {
                return Err(ModelError::Config("broken".to_string()));
            }
            passages.iter().map(tenths).collect()
        }
    }

    /// Four documents, in the order of their numbers without a reranker.
    fn index(name: &str) -> Index {
        let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("rerank-{name}.db"));
        for suffix in ["", "-wal", "-shm"] {
            let _ = std::fs::remove_file(format!("{}{suffix}", path.display()));
        }
        let index = Index::open(&path).unwrap();
        let db = Connection::open(&path).unwrap();
        for (key, value) in [
            ("embedder", model().repository),
            ("embedder_revision", model().revision),
            ("dims", "2".to_string()),
        ] {
            db.execute("INSERT INTO index_meta VALUES (?1, ?2)", [key, &value])
                .unwrap();
        }
        let docs = [
            (
                "passage 1",
                0.1_f32,
                "verified",
                "2020-01-01T00:00:00.000000Z",
            ),
            ("passage 3", 0.2, "uncertain", "2020-01-01T00:00:00.000000Z"),
            ("passage 2", 0.3, "verified", "2026-01-01T00:00:00.000000Z"),
            ("passage 9", 0.4, "verified", "2026-01-01T00:00:00.000000Z"),
        ];
        for (number, (body, away, trust, created)) in (1..).zip(docs) {
            let id = format!("urn:mif:00000000-0000-4000-8000-00000000000{number}");
            db.execute(
                "INSERT INTO doc_meta (id, acl_scope, source, trust_level, created, decay_model, \
                 half_life, content_hash, indexed_at) \
                 VALUES (?1, 'local/_local', ?1, ?2, ?3, 'exponential', 'P30D', 'h', ?3)",
                [&id, trust, created],
            )
            .unwrap();
            let vector: Vec<u8> = [1.0_f32, away]
                .iter()
                .flat_map(|x| x.to_le_bytes())
                .collect();
            db.execute(
                "INSERT INTO passages (doc_id, ord, header, body, dim, vector) \
                 VALUES (?1, 0, '', ?2, 2, ?3)",
                rusqlite::params![id, body, vector],
            )
            .unwrap();
        }
        index
    }

    fn search(index: &Index, question: &str, with: Option<&Reranking>, factors: Factors) -> Found {
        let embedder = Fixed(model());
        let searcher = Searcher::new(index, &embedder)
            .unwrap()
            .with_reranking(with)
            .with_factors(factors);
        let query = Query {
            text: question.to_string(),
            // Where the factors are the caller's and not the routing's.
            mode: Mode::Hybrid,
            ..Query::default()
        };
        let now = Instant::parse("2026-01-01").unwrap();
        searcher
            .search(&query, &Principal::implicit_local(), now)
            .unwrap()
    }

    fn order(found: &Found) -> String {
        let last = |id: &str| id.chars().last();
        found
            .documents
            .iter()
            .filter_map(|c| last(c.doc.as_str()))
            .collect()
    }

    #[test]
    fn only_the_candidates_change_places() {
        let index = index("order");
        let reranking = Reranking::new(Box::new(Last(model())), 3);
        let plain = search(&index, "what", None, Factors::default());
        assert_eq!(
            (order(&plain).as_str(), &plain.reranked),
            ("1234", &Reranked::Off)
        );
        // The fourth would score best, and is not asked about.
        let reranked = search(&index, "what", Some(&reranking), Factors::default());
        assert_eq!(order(&reranked), "2314");
        assert_eq!(reranked.reranked, Reranked::Yes);
    }

    #[test]
    fn a_candidate_of_no_worth_stays_ahead_of_what_was_not_reranked() {
        /// Finds that nothing answers the question.
        struct Nothing(ModelId);
        impl Reranker for Nothing {
            fn id(&self) -> &ModelId {
                &self.0
            }
            fn score(&self, _: &str, passages: &[&str]) -> Result<Vec<f32>, ModelError> {
                Ok(vec![0.0; passages.len()])
            }
        }
        let index = index("nothing");
        let reranking = Reranking::new(Box::new(Nothing(model())), 3);
        let found = search(&index, "what", Some(&reranking), Factors::default());
        assert_eq!(order(&found), "1234");
        assert!(found.documents[3].score > found.documents[2].score);
    }

    #[test]
    fn a_failing_reranker_costs_the_order_and_not_the_answer() {
        let index = index("failing");
        let reranking = Reranking::new(Box::new(Last(model())), 3);
        let plain = search(&index, "fail", None, Factors::default());
        let failed = search(&index, "fail", Some(&reranking), Factors::default());
        assert_eq!(failed.documents, plain.documents);
        assert!(matches!(&failed.reranked, Reranked::Failed(why) if why.contains("broken")));
    }

    #[test]
    fn a_factor_lowers_the_score_it_is_switched_on_for() {
        let index = index("factors");
        let reranking = Reranking::new(Box::new(Last(model())), 3);
        let with = |freshness, trust| {
            let factors = Factors { freshness, trust };
            search(&index, "what", Some(&reranking), factors)
        };
        // 0.1, 0.3 * 0.3 and 0.2.
        assert_eq!(order(&with(false, true)), "3124");
        // 0.1 * 0.8, 0.3 * 0.8 and 0.2: fully decayed is still worth most.
        let fresh = with(true, false);
        assert_eq!(order(&fresh), "2314");
        assert!((fresh.documents[0].score - 0.24).abs() < 1e-6);
        // Without a reranker they count in the fused score.
        let trust = Factors {
            freshness: false,
            trust: true,
        };
        assert_eq!(order(&search(&index, "what", None, trust)), "1342");
    }
}
