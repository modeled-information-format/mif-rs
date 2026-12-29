//! Validates `fixtures/proving/corpus` and checks that it has the properties
//! the pinned vault lacks.

#[cfg(test)]
mod proving_corpus {
    use std::collections::{BTreeMap, BTreeSet};
    use std::path::{Path, PathBuf};

    use mif_retrieval_core::{DocId, Edge, Instant, Window};
    use mif_retrieval_eval::{Corpus, CorpusDoc};
    use mif_schema::{Level, validate_level, validate_ontology_definition};
    use serde_json::Value;

    fn root() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/proving/corpus")
    }

    fn corpus() -> Corpus {
        Corpus::from_dir(&root()).unwrap()
    }

    fn now() -> Instant {
        Instant::parse("2026-06-01").unwrap()
    }

    fn window(doc: &CorpusDoc) -> Window {
        Window::of_document(&doc.projection)
    }

    #[test]
    fn every_document_validates_and_has_its_own_title() {
        let corpus = corpus();
        assert_eq!(corpus.skipped, []);
        assert_eq!(corpus.docs().len(), 398);
        for doc in corpus.docs() {
            let result = validate_level(&doc.projection, Level::L3);
            assert!(result.is_ok(), "{}: {result:?}", doc.path);
        }
        let titles: BTreeSet<_> = corpus.docs().iter().map(|d| &d.title).collect();
        assert_eq!(titles.len(), corpus.docs().len());
    }

    #[test]
    fn the_ontology_validates_and_declares_every_entity_type() {
        let file = root().join(".mif/ontologies/skerrow-ferries.ontology.yaml");
        let text = std::fs::read_to_string(file).unwrap();
        let ontology: Value = serde_norway::from_str(&text).unwrap();
        validate_ontology_definition(&ontology).unwrap();
        let types = ontology["entity_types"].as_array().unwrap();
        let declared: BTreeSet<&str> = types.iter().filter_map(|t| t["name"].as_str()).collect();
        let corpus = corpus();
        let used: BTreeSet<&str> = corpus
            .docs()
            .iter()
            .filter_map(CorpusDoc::entity_type)
            .collect();
        assert_eq!(used, declared);
    }

    /// A document's edges of one type with dates follow one another: no day
    /// has two answers, and no day between the first and now has none.
    #[test]
    fn dated_edges_are_back_to_back() {
        let corpus = corpus();
        let mut periods: BTreeMap<(&DocId, &str), Vec<&Edge>> = BTreeMap::new();
        for edge in corpus.edges().filter(|e| e.valid_from.is_some()) {
            let key = (&edge.src, edge.edge_type.as_str());
            periods.entry(key).or_default().push(edge);
        }
        assert!(periods.len() >= 100, "{}", periods.len());
        for ((src, kind), mut edges) in periods {
            edges.sort_by_key(|e| e.valid_from);
            for pair in edges.windows(2) {
                let what = format!("{src:?} {kind}");
                assert_eq!(pair[0].valid_until, pair[1].valid_from, "{what}");
                assert_ne!(pair[0].dst, pair[1].dst, "{what}");
            }
            let last = edges.last().unwrap();
            assert_eq!(last.valid_until, None);
            assert!(last.valid_from < Some(now()));
        }
    }

    #[test]
    fn versions_replace_one_another_without_a_gap() {
        let corpus = corpus();
        let mut links = 0;
        for edge in corpus.edges().filter(|e| e.edge_type == "supersedes") {
            let newer = window(corpus.get(&edge.src).unwrap());
            let older = window(corpus.get(edge.dst.as_ref().unwrap()).unwrap());
            assert!(older.until.is_some() && older.until == newer.from);
            links += 1;
        }
        assert_eq!(links, 16 * 3 + 12 * 2);
    }

    #[test]
    fn some_documents_have_expired_and_some_have_not_begun() {
        let corpus = corpus();
        let windows: Vec<Window> = corpus.docs().iter().map(window).collect();
        let expired = windows
            .iter()
            .filter(|w| w.until <= Some(now()) && w.until.is_some());
        assert!(expired.count() >= 100);
        assert_eq!(windows.iter().filter(|w| w.from > Some(now())).count(), 3);
        let has = |key: &str| {
            let temporal = corpus.docs().iter().map(|d| &d.projection["temporal"]);
            temporal.filter(|t| t.get(key).is_some()).count()
        };
        assert!(has("ttl") >= 20 && has("decay") >= 20);
    }

    #[test]
    fn exactly_two_targets_dangle() {
        assert_eq!(corpus().edges().filter(|e| e.dst.is_none()).count(), 2);
    }
}
