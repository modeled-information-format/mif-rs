//! The plugin's `tests/mcp-graph.test.ts`, at the commit in
//! `eval/plugin.lock`: the same notes, and its expectations of the graph. What
//! the tools say about it in words belongs to the server.

use std::fmt::Write as _;

use mif_retrieval_graph::{
    Direction, Follow, MAX_NEIGHBORHOOD_EDGES, MAX_NEIGHBORHOOD_NODES, MAX_PATHS, Neighborhood,
    Page, Paths, Standing,
};

use crate::support::{Named, first, follow, id, notes};

type Note = (
    &'static str,
    usize,
    &'static str,
    &'static str,
    &'static [(&'static str, &'static str)],
);

/// Path, number, title, temporal lines, and relationships.
const NOTES: [Note; 10] = [
    (
        "parts/sprocket.md",
        1,
        "Sprocket",
        "",
        &[
            ("fits-on", "/parts/axle.md"),
            ("needs-part", "/parts/bearing.md"),
            ("needs-part", "/parts/old-bearing.md"),
            ("relates-to", "/parts/missing.md"),
        ],
    ),
    (
        "parts/axle.md",
        2,
        "Axle",
        "",
        &[("needs-part", "/parts/bearing.md")],
    ),
    (
        "parts/bearing.md",
        3,
        "Bearing",
        "",
        &[("derived-from", "/suppliers/foundry.md")],
    ),
    (
        "suppliers/foundry.md",
        4,
        "Northwind Foundry profile",
        "",
        &[],
    ),
    (
        "plans/schedule.md",
        5,
        "Sprocket Maintenance Schedule",
        "",
        &[
            ("relates-to", "/parts/sprocket.md"),
            ("relates-to", "/parts/axle.md"),
        ],
    ),
    (
        "parts/old-bearing.md",
        6,
        "Bronze Bearing",
        "  validFrom: 2025-01-01T00:00:00Z\n  validUntil: 2025-06-01T00:00:00Z\n",
        &[("derived-from", "/suppliers/foundry.md")],
    ),
    (
        "policies/returns-v1.md",
        7,
        "WID-P-92 Widget Returns Policy",
        "  validFrom: 2025-01-01T00:00:00Z\n",
        &[],
    ),
    (
        "policies/returns-v2.md",
        8,
        "WID-P-92 Widget Returns Policy",
        "  validFrom: 2026-03-01T00:00:00Z\n",
        &[
            ("supersedes", "/policies/returns-v1.md"),
            ("relates-to", "/parts/sprocket.md"),
        ],
    ),
    ("notes/island.md", 9, "Café Opening Procedure", "", &[]),
    // The plugin's note has no identifier; the index leaves such a file out.
    (
        "notes/unnumbered.md",
        10,
        "Loose note",
        "",
        &[("relates-to", "/parts/axle.md")],
    ),
];

fn note(number: usize, title: &str, temporal: &str, relationships: &[(&str, String)]) -> String {
    let id = id(number);
    let mut text = format!(
        "---\nid: {}\ntype: semantic\ncreated: 2026-01-01T00:00:00Z\ntitle: {title}\n",
        id.uuid()
    );
    if !temporal.is_empty() {
        write!(text, "temporal:\n  \"@type\": TemporalMetadata\n{temporal}").unwrap();
    }
    if !relationships.is_empty() {
        text.push_str("relationships:\n");
    }
    for (edge_type, target) in relationships {
        write!(text, "  - type: {edge_type}\n    target: {target}\n").unwrap();
    }
    write!(text, "---\n# {title}\n\n{title} is an invented thing.\n").unwrap();
    text
}

fn vault_of(list: &[Note], when: &str) -> Named {
    let list = list
        .iter()
        .map(|(path, number, title, temporal, relationships)| {
            let relationships = relationships.iter().map(|(t, to)| (*t, (*to).to_string()));
            let relationships: Vec<_> = relationships.collect();
            (
                (*path).to_string(),
                note(*number, title, temporal, &relationships),
            )
        });
    notes(&list.collect::<Vec<_>>(), when)
}

fn vault(when: &str) -> Named {
    vault_of(&NOTES, when)
}

const NOW: &str = "2026-12-17";

fn around(g: &Named, depth: usize, follow: &Follow) -> Neighborhood {
    g.graph
        .neighborhood(&id(1), depth, first(25), follow)
        .unwrap()
}

fn title<'g>(g: &'g Named, id: &mif_retrieval_core::DocId) -> &'g str {
    g.graph.doc(id).unwrap().name()
}

fn titles<'g>(g: &'g Named, found: &Neighborhood) -> Vec<&'g str> {
    found.nodes.iter().map(|n| title(g, &n.id)).collect()
}

fn expired(follow: Follow) -> Follow {
    Follow {
        include_expired: true,
        ..follow
    }
}

#[test]
fn a_neighborhood_has_the_relationships_among_its_documents() {
    let g = vault(NOW);
    let found = around(&g, 1, &Follow::default());
    assert_eq!((found.total_nodes, found.total_edges), (4, 6));
    let left = found.omitted;
    assert_eq!(
        (left.nodes, left.edges, left.expired, left.unresolved),
        (0, 0, 1, 1)
    );
    assert_eq!(
        titles(&g, &found),
        [
            "Sprocket",
            "Axle",
            "Bearing",
            "Sprocket Maintenance Schedule",
            "WID-P-92 Widget Returns Policy"
        ]
    );
    let edges: Vec<_> = found
        .edges
        .iter()
        .map(|e| (e.from.clone(), e.edge_type.as_str(), e.to.clone()))
        .collect();
    assert_eq!(
        edges,
        [
            (id(1), "fits-on", id(2)),
            (id(1), "needs-part", id(3)),
            (id(5), "relates-to", id(1)),
            (id(8), "relates-to", id(1)),
            // Those between two of the neighbors.
            (id(2), "needs-part", id(3)),
            (id(5), "relates-to", id(2)),
        ]
    );
    assert_eq!(around(&g, 1, &Follow::default()), found);
}

#[test]
fn two_hops_out_with_history() {
    let g = vault(NOW);
    let found = around(&g, 2, &expired(Follow::default()));
    let nodes = found.nodes.iter();
    let nodes = nodes.map(|n| format!("{}@{}", title(&g, &n.id), n.hop));
    assert_eq!(
        nodes.collect::<Vec<_>>(),
        [
            "Sprocket@0",
            "Axle@1",
            "Bearing@1",
            "Bronze Bearing@1",
            "Sprocket Maintenance Schedule@1",
            "WID-P-92 Widget Returns Policy@1",
            "Loose note@2",
            "Northwind Foundry profile@2",
            "WID-P-92 Widget Returns Policy@2"
        ]
    );
    let standing = |n: usize| g.graph.standing(&found.nodes[n].id);
    assert_eq!(standing(3), Some(Standing::Expired));
    assert_eq!(found.nodes[8].id, id(7));
    assert_eq!(standing(8), Some(Standing::Superseded));
    assert_eq!((found.total_nodes, found.total_edges), (8, 11));
    assert_eq!(found.omitted.expired, 0);
}

#[test]
fn a_neighborhood_narrows_by_type_direction_and_instant() {
    let g = vault(NOW);
    let of = |types: &[&str], direction, depth| {
        titles(&g, &around(&g, depth, &follow(types, direction)))
    };
    assert_eq!(of(&["needs-part"], None, 1), ["Sprocket", "Bearing"]);
    let outgoing = Some(Direction::Outgoing);
    assert_eq!(of(&[], outgoing, 1), ["Sprocket", "Axle", "Bearing"]);
    assert_eq!(
        of(&[], Some(Direction::Incoming), 1),
        [
            "Sprocket",
            "Sprocket Maintenance Schedule",
            "WID-P-92 Widget Returns Policy"
        ]
    );
    assert_eq!(
        of(&[], outgoing, 2),
        ["Sprocket", "Axle", "Bearing", "Northwind Foundry profile"]
    );
    // Then the bronze bearing held, and the later policy did not yet.
    let then = vault("2025-03-01");
    assert_eq!(
        titles(&then, &around(&then, 1, &Follow::default())),
        [
            "Sprocket",
            "Axle",
            "Bearing",
            "Bronze Bearing",
            "Sprocket Maintenance Schedule"
        ]
    );
}

#[test]
fn an_unknown_document_is_a_problem() {
    let g = vault(NOW);
    let found = g
        .graph
        .neighborhood(&id(999), 1, first(25), &Follow::default());
    assert!(found.unwrap_err().to_string().contains(id(999).as_str()));
}

#[test]
fn a_wide_neighborhood_is_read_page_by_page() {
    let mut list = vec![("hub.md".to_string(), note(1, "Hub", "", &[]))];
    for n in 100..250 {
        let mut relationships = vec![("part-of", "/hub.md".to_string())];
        if n < 249 {
            relationships.push(("relates-to", format!("/spokes/s{}.md", n + 1)));
        }
        let text = note(n, &format!("Spoke {n}"), "", &relationships);
        list.push((format!("spokes/s{n}.md"), text));
    }
    let g = notes(&list, NOW);
    let found = around(&g, 1, &Follow::default());
    assert_eq!(found.nodes.len(), 26);
    assert_eq!((found.total_nodes, found.total_edges), (150, 299));
    assert_eq!(found.omitted.nodes, 125);
    assert_eq!(found.edges.len() + found.omitted.edges, 299);

    let most = g
        .graph
        .neighborhood(&id(1), 1, first(500), &Follow::default())
        .unwrap();
    assert_eq!(most.nodes.len(), MAX_NEIGHBORHOOD_NODES + 1);
    let has = |id: &mif_retrieval_core::DocId| most.nodes.iter().any(|n| n.id == *id);
    assert!(most.edges.iter().all(|e| has(&e.from) && has(&e.to)));
    assert_eq!(
        titles(&g, &most)[1..4],
        ["Spoke 100", "Spoke 101", "Spoke 102"]
    );

    // The pages put together have every document and every relationship once.
    let (mut nodes, mut edges, mut offset) = (Vec::new(), Vec::new(), Some(0));
    while let Some(at) = offset {
        let page = Page {
            limit: 40,
            offset: at,
        };
        let follow = Follow::default();
        let found = g.graph.neighborhood(&id(1), 1, page, &follow).unwrap();
        nodes.extend(found.nodes);
        for edge in &found.edges {
            let known = |id: &mif_retrieval_core::DocId| nodes.iter().any(|node| node.id == *id);
            assert!(known(&edge.from) && known(&edge.to));
        }
        edges.extend(found.edges);
        offset = found.next_offset;
    }
    assert_eq!((nodes.len(), edges.len()), (151, 299));
    edges.sort_by_key(|edge| (edge.from.clone(), edge.edge_type.clone(), edge.to.clone()));
    edges.dedup();
    assert_eq!(edges.len(), 299);
}

#[test]
fn a_page_ends_where_its_relationships_would_be_too_many() {
    let mut list = vec![("hub.md".to_string(), note(1, "Hub", "", &[]))];
    for n in 100..130 {
        let mut relationships = vec![("part-of", "/hub.md".to_string())];
        let before = (100..n).map(|m| ("relates-to", format!("/spokes/s{m}.md")));
        relationships.extend(before);
        let text = note(n, &format!("Spoke {n}"), "", &relationships);
        list.push((format!("spokes/s{n}.md"), text));
    }
    let g = notes(&list, NOW);
    let (mut sizes, mut offset) = (Vec::new(), Some(0));
    while let Some(at) = offset {
        let page = Page {
            limit: 60,
            offset: at,
        };
        let follow = Follow::default();
        let found = g.graph.neighborhood(&id(1), 1, page, &follow).unwrap();
        assert!(found.edges.len() <= MAX_NEIGHBORHOOD_EDGES);
        sizes.push((found.nodes.len(), found.edges.len()));
        offset = found.next_offset;
    }
    assert!(sizes.len() > 1, "{sizes:?}");
    let all = sizes
        .iter()
        .fold((0, 0), |all, n| (all.0 + n.0, all.1 + n.1));
    assert_eq!(all, (31, 30 + 30 * 29 / 2));
}

fn paths(g: &Named, from: usize, to: usize, hops: usize, limit: usize, follow: &Follow) -> Paths {
    g.graph
        .paths(&id(from), &id(to), hops, limit, follow)
        .unwrap()
}

/// The titles of each path, with the standing of what is not current.
fn passed(g: &Named, found: &Paths) -> Vec<Vec<String>> {
    let name = |step: &mif_retrieval_graph::Step| {
        let mut name = title(g, &step.id).to_string();
        if g.graph.standing(&step.id) == Some(Standing::Expired) {
            name.push_str(" [expired]");
        }
        name
    };
    found
        .paths
        .iter()
        .map(|p| p.iter().map(name).collect())
        .collect()
}

#[test]
fn the_shortest_paths_say_how_each_document_leads_to_the_next() {
    let g = vault(NOW);
    let found = paths(&g, 5, 4, 4, 3, &Follow::default());
    assert_eq!((found.hops, found.total), (Some(3), 2));
    assert_eq!(
        passed(&g, &found),
        [
            [
                "Sprocket Maintenance Schedule",
                "Axle",
                "Bearing",
                "Northwind Foundry profile"
            ],
            [
                "Sprocket Maintenance Schedule",
                "Sprocket",
                "Bearing",
                "Northwind Foundry profile"
            ],
        ]
    );
    let ways = |path: &[mif_retrieval_graph::Step]| -> Vec<Vec<(String, Direction)>> {
        let ways = path.iter().map(|s| s.to_next.iter());
        ways.map(|w| w.map(|w| (w.edge_type.clone(), w.direction)).collect())
            .collect()
    };
    let way = |edge_type: &str, direction| vec![(edge_type.to_string(), direction)];
    assert_eq!(
        ways(&found.paths[0]),
        [
            way("relates-to", Direction::Outgoing),
            way("needs-part", Direction::Outgoing),
            way("derived-from", Direction::Outgoing),
            vec![]
        ]
    );
    let back = paths(&g, 4, 5, 4, 1, &Follow::default());
    assert_eq!((back.hops, back.total), (Some(3), 2));
    assert_eq!(
        passed(&g, &back),
        [[
            "Northwind Foundry profile",
            "Bearing",
            "Axle",
            "Sprocket Maintenance Schedule"
        ]]
    );
    assert_eq!(
        ways(&back.paths[0])[0],
        way("derived-from", Direction::Incoming)
    );
}

#[test]
fn no_path_is_an_answer() {
    let g = vault(NOW);
    let none = |found: &Paths| found.hops.is_none() && found.total == 0 && found.paths.is_empty();
    assert!(none(&paths(&g, 1, 9, 4, 3, &Follow::default())));
    assert!(none(&paths(&g, 5, 4, 2, 3, &Follow::default())));
    assert!(none(&paths(&g, 5, 4, 4, 3, &follow(&["fits-on"], None))));
    assert!(none(&paths(
        &g,
        5,
        4,
        4,
        3,
        &follow(&[], Some(Direction::Incoming))
    )));
}

#[test]
fn a_path_passes_through_what_has_expired_only_when_asked() {
    let g = vault(NOW);
    let declared = follow(&[], Some(Direction::Outgoing));
    assert_eq!(paths(&g, 5, 4, 4, 3, &declared).paths.len(), 2);
    let parts = follow(&["fits-on", "needs-part"], None);
    let found = |from, to, follow: &Follow| passed(&g, &paths(&g, from, to, 4, 5, follow));
    assert_eq!(found(1, 3, &parts), [["Sprocket", "Bearing"]]);
    assert_eq!(
        found(1, 2, &follow(&["needs-part"], None)),
        [["Sprocket", "Bearing", "Axle"]]
    );
    // Neither end is hidden.
    assert_eq!(
        found(1, 6, &Follow::default()),
        [["Sprocket", "Bronze Bearing [expired]"]]
    );
    assert_eq!(
        found(6, 2, &parts),
        [["Bronze Bearing [expired]", "Sprocket", "Axle"]]
    );

    // Without the current bearing the only way is through the expired one.
    let mut list = NOTES;
    list[2].4 = &[];
    let g = vault_of(&list, NOW);
    assert_eq!(paths(&g, 4, 1, 4, 3, &Follow::default()).hops, None);
    assert_eq!(
        passed(&g, &paths(&g, 4, 1, 4, 3, &expired(Follow::default()))),
        [[
            "Northwind Foundry profile",
            "Bronze Bearing [expired]",
            "Sprocket"
        ]]
    );
}

#[test]
fn a_thousand_shortest_paths_are_counted_and_a_few_returned() {
    let to = |layer: usize| -> Vec<(&str, String)> {
        let targets = (0..4).map(|k| ("uses", format!("/l{layer}/n{k}.md")));
        if layer < 5 {
            targets.collect()
        } else {
            vec![("uses", "/t.md".to_string())]
        }
    };
    let mut list = vec![
        ("s.md".to_string(), note(1, "Start", "", &to(0))),
        ("t.md".to_string(), note(2, "Goal", "", &[])),
    ];
    for layer in 0..5 {
        for k in 0..4 {
            let title = format!("Layer {layer} node {k}");
            let text = note(10 + layer * 4 + k, &title, "", &to(layer + 1));
            list.push((format!("l{layer}/n{k}.md"), text));
        }
    }
    let g = notes(&list, NOW);
    let found = paths(&g, 1, 2, 6, 50, &Follow::default());
    assert_eq!((found.hops, found.total), (Some(6), 1024));
    assert_eq!(found.paths.len(), MAX_PATHS);
    assert_eq!(
        passed(&g, &found)[0],
        [
            "Start",
            "Layer 0 node 0",
            "Layer 1 node 0",
            "Layer 2 node 0",
            "Layer 3 node 0",
            "Layer 4 node 0",
            "Goal"
        ]
    );
}
