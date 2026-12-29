//! Removing a document leaves nothing of it.

#[cfg(test)]
mod remove {
    use std::path::Path;

    use mif_retrieval_store::Index;
    use rusqlite::Connection;

    const GONE: &str = "urn:mif:00000000-0000-4000-8000-000000000001";
    const KEPT: &str = "urn:mif:00000000-0000-4000-8000-000000000002";

    /// One row of `doc` in every table that a document has rows in.
    fn fill(db: &Connection, doc: &str, word: &str) {
        db.execute_batch(&format!(
            "INSERT INTO doc_meta (id, acl_scope, source, content_hash, indexed_at)
               VALUES ('{doc}', 'a/b', '{word}.md', 'h', '2026-01-01');
             INSERT INTO sources VALUES ('{word}.md', '{doc}', 'h');
             INSERT INTO sections VALUES ('{doc}', 0, 'H', '{word}', 1, 2);
             INSERT INTO passages (doc_id, ord, header, body, dim, vector)
               VALUES ('{doc}', 0, 'H', '{word}', 1, x'00000000');
             INSERT INTO edges (origin_doc, origin, ord, src_id, dst_id, dst_raw, type, strength, indexed_at)
               VALUES ('{doc}', 'relationship', 0, '{doc}', '{GONE}', '/x.md', 'cites', 1, '2026-01-01');
             INSERT INTO entities VALUES ('urn:e:{word}', '{doc}', 'note', '{word}', 1, '{word}', 1, x'00000000');
             INSERT INTO aliases (alias, target, kind, source_doc)
               VALUES ('{word}', '{doc}', 'title', '{doc}');
             INSERT INTO entity_mentions VALUES ('{doc}', 'urn:e:{word}', NULL);
             INSERT INTO citations (doc_id, ord, url) VALUES ('{doc}', 0, 'https://example.com');"
        ))
        .unwrap();
    }

    #[test]
    fn every_table_is_cleared_of_the_document_and_of_no_other() {
        let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join("remove.db");
        for suffix in ["", "-wal", "-shm"] {
            let _ = std::fs::remove_file(format!("{}{suffix}", path.display()));
        }
        let mut index = Index::open(&path).unwrap();
        let db = Connection::open(&path).unwrap();
        fill(&db, GONE, "gone");
        fill(&db, KEPT, "kept");
        let writer = index.writer().unwrap();
        writer.remove_doc(&GONE.parse().unwrap()).unwrap();
        writer.commit().unwrap();
        index.check().unwrap();

        // Whatever the table and column, so that a table added later counts.
        let tables: Vec<(String, String)> = db
            .prepare(
                "SELECT t.name, c.name FROM sqlite_schema t, pragma_table_info(t.name) c \
                 WHERE t.type = 'table' AND t.sql NOT LIKE '%VIRTUAL%' AND t.name NOT LIKE '%_fts_%'",
            )
            .unwrap()
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        let count = |sql: String| db.query_row(&sql, [], |row| row.get::<_, i64>(0)).unwrap();
        for (table, column) in &tables {
            let left = count(format!(
                "SELECT count(*) FROM {table} WHERE {column} = '{GONE}' OR {column} LIKE '%gone%'"
            ));
            // The log of changes says that the document is gone, by its
            // identifier alone.
            let logged = i64::from(table == "doc_changes" && column == "doc_id");
            assert_eq!(left, logged, "{table}.{column}");
        }
        for table in [
            "doc_meta",
            "sources",
            "sections",
            "passages",
            "edges",
            "entities",
            "aliases",
            "entity_mentions",
            "citations",
        ] {
            assert_eq!(count(format!("SELECT count(*) FROM {table}")), 1, "{table}");
        }
        let hits = |word: &str| {
            count(format!(
                "SELECT count(*) FROM passage_fts WHERE passage_fts MATCH '{word}'"
            ))
        };
        assert_eq!((hits("gone"), hits("kept")), (0, 1));
        assert_eq!(
            count("SELECT count(*) FROM edges WHERE dst_id IS NULL".to_string()),
            1
        );
    }
}
