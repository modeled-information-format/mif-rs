//! Rankings over small graphs, against masses that were worked out by hand.
//!
//! The mass of a node is `(1 - d) * start + d * (what its neighbors pass on)`,
//! which for these graphs is a few linear equations. Each test gives them.

#[cfg(test)]
mod ranking {
    use std::collections::BTreeSet;

    use mif_retrieval_core::{DocId, Edge, EdgeOrigin, Instant};
    use mif_retrieval_graph::{RankGraph, RankOptions, Seeds, TypeWeights, Walked};
    use mif_retrieval_store::{GraphDoc, PassageKey, RankSource};
    use serde_json::Value;

    const HALF: f64 = 0.5;

    fn id(n: usize) -> DocId {
        DocId::parse(&format!("00000000-0000-4000-8000-{n:012}")).unwrap()
    }

    fn day(text: &str) -> Instant {
        Instant::parse(text).unwrap()
    }

    /// Documents 1 to `docs`, with edges as source, type, and target.
    fn source(docs: usize, edges: &[(usize, &str, usize)]) -> RankSource {
        let doc = |n| GraphDoc {
            id: id(n),
            source: format!("{n}.md"),
            title: None,
            namespace: None,
            concept_type: None,
            entity_type: None,
            created: None,
            modified: None,
            recorded_at: None,
            valid_from: None,
            valid_until: None,
            lapses_at: None,
        };
        let edge = |(ord, (src, edge_type, dst)): (u32, &(usize, &str, usize))| Edge {
            origin_doc: id(*src),
            src: id(*src),
            dst: Some(id(*dst)),
            dst_raw: String::new(),
            edge_type: (*edge_type).to_string(),
            strength: 1.0,
            origin: EdgeOrigin::Relationship,
            role: None,
            derived: false,
            ord,
            valid_from: None,
            valid_until: None,
            metadata: Value::Null,
        };
        RankSource {
            docs: (1..=docs).map(doc).collect(),
            edges: (0..).zip(edges).map(edge).collect(),
            ..RankSource::default()
        }
    }

    /// A document that does not hold passes nothing on, also where another
    /// mentions it as an entity.
    #[test]
    fn a_lapsed_document_is_no_bridge_as_an_entity() {
        let mut source = source(3, &[(2, "relates-to", 3)]);
        source.docs[1].valid_until = Some(day("2026-01-01"));
        source.mentions = vec![(id(1), id(2).to_string())];
        let walked = graph(&source, &typed()).rank(&named(&[1]), HALF);
        assert_scores(&walked, &[(1, 1.0)]);
    }

    /// One that says itself that it was replaced is a version like any other.
    #[test]
    fn a_version_may_say_itself_what_replaced_it() {
        let mut source = source(2, &[(1, "superseded-by", 2)]);
        source.docs[0].valid_until = Some(day("2026-01-01"));
        let options = RankOptions {
            at: Some(day("2026-06-01")),
            weights: &typed(),
            trust: false,
            named: &[id(2)].into(),
        };
        let walked = RankGraph::new(&source, &options).rank(&named(&[2]), HALF);
        assert_eq!(walked.documents.len(), 2);
    }

    fn typed() -> TypeWeights {
        let declared = [("uses", 0.7), ("relates-to", 0.3)];
        TypeWeights::new(
            declared
                .map(|(name, weight)| (name.to_string(), weight))
                .into(),
        )
    }

    fn graph(source: &RankSource, weights: &TypeWeights) -> RankGraph {
        let options = RankOptions {
            at: Some(day("2026-06-01")),
            weights,
            trust: false,
            named: &BTreeSet::new(),
        };
        RankGraph::new(source, &options)
    }

    /// The seeds of a question that names the documents `named`.
    fn named(named: &[usize]) -> Seeds {
        let seed = |n: &usize| (id(*n).to_string(), 1.0);
        Seeds {
            entities: named.iter().map(seed).collect(),
            passages: Vec::new(),
        }
    }

    fn assert_scores(walked: &Walked, expected: &[(usize, f64)]) {
        let found: Vec<&DocId> = walked.documents.iter().map(|(doc, _)| doc).collect();
        let docs: Vec<DocId> = expected.iter().map(|(n, _)| id(*n)).collect();
        assert_eq!(found, docs.iter().collect::<Vec<_>>());
        for ((doc, score), (_, expected)) in walked.documents.iter().zip(expected) {
            assert!((score - expected).abs() < 1e-5, "{doc}: {score}");
        }
    }

    /// `a = 1/2 + (b + c) / 2` and `b + c = a / 2`, so `a = 2/3`; b and c
    /// share 1/3 by their weights.
    #[test]
    fn what_a_document_passes_on_is_shared_by_weight() {
        let source = source(3, &[(1, "supersedes", 2), (3, "relates-to", 1)]);
        let third = 1.0 / 3.0;
        let walked = graph(&source, &typed()).rank(&named(&[1]), HALF);
        let (b, c) = (third / 1.3, third * 0.3 / 1.3);
        assert_scores(&walked, &[(1, 2.0 * third), (2, b), (3, c)]);
        assert_eq!(walked.reached[&id(1)], 0);
        assert_eq!(walked.reached[&id(3)], 1);
        assert_eq!(walked.seeds, [id(1)].into());

        // Alike in all, so in the order of their identifiers.
        let walked = graph(&source, &TypeWeights::uniform()).rank(&named(&[1]), HALF);
        assert_scores(
            &walked,
            &[(1, 2.0 * third), (2, third / 2.0), (3, third / 2.0)],
        );
        assert!(
            walked.documents[1]
                .1
                .total_cmp(&walked.documents[2].1)
                .is_eq()
        );
    }

    /// With damping 0.85, `a = 0.15 + 0.85 b` and `b = 0.85 a`.
    #[test]
    fn damping_is_how_often_an_edge_is_followed() {
        let source = source(2, &[(1, "uses", 2)]);
        let walked = graph(&source, &typed()).rank(&named(&[1]), 0.85);
        let a = 0.15 / 0.85_f64.mul_add(-0.85, 1.0);
        assert_scores(&walked, &[(1, a), (2, 0.85 * a)]);
    }

    /// Document 1 has the passages p and q, and a question starts at p:
    /// `a = (p + q) / 2`, `p = 1/2 + a/4`, `q = a/4`, so `a = 1/3` and
    /// `p = 7/12`. A document counts with its best passage.
    #[test]
    fn a_document_counts_with_its_best_passage() {
        let mut source = source(1, &[]);
        source.passages = vec![(PassageKey(7), id(1)), (PassageKey(8), id(1))];
        let seeds = Seeds {
            passages: vec![(PassageKey(7), 0.2)],
            entities: Vec::new(),
        };
        let walked = graph(&source, &typed()).rank(&seeds, HALF);
        assert_scores(&walked, &[(1, 11.0 / 12.0)]);
        assert_eq!(walked.seeds, [id(1)].into());
        assert_eq!(walked.reached[&id(1)], 1);
    }

    /// Two documents name the entity e: `a = 1/2 + e/4`, `e = (a + b) / 2`,
    /// `b = e/4`, so `a = 7/12` and `b = 1/12`.
    #[test]
    fn documents_that_name_one_entity_are_near() {
        let mut source = source(3, &[]);
        source.mentions = vec![(id(1), "urn:x:e".into()), (id(2), "urn:x:f".into())];
        let alone = graph(&source, &typed()).rank(&named(&[1]), HALF);
        assert_eq!(alone.documents.len(), 1);

        source.merged = [("urn:x:f".to_string(), "urn:x:e".to_string())].into();
        let merged = graph(&source, &typed());
        assert_scores(
            &merged.rank(&named(&[1]), HALF),
            &[(1, 7.0 / 12.0), (2, 1.0 / 12.0)],
        );
        // The one that was merged is the one that was kept.
        let from = |urn: &str| {
            let entities = vec![(urn.to_string(), 1.0)];
            let seeds = Seeds {
                entities,
                ..Seeds::default()
            };
            merged.rank(&seeds, HALF).documents
        };
        assert_eq!(from("urn:x:f"), from("urn:x:e"));
    }

    /// Nothing leaves document 2, so all that a walk does there is start
    /// again: both keep the half that each has.
    #[test]
    fn a_document_with_no_edge_keeps_its_share() {
        let walked = graph(&source(2, &[]), &typed()).rank(&named(&[1, 2]), HALF);
        assert_scores(&walked, &[(1, 0.5), (2, 0.5)]);
        let nothing = graph(&source(2, &[]), &typed()).rank(&named(&[9]), HALF);
        assert_eq!(nothing, Walked::default());
    }

    #[test]
    fn a_walk_goes_three_hops() {
        let chain: Vec<_> = (1..5).map(|n| (n, "uses", n + 1)).collect();
        let walked = graph(&source(5, &chain), &typed()).rank(&named(&[1]), HALF);
        let reached: Vec<usize> = walked.reached.values().copied().collect();
        assert_eq!(reached, [0, 1, 2, 3]);
    }

    #[test]
    fn only_what_holds_is_walked_and_trust_counts_where_it_is_switched_on() {
        let edges = [
            (1, "uses", 2),
            (3, "uses", 1),
            (1, "uses", 4),
            (1, "uses", 5),
        ];
        let mut source = source(5, &edges);
        source.docs[3].valid_until = Some(day("2026-01-01"));
        source.edges[3].valid_from = Some(day("2027-01-01"));
        source.trust = [(id(1), "verified".into()), (id(3), "uncertain".into())].into();
        let walked = graph(&source, &typed()).rank(&named(&[1]), HALF);
        assert_eq!(walked.reached.len(), 3);

        let weights = typed();
        let options = RankOptions {
            at: None,
            weights: &weights,
            trust: true,
            named: &BTreeSet::new(),
        };
        let walked = RankGraph::new(&source, &options).rank(&named(&[1]), HALF);
        let share = |n: usize| walked.documents.iter().find(|d| d.0 == id(n)).unwrap().1;
        assert!((share(3) / share(2) - 0.3).abs() < 1e-4);
        assert_eq!(walked.reached.len(), 5);
    }

    /// A question about an earlier day names the document of today, and the
    /// one that held then is two versions before it.
    #[test]
    fn earlier_versions_of_what_is_named_are_reached() {
        let mut source = source(
            4,
            &[(1, "supersedes", 2), (2, "supersedes", 3), (1, "uses", 4)],
        );
        source.docs[0].valid_from = Some(day("2026-01-01"));
        source.docs[1].valid_from = Some(day("2025-01-01"));
        source.docs[3].valid_from = Some(day("2026-01-01"));
        let weights = typed();
        let reached = |named: &BTreeSet<DocId>| {
            let options = RankOptions {
                at: Some(day("2024-06-01")),
                weights: &weights,
                trust: false,
                named,
            };
            let seeds = super::ranking::named(&[1]);
            RankGraph::new(&source, &options).rank(&seeds, HALF).reached
        };
        assert!(reached(&BTreeSet::new()).is_empty());
        let reached: Vec<DocId> = reached(&[id(1)].into()).into_keys().collect();
        assert_eq!(reached, [id(1), id(2), id(3)]);
    }

    #[test]
    fn neighbors_rank_by_the_relationship_and_where_they_were_reached_from() {
        let edges = [
            (1, "relates-to", 2),
            (1, "uses", 3),
            (4, "relates-to", 3),
            (3, "uses", 5),
        ];
        let graph = graph(&source(5, &edges), &typed());
        let found = graph.expand(&[(id(1), 0.5), (id(4), 1.0)]);
        let expected = [(3, 0.5 * 0.7), (2, 0.5 * 0.3)];
        assert_eq!(found, expected.map(|(n, score)| (id(n), score)));

        let ties = graph.ties([&id(1), &id(3), &id(4)]);
        let ties: Vec<_> = ties
            .iter()
            .map(|t| (&t.source, t.edge_type.as_str()))
            .collect();
        assert_eq!(ties, [(&id(1), "uses"), (&id(4), "relates-to")]);
    }
}
