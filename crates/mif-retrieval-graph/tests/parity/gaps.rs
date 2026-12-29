//! What the documents lack (design, "What the documents lack"). The plugin
//! has no such tool; the graph is invented.

use mif_retrieval_core::DocId;
use mif_retrieval_graph::{Direction, GapKind, GapQuery, Gaps, Page};
use mif_retrieval_store::GraphDoc;

use crate::support::{Named, doc, edge, id};

/// Twelve pumps and twelve rules. Each pump is bound by its rule, and each
/// rule but the last two binds its pump back. The last pump is not in the
/// yard, as the others are. One pump is also fed from a file that is not
/// there, and from a place that is no document.
fn yard() -> Named {
    let typed = |n: usize, path: String, entity: &str| GraphDoc {
        entity_type: Some(entity.to_string()),
        ..doc(n, &path)
    };
    let mut docs = vec![typed(100, "yard.md".to_string(), "site")];
    let mut edges = Vec::new();
    for n in 1..=12 {
        let (pump, rule) = (id(n), id(n + 20));
        docs.push(typed(n, format!("pumps/p{n:02}.md"), "pump"));
        docs.push(typed(n + 20, format!("rules/r{n:02}.md"), "rule"));
        edges.push(edge(&pump, "bound-by", Some(&rule), "", 0));
        if n <= 10 {
            edges.push(edge(&rule, "binds", Some(&pump), "", 0));
        }
        if n <= 11 {
            edges.push(edge(&pump, "part-of", Some(&id(100)), "", 1));
        }
    }
    edges.push(edge(&id(1), "fed-from", None, "/tanks/t1.md", 2));
    edges.push(edge(
        &id(1),
        "fed-from",
        None,
        "urn:mif:entity:place:weir",
        3,
    ));
    Named::new(docs, edges, "2026-12-17")
}

fn gaps(g: &Named, kinds: &[GapKind], entity_types: &[&str]) -> Gaps {
    g.graph.gaps(&GapQuery {
        kinds: kinds.to_vec(),
        entity_types: entity_types.iter().map(ToString::to_string).collect(),
        types: Vec::new(),
        include_expired: false,
        page: Page {
            limit: 100,
            offset: 0,
        },
    })
}

#[test]
fn the_rules_are_learned_and_the_gaps_come_by_kind() {
    use GapKind::{BrokenTarget, MissingUsual, OneSided};
    let g = yard();
    let found = gaps(&g, &[], &[]);
    let pairs = found.inverses.iter();
    let pairs = pairs.map(|p| (p.edge_type.as_str(), p.inverse.as_str(), p.have, p.of));
    assert_eq!(
        pairs.collect::<Vec<_>>(),
        [("binds", "bound-by", 10, 10), ("bound-by", "binds", 10, 12)]
    );
    let usual = found.usual.iter();
    let usual = usual.map(|u| {
        (
            u.entity_type.as_str(),
            u.edge_type.as_str(),
            u.direction,
            u.have,
            u.of,
        )
    });
    assert_eq!(
        usual.collect::<Vec<_>>(),
        [
            ("pump", "bound-by", Direction::Outgoing, 12, 12),
            ("pump", "part-of", Direction::Outgoing, 11, 12),
            ("pump", "binds", Direction::Incoming, 10, 12),
            ("rule", "binds", Direction::Outgoing, 10, 12),
            ("rule", "bound-by", Direction::Incoming, 12, 12),
        ]
    );
    let name = |id: &Option<DocId>| id.as_ref().map(|id| g.name(id));
    let listed = found.gaps.iter().map(|gap| {
        (
            gap.kind,
            g.name(&gap.id),
            name(&gap.other),
            gap.edge_type.as_str(),
            gap.expected.as_deref().or(gap.target.as_deref()),
            (gap.have, gap.of),
        )
    });
    assert_eq!(
        listed.collect::<Vec<_>>(),
        [
            (
                OneSided,
                "rules/r11.md",
                Some("pumps/p11.md"),
                "bound-by",
                Some("binds"),
                (10, 12)
            ),
            (
                OneSided,
                "rules/r12.md",
                Some("pumps/p12.md"),
                "bound-by",
                Some("binds"),
                (10, 12)
            ),
            // A place is no document, so only the file is a broken target.
            (
                BrokenTarget,
                "pumps/p01.md",
                None,
                "fed-from",
                Some("/tanks/t1.md"),
                (0, 0)
            ),
            // The surest rule first: 11 of 12, then 10 of 12.
            (
                MissingUsual,
                "pumps/p12.md",
                None,
                "part-of",
                None,
                (11, 12)
            ),
            (MissingUsual, "pumps/p11.md", None, "binds", None, (10, 12)),
            (MissingUsual, "pumps/p12.md", None, "binds", None, (10, 12)),
            (MissingUsual, "rules/r11.md", None, "binds", None, (10, 12)),
            (MissingUsual, "rules/r12.md", None, "binds", None, (10, 12)),
        ]
    );
    assert_eq!((found.total, found.next_offset), (8, None));
    assert_eq!(found.kinds[&MissingUsual], 5);
}

#[test]
fn a_question_can_be_about_one_kind_and_one_entity_type() {
    let g = yard();
    let found = gaps(&g, &[GapKind::MissingUsual], &["rule"]);
    let listed: Vec<_> = found.gaps.iter().map(|gap| g.name(&gap.id)).collect();
    assert_eq!(listed, ["rules/r11.md", "rules/r12.md"]);
    // The rules are those of all the documents, whatever is asked for.
    assert_eq!(found.usual.len(), 5);
}
