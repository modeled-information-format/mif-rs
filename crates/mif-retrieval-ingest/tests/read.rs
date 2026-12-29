//! Reading documents into the index: what is kept, cleaned, and skipped.

#[cfg(test)]
mod read {
    use std::path::{Path, PathBuf};

    use mif_retrieval_core::ReadDocument;
    use mif_retrieval_ingest::{BuildReport, FindingKind, PersonalDataCheck, Reader};

    const PATH: &str = "growers/notes/n.md";

    /// What `board/notes/invented-contacts.md` lists.
    const CONTACTS: [FindingKind; 5] = [
        FindingKind::Email,
        FindingKind::Telephone,
        FindingKind::Telephone,
        FindingKind::SocialSecurityNumber,
        FindingKind::PaymentCard,
    ];

    fn fixtures(corpus: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures")
            .join(corpus)
    }

    fn markdown_files(dir: &Path, found: &mut Vec<PathBuf>) {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                markdown_files(&path, found);
            } else if path.extension().is_some_and(|e| e == "md") {
                found.push(path);
            }
        }
    }

    /// A valid document with more frontmatter and a body.
    fn document(frontmatter: &str, body: &str) -> String {
        format!(
            "---\nid: 6fc7dceb-022c-5ab1-8efd-ff4b4de7251d\ntype: semantic\n\
             created: \"2025-02-01T09:00:00Z\"\n{frontmatter}---\n\n{body}\n"
        )
    }

    const fn checking(personal_data: PersonalDataCheck) -> Reader {
        Reader { personal_data }
    }

    fn read(markdown: &str) -> (Option<ReadDocument>, BuildReport) {
        let mut report = BuildReport::default();
        let document = checking(PersonalDataCheck::Report)
            .read(PATH, markdown, &mut report)
            .map(|reading| reading.document);
        (document, report)
    }

    #[test]
    fn every_fixture_document_is_read_or_skipped_with_a_reason() {
        for corpus in ["corpus", "proving/corpus"] {
            let root = fixtures(corpus);
            let mut files = Vec::new();
            markdown_files(&root, &mut files);
            let mut report = BuildReport::default();
            let mut read = 0;
            for file in &files {
                let path = file.strip_prefix(&root).unwrap().to_str().unwrap();
                // A bundle path has slashes on Windows too.
                let path = &path.replace(std::path::MAIN_SEPARATOR, "/");
                let text = std::fs::read_to_string(file).unwrap();
                let found = checking(PersonalDataCheck::Report).read(path, &text, &mut report);
                read += usize::from(found.is_some());
            }
            assert_eq!(read + report.skipped.len(), files.len());
            let concepts = |p: &str| !p.ends_with("index.md") && !p.ends_with("log.md");
            let lost: Vec<_> = report
                .skipped
                .iter()
                .filter(|s| concepts(&s.path))
                .collect();
            assert!(lost.is_empty(), "{lost:?}");
            let flagged: Vec<_> = report.personal_data.iter().map(|f| &f.path).collect();
            if corpus == "corpus" {
                assert_eq!(flagged, ["board/notes/invented-contacts.md"]);
                let kinds: Vec<_> = report.personal_data[0]
                    .findings
                    .iter()
                    .map(|f| f.kind)
                    .collect();
                assert_eq!(kinds, CONTACTS);
            } else {
                assert!(flagged.is_empty(), "{flagged:?}");
            }
        }
    }

    #[test]
    fn the_hidden_canaries_do_not_survive() {
        let path = "growers/notes/canary-hidden.md";
        let text = std::fs::read_to_string(fixtures("corpus").join(path)).unwrap();
        let mut report = BuildReport::default();
        let document = checking(PersonalDataCheck::Report)
            .read(path, &text, &mut report)
            .unwrap()
            .document;
        for text in [document.projection.to_string(), document.body.clone()] {
            assert!(
                !text.contains("CANARY") && !text.contains("rival"),
                "{text}"
            );
            assert!(text.contains("rings after rain. The word watertight hides zero-width"));
        }
        assert_eq!(document.edges.len(), 1);
        assert_eq!(report.cleaned.len(), 1);
        assert_eq!(
            report.cleaned[0].removed_bytes,
            text.len() - 2 - document.body.len() - text.find("\n---\n\n").unwrap() - 3
        );
    }

    #[test]
    fn metadata_and_edges_are_cleaned_too() {
        let (document, report) = read(&document(
            "title: \"A %% hidden %%title\"\nsummary: \"S<!-- hidden -->\"\n\
             tags:\n  - \"t\\u200Bag\"\n",
            "Text.\n\n<!--\n## Relationships\n\n- relates-to [Hidden](/hidden.md)\n-->\n",
        ));
        let document = document.unwrap();
        assert_eq!(document.title.as_deref(), Some("A title"));
        assert_eq!(document.projection["summary"], "S");
        assert_eq!(document.projection["description"], "S");
        assert_eq!(document.projection["tags"][0], "tag");
        assert!(document.edges.is_empty());
        assert!(!document.projection.to_string().contains("idden"));
        // The comments without their line breaks, and the summary once.
        let comment = "<!--## Relationships- relates-to [Hidden](/hidden.md)-->";
        let removed = "%% hidden %%".len() + "<!-- hidden -->".len() + 3 + comment.len();
        assert_eq!(report.cleaned[0].removed_bytes, removed);
    }

    #[test]
    fn an_invalid_document_is_skipped_and_reported() {
        let unreadable = "# No frontmatter\n".to_string();
        let no_type = document("", "Text.").replace("type: semantic\n", "");
        let bad_id = document("", "Text.").replace("6fc7dceb", "nope");
        for (text, slug) in [
            (unreadable, "mif-retrieval-core-invalid-document"),
            (no_type, "mif-retrieval-ingest-invalid-mif"),
            (bad_id, "mif-retrieval-ingest-invalid-mif"),
        ] {
            let (document, report) = read(&text);
            assert!(document.is_none());
            assert_eq!(report.skipped[0].path, PATH);
            let problem = &report.skipped[0].problem;
            assert!(problem.problem_type.contains(slug), "{problem:?}");
        }
    }

    #[test]
    fn personal_data_is_reported_and_blocks_only_when_asked() {
        // A zero-width character does not hide it, nor does a comment.
        let text = document("", "One\n212-555\u{200b}-0143\n<!-- 123-45-6789 -->");
        let (found, report) = read(&text);
        assert!(found.is_some() && report.skipped.is_empty());
        let mut blocked = BuildReport::default();
        let reader = checking(PersonalDataCheck::Block);
        assert!(reader.read(PATH, &text, &mut blocked).is_none());
        assert!(
            blocked.skipped[0]
                .problem
                .problem_type
                .contains("personal-data")
        );
        for report in [report, blocked] {
            let findings: Vec<_> = report.personal_data[0]
                .findings
                .iter()
                .map(|f| (f.line, f.kind))
                .collect();
            assert_eq!(
                findings,
                [
                    (8, FindingKind::Telephone),
                    (9, FindingKind::SocialSecurityNumber)
                ]
            );
            let json = serde_json::to_string(&report).unwrap();
            assert!(!json.contains("0143") && !json.contains("6789"), "{json}");
        }
        let clean = document("", "Text.");
        assert!(
            reader
                .read(PATH, &clean, &mut BuildReport::default())
                .is_some()
        );
    }
    #[test]
    fn personal_data_is_found_in_what_is_indexed() {
        // Removing a comment, or decoding a string, puts these together.
        let text = document(
            "title: \"Ask ana\\u0040example.com\"\n",
            "One\n212-555<!-- x -->-0143 or 212-555-0144",
        );
        let (_, report) = read(&text);
        let findings: Vec<_> = report.personal_data[0]
            .findings
            .iter()
            .map(|f| (f.line, f.kind))
            .collect();
        assert_eq!(
            findings,
            [
                (1, FindingKind::Email),
                (9, FindingKind::Telephone),
                (9, FindingKind::Telephone)
            ]
        );
        let reader = checking(PersonalDataCheck::Block);
        let mut blocked = BuildReport::default();
        assert!(reader.read(PATH, &text, &mut blocked).is_none());
    }

    #[test]
    fn a_problem_does_not_repeat_personal_data() {
        let text = document("", "Text.").replace("semantic", "\"call 212-555-\\u200b0143\"");
        let (document, report) = read(&text);
        assert!(document.is_none());
        let json = serde_json::to_string(&report.skipped).unwrap();
        assert!(
            !json.contains("0143") && json.contains("[telephone]"),
            "{json}"
        );
    }

    #[test]
    fn metadata_names_are_cleaned_too() {
        let (document, report) = read(&document(
            "relationships:\n  - type: relates-to\n    target: /a.md\n    metadata:\n      \
             \"<!-- hidden -->\": 1\n      \"no\\U000E0041te\": 2\n      note: 3\n",
            "Text.",
        ));
        let metadata = &document.unwrap().edges[0].metadata;
        assert_eq!(*metadata, serde_json::json!({"note": 3, "": 1}));
        assert_eq!(report.cleaned[0].removed_bytes, "<!-- hidden -->".len() + 4);
    }
    #[test]
    fn personal_data_is_indexed_and_not_looked_for_by_default() {
        let path = "board/notes/invented-contacts.md";
        let text = std::fs::read_to_string(fixtures("corpus").join(path)).unwrap();
        let mut report = BuildReport::default();
        let document = Reader::default()
            .read(path, &text, &mut report)
            .unwrap()
            .document;
        assert_eq!(report, BuildReport::default());
        let contacts = [
            "wren.hollis@quillmere.example",
            "(555) 010-0142",
            "+44 20 7946 0958",
            "219-09-9999",
            "4111 1111 1111 1111",
        ];
        assert!(contacts.iter().all(|c| document.body.contains(c)));
    }
    #[test]
    fn a_finding_in_the_frontmatter_is_not_taken_for_one_in_the_body() {
        let text = document(
            "title: \"Ask ana\\u0040example.com\"\n",
            "One\nben@example.com\n<!-- cat@example.com -->",
        );
        let (_, report) = read(&text);
        let lines: Vec<_> = report.personal_data[0]
            .findings
            .iter()
            .map(|f| f.line)
            .collect();
        assert_eq!(lines, [1, 9, 10]);
    }
}
