//! Each part of a query reaches the filter it is for.

#[cfg(test)]
mod filters {
    use std::path::Path;

    use mif_retrieval_core::{Instant, Principal};
    use mif_retrieval_models::{Embedder, ModelError, ModelId};
    use mif_retrieval_pipeline::{Query, Searcher};
    use mif_retrieval_store::Index;
    use rusqlite::Connection;

    /// The same vector for every text.
    struct Fixed(ModelId);

    impl Embedder for Fixed {
        fn id(&self) -> &ModelId {
            &self.0
        }
        fn dims(&self) -> usize {
            1
        }
        fn count_tokens(&self, text: &str) -> usize {
            text.len()
        }
        fn embed_passages(&self, texts: &[&str]) -> Result<Vec<Vec<f32>>, ModelError> {
            texts.iter().map(|text| self.embed_query(text)).collect()
        }
        fn embed_query(&self, _: &str) -> Result<Vec<f32>, ModelError> {
            Ok(vec![1.0])
        }
    }

    /// Documents 1 to 3: one that ended in 2026, one that began then, and one
    /// of another namespace and other types.
    fn index() -> Index {
        let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join("filters.db");
        for suffix in ["", "-wal", "-shm"] {
            let _ = std::fs::remove_file(format!("{}{suffix}", path.display()));
        }
        let index = Index::open(&path).unwrap();
        Connection::open(&path)
            .unwrap()
            .execute_batch(
                "INSERT INTO index_meta VALUES ('embedder', 'a/b'), ('embedder_revision', 'c'), \
                 ('dims', '1');
                 INSERT INTO doc_meta (id, acl_scope, source, namespace, entity_type, \
                 concept_type, valid_from, valid_until, content_hash, indexed_at) VALUES
                 ('urn:mif:00000000-0000-4000-8000-000000000001', 'local/_local', '1', 'ns', \
                  'et', 'ct', NULL, '2026-02-01T00:00:00.000000Z', 'h', '2026'),
                 ('urn:mif:00000000-0000-4000-8000-000000000002', 'local/_local', '2', 'ns', \
                  'et', 'ct', '2026-02-01T00:00:00.000000Z', NULL, 'h', '2026'),
                 ('urn:mif:00000000-0000-4000-8000-000000000003', 'local/_local', '3', 'other', \
                  'other', 'other', NULL, NULL, 'h', '2026');
                 INSERT INTO passages (doc_id, ord, header, body, dim, vector) \
                 SELECT id, 0, '', 'text', 1, x'0000803f' FROM doc_meta;",
            )
            .unwrap();
        index
    }

    #[test]
    fn each_part_of_a_query_reaches_its_filter() {
        let index = index();
        let embedder = Fixed(ModelId {
            repository: "a/b".to_string(),
            revision: "c".to_string(),
        });
        let searcher = Searcher::new(&index, &embedder).unwrap();
        let now = Instant::parse("2026-12-16").unwrap();
        let found = |query: Query| -> String {
            let found = searcher.search(&query, &Principal::implicit_local(), now);
            let mut numbers: Vec<char> = found
                .unwrap()
                .documents
                .iter()
                .filter_map(|candidate| candidate.doc.as_str().chars().last())
                .collect();
            numbers.sort_unstable();
            numbers.into_iter().collect()
        };
        let query = |text: &str| Query {
            text: text.to_string(),
            ..Query::default()
        };
        let list = |value: &str| vec![value.to_string()];

        assert_eq!(found(query("text")), "23");
        assert_eq!(
            found(query("which text held on 2026-01-15 when asked")),
            "13"
        );
        assert_eq!(
            found(Query {
                as_of: Some(Instant::parse("2026-01-15").unwrap()),
                ..query("text of 2026-03-01")
            }),
            "13"
        );
        assert_eq!(
            found(Query {
                include_expired: true,
                ..query("text")
            }),
            "123"
        );
        assert_eq!(
            found(Query {
                namespaces: list("ns"),
                ..query("text")
            }),
            "2"
        );
        assert_eq!(
            found(Query {
                entity_types: list("et"),
                ..query("text")
            }),
            "2"
        );
        assert_eq!(
            found(Query {
                concept_types: list("ct"),
                ..query("text")
            }),
            "2"
        );
    }
}
