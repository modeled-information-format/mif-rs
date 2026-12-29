//! Which merges one who asks may follow (Requirement 11.1).

#[cfg(test)]
mod merged {
    use std::collections::BTreeMap;
    use std::path::Path;

    use mif_retrieval_core::Principal;
    use mif_retrieval_store::Index;
    use rusqlite::{Connection, params};

    fn merged(index: &Index, scopes: &[&str]) -> BTreeMap<String, String> {
        let who = Principal {
            subject: "test".to_string(),
            scopes: scopes.iter().map(|scope| scope.parse().unwrap()).collect(),
        };
        index.merged(&who).unwrap()
    }

    #[test]
    fn a_merge_into_what_only_a_hidden_document_names_is_not_told() {
        let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join("merged.db");
        for suffix in ["", "-wal", "-shm"] {
            let _ = std::fs::remove_file(format!("{}{suffix}", path.display()));
        }
        let index = Index::open(&path).unwrap();
        let db = Connection::open(&path).unwrap();
        // "a" and "c" are named in the open, "b" only in a board document.
        for (doc, scope, entity) in [
            (1, "local/a", "a"),
            (2, "local/b", "b"),
            (3, "local/a", "c"),
        ] {
            let id = format!("urn:mif:00000000-0000-4000-8000-{doc:012}");
            db.execute(
                "INSERT INTO doc_meta (id, acl_scope, source, content_hash, indexed_at) \
                 VALUES (?1, ?2, ?1, 'h', '2026-01-01T00:00:00.000000Z')",
                params![id, scope],
            )
            .unwrap();
            db.execute(
                "INSERT INTO entity_mentions (doc_id, entity_urn) VALUES (?1, ?2)",
                params![id, entity],
            )
            .unwrap();
        }
        let merge = |from: &str, into: &str| {
            db.execute(
                "INSERT INTO entity_merges (merge_id, kept, merged, evidence, tier, status, \
                 proposed_at) VALUES (?1, ?2, ?1, '[]', '1', 'accepted', '2026-01-01')",
                params![from, into],
            )
            .unwrap();
        };
        let pair = |from: &str, into: &str| (from.to_string(), into.to_string());
        merge("a", "b");
        assert_eq!(merged(&index, &["local/a"]), BTreeMap::new());
        assert_eq!(
            merged(&index, &["local/a", "local/b"]),
            [pair("a", "b")].into()
        );
        // Through the hidden one to one that is in the open.
        merge("b", "c");
        assert_eq!(merged(&index, &["local/a"]), [pair("a", "c")].into());
    }
}
