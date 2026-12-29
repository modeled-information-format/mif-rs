//! What other documents say of one document (design, "What other documents
//! say of one"). The plugin has no such tool; the notes are invented.

use mif_retrieval_core::Section;
use mif_retrieval_graph::{ImpactKind, Texts};

use crate::support::{FIRST, Named, id, notes};

/// Path, title, concept type, and body.
type Note = (&'static str, &'static str, &'static str, &'static str);

const SAME: &str = "The site follows [[RULE-0042]] for every pump that it runs.";
const NOTES: [Note; 8] = [
    (
        "rules/RULE-0042.md",
        "RULE-0042 Pumps run through the control room",
        "semantic",
        "# Rule\n\nA hand-wired pump is not allowed.\nReport each hand-wired pump.\nA \
         hand-wired pump is removed within a week.\n",
    ),
    (
        "index.md",
        "Index",
        "semantic",
        "# Index\n\n- [[RULE-0042]]\nThe mill inspection found no risk with [[RULE-0042]] at the weir pumps today.\n",
    ),
    (
        "logs/yard.md",
        "Yard walk",
        "episodic",
        "# Yard\n\nThe yard has a hand-wired pump, a shadow setup that nobody approved.\n",
    ),
    (
        "logs/visit.md",
        "Visit",
        "episodic",
        "# Visit\n\nThe visit found an exception to RULE-0042 at the weir.\nNow in [[RULE-0042]]: \
         a hand-wired pump is removed within a week, at risk.\n",
    ),
    (
        "other.md",
        "Other",
        "semantic",
        "# Other\n\nRULE-00421 is another rule, and it has a risk.\nA risk review binds \
         RULE-0042, RULE-0050, RULE-0051, RULE-0052, and RULE-0053 at the weir.\n",
    ),
    ("sites/east.md", "East", "semantic", SAME),
    ("sites/north.md", "North", "semantic", SAME),
    (
        "sites/south.md",
        "South",
        "semantic",
        "# South\n\n| Rule | Note |\n|---|---|\n| RULE-0042 | Risk: the south pumps bypass the \
         control room. |\n\nThe plan of the south site does not mention [[RULE-0042]].\n",
    ),
];

/// The lines of the frontmatter that a note has here.
const HEAD: usize = 6;

fn vault() -> (Named, Texts) {
    let mut files = Vec::new();
    let mut texts = Vec::new();
    for (n, (path, title, concept, body)) in NOTES.iter().enumerate() {
        let id = id(n + 1);
        let head = format!(
            "---\nid: {}\ntype: {concept}\ncreated: 2026-01-01T00:00:00Z\ntitle: \"{title}\"\n---\n",
            id.uuid()
        );
        files.push(((*path).to_string(), format!("{head}{body}")));
        let section = Section {
            heading: Some((*title).to_string()),
            text: (*body).to_string(),
            start_line: HEAD,
            end_line: HEAD + body.lines().count(),
        };
        texts.push((id, vec![section]));
    }
    (notes(&files, "2026-12-17"), Texts::new(texts))
}

#[test]
fn what_matters_comes_first_and_nothing_is_cut() {
    use ImpactKind::{Conflict, Lists, PossibleConflict, States};
    let (g, texts) = vault();
    let found = g
        .graph
        .impact(&texts, g.id("rules/RULE-0042.md"), false, FIRST);
    let found = found.unwrap();
    assert_eq!(found.terms, ["hand-wired", "hand-wired pump"]);
    let lines = found.said.iter().map(|said| {
        (
            said.kind,
            g.name(&said.id),
            said.cites,
            said.trouble.join(", "),
            g.names(&said.repeated_in).join(", "),
        )
    });
    assert_eq!(
        lines.collect::<Vec<_>>(),
        [
            // A line that links comes before one that names.
            (
                Conflict,
                "sites/south.md",
                true,
                "not mention".to_string(),
                String::new()
            ),
            (
                Conflict,
                "sites/south.md",
                false,
                "risk, bypass".to_string(),
                String::new()
            ),
            // What happened once comes after what holds.
            (
                Conflict,
                "logs/visit.md",
                false,
                "exception".to_string(),
                String::new()
            ),
            // It does not link the rule, and has a term of it.
            (
                PossibleConflict,
                "logs/yard.md",
                false,
                "shadow".to_string(),
                String::new()
            ),
            // A risk that is denied is none. The same line is one entry.
            (States, "index.md", true, String::new(), String::new()),
            (
                States,
                "sites/east.md",
                true,
                String::new(),
                "sites/north.md".to_string()
            ),
            // A line about five rules is not a conflict with this one.
            (States, "other.md", false, "risk".to_string(), String::new()),
            // A log that repeats a line of the rule says nothing more.
            (Lists, "index.md", true, String::new(), String::new()),
            (
                Lists,
                "logs/visit.md",
                true,
                "risk".to_string(),
                String::new()
            ),
        ]
    );
    let row = &found.said[1];
    assert_eq!(row.head.as_deref(), Some("| Rule | Note |"));
    assert_eq!(row.heading.as_deref(), Some("South"));
    assert_eq!(
        row.text,
        "| RULE-0042 | Risk: the south pumps bypass the control room. |"
    );
    assert_eq!(
        (found.total, found.concepts, found.next_offset),
        (9, 6, None)
    );
    assert_eq!(found.kinds[&Conflict], 3);
}

#[test]
fn the_lines_come_in_pages() {
    let (g, texts) = vault();
    let page = |offset| mif_retrieval_graph::Page { limit: 3, offset };
    let first = g
        .graph
        .impact(&texts, g.id("rules/RULE-0042.md"), false, page(0));
    let first = first.unwrap();
    assert_eq!(
        (first.said.len(), first.total, first.next_offset),
        (3, 9, Some(3))
    );
    let rest = g
        .graph
        .impact(&texts, g.id("rules/RULE-0042.md"), false, page(3));
    let rest = rest.unwrap();
    assert_eq!((rest.said.len(), rest.next_offset), (3, Some(6)));
    assert_eq!(rest.said[0].kind, ImpactKind::PossibleConflict);
}
