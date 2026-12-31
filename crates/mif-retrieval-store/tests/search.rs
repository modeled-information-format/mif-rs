//! A search ranks only what its filter and principal let through.

#[cfg(test)]
mod search {
    use std::path::Path;

    use mif_retrieval_core::{Instant, Principal};
    use mif_retrieval_store::{Filter, Hit, Index, is_below};
    use rusqlite::Connection;

    type Passages = &'static [(&'static str, [f32; 2])];

    /// Documents by number: scope, namespace, entity type, valid from, valid
    /// until, lapses at, and passages with their vectors.
    const DOCS: [(&str, &str, &str, [&str; 3], Passages); 5] = [
        (
            "local/_local",
            "board",
            "decision",
            ["", "", ""],
            &[
                ("nothing here", [0.0, 1.0]),
                ("the greenhouse roof", [1.0, 0.0]),
            ],
        ),
        (
            "local/_shared",
            "board/notes",
            "note",
            ["2026-03-01", "2026-06-01", ""],
            &[("a greenhouse greenhouse", [0.8, 0.6])],
        ),
        (
            "local/_local",
            "boarding",
            "note",
            ["", "", "2026-02-01"],
            &[(
                "a greenhouse for rent, by the sea, in the summer",
                [0.6, 0.8],
            )],
        ),
        (
            "other/_local",
            "board",
            "decision",
            ["", "", ""],
            &[("greenhouse", [1.0, 0.0])],
        ),
        (
            "local/_local",
            "",
            "",
            ["", "", ""],
            &[("a shed", [-1.0, 0.0])],
        ),
    ];

    fn index(name: &str) -> Index {
        let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("search-{name}.db"));
        for suffix in ["", "-wal", "-shm"] {
            let _ = std::fs::remove_file(format!("{}{suffix}", path.display()));
        }
        let index = Index::open(&path).unwrap();
        let db = Connection::open(&path).unwrap();
        for (number, (scope, namespace, entity, dates, passages)) in DOCS.iter().enumerate() {
            let id = format!("urn:mif:00000000-0000-4000-8000-00000000000{number}");
            let time = |date: &str| (!date.is_empty()).then(|| format!("{date}T00:00:00.000000Z"));
            let text = |text: &str| (!text.is_empty()).then(|| text.to_string());
            db.execute(
                "INSERT INTO doc_meta (id, acl_scope, source, namespace, entity_type, concept_type, \
                 valid_from, valid_until, lapses_at, content_hash, indexed_at) \
                 VALUES (?1, ?2, ?1, ?3, ?4, 'semantic', ?5, ?6, ?7, 'h', '2026-01-01')",
                rusqlite::params![
                    id, scope, text(namespace), text(entity),
                    time(dates[0]), time(dates[1]), time(dates[2])
                ],
            )
            .unwrap();
            for (ord, (body, vector)) in passages.iter().enumerate() {
                let bytes: Vec<u8> = vector.iter().flat_map(|x| x.to_le_bytes()).collect();
                db.execute(
                    "INSERT INTO passages (doc_id, ord, header, body, dim, vector) \
                     VALUES (?1, ?2, '', ?3, 2, ?4)",
                    rusqlite::params![id, ord, body, bytes],
                )
                .unwrap();
            }
        }
        index
    }

    /// The numbers of the documents found, in order.
    fn numbers(hits: &[Hit]) -> Vec<char> {
        hits.iter()
            .filter_map(|hit| hit.doc.as_str().chars().last())
            .collect()
    }

    /// Both searches of `index`, which must find the same documents among
    /// those about greenhouses.
    fn found(index: &Index, filter: &Filter) -> Vec<char> {
        let who = Principal::implicit_local();
        let mut words = numbers(&index.lexical("greenhouse?", filter, &who).unwrap());
        let mut vectors = numbers(&index.dense(&[1.0, 0.0], filter, &who).unwrap());
        vectors.retain(|number| *number != '4');
        words.sort_unstable();
        vectors.sort_unstable();
        assert_eq!(words, vectors, "{filter:?}");
        words
    }

    #[test]
    fn the_best_passage_ranks_its_document() {
        let index = index("best");
        let who = Principal::implicit_local();
        let dense = index.dense(&[2.0, 0.0], &Filter::default(), &who).unwrap();
        assert_eq!(numbers(&dense), ['0', '1', '2', '4']);
        let best = index.passage(dense[0].passage, &who).unwrap().unwrap();
        assert_eq!(best.body, "the greenhouse roof");
        assert!((dense[0].score - 1.0).abs() < 1e-6);

        let lexical = index
            .lexical("greenhouse", &Filter::default(), &who)
            .unwrap();
        assert_eq!(numbers(&lexical), ['1', '0', '2']);
        let none = index.lexical("\" - ?", &Filter::default(), &who).unwrap();
        assert!(none.is_empty());
        // A vector of another length is comparable with none.
        assert!(
            index
                .dense(&[1.0], &Filter::default(), &who)
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn each_filter_holds_for_both_searches() {
        let index = index("filters");
        let list = |value: &str| vec![value.to_string()];
        let at = |date: &str| Filter {
            at: Some(Instant::parse(date).unwrap()),
            ..Filter::default()
        };
        assert_eq!(found(&index, &Filter::default()), ['0', '1', '2']);
        // A window holds its start and not its end.
        assert_eq!(found(&index, &at("2026-01-31")), ['0', '2']);
        assert_eq!(found(&index, &at("2026-02-01")), ['0']);
        assert_eq!(found(&index, &at("2026-03-01")), ['0', '1']);
        assert_eq!(found(&index, &at("2026-06-01")), ['0']);
        // Whole segments: not `boarding`.
        let board = Filter {
            namespaces: list("board"),
            ..Filter::default()
        };
        assert_eq!(found(&index, &board), ['0', '1']);
        let notes = Filter {
            entity_types: list("note"),
            ..board
        };
        assert_eq!(found(&index, &notes), ['1']);
        let episodic = Filter {
            concept_types: list("episodic"),
            ..Filter::default()
        };
        assert_eq!(found(&index, &episodic), []);
    }

    #[test]
    fn a_base_type_is_found_with_and_without_an_underscore() {
        let index = index("spellings");
        let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join("search-spellings.db");
        let db = Connection::open(path).unwrap();
        for (number, namespace) in [
            (0, "semantic/plans"),
            (1, "_semantic/plans/roof"),
            (2, "_semantic/_plans"),
        ] {
            let id = format!("urn:mif:00000000-0000-4000-8000-00000000000{number}");
            let sql = "UPDATE doc_meta SET namespace = ?1 WHERE id = ?2";
            assert_eq!(db.execute(sql, [namespace, id.as_str()]).unwrap(), 1);
        }
        for space in ["semantic/plans", "_semantic/plans"] {
            let filter = Filter {
                namespaces: vec![space.to_string()],
                ..Filter::default()
            };
            assert_eq!(found(&index, &filter), ['0', '1'], "{space}");
            // The graph and the change feed compare with this one.
            for held in ["semantic/plans", "_semantic/plans/roof"] {
                assert!(is_below(Some(held), space), "{held} {space}");
            }
            assert!(!is_below(Some("semantic/_plans"), space), "{space}");
        }
    }

    /// Requirement 11.2: what another scope says is in no ranking over the graph
    /// and links no question, though the local documents lead to it.
    #[test]
    fn nothing_of_another_scope_is_ranked_or_linked() {
        let index = index("ranked");
        let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join("search-ranked.db");
        let db = Connection::open(path).unwrap();
        let id = |n: usize| format!("urn:mif:00000000-0000-4000-8000-00000000000{n}");
        // The document 3 is of another scope.
        for (n, (from, to, kind)) in [(0, 1, "uses"), (0, 3, "uses"), (3, 0, "hides")]
            .into_iter()
            .enumerate()
        {
            db.execute(
                "INSERT INTO edges (origin_doc, origin, ord, derived, src_id, dst_id, dst_raw, \
                 type, strength, indexed_at) \
                 VALUES (?1, 'relationship', ?2, 0, ?1, ?3, 'x', ?4, 1.0, '2026-01-01')",
                rusqlite::params![id(from), n, id(to), kind],
            )
            .unwrap();
        }
        for n in [0, 3] {
            let vector: Vec<u8> = [1.0_f32, 0.0]
                .iter()
                .flat_map(|x| x.to_le_bytes())
                .collect();
            db.execute(
                "INSERT INTO entities (urn, source_doc, entity_type, name, defined, text, dim, \
                 vector) VALUES (?1, ?2, 't', 'n', 1, 'n', 2, ?3)",
                rusqlite::params![format!("urn:x:{n}"), id(n), vector],
            )
            .unwrap();
            db.execute(
                "INSERT INTO aliases (alias, target, kind, source_doc) VALUES (?1, ?1, 'name', ?2)",
                [format!("urn:x:{n}"), id(n)],
            )
            .unwrap();
        }
        let who = Principal::implicit_local();
        let source = index.rank_source(&who).unwrap();
        assert_eq!(source.docs.len(), 4);
        assert!(source.docs.iter().all(|doc| doc.id.as_str() != id(3)));
        assert!(source.passages.iter().all(|(_, doc)| doc.as_str() != id(3)));
        let ends: Vec<_> = source.edges.iter().map(|edge| edge.dst.is_some()).collect();
        assert_eq!(ends, [true, false]);
        let mentions: Vec<_> = source
            .mentions
            .iter()
            .map(|(_, urn)| urn.as_str())
            .collect();
        // Only the document 0 defines the entity, so the entity is the document.
        assert_eq!(mentions, [id(0)]);
        assert_eq!(index.called(&who).unwrap().len(), 1);
        assert_eq!(index.entity_vectors(&who).unwrap().len(), 1);
        assert_eq!(index.edge_types(&who).unwrap(), ["uses"]);
        let linked = |n: usize, at: Option<&str>| -> Vec<String> {
            let docs = std::iter::once(id(n).parse().unwrap()).collect();
            let at = at.map(|at| Instant::parse(at).unwrap());
            let found = index.linked(&docs, at, &who).unwrap();
            found.values().flatten().map(ToString::to_string).collect()
        };
        // Either way round, and nothing of or by the other scope.
        assert_eq!(linked(0, None), [id(1)]);
        assert_eq!(linked(1, None), [id(0)]);
        assert!(linked(3, None).is_empty());
        db.execute(
            "UPDATE edges SET valid_until = '2026-03-01T00:00:00.000000Z'",
            [],
        )
        .unwrap();
        assert_eq!(linked(0, Some("2026-02-01")), [id(1)]);
        assert!(linked(0, Some("2026-03-01")).is_empty());
        assert!(!index.kinds(&who).unwrap().is_empty());
    }

    #[test]
    fn another_scope_is_never_found_or_read() {
        let index = index("scopes");
        let local = Principal::implicit_local();
        let mut other = local.clone();
        other.scopes = std::iter::once("other/_local".parse().unwrap()).collect();
        let hits = index
            .dense(&[1.0, 0.0], &Filter::default(), &other)
            .unwrap();
        assert_eq!(numbers(&hits), ['3']);
        assert!(index.passage(hits[0].passage, &other).unwrap().is_some());
        assert!(index.passage(hits[0].passage, &local).unwrap().is_none());
        other.scopes.clear();
        assert!(
            index
                .lexical("greenhouse", &Filter::default(), &other)
                .unwrap()
                .is_empty()
        );
    }
}
