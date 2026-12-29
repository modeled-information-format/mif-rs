//! How two documents are connected (D61): what the plugin's `find_path` does
//! not do. The notes are invented.

use mif_retrieval_core::Section;
use mif_retrieval_graph::{Follow, Texts};

use crate::support::{Named, id, notes};

/// Path, concept type, body, and the paths that it relates to.
type Note = (
    &'static str,
    &'static str,
    &'static str,
    &'static [&'static str],
);

const NOTES: [Note; 4] = [
    (
        "pump.md",
        "semantic",
        "# Pump\n\nThe pump is bound by [[rule]].\n",
        &["/rule.md"],
    ),
    (
        "tank.md",
        "semantic",
        "# Tank\n\nNothing links here.\n",
        &[],
    ),
    (
        "a-visit.md",
        "episodic",
        "# Visit\n\nSaw the [[pump]].\nSaw the [[tank]] too.\n",
        &["/pump.md", "/tank.md"],
    ),
    (
        "rule.md",
        "semantic",
        "# Rule\n\nIt binds the [[tank]] as well.\n",
        &["/tank.md"],
    ),
];

/// The lines of the frontmatter that a note has here.
const HEAD: usize = 6;

fn vault() -> (Named, Texts) {
    let mut files = Vec::new();
    let mut texts = Vec::new();
    for (n, (path, concept, body, related)) in NOTES.iter().enumerate() {
        let id = id(n + 1);
        let targets: Vec<String> = related
            .iter()
            .map(|target| format!("{{type: relates-to, target: {target}}}"))
            .collect();
        let head = format!(
            "---\nid: {}\ntype: {concept}\ncreated: 2026-01-01T00:00:00Z\ntitle: {path}\nrelationships: [{}]\n---\n",
            id.uuid(),
            targets.join(", ")
        );
        files.push(((*path).to_string(), format!("{head}{body}")));
        let section = Section {
            heading: None,
            text: (*body).to_string(),
            start_line: HEAD + 1,
            end_line: HEAD + body.lines().count(),
        };
        texts.push((id, vec![section]));
    }
    (notes(&files, "2026-12-17"), Texts::new(texts))
}

#[test]
fn a_path_through_what_holds_comes_before_one_through_what_happened() {
    let (g, texts) = vault();
    let follow = Follow::default();
    let found = g
        .graph
        .paths(g.id("pump.md"), g.id("tank.md"), 4, 5, &follow);
    let found = found.unwrap();
    let through: Vec<_> = found.paths.iter().map(|path| g.name(&path[1].id)).collect();
    // By title alone the visit would be first.
    assert_eq!(
        (found.hops, through),
        (Some(2), vec!["rule.md", "a-visit.md"])
    );

    let pairs = found.paths[0].windows(2);
    let pairs: Vec<_> = pairs
        .map(|pair| (pair[0].id.clone(), pair[1].id.clone()))
        .collect();
    let stated = g.graph.stated(&texts, &pairs);
    let lines = stated.iter().flatten();
    let lines: Vec<_> = lines
        .map(|s| (g.name(&s.id), s.line, s.text.as_str()))
        .collect();
    assert_eq!(
        lines,
        [
            ("pump.md", 9, "The pump is bound by [[rule]]."),
            ("rule.md", 9, "It binds the [[tank]] as well."),
        ]
    );
    // The line may be in the second of the two, and there may be none.
    let back = [(g.id("tank.md").clone(), g.id("a-visit.md").clone())];
    let stated = g.graph.stated(&texts, &back);
    assert_eq!(stated[0].as_ref().map(|s| s.line), Some(10));
    let none = [(g.id("pump.md").clone(), g.id("tank.md").clone())];
    assert_eq!(g.graph.stated(&texts, &none), [None]);
}

/// Two documents that no relationship and no link joins are joined by what
/// is written of both.
#[test]
fn lines_about_both_join_what_no_link_joins() {
    let (g, texts) = vault();
    let page = crate::support::FIRST;
    let ends = (g.id("pump.md"), g.id("tank.md"));
    let found = g.graph.together(&texts, ends, false, page).unwrap();
    // The visit links both, on two lines: no one line is about both.
    assert_eq!((found.total, found.within), (0, 0));

    let ends = (g.id("pump.md"), g.id("rule.md"));
    let found = g.graph.together(&texts, ends, false, page).unwrap();
    let lines: Vec<_> = found.said.iter().map(|s| (g.name(&s.id), s.line)).collect();
    assert_eq!((lines, found.within), (vec![("pump.md", 9)], 1));
}

/// D64: what is declared of a document, and between two.
#[test]
fn what_is_declared_of_a_document_and_between_two_is_counted() {
    use mif_retrieval_graph::Direction;
    let (g, _) = vault();
    let counts = g.graph.by_type(g.id("pump.md")).unwrap();
    let counts: Vec<_> = counts
        .iter()
        .map(|c| {
            (
                c.edge_type.as_str(),
                c.declares,
                c.declared_by,
                c.not_holding,
            )
        })
        .collect();
    assert_eq!(counts, [("relates-to", 1, 1, 0)]);

    let apart = g.graph.between(g.id("pump.md"), g.id("tank.md")).unwrap();
    assert_eq!(
        (apart.declared.len(), apart.hops, apart.shared),
        (0, Some(2), 2)
    );
    let joined = g.graph.between(g.id("rule.md"), g.id("pump.md")).unwrap();
    let ways: Vec<_> = joined
        .declared
        .iter()
        .map(|w| (w.edge_type.as_str(), w.direction))
        .collect();
    assert_eq!(ways, [("relates-to", Direction::Incoming)]);
    assert_eq!(joined.hops, Some(1));
}
