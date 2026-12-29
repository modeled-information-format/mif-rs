//! From documents to the sections and passages of the index.

#[cfg(test)]
mod passages {
    use std::collections::BTreeSet;
    use std::path::{Path, PathBuf};

    use mif_retrieval_core::{DocId, Edge, EdgeOrigin, Principal, Scope};
    use mif_retrieval_ingest::{
        BuildReport, Context, Extractor, HEADER_MAX_TOKENS, Ontologies, Reader, Reading,
        ScopeRules, content_hash, related, sections, split,
    };
    use mif_retrieval_store::{Index, StoreError};

    fn fixture(path: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures")
            .join(path)
    }

    fn read(path: &str) -> (Reading, String) {
        let text = std::fs::read_to_string(fixture("corpus").join(path)).unwrap();
        let reading = Reader::default()
            .read(path, &text, &mut BuildReport::default())
            .unwrap();
        (reading, text)
    }

    fn words(text: &str) -> usize {
        text.split_whitespace().count()
    }

    #[test]
    fn sections_are_on_the_lines_of_the_file() {
        // It has comments, which are removed without moving a line.
        let (reading, text) = read("growers/notes/canary-hidden.md");
        let sections = sections(&reading);
        let lines: Vec<&str> = text.lines().collect();
        assert!(!sections.is_empty());
        for section in &sections {
            let first = section.text.lines().next().unwrap();
            assert_eq!(lines[section.start_line - 1], first);
            assert_eq!(
                section.end_line - section.start_line + 1,
                section.text.lines().count()
            );
        }
    }

    /// The summary of a document is a passage of its own, under no heading.
    #[test]
    fn a_summary_passage_has_the_header_of_the_document_and_no_heading() {
        let (reading, text) = read("board/minutes/autumn-board-minutes.md");
        let context = Context {
            title: reading.document.title.clone(),
            entity_type: Some("minutes".to_string()),
            namespace: Some("board/minutes".to_string()),
            ..Context::default()
        };
        let passages = split(&reading, &context, &words);
        let summary = &passages[0];
        assert_eq!((summary.section, summary.heading.as_deref()), (None, None));
        let title = reading.document.title.as_deref().unwrap();
        assert_eq!(summary.header, format!("{title} | minutes | board/minutes"));
        // Its text is the title and the summary of the frontmatter, and of
        // no section.
        let said = text.lines().find_map(|line| line.strip_prefix("summary:"));
        let said = said.unwrap().trim().trim_matches('"');
        assert_eq!(summary.body.trim(), format!("{title}\n{said}"));
        assert!(sections(&reading).iter().all(|s| !s.text.contains(said)));
    }

    #[test]
    fn every_passage_has_a_header_and_its_own_text() {
        let (reading, _) = read("board/notes/invented-contacts.md");
        let context = Context {
            title: reading.document.title.clone(),
            entity_type: Some("note".to_string()),
            ..Context::default()
        };
        let passages = split(&reading, &context, &words);
        let sections = sections(&reading);
        assert_eq!(passages[0].section, None);
        for passage in &passages {
            assert!(
                passage
                    .header
                    .starts_with(reading.document.title.as_deref().unwrap())
            );
            assert_eq!(
                passage.text(),
                format!("{}\n{}", passage.header, passage.body)
            );
            assert!(words(&passage.header) <= HEADER_MAX_TOKENS);
            if let Some(section) = passage.section {
                assert_eq!(sections[section].heading, passage.heading);
            }
        }
        // Link lists are no passages.
        assert!(
            passages
                .iter()
                .all(|p| p.heading.as_deref() != Some("Relationships"))
        );
    }

    #[test]
    fn a_header_names_only_targets_of_the_same_scope() {
        let id = |n: u8| -> DocId {
            format!("urn:mif:00000000-0000-4000-8000-00000000000{n}")
                .parse()
                .unwrap()
        };
        let edge = |n: u8, origin: EdgeOrigin, derived: bool| Edge {
            origin_doc: id(0),
            src: id(0),
            dst: (n < 9).then(|| id(n)),
            dst_raw: String::new(),
            edge_type: "cites".to_string(),
            strength: 1.0,
            origin,
            role: None,
            derived,
            ord: 0,
            valid_from: None,
            valid_until: None,
            metadata: serde_json::Value::Null,
        };
        let edges = [
            edge(1, EdgeOrigin::Relationship, false),
            edge(2, EdgeOrigin::Relationship, false),
            edge(1, EdgeOrigin::Relationship, true),
            edge(1, EdgeOrigin::BodyLink, false),
            edge(3, EdgeOrigin::Relationship, false),
            edge(9, EdgeOrigin::Relationship, false),
            edge(4, EdgeOrigin::Relationship, false),
        ];
        let (shared, private) = (Scope::local_shared(), Scope::local_private());
        let target = |target: &DocId| match target.as_str().as_bytes().last() {
            Some(b'1') => Some((&shared, "Open")),
            Some(b'2') => Some((&private, "Secret")),
            Some(b'3') => Some((&shared, "Other\nline")),
            _ => None,
        };
        assert_eq!(
            related(&edges, &shared, target),
            ["cites Open", "cites Other line"]
        );
        assert_eq!(related(&edges, &private, target), ["cites Secret"]);
    }

    #[test]
    fn text_is_stored_for_those_who_may_see_it() {
        let path = "growers/notes/canary-hidden.md";
        let (reading, text) = read(path);
        let extractor = Extractor {
            scopes: ScopeRules::load(&fixture("scopes.toml")).unwrap(),
            ontologies: Ontologies::default(),
            release: None,
            indexed_at: "2026-12-16".parse().unwrap(),
        };
        let meta = extractor
            .extract(&reading, content_hash(&text), &mut BuildReport::default())
            .unwrap();
        let sections = sections(&reading);
        let passages = split(&reading, &Context::default(), &words);
        let vectors = vec![vec![0.5_f32, -1.0]; passages.len()];

        let file = Path::new(env!("CARGO_TARGET_TMPDIR")).join("passages.db");
        for suffix in ["", "-wal", "-shm"] {
            let _ = std::fs::remove_file(format!("{}{suffix}", file.display()));
        }
        let mut index = Index::open(&file).unwrap();
        let writer = index.writer().unwrap();
        writer.put_doc(&meta).unwrap();
        // Twice, as when the document changes.
        for _ in 0..2 {
            writer
                .put_text(&meta.id, &sections, &passages, &vectors)
                .unwrap();
        }
        for bad in [&vectors[1..], &vec![vec![]; passages.len()]] {
            let result = writer.put_text(&meta.id, &sections, &passages, bad);
            assert!(matches!(result, Err(StoreError::Vectors(_))));
        }
        writer.commit().unwrap();
        index.check().unwrap();
        let holding = |scope: Scope| Principal {
            subject: "someone".to_string(),
            scopes: BTreeSet::from([scope]),
        };
        let private = holding(Scope::local_private());
        assert_eq!(index.sections(&meta.id, &private).unwrap(), sections);
        let shared = holding(Scope::local_shared());
        assert!(index.sections(&meta.id, &shared).unwrap().is_empty());
    }
}
