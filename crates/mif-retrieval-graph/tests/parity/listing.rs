//! The plugin's tests of `mif_vault_list_relationships` in `tests/mcp.test.ts`,
//! at the commit in `eval/plugin.lock`, on its test vault's notes.

use mif_retrieval_graph::{
    Combine, Counts, Direction, Follow, Page, PathStep, RelationshipQuery, Relationships,
};

use crate::support::{Named, follow, id, notes};

const INCIDENT: &str = "episodic/incident-2026-01-rate-spike.md";
const POLICY: &str = "semantic/rate-limit-policy.md";
const RUNBOOK: &str = "procedural/rotate-api-keys.md";
const OLD: &str = "semantic/old-limit.md";

/// The policy, the incident it is from, the runbook it names and is named by,
/// and a limit that stopped holding on 2026-02-01.
fn vault(when: &str) -> Named {
    let note = |n: usize, path: &str, rest: &str| {
        let head = format!(
            "---\nid: {}\ntype: semantic\ncreated: 2026-01-08T03:12:00Z\n",
            id(n).uuid()
        );
        (
            path.to_string(),
            format!("{head}title: {path}\n{rest}---\n\nText.\n"),
        )
    };
    let list = [
        note(1, INCIDENT, ""),
        note(
            2,
            POLICY,
            "relationships:\n  - type: derived-from\n    \
             target: /episodic/incident-2026-01-rate-spike.md\n    strength: 0.9\n  \
             - type: relates-to\n    target: /procedural/rotate-api-keys.md\n",
        ),
        note(
            3,
            RUNBOOK,
            "relationships:\n  - type: relates-to\n    target: /semantic/rate-limit-policy.md\n",
        ),
        note(
            4,
            OLD,
            "temporal:\n  \"@type\": TemporalMetadata\n  validFrom: 2025-06-01T00:00:00Z\n  \
             validUntil: 2026-02-01T00:00:00Z\n\
             relationships:\n  - type: relates-to\n    target: /semantic/rate-limit-policy.md\n",
        ),
    ];
    notes(&list, when)
}

fn now() -> Named {
    vault("2026-12-17")
}

fn query(g: &Named, names: &[&str]) -> RelationshipQuery {
    RelationshipQuery::of(names.iter().map(|name| g.id(name).clone()).collect())
}

/// Hop, the document it was read from, type, direction, and the far end.
type Row<'a> = (usize, &'a str, &'a str, Direction, &'a str);

fn rows<'a>(g: &'a Named, found: &'a Relationships) -> Vec<Row<'a>> {
    let row = |r: &'a mif_retrieval_graph::Related| {
        let to = g.name(r.to.as_ref().unwrap());
        (
            r.hop,
            g.name(&r.from),
            r.edge_type.as_str(),
            r.direction,
            to,
        )
    };
    found.relationships.iter().map(row).collect()
}

fn ends<'a>(g: &'a Named, found: &'a Relationships) -> Vec<&'a str> {
    rows(g, found).into_iter().map(|row| row.4).collect()
}

#[test]
fn relationships_go_both_ways_and_expired_ends_are_counted() {
    let g = now();
    let found = g.graph.relationships(&query(&g, &[POLICY])).unwrap();
    assert_eq!(
        rows(&g, &found),
        [
            (1, POLICY, "derived-from", Direction::Outgoing, INCIDENT),
            (1, POLICY, "relates-to", Direction::Outgoing, RUNBOOK),
            (1, POLICY, "relates-to", Direction::Incoming, RUNBOOK),
        ]
    );
    let strength = serde_json::to_value(&found.relationships[0]).unwrap();
    assert_eq!(strength["strength"], 0.9);
    assert_eq!((found.total, found.excluded_expired), (3, 1));
    assert_eq!(found.types, ["derived-from", "relates-to"]);
    let all = RelationshipQuery {
        follow: Follow {
            include_expired: true,
            ..Follow::default()
        },
        ..query(&g, &[POLICY])
    };
    assert!(ends(&g, &g.graph.relationships(&all).unwrap()).contains(&OLD));
    let g = vault("2026-01-20");
    let past = g.graph.relationships(&query(&g, &[POLICY])).unwrap();
    assert_eq!(past.excluded_expired, 0);
}

#[test]
fn a_listing_follows_hops_narrows_and_pages() {
    let g = now();
    let two = RelationshipQuery {
        depth: 2,
        ..query(&g, &[INCIDENT])
    };
    let two = g.graph.relationships(&two).unwrap();
    assert_eq!(
        rows(&g, &two),
        [
            (1, INCIDENT, "derived-from", Direction::Incoming, POLICY),
            (2, POLICY, "relates-to", Direction::Outgoing, RUNBOOK),
            (2, POLICY, "relates-to", Direction::Incoming, RUNBOOK),
        ]
    );
    let typed = RelationshipQuery {
        follow: follow(&["DerivedFrom"], Some(Direction::Outgoing)),
        ..query(&g, &[POLICY])
    };
    assert_eq!(g.graph.relationships(&typed).unwrap().total, 1);
    let page = |offset| {
        let page = Page { limit: 2, offset };
        let found = g.graph.relationships(&RelationshipQuery {
            page,
            ..query(&g, &[POLICY])
        });
        let found = found.unwrap();
        (found.relationships.len(), found.total, found.next_offset)
    };
    assert_eq!(page(0), (2, 3, Some(2)));
    assert_eq!(page(2), (1, 3, None));
    assert_eq!(page(9), (0, 3, None));
}

fn counts(outgoing: &[(&str, usize)], incoming: &[(&str, usize)]) -> Counts {
    let side = |list: &[(&str, usize)]| list.iter().map(|(t, n)| ((*t).to_string(), *n)).collect();
    Counts {
        outgoing: side(outgoing),
        incoming: side(incoming),
    }
}

#[test]
fn counts_are_of_every_relationship() {
    let g = now();
    let only = |follow| RelationshipQuery {
        counts_only: true,
        follow,
        ..query(&g, &[POLICY])
    };
    let found = g.graph.relationships(&only(Follow::default())).unwrap();
    assert_eq!((found.total, found.relationships.len()), (4, 0));
    assert_eq!(found.types, ["derived-from", "relates-to"]);
    // The expired note's relationship is counted too.
    assert_eq!(
        found.concepts[0].relationship_counts,
        counts(
            &[("derived-from", 1), ("relates-to", 1)],
            &[("relates-to", 2)]
        )
    );
    let incoming = follow(&["relates-to"], Some(Direction::Incoming));
    let found = g.graph.relationships(&only(incoming)).unwrap();
    assert_eq!(
        (found.total, found.types),
        (2, vec!["relates-to".to_string()])
    );

    let neighbors = RelationshipQuery {
        neighbor_counts: true,
        follow: follow(&[], Some(Direction::Outgoing)),
        ..query(&g, &[POLICY])
    };
    let found = g.graph.relationships(&neighbors).unwrap();
    let found: Vec<_> = found
        .relationships
        .into_iter()
        .map(|r| r.counts.unwrap())
        .collect();
    assert_eq!(
        found,
        [
            counts(&[], &[("derived-from", 1)]),
            counts(&[("relates-to", 1)], &[("relates-to", 1)]),
        ]
    );
}

#[test]
fn several_documents_are_listed_and_compared() {
    let g = now();
    let combined = |names: &[&str], combine, follow| {
        g.graph.relationships(&RelationshipQuery {
            combine,
            follow,
            ..query(&g, names)
        })
    };
    let all = Follow::default;
    let each = combined(&[INCIDENT, RUNBOOK], Combine::Each, all()).unwrap();
    assert_eq!(each.total, 3);
    assert_eq!(
        g.names(each.concepts.iter().map(|c| &c.id)),
        [INCIDENT, RUNBOOK]
    );
    let shared = combined(&[INCIDENT, RUNBOOK], Combine::Intersect, all()).unwrap();
    assert_eq!(ends(&g, &shared), [POLICY]);
    let outgoing = follow(&[], Some(Direction::Outgoing));
    let only = combined(&[POLICY, INCIDENT], Combine::Subtract, outgoing).unwrap();
    assert_eq!(ends(&g, &only), [INCIDENT, RUNBOOK]);
    let none = combined(&[INCIDENT, RUNBOOK], Combine::Subtract, all()).unwrap();
    assert_eq!(none.total, 0);
    let typed = follow(&["relates-to"], None);
    let any = combined(&[INCIDENT, POLICY], Combine::Union, typed).unwrap();
    assert_eq!(ends(&g, &any), [RUNBOOK]);
    assert!(combined(&[POLICY, POLICY], Combine::Intersect, all()).is_err());
    let mut unknown = query(&g, &[POLICY]);
    unknown.concepts.push(id(99));
    assert!(g.graph.relationships(&unknown).is_err());
}

#[test]
fn a_chain_of_types_is_followed_one_per_hop() {
    let g = now();
    let step = |edge_type: &str, direction| PathStep {
        edge_type: edge_type.to_string(),
        direction,
    };
    let along = |path, names: &[&str], combine| {
        g.graph.relationships(&RelationshipQuery {
            path,
            combine,
            ..query(&g, names)
        })
    };
    let path = vec![
        step("derived-from", Direction::Incoming),
        step("relates-to", Direction::Outgoing),
    ];
    let found = along(path.clone(), &[INCIDENT], Combine::Each).unwrap();
    assert_eq!(
        rows(&g, &found),
        [
            (1, INCIDENT, "derived-from", Direction::Incoming, POLICY),
            (2, POLICY, "relates-to", Direction::Outgoing, RUNBOOK),
        ]
    );
    let dead = along(path[1..].to_vec(), &[INCIDENT], Combine::Each).unwrap();
    assert_eq!(dead.total, 0);
    assert!(along(path, &[INCIDENT, POLICY], Combine::Intersect).is_err());
}

#[test]
fn the_path_to_a_second_document() {
    let g = now();
    let to = |names: &[&str], follow| {
        g.graph.relationships(&RelationshipQuery {
            path_to: Some(g.id(RUNBOOK).clone()),
            follow,
            ..query(&g, names)
        })
    };
    let found = to(&[INCIDENT], Follow::default()).unwrap();
    assert_eq!(found.hops, Some(2));
    assert_eq!(
        rows(&g, &found),
        [
            (1, INCIDENT, "derived-from", Direction::Incoming, POLICY),
            (2, POLICY, "relates-to", Direction::Outgoing, RUNBOOK),
        ]
    );
    let blocked = to(&[INCIDENT], follow(&["relates-to"], None)).unwrap();
    assert_eq!((blocked.total, blocked.hops), (0, None));
    assert!(to(&[INCIDENT, POLICY], Follow::default()).is_err());
}
