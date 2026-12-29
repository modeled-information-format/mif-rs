//! The plugin's tests of dependent lines and of links in
//! `tests/claims.test.ts`, at the commit in `eval/plugin.lock`.

use mif_retrieval_core::Section;
use mif_retrieval_graph::{Dependents, Texts, Via};

use crate::support::{FIRST, Named, at, id, notes};

/// Path, body, and what it supersedes.
type Note = (&'static str, &'static str, &'static str);

const NOTES: [Note; 6] = [
    (
        "sources/load-test.md",
        "# Load test\n\nThroughput reached 45 requests per second.\n",
        "",
    ),
    ("policy/limit-v1.md", "# Limit v1\n\nThe limit is 40.\n", ""),
    (
        "policy/limit.md",
        "# Limit\n\nThe limit is 45 requests per second ([[load-test]]).\n",
        "/policy/limit-v1.md",
    ),
    (
        "briefs/brief.md",
        "# Brief\n\nPlan for 45 requests per second at peak ([[load-test]]).\n\
         The gateway team owns capacity ([[load-test]]).\n",
        "",
    ),
    (
        "runbooks/scale.md",
        "# Scale\n\nScale out before the limit of requests per second is reached, as \
         [[limit-v1]] sets it.\nUnrelated line about [[limit]].\n",
        "",
    ),
    (
        "notes/other.md",
        "# Other\n\nWe have 45 chairs ([[brief]]).\n",
        "",
    ),
];
const CHANGED: &str = "The limit is 45 requests per second ([[load-test]]).";

/// The lines of the frontmatter that a note has here.
const HEAD: usize = 6;

fn vault(list: &[Note]) -> (Named, Texts) {
    let mut files = Vec::new();
    let mut texts = Vec::new();
    for (n, (path, body, supersedes)) in list.iter().enumerate() {
        let id = id(n + 1);
        let relationships = if supersedes.is_empty() {
            String::new()
        } else {
            format!("relationships: [{{type: supersedes, target: {supersedes}}}]\n")
        };
        let head = format!(
            "---\nid: {}\ntype: semantic\ncreated: 2026-01-01T00:00:00Z\ntitle: {path}\n{relationships}---\n",
            id.uuid()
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

fn dependents(list: &[Note], of: &str, old: &[&str]) -> (Named, Dependents) {
    let (g, texts) = vault(list);
    let old: Vec<String> = old.iter().map(ToString::to_string).collect();
    let found = g.graph.dependents(&texts, g.id(of), &old, false, FIRST);
    let found = found.unwrap();
    (g, found)
}

#[test]
fn lines_rest_on_an_old_one_by_what_they_cite_and_share() {
    let (g, found) = dependents(&NOTES, "policy/limit.md", &[CHANGED]);
    let lines = found.dependents.iter().map(|d| {
        let sources = g.names(&d.shared_sources);
        (
            g.name(&d.id),
            d.line,
            d.via,
            sources,
            d.shared_figures.join(" "),
        )
    });
    assert_eq!(
        lines.collect::<Vec<_>>(),
        [
            (
                "briefs/brief.md",
                9,
                Via::CitesSameSource,
                vec!["sources/load-test.md"],
                "45".to_string()
            ),
            // It cites the version that this one supersedes, and shares three
            // words with the old line.
            (
                "runbooks/scale.md",
                9,
                Via::CitesChangedConcept,
                vec!["policy/limit-v1.md"],
                String::new()
            ),
        ]
    );
    assert_eq!(
        found.dependents[0].text,
        "Plan for 45 requests per second at peak ([[load-test]])."
    );
    assert_eq!(found.dependents[0].rests_on, CHANGED);
    assert_eq!(
        (found.total, found.concepts, found.excluded_expired),
        (2, 2, 0)
    );
}

#[test]
fn no_old_line_has_no_dependents_and_a_document_not_its_own() {
    for old in [&[][..], &["# Limit", " "]] {
        assert!(
            dependents(&NOTES, "policy/limit.md", old)
                .1
                .dependents
                .is_empty()
        );
    }
    let old = ["Throughput reached 45 requests per second."];
    let (g, found) = dependents(&NOTES, "sources/load-test.md", &old);
    assert_eq!(
        g.names(found.dependents.iter().map(|d| &d.id)),
        ["briefs/brief.md", "policy/limit.md"]
    );
}

#[test]
fn lines_in_history_are_left_out_and_counted() {
    let mut list = NOTES;
    list[2].2 = "/briefs/brief.md";
    let old = ["Throughput reached 45 requests per second."];
    let (g, found) = dependents(&list, "sources/load-test.md", &old);
    assert_eq!(
        g.names(found.dependents.iter().map(|d| &d.id)),
        ["policy/limit.md"]
    );
    assert_eq!((found.total, found.excluded_expired), (1, 1));
    assert_eq!(g.graph.at(), at("2026-12-17"));
}

/// The documents that a line of `reports/q1.md` cites, found by having each
/// of them change.
fn cited(line: &'static str) -> Vec<&'static str> {
    const PATHS: [&str; 3] = [
        "sources/load-test.md",
        "sources/2026-05-04 standup.md",
        "reports/q1.md",
    ];
    let mut list: Vec<Note> = PATHS.iter().map(|path| (*path, "", "")).collect();
    list[2].1 = line;
    let old = ["widgets gadgets sprockets"];
    let cites = |path: &&str| !dependents(&list, path, &old).1.dependents.is_empty();
    PATHS.into_iter().filter(cites).collect()
}

#[test]
fn links_are_read_as_obsidian_and_markdown_read_them() {
    assert_eq!(
        cited(
            "widgets gadgets sprockets [[load-test]] [[sources/load-test|shown]] [[load-test#Results]]"
        ),
        ["sources/load-test.md"]
    );
    assert_eq!(
        cited(
            "widgets gadgets sprockets [x](/sources/load-test.md) [y](<../sources/2026-05-04 standup.md>)"
        ),
        ["sources/load-test.md", "sources/2026-05-04 standup.md"]
    );
    assert!(
        cited(
            "widgets gadgets sprockets ![[load-test]] [[q1]] [[nowhere]] [z](https://example.test)"
        )
        .is_empty()
    );
}
