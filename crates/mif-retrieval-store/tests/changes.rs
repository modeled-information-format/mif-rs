//! The log of changed documents.

#[cfg(test)]
mod tests {
    use mif_retrieval_core::{DocId, DocMeta, Principal};
    use mif_retrieval_store::{ChangeLog, Index, MIGRATE_V1_SQL};
    use rusqlite::Connection;
    use serde_json::json;

    fn id(n: usize) -> DocId {
        format!("urn:mif:00000000-0000-4000-8000-{n:012}")
            .parse()
            .unwrap()
    }

    fn doc(n: usize, scope: &str, hash: &str) -> DocMeta {
        serde_json::from_value(json!({
            "id": id(n), "acl_scope": scope, "source": format!("{n}.md"),
            "content_hash": hash, "pii_findings": 0, "indexed_at": "2026-01-01T00:00:00Z",
        }))
        .unwrap()
    }

    fn who(scopes: &[&str]) -> Principal {
        let scopes = scopes.iter().map(|scope| scope.parse().unwrap()).collect();
        Principal {
            subject: "test".to_string(),
            scopes,
        }
    }

    fn build(index: &mut Index, docs: &[DocMeta], gone: &[usize]) {
        let writer = index.writer().unwrap();
        for gone in gone {
            writer.remove_doc(&id(*gone)).unwrap();
        }
        for doc in docs {
            writer.put_doc(doc).unwrap();
        }
        let meta = writer.index_meta().unwrap();
        writer.put_index_meta(&meta).unwrap();
        writer.commit().unwrap();
    }

    fn open(name: &str) -> (std::path::PathBuf, Index) {
        let path = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
        let _ = std::fs::remove_file(&path);
        let index = Index::open(&path).unwrap();
        (path, index)
    }

    /// Build, number, document, and kind of the changes after `from`.
    fn seen(index: &Index, scopes: &[&str], from: (i64, i64)) -> Vec<(i64, i64, usize, String)> {
        let changes = index.changes_after(&who(scopes), from, 100).unwrap();
        let of = |id: &DocId| id.as_str().rsplit('-').next().unwrap().parse().unwrap();
        let changes = changes.iter();
        let changes = changes.map(|c| (c.build, c.n, of(&c.id), c.change.as_str().to_string()));
        changes.collect()
    }

    /// Two copies of a file that go on from the same build have the same number then.
    #[test]
    fn each_build_leaves_a_mark_of_its_own() {
        let (path, mut index) = open("changes-written.db");
        assert_eq!(index.written().unwrap(), None);
        build(&mut index, &[doc(1, "local/a", "h")], &[]);
        let copy = path.with_file_name("changes-written-copy.db");
        let _ = std::fs::remove_file(&copy);
        let db = Connection::open(&path).unwrap();
        db.execute("VACUUM INTO ?1", [copy.to_str()]).unwrap();
        let mut copy = Index::open(&copy).unwrap();
        assert_eq!(index.written().unwrap(), copy.written().unwrap());
        for index in [&mut index, &mut copy] {
            index.writer().unwrap().commit().unwrap();
        }
        assert_eq!(index.change_log().unwrap(), copy.change_log().unwrap());
        assert_ne!(index.written().unwrap(), copy.written().unwrap());
    }

    #[test]
    fn each_scope_sees_its_changes_alone() {
        let (_, mut index) = open("changes-scopes.db");
        let (a, b) = ("local/a", "local/b");
        build(
            &mut index,
            &[doc(1, a, "h"), doc(2, b, "h"), doc(3, a, "h")],
            &[],
        );
        let id = index.change_log().unwrap().unwrap().id;
        // 1 changed, 2 moved to the other scope, 3 was moved and is the same.
        build(
            &mut index,
            &[doc(1, a, "i"), doc(2, a, "h"), doc(3, a, "h")],
            &[3],
        );
        build(&mut index, &[], &[1]);
        let row = |build, n, doc, kind: &str| (build, n, doc, kind.to_string());
        assert_eq!(
            seen(&index, &[a], (0, 0)),
            [
                row(1, 1, 1, "added"),
                row(1, 2, 3, "added"),
                row(2, 1, 1, "updated"),
                row(2, 2, 2, "added"),
                row(3, 1, 1, "removed"),
            ]
        );
        assert_eq!(
            seen(&index, &[b], (0, 0)),
            [row(1, 1, 2, "added"), row(2, 1, 2, "removed")]
        );
        assert_eq!(
            seen(&index, &[a], (2, 1)),
            [row(2, 2, 2, "added"), row(3, 1, 1, "removed")]
        );
        assert_eq!(seen(&index, &[], (0, 0)), []);
        let log = index.change_log().unwrap().unwrap();
        let expected = ChangeLog {
            id,
            build: 3,
            dropped: 0,
        };
        assert_eq!(log, expected);
    }

    #[test]
    fn old_builds_are_dropped_as_a_whole() {
        let (_, mut index) = open("changes-dropped.db");
        let docs = |from: usize, to: usize| -> Vec<DocMeta> {
            (from..to).map(|n| doc(n, "local/a", "h")).collect()
        };
        build(&mut index, &docs(0, 3), &[]);
        build(&mut index, &docs(3, 5), &[]);
        build(&mut index, &docs(5, 10_004), &[]);
        let log = index.change_log().unwrap().unwrap();
        assert_eq!((log.build, log.dropped), (3, 2));
        let first = seen(&index, &["local/a"], (0, 0));
        assert_eq!((first.len(), first[0].0, first[0].1), (100, 3, 1));
    }

    #[test]
    fn an_older_file_gets_the_log_when_it_is_written() {
        let path = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("changes-v1.db");
        let _ = std::fs::remove_file(&path);
        let db = Connection::open(&path).unwrap();
        db.execute_batch(MIGRATE_V1_SQL).unwrap();
        db.pragma_update(None, "user_version", 1).unwrap();
        drop(db);
        let old = Index::open_read_only(&path).unwrap();
        assert_eq!(old.change_log().unwrap(), None);
        drop(old);
        let mut index = Index::open(&path).unwrap();
        build(&mut index, &[doc(1, "local/a", "h")], &[]);
        assert_eq!(index.change_log().unwrap().unwrap().build, 1);
        assert_eq!(seen(&index, &["local/a"], (0, 0)).len(), 1);
    }
}
