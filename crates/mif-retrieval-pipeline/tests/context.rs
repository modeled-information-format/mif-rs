//! What an agent reads of the documents found.

#[cfg(test)]
mod context {
    use std::path::Path;

    use mif_retrieval_core::{DocId, Instant, Principal};
    use mif_retrieval_graph::Graph;
    use mif_retrieval_pipeline::{MAX_LINES, Piece, Place, Shown, assemble};
    use mif_retrieval_store::{Index, PassageKey};
    use rusqlite::{Connection, params};

    fn id(n: usize) -> DocId {
        DocId::parse(&format!("00000000-0000-4000-8000-{n:012}")).unwrap()
    }

    /// Documents 1 to 9, each with a section of as many words as `words` says,
    /// of which its one passage has five; document 9 is another's.
    fn index(name: &str, words: &[usize], edges: &[(usize, &str, usize)]) -> Index {
        let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("context-{name}.db"));
        for suffix in ["", "-wal", "-shm"] {
            let _ = std::fs::remove_file(format!("{}{suffix}", path.display()));
        }
        let index = Index::open(&path).unwrap();
        let db = Connection::open(&path).unwrap();
        for n in 1..=9 {
            let doc = id(n).to_string();
            let scope = if n == 9 {
                "other/_local"
            } else {
                "local/_local"
            };
            db.execute(
                "INSERT INTO doc_meta (id, acl_scope, source, title, content_hash, indexed_at) \
                 VALUES (?1, ?2, ?3, ?4, 'h', '2026-01-01T00:00:00.000000Z')",
                params![doc, scope, format!("{n}.md"), format!("Doc{n}")],
            )
            .unwrap();
            let words = words.get(n - 1).copied().unwrap_or(5);
            let text = vec!["word"; words].join(" ");
            db.execute(
                "INSERT INTO sections VALUES (?1, 0, 'One', 'not this', 1, 2), \
                 (?1, 1, 'Two', ?2, 3, 4)",
                params![doc, text],
            )
            .unwrap();
            db.execute(
                "INSERT INTO passages (id, doc_id, ord, section, heading, header, body, dim, vector) \
                 VALUES (?1, ?2, 0, 1, 'Two', 'Doc', 'a b c d e', 1, x'00000000')",
                params![n, doc],
            )
            .unwrap();
            db.execute(
                "INSERT INTO citations (doc_id, ord, url, role) VALUES (?1, 0, 'https://a.test', 'source')",
                [&doc],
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
        index
    }

    /// The context of `documents` in 100 tokens, which are words.
    fn context(index: &Index, documents: &[usize]) -> Vec<Piece> {
        let who = Principal::implicit_local();
        let at = Instant::parse("2026-06-01").unwrap();
        let graph = Graph::load(index, &who, at).unwrap();
        let found = documents
            .iter()
            .map(|&n| (id(n), i64::try_from(n).ok().map(PassageKey)));
        let found: Vec<_> = found.collect();
        let count = |text: &str| text.split_whitespace().count();
        assemble(index, &graph, &who, &found, 100, &count).unwrap()
    }

    #[test]
    fn a_short_section_is_whole_and_a_longer_one_is_not() {
        // The second has more characters than a section that is shown whole,
        // all in one line, which the passage "a b c d e" is not from.
        let index = index("share", &[20, 521, 1], &[]);
        let pieces = context(&index, &[1, 2, 3]);
        let shape: Vec<_> = pieces.iter().map(|p| (p.tokens, p.longer)).collect();
        // The first section is "not this", and a line end comes between them.
        let place = Place {
            offset: 9,
            chars: 2_604,
        };
        assert_eq!(shape, [(20, None), (5, Some(place)), (1, None)]);
        assert_eq!(
            (pieces[1].text.as_str(), pieces[1].shown),
            ("a b c d e", Shown::Passage)
        );
        assert_eq!(pieces[0].shown, Shown::Section);
        assert_eq!(pieces[0].heading.as_deref(), Some("Two"));
        assert_eq!(pieces[0].citations[0].role.as_deref(), Some("source"));
    }

    #[test]
    fn the_context_ends_where_the_next_does_not_fit() {
        let index = index("budget", &[20, 20, 20, 20, 18, 20, 3], &[]);
        let pieces = context(&index, &[1, 2, 3, 4, 5, 6, 7]);
        // 98 tokens, and the sixth does not fit any more.
        assert_eq!(pieces.len(), 5);
        assert_eq!(pieces.iter().map(|p| p.tokens).sum::<usize>(), 98);
    }

    #[test]
    fn relationships_come_with_it_those_to_other_results_first() {
        let many = (2..=8).map(|n| (1, "uses", n));
        let mut edges: Vec<_> = many.collect();
        edges.extend([
            (1, "conflicts-with", 3),
            (4, "conflicts-with", 1),
            (1, "uses", 9),
        ]);
        let index = index("lines", &[], &edges);
        let pieces = context(&index, &[1, 8]);
        let first = &pieces[0];
        assert_eq!(first.relationships.len(), MAX_LINES);
        assert_eq!(first.relationships_total, 10);
        assert_eq!(first.relationships[0].to, Some(id(8)));
        // Each is counted: its type and its title.
        assert_eq!(first.tokens, 5 + 2 * MAX_LINES);
        assert_eq!(first.conflicts_with, [id(3), id(4)]);
        let told = format!("{pieces:?}");
        assert!(!told.contains(id(9).as_str()), "{told}");
    }

    #[test]
    fn an_entity_counts_by_the_name_it_is_shown_with() {
        let index = index("entity", &[], &[(1, "uses", 2)]);
        let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join("context-entity.db");
        let db = Connection::open(path).unwrap();
        db.execute_batch(
            "UPDATE edges SET dst_id = NULL, dst_raw = 'urn:mif:entity:person:ada'; \
             INSERT INTO entity_records VALUES ('.mif/entities/ada.yaml', \
             'urn:mif:entity:person:ada', 'person', 'Ada of the Sea', '[]', '', 'local/_local');",
        )
        .unwrap();
        // The section, the type, and the four words of the name.
        assert_eq!(context(&index, &[1])[0].tokens, 5 + 1 + 4);
    }

    #[test]
    fn what_may_not_be_read_is_not_in_it() {
        let index = index("hidden", &[], &[]);
        let pieces = context(&index, &[9, 1]);
        let docs: Vec<_> = pieces.into_iter().map(|p| p.doc).collect();
        assert_eq!(docs, [id(1)]);
    }
}
