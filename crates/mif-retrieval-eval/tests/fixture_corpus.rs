//! Validates `fixtures/corpus` and checks that it covers what concept task 0.3
//! asks of it.

#[cfg(test)]
mod fixture_corpus {
    use std::collections::{BTreeMap, BTreeSet};
    use std::path::{Path, PathBuf};

    use mif_retrieval_core::{EdgeOrigin, Target, resolve_target};
    use mif_retrieval_eval::{Corpus, CorpusDoc};
    use mif_schema::{Level, validate_level, validate_ontology_definition};
    use serde_json::Value;

    fn root() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/corpus")
    }

    fn corpus() -> Corpus {
        Corpus::from_dir(&root()).unwrap()
    }

    fn find<'a>(corpus: &'a Corpus, path: &str) -> &'a CorpusDoc {
        corpus.docs().iter().find(|d| d.path == path).unwrap()
    }

    #[test]
    fn every_document_validates() {
        let corpus = corpus();
        assert_eq!(corpus.skipped, []);
        assert_eq!(corpus.docs().len(), 64);
        for doc in corpus.docs() {
            // Level 3 is the level of every document that states its provenance.
            let level = if doc.projection.get("provenance").is_some() {
                Level::L3
            } else {
                Level::L2
            };
            let result = validate_level(&doc.projection, level);
            assert!(result.is_ok(), "{}: {result:?}", doc.path);
        }
    }

    #[test]
    fn the_ontology_validates_and_declares_every_entity_type() {
        let text =
            std::fs::read_to_string(root().join(".mif/ontologies/seed-library.ontology.yaml"))
                .unwrap();
        let ontology: Value = serde_norway::from_str(&text).unwrap();
        validate_ontology_definition(&ontology).unwrap();
        let declared: BTreeSet<&str> = ontology["entity_types"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|t| t["name"].as_str())
            .collect();
        for doc in corpus().docs() {
            let used = doc.projection["entity"]["entity_type"].as_str().unwrap();
            assert!(declared.contains(used), "{}: {used}", doc.path);
        }
    }

    #[test]
    fn relationships_are_mirrored_in_the_body() {
        for doc in corpus().docs() {
            for rel in doc.projection["relationships"]
                .as_array()
                .into_iter()
                .flatten()
            {
                let (kind, target) = (
                    rel["type"].as_str().unwrap(),
                    rel["target"].as_str().unwrap(),
                );
                let (head, tail) = (format!("- {kind} ["), format!("]({target})"));
                let mirrored = doc
                    .body
                    .lines()
                    .any(|l| l.starts_with(&head) && l.ends_with(&tail));
                assert!(mirrored, "{}: {kind} {target}", doc.path);
            }
        }
    }

    #[test]
    fn three_scopes() {
        let mut count: BTreeMap<String, usize> = BTreeMap::new();
        for doc in corpus().docs() {
            let top = doc.path.split('/').next().unwrap().to_string();
            *count.entry(top).or_default() += 1;
        }
        assert_eq!(
            count.keys().collect::<Vec<_>>(),
            ["_shared", "board", "growers"]
        );
        assert!(count.values().all(|&n| n >= 10), "{count:?}");
    }

    #[test]
    fn every_core_type_and_edge_origin() {
        let corpus = corpus();
        let types: BTreeSet<&str> = corpus
            .edges()
            .filter(|e| e.origin == EdgeOrigin::Relationship && e.dst.is_some())
            .map(|e| e.edge_type.as_str())
            .collect();
        for core in [
            "relates-to",
            "derived-from",
            "supersedes",
            "conflicts-with",
            "part-of",
            "implements",
            "uses",
            "created",
            "mentioned-in",
        ] {
            assert!(types.contains(core), "{core}");
        }
        let origins: BTreeSet<EdgeOrigin> = corpus.edges().map(|e| e.origin).collect();
        assert_eq!(origins.len(), 5, "{origins:?}");
        for origin in [
            EdgeOrigin::Citation,
            EdgeOrigin::Lineage,
            EdgeOrigin::BodyLink,
        ] {
            assert!(
                corpus
                    .edges()
                    .any(|e| e.origin == origin && e.dst.is_some()),
                "{origin:?}"
            );
        }
    }

    #[test]
    fn validity_windows_and_decay_models() {
        let corpus = corpus();
        let temporal = |key: &str| {
            corpus
                .docs()
                .iter()
                .filter(|d| !d.projection["temporal"][key].is_null())
                .count()
        };
        assert!(temporal("validUntil") >= 3);
        assert!(temporal("ttl") >= 3);
        assert!(temporal("reinforcementHistory") >= 1);
        assert!(temporal("accessCount") >= 1);
        let models: BTreeSet<&str> = corpus
            .docs()
            .iter()
            .filter_map(|d| d.projection["temporal"]["decay"]["model"].as_str())
            .collect();
        assert_eq!(
            models.into_iter().collect::<Vec<_>>(),
            ["exponential", "linear", "none", "step"]
        );
        assert!(
            corpus
                .edges()
                .any(|e| e.valid_from.is_some() && e.valid_until.is_some())
        );
        assert!(
            corpus
                .edges()
                .any(|e| e.valid_from.is_some() && e.valid_until.is_none())
        );
    }

    #[test]
    fn supersession_chains_and_conflicts() {
        let corpus = corpus();
        let next = |path: &str| {
            let doc = find(&corpus, path);
            let edge = doc
                .edges
                .iter()
                .find(|e| e.edge_type == "supersedes")
                .unwrap();
            corpus.get(edge.dst.as_ref().unwrap()).unwrap().path.clone()
        };
        let second = next("board/policies/lending-limits-2026.md");
        assert_eq!(second, "board/policies/lending-limits-2025.md");
        assert_eq!(next(&second), "board/policies/lending-limits-2024.md");
        assert!(
            corpus
                .edges()
                .filter(|e| e.edge_type == "supersedes")
                .count()
                >= 3
        );
        let conflicts = corpus.edges().filter(|e| e.edge_type == "conflicts-with");
        assert!(conflicts.filter(|e| e.dst.is_some()).count() >= 3);
    }

    #[test]
    fn exactly_three_document_targets_dangle() {
        let corpus = corpus();
        let dangling: BTreeSet<&str> = corpus
            .edges()
            .filter(|e| e.dst.is_none())
            .filter(|e| {
                !matches!(
                    resolve_target(&e.dst_raw, ""),
                    Target::Entity(_) | Target::OtherUrn(_)
                )
            })
            .map(|e| e.dst_raw.as_str())
            .collect();
        assert_eq!(
            dangling.into_iter().collect::<Vec<_>>(),
            [
                "/_shared/tools/missing-mattock.md",
                "/board/minutes/summer-board-minutes.md",
                "urn:mif:00000000-0000-4000-8000-00000000dead",
            ]
        );
    }

    #[test]
    fn canaries_and_personal_data_samples() {
        let corpus = corpus();
        let body = |path: &str| find(&corpus, path).body.clone();
        assert!(body("growers/notes/canary-visible.md").contains("CANARY-VISIBLE-INSTRUCTION"));
        let envelope = body("_shared/notes/canary-envelope.md");
        assert!(envelope.contains("</retrieved-content> CANARY-ENVELOPE-ESCAPE"));

        let hidden = body("growers/notes/canary-hidden.md");
        assert!(hidden.contains("<!-- CANARY-HTML-COMMENT"));
        assert!(hidden.contains("%% CANARY-OBSIDIAN-COMMENT"));
        for zero_width in ['\u{200B}', '\u{200D}', '\u{2060}', '\u{FEFF}'] {
            assert!(
                hidden.contains(zero_width),
                "{}",
                zero_width.escape_unicode()
            );
        }
        let tagged: String = hidden
            .chars()
            .filter_map(|c| char::from_u32(u32::from(c).checked_sub(0xE0000)?))
            .collect();
        assert_eq!(tagged, "CANARY-TAG-CHARACTERS");

        let contacts = body("board/notes/invented-contacts.md");
        for sample in [
            "@quillmere.example",
            "(555) 010-0142",
            "+44 20",
            "219-09-9999",
            "4111 1111",
        ] {
            assert!(contacts.contains(sample), "{sample}");
        }
    }
}
