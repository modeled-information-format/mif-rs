//! Creating, reopening, and refusing index files, and keeping full-text search
//! in step with the rows.

#[cfg(test)]
mod schema {
    use std::path::{Path, PathBuf};

    use mif_problem::ToProblem;
    use mif_retrieval_store::{
        Index, MIGRATE_V1_SQL, MIGRATE_V2_SQL, MIGRATE_V3_SQL, SCHEMA_VERSION, StoreError,
    };
    use rusqlite::{Connection, params};

    /// A fresh folder for one test.
    fn folder(name: &str) -> PathBuf {
        let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
        if path.exists() {
            // A test that failed may have left it read-only.
            #[cfg(unix)]
            set_mode(&path, 0o755);
            std::fs::remove_dir_all(&path).unwrap();
        }
        std::fs::create_dir_all(&path).unwrap();
        path
    }

    #[cfg(unix)]
    fn set_mode(path: &Path, mode: u32) {
        let mode = std::os::unix::fs::PermissionsExt::from_mode(mode);
        std::fs::set_permissions(path, mode).unwrap();
    }

    fn add_passage(db: &Connection, doc: &str, ord: i64, body: &str) {
        db.execute(
            "INSERT INTO passages (doc_id, ord, header, body, dim, vector) \
             VALUES (?1, ?2, 'Header', ?3, 1, x'00000000')",
            params![doc, ord, body],
        )
        .unwrap();
    }

    /// The versions that eight threads opening `path` together see.
    fn open_at_once(path: &Path) -> Vec<i64> {
        let (send, versions) = std::sync::mpsc::channel();
        std::thread::scope(|scope| {
            for send in vec![send; 8] {
                let open = || Index::open(path).unwrap().schema_version();
                scope.spawn(move || send.send(open()).unwrap());
            }
        });
        versions.iter().collect()
    }

    fn matches(db: &Connection, word: &str) -> Vec<String> {
        db.prepare(
            "SELECT p.doc_id FROM passage_fts f JOIN passages p ON p.id = f.rowid \
             WHERE passage_fts MATCH ?1 ORDER BY p.id",
        )
        .unwrap()
        .query_map([word], |row| row.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap()
    }

    #[test]
    fn the_migration_is_the_schema_of_the_design() {
        let design = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../docs/retrieval/specs/graph-rag/design.md");
        let design = std::fs::read_to_string(design).unwrap();
        assert!(design.contains(&format!(
            "```sql\nPRAGMA journal_mode = WAL;\n{MIGRATE_V1_SQL}PRAGMA user_version = 1;\n```"
        )));
        assert!(design.contains(&format!(
            "```sql\n{MIGRATE_V2_SQL}PRAGMA user_version = 2;\n```"
        )));
        assert!(design.contains(&format!(
            "```sql\n{MIGRATE_V3_SQL}PRAGMA user_version = 3;\n```"
        )));
    }

    #[test]
    fn a_new_index_is_created_once_and_reopened() {
        let path = folder("create").join("i.db");
        assert_eq!(Index::open(&path).unwrap().schema_version(), SCHEMA_VERSION);
        let db = Connection::open(&path).unwrap();
        let mode: String = db
            .query_row("PRAGMA journal_mode", [], |row| row.get(0))
            .unwrap();
        assert_eq!(mode, "wal");
        add_passage(&db, "a", 0, "rowing");
        drop(db);
        let index = Index::open(&path).unwrap();
        assert_eq!(index.schema_version(), SCHEMA_VERSION);
        index.check().unwrap();
        assert_eq!(matches(&Connection::open(&path).unwrap(), "rowing"), ["a"]);
    }

    #[test]
    fn processes_that_create_the_same_index_do_not_collide() {
        for round in 0..20 {
            let path = folder(&format!("race-{round}")).join("i.db");
            assert_eq!(open_at_once(&path), [SCHEMA_VERSION; 8]);
        }
    }

    #[test]
    fn reading_never_creates_or_changes_a_file() {
        let dir = folder("read");
        let path = dir.join("i.db");
        assert!(matches!(
            Index::open_read_only(&path),
            Err(StoreError::Open { .. })
        ));
        assert!(!path.exists());
        drop(Index::open(&path).unwrap());
        let index = Index::open_read_only(&path).unwrap();
        assert_eq!(index.schema_version(), SCHEMA_VERSION);
        assert!(index.check().is_err());
    }

    /// On Unix only: Windows has no folder mode that keeps a file from being
    /// made, and no `?` in a name.
    #[cfg(unix)]
    #[test]
    fn a_file_that_cannot_be_written_opens_as_it_is() {
        // The folder too, as on a read-only mount, then the file alone.
        for mode in [0o555, 0o755] {
            // The name holds what a URI would take as its own.
            let dir = folder(&format!("read only #{mode}?100%25"));
            let path = dir.join("i.db");
            drop(Index::open(&path).unwrap());
            assert!(!dir.join("i.db-wal").exists() && !dir.join("i.db-shm").exists());
            set_mode(&path, 0o444);
            set_mode(&dir, mode);
            for open in [Index::open, Index::open_read_only] {
                let index = open(&path).unwrap();
                assert_eq!(index.schema_version(), SCHEMA_VERSION);
            }
            set_mode(&dir, 0o755);
        }
    }

    /// On Unix only, for the same reason.
    #[cfg(unix)]
    #[test]
    fn unmerged_writes_in_a_read_only_folder_are_never_ignored() {
        let path = folder("wal-source").join("i.db");
        drop(Index::open(&path).unwrap());
        let db = Connection::open(&path).unwrap();
        add_passage(&db, "a", 0, "rowing");
        let dir = folder("wal-copy");
        for name in ["i.db", "i.db-wal"] {
            std::fs::copy(path.with_file_name(name), dir.join(name)).unwrap();
        }
        set_mode(&dir, 0o555);
        for open in [Index::open, Index::open_read_only] {
            assert!(matches!(
                open(&dir.join("i.db")),
                Err(StoreError::Open { .. })
            ));
        }
        set_mode(&dir, 0o755);
    }

    #[test]
    fn a_truncated_index_is_reported_as_damaged() {
        let path = folder("truncated").join("i.db");
        drop(Index::open(&path).unwrap());
        let db = Connection::open(&path).unwrap();
        for ord in 0..500 {
            add_passage(&db, "a", ord, &"rowing ".repeat(50));
        }
        drop(db);
        let file = std::fs::File::options().write(true).open(&path).unwrap();
        file.set_len(file.metadata().unwrap().len() / 2).unwrap();
        let result = Index::open(&path).and_then(|index| index.check());
        assert!(matches!(result, Err(StoreError::Damaged(_))), "{result:?}");
    }

    /// Development builds had this table in version 1.
    #[test]
    fn an_index_of_version_1_that_has_entity_types_is_migrated() {
        let path = folder("v1-types").join("i.db");
        let db = Connection::open(&path).unwrap();
        db.execute_batch(MIGRATE_V1_SQL).unwrap();
        db.execute_batch("CREATE TABLE entity_types (name TEXT);")
            .unwrap();
        db.pragma_update(None, "user_version", 1).unwrap();
        drop(db);
        let index = Index::open(&path).unwrap();
        assert_eq!(index.schema_version(), SCHEMA_VERSION);
    }

    /// An index of version 1 keeps its documents, and gets the tables of names
    /// that version 2 has.
    #[test]
    fn an_index_of_version_1_gets_the_new_tables_of_names() {
        let path = folder("v1").join("i.db");
        let db = Connection::open(&path).unwrap();
        db.execute_batch(MIGRATE_V1_SQL).unwrap();
        db.pragma_update(None, "user_version", 1).unwrap();
        db.execute_batch(
            "INSERT INTO entities VALUES ('urn:mif:entity:a:b', 'a', 'B', 'd');
             INSERT INTO aliases (alias, target, kind) VALUES ('B', 'urn:mif:entity:a:b', 'name');",
        )
        .unwrap();
        add_passage(&db, "d", 0, "rowing");
        drop(db);
        let mut index = Index::open(&path).unwrap();
        assert_eq!(index.schema_version(), SCHEMA_VERSION);
        let writer = index.writer().unwrap();
        assert!(writer.entities().unwrap().is_empty());
        assert!(writer.aliases().unwrap().is_empty());
        assert!(writer.entity_types().unwrap().is_empty());
        drop(writer);
        assert_eq!(matches(&Connection::open(&path).unwrap(), "rowing"), ["d"]);
    }

    #[test]
    fn a_newer_index_is_refused_naming_both_versions() {
        let path = folder("newer").join("i.db");
        drop(Index::open(&path).unwrap());
        let db = Connection::open(&path).unwrap();
        db.pragma_update(None, "user_version", 7).unwrap();
        drop(db);
        for open in [Index::open, Index::open_read_only] {
            let problem = open(&path).unwrap_err().to_problem();
            let text = serde_json::to_string(&problem).unwrap();
            assert!(
                text.contains("mif-retrieval-store-schema-too-new"),
                "{text}"
            );
            assert!(
                text.contains("version 7") && text.contains("version 3"),
                "{text}"
            );
        }
    }

    #[test]
    fn another_programs_file_is_refused_and_left_alone() {
        let dir = folder("foreign");
        for version in [0, 1, 2, 3] {
            let path = dir.join(format!("{version}.db"));
            let db = Connection::open(&path).unwrap();
            db.execute_batch("CREATE TABLE vectors (id TEXT)").unwrap();
            db.pragma_update(None, "user_version", version).unwrap();
            drop(db);
            let before = std::fs::read(&path).unwrap();
            for open in [Index::open, Index::open_read_only] {
                assert!(matches!(open(&path), Err(StoreError::NotAnIndex { .. })));
            }
            assert_eq!(std::fs::read(&path).unwrap(), before);
        }
        let text = dir.join("notes.md");
        std::fs::write(&text, "# Notes\n".repeat(200)).unwrap();
        assert!(matches!(
            Index::open(&text),
            Err(StoreError::NotAnIndex { .. })
        ));
    }

    #[test]
    fn full_text_search_follows_every_change() {
        let path = folder("fts").join("i.db");
        let index = Index::open(&path).unwrap();
        let db = Connection::open(&path).unwrap();
        for (ord, (doc, body)) in (0..).zip([("a", "rowing"), ("b", "sailing"), ("c", "rowing")]) {
            add_passage(&db, doc, ord, body);
        }
        db.execute_batch(
            "INSERT INTO aliases (alias, target, kind) VALUES ('Old Pier', 'x', 'title'), \
             ('Quay', 'y', 'title');",
        )
        .unwrap();
        assert_eq!(matches(&db, "rowing"), ["a", "c"]);
        db.execute_batch(
            "DELETE FROM passages WHERE doc_id = 'a'; \
             UPDATE passages SET body = 'rowing' WHERE doc_id = 'b'; \
             DELETE FROM aliases WHERE alias = 'Old Pier'; \
             UPDATE aliases SET alias = 'Dock' WHERE alias = 'Quay';",
        )
        .unwrap();
        index.check().unwrap();
        db.execute_batch("VACUUM").unwrap();
        index.check().unwrap();
        assert_eq!(matches(&db, "rowing"), ["b", "c"]);
        assert!(matches(&db, "sailing").is_empty());
        let alias: i64 = db
            .query_row(
                "SELECT count(*) FROM alias_fts WHERE alias_fts MATCH 'dock'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(alias, 1);

        // The check does notice when they differ.
        db.execute_batch("DROP TRIGGER passages_ad; DELETE FROM passages WHERE doc_id = 'b'")
            .unwrap();
        assert!(matches!(index.check(), Err(StoreError::Damaged(_))));
    }
}
