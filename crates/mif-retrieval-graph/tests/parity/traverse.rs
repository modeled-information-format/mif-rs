//! The plugin's `tests/traverse.test.ts`, at the commit in
//! `eval/plugin.lock`: the same graphs and the same expectations.

use mif_retrieval_core::Edge;
use mif_retrieval_graph::{
    Direction, Follow, Neighborhood, PathStep, Paths, RelationshipQuery, Relationships,
};

use crate::support::{FIRST, Named, at, doc, edge, first, follow, id};

fn all() -> Follow {
    Follow::default()
}

/// The rows as "hop:from→type:to".
fn shown(g: &Named, found: &Relationships) -> Vec<String> {
    let rows = found.relationships.iter().map(|r| {
        let arrow = arrow(r.direction);
        let to = r.to.as_ref().map(|to| g.name(to));
        let to = to.or(r.target.as_deref()).unwrap();
        format!("{}:{}{arrow}{}:{to}", r.hop, g.name(&r.from), r.edge_type)
    });
    rows.collect()
}

const fn arrow(direction: Direction) -> &'static str {
    match direction {
        Direction::Outgoing => "→",
        Direction::Incoming => "←",
    }
}

const WALK: [&str; 6] = [
    "a uses b",
    "a uses c",
    "b uses d",
    "c cites d",
    "d uses e",
    "a cites ?gone",
];

fn walk(g: &Named, depth: usize) -> Relationships {
    let query = RelationshipQuery {
        depth,
        ..RelationshipQuery::of(vec![g.id("a").clone()])
    };
    g.graph.relationships(&query).unwrap()
}

#[test]
fn every_relationship_within_the_hops_is_listed_once() {
    let g = Named::of(&WALK, &[]);
    // In the order of a listing: type, then target.
    let one = ["1:a→cites:?gone", "1:a→uses:b", "1:a→uses:c"];
    assert_eq!(shown(&g, &walk(&g, 1)), one);
    let two = [&one[..], &["2:c→cites:d", "2:b→uses:d"]].concat();
    assert_eq!(shown(&g, &walk(&g, 2)), two);
}

#[test]
fn a_type_per_hop_is_followed() {
    let g = Named::of(&WALK, &[]);
    let step = |edge_type: &str| PathStep {
        edge_type: edge_type.to_string(),
        direction: Direction::Outgoing,
    };
    let query = RelationshipQuery {
        path: vec![step("uses"), step("cites")],
        ..RelationshipQuery::of(vec![g.id("a").clone()])
    };
    let found = g.graph.relationships(&query).unwrap();
    assert_eq!(
        shown(&g, &found),
        ["1:a→uses:b", "1:a→uses:c", "2:c→cites:d"]
    );
}

#[test]
fn what_is_hidden_is_counted_and_not_walked_through() {
    let g = Named::of(&WALK, &["b"]);
    let found = walk(&g, 3);
    // The relationship to b is met from a and from d.
    assert_eq!(found.excluded_expired, 2);
    assert_eq!(
        shown(&g, &found),
        ["1:a→cites:?gone", "1:a→uses:c", "2:c→cites:d", "3:d→uses:e"]
    );
}

/// Not of the plugin, whose relationships do not end by themselves.
#[test]
fn a_relationship_that_ended_does_not_hide_the_same_one_declared_again() {
    let ended = |ord| Edge {
        valid_until: Some(at("2026-01-01")),
        metadata: serde_json::json!({"validUntil": "2026-01-01"}),
        ..edge(&id(1), "uses", Some(&id(2)), "b", ord)
    };
    let again = |ord| edge(&id(1), "uses", Some(&id(2)), "b", ord);
    for edges in [vec![ended(0), again(1)], vec![again(0), ended(1)]] {
        let g = Named::new(vec![doc(1, "a"), doc(2, "b")], edges, "2026-06-15");
        let found = walk(&g, 2);
        assert_eq!(shown(&g, &found), ["1:a→uses:b"]);
        assert_eq!(found.excluded_expired, 0);
    }
    let g = Named::new(vec![doc(1, "a"), doc(2, "b")], vec![ended(0)], "2026-06-15");
    assert_eq!(walk(&g, 2).excluded_expired, 1);
}

/// Not of the plugin, which knows no metadata.
#[test]
fn one_that_ended_under_another_condition_is_counted_as_left_out() {
    let when = |condition: &str, until: Option<&str>, ord| Edge {
        valid_until: until.map(at),
        metadata: serde_json::json!({"condition": condition, "validUntil": until}),
        ..edge(&id(1), "precedes", Some(&id(2)), "b", ord)
    };
    let past = Some("2026-01-01");
    let left_out = |edges| {
        let g = Named::new(vec![doc(1, "a"), doc(2, "b")], edges, "2026-06-15");
        let found = walk(&g, 2);
        let to_b = RelationshipQuery {
            path_to: Some(g.id("b").clone()),
            ..RelationshipQuery::of(vec![g.id("a").clone()])
        };
        let chain = g.graph.relationships(&to_b).unwrap();
        if chain.hops.is_some() {
            let same = (chain.total, chain.excluded_expired);
            assert_eq!(same, (found.total, found.excluded_expired));
        }
        (found.total, found.excluded_expired)
    };
    assert_eq!(
        left_out(vec![when("wet", past, 0), when("dry", None, 1)]),
        (1, 1)
    );
    assert_eq!(
        left_out(vec![when("wet", past, 0), when("dry", past, 1)]),
        (0, 2)
    );
    assert_eq!(
        left_out(vec![when("wet", past, 0), when("wet", None, 1)]),
        (1, 0)
    );
    let earlier = Some("2025-01-01");
    assert_eq!(
        left_out(vec![when("wet", earlier, 0), when("wet", past, 1)]),
        (0, 2)
    );
}

/// Not of the plugin: a vault that declares two conditions means both.
#[test]
fn relationships_that_differ_in_their_metadata_are_two() {
    let when = |condition: &str, ord| Edge {
        metadata: serde_json::json!({"condition": condition}),
        ..edge(&id(1), "precedes", Some(&id(2)), "b", ord)
    };
    // The third says the same as the first.
    let edges = vec![when("wet", 0), when("dry", 1), when("wet", 2)];
    let g = Named::new(vec![doc(1, "a"), doc(2, "b")], edges, "2026-06-15");
    let conditions = ["wet", "dry"];
    let of = |metadata: Vec<serde_json::Value>| {
        let texts = metadata.iter().map(|m| m["condition"].as_str().unwrap());
        assert_eq!(texts.collect::<Vec<_>>(), conditions);
    };
    let listed = walk(&g, 2);
    assert_eq!(listed.total, 2);
    of(listed
        .relationships
        .into_iter()
        .map(|r| r.metadata)
        .collect());
    let to_b = RelationshipQuery {
        path_to: Some(g.id("b").clone()),
        ..RelationshipQuery::of(vec![g.id("a").clone()])
    };
    let chain = g.graph.relationships(&to_b).unwrap();
    assert_eq!((chain.hops, chain.total), (Some(1), 2));
    of(chain
        .relationships
        .into_iter()
        .map(|r| r.metadata)
        .collect());
    // From either end, and between two documents that are both the farthest.
    for start in ["a", "b"] {
        let found = g.graph.neighborhood(g.id(start), 1, FIRST, &all()).unwrap();
        assert_eq!(found.total_edges, 2);
        of(found.edges.into_iter().map(|e| e.metadata).collect());
    }
    let mut found = paths(&g, ("a", "b"), 2, 3, &all());
    assert_eq!((found.total, found.paths.len()), (1, 1));
    let ways = std::mem::take(&mut found.paths[0][0].to_next);
    of(ways.into_iter().map(|w| w.metadata).collect());
}

const HUB: [&str; 9] = [
    "hub uses n3",
    "hub uses n1",
    "hub cites n2",
    "n1 uses far1",
    "n2 uses far2",
    "n3 cites n1",
    "far1 cites far2",
    "hub uses ?gone",
    "old uses hub",
];

fn around(g: &Named, depth: usize, nodes: usize, follow: &Follow) -> Neighborhood {
    let start = g.id("hub");
    g.graph
        .neighborhood(start, depth, first(nodes), follow)
        .unwrap()
}

fn nodes(g: &Named, found: &Neighborhood) -> Vec<String> {
    let nodes = found.nodes.iter();
    nodes
        .map(|n| format!("{}@{}", g.name(&n.id), n.hop))
        .collect()
}

fn edges(g: &Named, found: &Neighborhood) -> Vec<String> {
    let edges = found.edges.iter();
    edges
        .map(|e| format!("{} {} {}", g.name(&e.from), e.edge_type, g.name(&e.to)))
        .collect()
}

#[test]
fn a_neighborhood_is_nearest_first_and_in_a_fixed_order() {
    let g = Named::of(&HUB, &[]);
    let one = around(&g, 1, 60, &all());
    assert_eq!(nodes(&g, &one), ["hub@0", "n2@1", "n1@1", "n3@1", "old@1"]);
    assert_eq!(
        edges(&g, &one),
        [
            "hub cites n2",
            "hub uses n1",
            "hub uses n3",
            "old uses hub",
            "n3 cites n1"
        ]
    );
    assert_eq!((one.total_nodes, one.total_edges), (4, 5));
    let left = one.omitted;
    assert_eq!(
        (left.nodes, left.edges, left.expired, left.unresolved),
        (0, 0, 0, 1)
    );
    let two = around(&g, 2, 60, &all());
    assert_eq!(
        nodes(&g, &two),
        ["hub@0", "n2@1", "n1@1", "n3@1", "old@1", "far2@2", "far1@2"]
    );
    assert!(edges(&g, &two).contains(&"far1 cites far2".to_string()));
    assert_eq!(two.total_edges, 8);
}

#[test]
fn a_neighborhood_does_not_depend_on_how_edges_are_stored() {
    let mut reversed = HUB;
    reversed.reverse();
    let (g, r) = (Named::of(&HUB, &[]), Named::of(&reversed, &[]));
    let (a, b) = (around(&g, 2, 60, &all()), around(&r, 2, 60, &all()));
    assert_eq!(nodes(&g, &a), nodes(&r, &b));
    assert_eq!(edges(&g, &a), edges(&r, &b));
}

#[test]
fn the_cap_keeps_the_nearest_and_counts_the_rest() {
    let g = Named::of(&HUB, &[]);
    let capped = around(&g, 2, 3, &all());
    assert_eq!(nodes(&g, &capped), ["hub@0", "n2@1", "n1@1", "n3@1"]);
    assert_eq!(
        edges(&g, &capped),
        ["hub cites n2", "hub uses n1", "hub uses n3", "n3 cites n1"]
    );
    assert_eq!((capped.total_nodes, capped.omitted.nodes), (6, 3));
    assert_eq!((capped.total_edges, capped.omitted.edges), (8, 4));
}

#[test]
fn a_neighborhood_follows_what_is_allowed_and_not_what_is_hidden() {
    let g = Named::of(&HUB, &[]);
    let outgoing = follow(&["uses"], Some(Direction::Outgoing));
    assert_eq!(
        nodes(&g, &around(&g, 2, 60, &outgoing)),
        ["hub@0", "n1@1", "n3@1", "far1@2"]
    );
    let g = Named::of(&HUB, &["n1"]);
    let hiding = around(&g, 2, 60, &all());
    assert_eq!(
        nodes(&g, &hiding),
        ["hub@0", "n2@1", "n3@1", "old@1", "far2@2"]
    );
    assert_eq!(hiding.omitted.expired, 1);
    assert!(edges(&g, &hiding).iter().all(|e| !e.contains("n1")));
}

const CHAINS: [&str; 9] = [
    "a uses m",
    "m uses z",
    "k cites a",
    "z cites k",
    "a uses p",
    "p uses q",
    "q uses z",
    "a cites m",
    "x uses y",
];

fn paths(g: &Named, ends: (&str, &str), hops: usize, limit: usize, follow: &Follow) -> Paths {
    let (from, to) = (g.id(ends.0), g.id(ends.1));
    g.graph.paths(from, to, hops, limit, follow).unwrap()
}

fn chains(g: &Named, found: &Paths) -> Vec<String> {
    let path = |steps: &Vec<mif_retrieval_graph::Step>| {
        let steps = steps.iter().map(|s| {
            let ways = s.to_next.iter();
            let ways = ways.map(|w| format!("{}{}", arrow(w.direction), w.edge_type));
            let ways = ways.collect::<Vec<_>>().join(",");
            format!("{} {ways}", g.name(&s.id)).trim_end().to_string()
        });
        steps.collect::<Vec<_>>().join(" | ")
    };
    found.paths.iter().map(path).collect()
}

#[test]
fn every_shortest_path_is_found_in_a_fixed_order() {
    let g = Named::of(&CHAINS, &[]);
    let found = paths(&g, ("a", "z"), 6, 5, &all());
    assert_eq!((found.hops, found.total), (Some(2), 2));
    assert_eq!(
        chains(&g, &found),
        ["a ←cites | k ←cites | z", "a →cites,→uses | m →uses | z"]
    );
    assert_eq!(
        chains(&g, &paths(&g, ("z", "a"), 6, 5, &all())),
        ["z →cites | k →cites | a", "z ←uses | m ←cites,←uses | a"]
    );
}

#[test]
fn fewer_paths_are_returned_and_all_are_counted() {
    let g = Named::of(&CHAINS, &[]);
    let one = paths(&g, ("a", "z"), 6, 1, &all());
    assert_eq!(chains(&g, &one), ["a ←cites | k ←cites | z"]);
    assert_eq!(one.total, 2);
}

#[test]
fn paths_narrow_by_type_direction_and_what_is_hidden() {
    let uses = follow(&["uses"], None);
    let g = Named::of(&CHAINS, &[]);
    let found = paths(&g, ("a", "z"), 6, 5, &uses);
    assert_eq!(chains(&g, &found), ["a →uses | m →uses | z"]);
    let declared = follow(&[], Some(Direction::Outgoing));
    let found = paths(&g, ("z", "a"), 6, 5, &declared);
    assert_eq!(chains(&g, &found), ["z →cites | k →cites | a"]);
    let none = Paths {
        hops: None,
        total: 0,
        paths: Vec::new(),
    };
    assert_eq!(paths(&g, ("a", "x"), 6, 5, &all()), none);
    assert_eq!(paths(&g, ("a", "z"), 1, 5, &all()), none);

    let g = Named::of(&CHAINS, &["m"]);
    let longer = paths(&g, ("a", "z"), 6, 5, &uses);
    assert_eq!(longer.hops, Some(3));
    assert_eq!(chains(&g, &longer), ["a →uses | p →uses | q →uses | z"]);
    assert_eq!(paths(&g, ("a", "z"), 2, 5, &uses), none);
}

#[test]
fn a_path_from_a_document_to_itself_has_no_hops() {
    let g = Named::of(&CHAINS, &[]);
    let found = paths(&g, ("a", "a"), 6, 5, &all());
    assert_eq!((found.hops, found.total), (Some(0), 1));
    assert_eq!(chains(&g, &found), ["a"]);
    assert_eq!(chain(&g, "a"), (Some(0), Vec::new()));
}

/// The path from a to `to` that a listing gives, and its hops.
fn chain(g: &Named, to: &str) -> (Option<usize>, Vec<String>) {
    let query = RelationshipQuery {
        path_to: Some(g.id(to).clone()),
        ..RelationshipQuery::of(vec![g.id("a").clone()])
    };
    let found = g.graph.relationships(&query).unwrap();
    (found.hops, shown(g, &found))
}

#[test]
fn a_listing_gives_the_path_that_is_found_first() {
    let rows = ["1:a→uses:m", "2:m→uses:z"].map(str::to_string);
    assert_eq!(chain(&Named::of(&CHAINS, &[]), "z"), (Some(2), rows.into()));
    assert_eq!(chain(&Named::of(&CHAINS, &[]), "x"), (None, Vec::new()));
    // A hidden goal is not reached.
    assert_eq!(chain(&Named::of(&CHAINS, &["z"]), "z"), (None, Vec::new()));
}

#[test]
fn many_shortest_paths_are_counted_without_being_listed() {
    let layer = |i: usize| ["a", "b", "c"].map(|n| format!("{n}{i}"));
    let mut lines: Vec<String> = layer(0).iter().map(|n| format!("s to {n}")).collect();
    for i in 0..3 {
        for from in layer(i) {
            lines.extend(layer(i + 1).iter().map(|to| format!("{from} to {to}")));
        }
    }
    lines.extend(layer(3).iter().map(|n| format!("{n} to t")));
    let lines: Vec<&str> = lines.iter().map(String::as_str).collect();
    let g = Named::of(&lines, &[]);
    let found = paths(&g, ("s", "t"), 6, 3, &all());
    assert_eq!(found.total, 81);
    let passed =
        |path: &Vec<mif_retrieval_graph::Step>| g.names(path.iter().map(|step| &step.id)).join(">");
    assert_eq!(
        found.paths.iter().map(passed).collect::<Vec<_>>(),
        ["s>a0>a1>a2>a3>t", "s>a0>a1>a2>b3>t", "s>a0>a1>a2>c3>t"]
    );
}
