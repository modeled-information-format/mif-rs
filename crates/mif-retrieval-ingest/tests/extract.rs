//! From documents to the metadata rows of the index.

#[cfg(test)]
mod extract {
    use std::collections::BTreeSet;
    use std::path::{Path, PathBuf};

    use mif_problem::ToProblem;
    use mif_retrieval_core::{DocMeta, IndexMeta, Instant, Principal, Scope};
    use mif_retrieval_ingest::{
        BuildReport, Extractor, NoticeKind, Ontologies, PersonalDataCheck, Reader, ScopeRules,
        content_hash, source_commit,
    };
    use mif_retrieval_store::Index;

    const PATH: &str = "board/n.md";

    fn fixture(path: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures")
            .join(path)
    }

    fn extractor() -> Extractor {
        Extractor {
            scopes: ScopeRules::load(&fixture("scopes.toml")).unwrap(),
            ontologies: Ontologies::of_bundle(&fixture("corpus")).unwrap(),
            release: None,
            indexed_at: Instant::parse("2026-12-16T12:00:00.25Z").unwrap(),
        }
    }

    fn new_index(name: &str) -> Index {
        let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
        for suffix in ["", "-wal", "-shm"] {
            let _ = std::fs::remove_file(format!("{}{suffix}", path.display()));
        }
        Index::open(&path).unwrap()
    }

    fn holding(scope: &str) -> Principal {
        Principal {
            subject: "someone".to_string(),
            scopes: BTreeSet::from([scope.parse::<Scope>().unwrap()]),
        }
    }

    fn extract(with: &Extractor, path: &str, text: &str) -> (Option<DocMeta>, BuildReport) {
        let mut report = BuildReport::default();
        let reader = Reader {
            personal_data: PersonalDataCheck::Report,
        };
        let reading = reader.read(path, text, &mut report).unwrap();
        let meta = with.extract(&reading, content_hash(text), &mut report);
        (meta, report)
    }

    fn document(frontmatter: &str) -> String {
        format!(
            "---\nid: 6FC7DCEB-022c-5ab1-8efd-ff4b4de7251d\ntype: semantic\n\
             created: \"2025-02-01T09:00:00Z\"\n{frontmatter}---\n\nText.\n"
        )
    }

    const FULL: &str = r#"modified: "2025-03-01T10:00:00+02:00"
namespace: board/notes
title: Title
summary: Summary.
entity:
  name: Thing
  entity_type: note
ontology:
  "@type": OntologyReference
  id: seed-library
  version: latest
temporal:
  "@type": TemporalMetadata
  validFrom: "2025-02-02T00:00:00Z"
  validUntil: "2027-01-01T00:00:00Z"
  recordedAt: "2025-02-03T00:00:00Z"
  ttl: P1Y
  accessCount: 7
  lastAccessed: "2025-05-01T00:00:00.5Z"
  decay:
    model: exponential
    halfLife: P30D
    currentStrength: 0.75
    strength: 0.5
    lastReinforced: "2025-04-01T00:00:00Z"
  reinforcementHistory:
    - timestamp: "2025-04-01T00:00:00Z"
      event: cited
provenance:
  "@type": Provenance
  sourceType: user_explicit
  trustLevel: verified
  confidence: 0.9
"#;

    #[test]
    fn every_listed_field_is_kept_and_comes_back_from_the_index() {
        let mut with = extractor();
        with.release = Some("1.2.0".to_string());
        let text = document(FULL);
        let (meta, report) = extract(&with, PATH, &text);
        let meta = meta.unwrap();
        assert!(report.notices.is_empty(), "{:?}", report.notices);
        let at = |s: &str| Some(Instant::parse(s).unwrap());
        let text_of = |s: &str| Some(s.to_string());
        let expected = DocMeta {
            id: "urn:mif:6fc7dceb-022c-5ab1-8efd-ff4b4de7251d"
                .parse()
                .unwrap(),
            acl_scope: "local/board".parse().unwrap(),
            source: PATH.to_string(),
            title: text_of("Title"),
            namespace: text_of("board/notes"),
            concept_type: text_of("semantic"),
            entity_type: text_of("note"),
            ontology_id: text_of("seed-library"),
            ontology_version: text_of("0.1.0"),
            summary: text_of("Summary."),
            created: at("2025-02-01T09:00:00Z"),
            modified: at("2025-03-01T08:00:00Z"),
            valid_from: at("2025-02-02T00:00:00Z"),
            valid_until: at("2027-01-01T00:00:00Z"),
            recorded_at: at("2025-02-03T00:00:00Z"),
            ttl: text_of("P1Y"),
            lapses_at: meta.lapses_at,
            decay_model: text_of("exponential"),
            half_life: text_of("P30D"),
            decay_strength: Some(0.75),
            last_reinforced: at("2025-04-01T00:00:00Z"),
            last_accessed: at("2025-05-01T00:00:00.5Z"),
            access_count: Some(7),
            reinforcement_history: Some(serde_json::json!([
                {"timestamp": "2025-04-01T00:00:00Z", "event": "cited"}
            ])),
            trust_level: text_of("verified"),
            confidence: Some(0.9),
            source_type: text_of("user_explicit"),
            release: text_of("1.2.0"),
            content_hash: content_hash(&text),
            pii_findings: 0,
            indexed_at: with.indexed_at,
        };
        assert_eq!(meta, expected);
        // The time to live ends before `validUntil`.
        let end = meta.window().until.unwrap();
        assert_eq!(Some(end), meta.lapses_at);
        assert!(end.to_string().starts_with("2026-02-0"), "{end}");

        let mut index = new_index("extract");
        let writer = index.writer().unwrap();
        writer.put_doc(&meta).unwrap();
        writer.put_doc(&meta).unwrap();
        writer.commit().unwrap();
        let found = index.doc(&meta.id, &holding("local/board")).unwrap();
        assert_eq!(found, Some(meta.clone()));
        assert_eq!(index.doc(&meta.id, &holding("local/_local")).unwrap(), None);

        // What is not committed leaves no trace.
        let writer = index.writer().unwrap();
        writer.put_index_meta(&IndexMeta::default()).unwrap();
        drop(writer);
        let about = IndexMeta {
            embedder: text_of("m"),
            dims: Some(384),
            ontologies: with.ontologies.versions(),
            source_commit: text_of("abc"),
            scope: Some(meta.acl_scope),
            pii_check: text_of(PersonalDataCheck::Report.as_str()),
            built_at: Some(with.indexed_at),
            ..IndexMeta::default()
        };
        let writer = index.writer().unwrap();
        writer.put_index_meta(&about).unwrap();
        writer.commit().unwrap();
        assert_eq!(index.index_meta().unwrap(), about);
        assert_eq!(about.ontologies["seed-library"], "0.1.0");
    }

    #[test]
    fn what_cannot_be_used_is_reported_and_the_document_kept() {
        let text = document(
            "temporal:\n  ttl: Pfoo\n  decay:\n    halfLife: Pbar\n    strength: 0.5\n\
             ontology:\n  id: seed-library\n  version: 9.0.0\n",
        );
        let (meta, report) = extract(&extractor(), PATH, &text);
        let meta = meta.unwrap();
        assert_eq!(meta.lapses_at, None);
        assert_eq!(meta.decay_strength, Some(0.5));
        assert_eq!(meta.ontology_version.as_deref(), Some("0.1.0"));
        let unusable = |field: &str| NoticeKind::UnusableValue {
            field: field.to_string(),
        };
        let kinds: Vec<_> = report.notices.into_iter().map(|n| n.kind).collect();
        assert_eq!(
            kinds,
            [
                unusable("temporal.ttl"),
                unusable("temporal.decay.halfLife"),
                NoticeKind::OntologyVersion {
                    id: "seed-library".to_string(),
                    declared: "9.0.0".to_string(),
                    loaded: "0.1.0".to_string(),
                },
            ]
        );
    }

    /// MIF's validator lets no such date through a [`Reader`], but an extractor
    /// takes a reading from anywhere, and the two read dates each in their own
    /// way.
    #[test]
    fn a_date_that_cannot_be_read_is_reported_and_left_empty() {
        let text = document("temporal:\n  validUntil: 2026-07-02T10:30:00Z\n");
        let mut report = BuildReport::default();
        let reader = Reader {
            personal_data: PersonalDataCheck::Report,
        };
        let mut reading = reader.read(PATH, &text, &mut report).unwrap();
        reading.document.projection["temporal"]["validUntil"] = "soon".into();
        let meta = extractor().extract(&reading, content_hash(&text), &mut report);
        let meta = meta.unwrap();
        assert_eq!(meta.valid_until, None);
        assert!(meta.created.is_some());
        let kinds: Vec<_> = report.notices.into_iter().map(|n| n.kind).collect();
        let field = "temporal.validUntil".to_string();
        assert_eq!(kinds, [NoticeKind::UnusableValue { field }]);
    }

    /// Whatever form of a date MIF's validator accepts is read.
    #[test]
    fn a_valid_date_is_never_left_empty() {
        for date in [
            "2026-07-02",
            "2026-07-02T10:30:00Z",
            "2026-07-02t10:30:00z",
            "2026-07-02 10:30:00Z",
            "2026-07-02 10:30:00.5+02:00",
            "2026-07-02T10:30:00.1234567890123-08:00",
            "2016-12-31T23:59:60Z",
            "2026-07-02T10:30:60Z",
            "2026-07-02T10:30:00-00:00",
            "0000-01-01T00:00:00+23:59",
            "9999-12-31T23:59:59-23:59",
        ] {
            let text = document(&format!("temporal:\n  validUntil: \"{date}\"\n"));
            let (meta, report) = extract(&extractor(), PATH, &text);
            assert!(meta.unwrap().valid_until.is_some(), "{date}");
            assert!(report.notices.is_empty(), "{date}");
        }
    }

    /// Requirement 1.8: MIF's validator refuses a date that is none and a
    /// relative citation address, and such a document is not indexed.
    #[test]
    fn a_value_in_a_wrong_format_makes_the_document_invalid() {
        let citation = |url: &str| {
            format!(
                "citations:\n  - '@type': Citation\n    citationType: article\n    \
                 citationRole: supports\n    title: A page\n    url: {url}\n"
            )
        };
        let valid = |frontmatter: &str| {
            let reader = Reader {
                personal_data: PersonalDataCheck::Report,
            };
            let mut report = BuildReport::default();
            let text = document(frontmatter);
            reader.read(PATH, &text, &mut report).is_some()
        };
        assert!(valid("temporal:\n  validUntil: 2026-07-03\n"));
        assert!(valid("temporal:\n  validUntil: 2026-07-02T10:30:00Z\n"));
        assert!(!valid("temporal:\n  validUntil: soon\n"));
        // MIF asks for a time zone (D18), and for seconds as RFC 3339 has them.
        assert!(!valid("temporal:\n  validUntil: 2026-07-02T10:30:00\n"));
        assert!(!valid("temporal:\n  validUntil: 2026-07-02T10:30Z\n"));
        assert!(!valid("temporal:\n  validFrom: \"\"\n"));
        let concept = "urn:mif:6fc7dceb-022c-5ab1-8efd-ff4b4de7251d";
        assert!(valid(&citation(concept)));
        assert!(valid(&citation("https://example.org/x")));
        assert!(!valid(&citation("/sub/d.md")));
        assert!(valid(&citation("https://example.org/caf%C3%A9")));
        assert!(!valid(&citation("https://example.org/café")));
    }

    #[test]
    fn an_ontology_that_is_not_loaded_keeps_its_declared_version() {
        for (declared, kept) in [("1.2.3", Some("1.2.3")), ("latest", None)] {
            let text = document(&format!("ontology:\n  id: other\n  version: {declared}\n"));
            let (meta, report) = extract(&extractor(), PATH, &text);
            assert_eq!(meta.unwrap().ontology_version.as_deref(), kept);
            assert_eq!(
                report.notices[0].kind,
                NoticeKind::OntologyNotLoaded {
                    id: "other".to_string()
                }
            );
        }
    }

    #[test]
    fn a_document_without_a_scope_is_skipped_and_reported() {
        let (meta, report) = extract(&extractor(), "elsewhere/n.md", &document(""));
        assert!(meta.is_none());
        assert_eq!(report.skipped[0].path, "elsewhere/n.md");
        assert!(report.skipped[0].problem.problem_type.contains("no-scope"));
    }

    #[test]
    fn a_document_that_the_rules_contradict_each_other_for_is_skipped_and_reported() {
        let mut extractor = extractor();
        let rules = "[[rules]]\nnamespace = 'semantic'\nscope = 'a/wide'\n\
                     [[rules]]\npath = 'plans/**'\nscope = 'a/own'";
        extractor.scopes = ScopeRules::parse(rules, "test").unwrap();
        let text = document("namespace: _semantic/plans\n");
        let (meta, report) = extract(&extractor, "plans/n.md", &text);
        assert!(meta.is_none());
        let problem = &report.skipped[0].problem;
        assert!(problem.problem_type.contains("invalid-scopes"));
        assert!(
            problem.detail.contains("'_semantic/plans'"),
            "{}",
            problem.detail
        );
    }

    #[test]
    fn the_digest_is_sha_256() {
        assert_eq!(
            content_hash("abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn the_commit_is_known_only_in_a_checkout() {
        let commit = source_commit(&fixture("corpus")).unwrap();
        assert_eq!(commit.len(), 40);
        // On Windows this is the long form of the path, which Git may refuse.
        let whole = fixture("corpus").canonicalize().unwrap();
        assert_eq!(source_commit(&whole), Some(commit));
        assert_eq!(source_commit(Path::new("/")), None);
        assert_eq!(source_commit(Path::new("/no/such/folder")), None);
    }
    #[test]
    fn a_new_identifier_at_a_path_ends_the_old_document() {
        let mut index = new_index("new-identifier");
        let (old, _) = extract(&extractor(), PATH, &document(""));
        let old = old.unwrap();
        let mut new = old.clone();
        new.id = "urn:mif:00000000-0000-4000-8000-000000000001"
            .parse()
            .unwrap();
        new.acl_scope = "local/secret".parse().unwrap();
        let writer = index.writer().unwrap();
        writer.put_doc(&old).unwrap();
        writer.put_doc(&new).unwrap();
        writer.commit().unwrap();
        assert_eq!(index.doc(&old.id, &holding("local/board")).unwrap(), None);
        assert!(
            index
                .doc(&new.id, &holding("local/secret"))
                .unwrap()
                .is_some()
        );
    }

    #[test]
    fn two_documents_cannot_share_an_identifier() {
        let mut index = new_index("shared-identifier");
        let (first, _) = extract(&extractor(), PATH, &document(""));
        let (second, _) = extract(&extractor(), "_shared/n.md", &document(""));
        let (first, second) = (first.unwrap(), second.unwrap());
        let writer = index.writer().unwrap();
        writer.put_doc(&first).unwrap();
        let problem = writer.put_doc(&second).unwrap_err().to_problem();
        let text = problem.detail;
        assert!(
            text.contains(PATH) && text.contains("_shared/n.md"),
            "{text}"
        );
        // A document that has moved is removed from where it was first.
        writer.remove_doc(&first.id).unwrap();
        writer.put_doc(&second).unwrap();
        writer.commit().unwrap();
        assert_eq!(index.doc(&first.id, &holding("local/board")).unwrap(), None);
        assert_eq!(
            index.doc(&second.id, &holding("local/_shared")).unwrap(),
            Some(second)
        );
    }

    #[test]
    fn an_end_in_the_far_future_is_still_the_future() {
        let mut index = new_index("far-future");
        for (ttl, created) in [("P9000Y", "2025-02-01"), ("P1D", "9999-12-31")] {
            let text =
                document(&format!("temporal:\n  ttl: {ttl}\n")).replace("2025-02-01", created);
            let (meta, _) = extract(&extractor(), PATH, &text);
            let writer = index.writer().unwrap();
            writer.put_doc(&meta.unwrap()).unwrap();
            writer.commit().unwrap();
            let id = "6fc7dceb-022c-5ab1-8efd-ff4b4de7251d".parse().unwrap();
            let found = index.doc(&id, &holding("local/board")).unwrap().unwrap();
            let end = found.window().until.unwrap();
            assert_eq!(end.to_string(), "9999-12-31T23:59:59.999999Z");
        }
    }
}
