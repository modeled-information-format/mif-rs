//! The plugin's tests of lines that rest on an outside source named by tag,
//! of citation mismatches, and of the relationship a text states, in
//! `tests/claims.test.ts`, at the commit in `eval/plugin.lock`. Each test has
//! the name of the plugin's, and its expectations in the plugin's order.
//!
//! A line's number is its place in the document's file, from 1, where the
//! plugin counts from 0 in the body: [`BODY`] is the difference.

use mif_retrieval_core::{DocId, Section};
use mif_retrieval_graph::{
    ClaimProblemKind, ClaimReport, Frontmatter, StatedRelationship, Texts, citation_mismatches,
};

use crate::support::{Named, id, notes};

/// A path, a body, and the address of each citation.
type Note = (&'static str, String, Vec<&'static str>);

/// The line of a file that the first line of its body is on, in a document
/// with no citations.
const BODY: usize = 7;

/// The plugin's `note`: a document whose title is the name of its file.
fn note(path: &'static str, body: &str) -> Note {
    (path, body.to_string(), Vec::new())
}

/// A bundle of `list`, as the plugin's `indexOf` gives one.
fn bundle(list: &[Note]) -> (Named, Texts, Vec<(DocId, Frontmatter)>) {
    let mut files = Vec::new();
    let mut texts = Vec::new();
    let mut heads = Vec::new();
    for (n, (path, body, cited)) in list.iter().enumerate() {
        let id = id(n + 1);
        let title = path.rsplit('/').next().unwrap().trim_end_matches(".md");
        let mut fields = vec![
            format!("id: {}", id.uuid()),
            "type: semantic".to_string(),
            "created: 2026-01-01T00:00:00Z".to_string(),
            format!("title: {title}"),
        ];
        let mut head = format!("---\n{}\n", fields.join("\n"));
        if !cited.is_empty() {
            head.push_str("citations:\n");
            fields.push(format!("citations: {cited:?}"));
        }
        let entry = |url: &&str| {
            format!(
                "  - \"@type\": Citation\n    citationType: documentation\n    \
                 citationRole: source\n    title: Pricing\n    url: {url}\n"
            )
        };
        head.push_str(&cited.iter().map(entry).collect::<String>());
        // The line after the frontmatter and the mark that closes it.
        let start = head.lines().count() + 2;
        files.push(((*path).to_string(), format!("{head}---\n{body}\n")));
        let section = Section {
            heading: None,
            text: body.clone(),
            start_line: start,
            end_line: start + body.lines().count(),
        };
        texts.push((id.clone(), vec![section]));
        let citations = cited.iter().map(ToString::to_string).collect();
        heads.push((
            id,
            Frontmatter {
                fields,
                citations,
                date: None,
            },
        ));
    }
    (notes(&files, "2026-12-17"), Texts::new(texts), heads)
}

/// The plugin's `checkClaims(indexOf(...), [path])`.
fn check(list: &[Note], path: &str) -> (Named, ClaimReport) {
    let (g, texts, heads) = bundle(list);
    let only = [g.id(path).clone()];
    let report = g.graph.check_claims(&texts, &heads, Some(&only));
    (g, report)
}

fn strings(list: &[&str]) -> Vec<String> {
    list.iter().map(ToString::to_string).collect()
}

// Lines that rest on an outside source named by tag.

const PERSON: &str = "people/Singh, Rakesh.md";
const MAP: &str = "assessments/map.md";

fn person() -> Note {
    let body = "# Singh, Rakesh\n\nAccount manager on the AWS account team.\n";
    note(PERSON, body)
}

fn index() -> [Note; 2] {
    let map = [
        "# Map",
        "",
        "- Enterprise is $40 a user a month plus $250 an account, with 18 agent hours (S3, S13). The account team, through [[Singh, Rakesh]].",
        "- Enterprise is $40 a user a month. The account team, through [[Singh, Rakesh]].",
        "- Enterprise is $40 a user a month (S1). The account team, through [[Singh, Rakesh]].",
        "- Enterprise is $40 a user a month (S9). The account team, through [[Singh, Rakesh]].",
        "",
        "## Live console, 2026-11-03 (C-S1)",
        "",
        "| Plugins | Inventory of 3,496 items; skills by [[Singh, Rakesh]] |",
        "",
        "### Members",
        "",
        "- 64 members, among them [[Singh, Rakesh]].",
        "",
        "## Bottom line",
        "",
        "- 64 members, among them [[Singh, Rakesh]].",
        "",
        "## Sources",
        "",
        "1. S1. Meeting note. [[Singh, Rakesh]]",
        "2. S3. Pricing, AWS. https://aws.example.test/quick/pricing",
        "3. C-S1. Admin console, read 2026-11-03. https://console.example.test/admin",
    ];
    [person(), note(MAP, &map.join("\n"))]
}

#[test]
fn reports_as_unverifiable_not_as_a_problem_a_line_whose_tag_the_concept_defines_with_a_web_address()
 {
    let (g, r) = check(&index(), MAP);
    let lines = r.unverifiable.iter().map(|u| {
        let tags: Vec<&str> = u.outside.iter().map(|o| o.tag.as_str()).collect();
        (u.line, u.missing.clone(), tags)
    });
    assert_eq!(
        lines.collect::<Vec<_>>(),
        [
            (BODY + 2, strings(&["18", "250", "40"]), vec!["S3"]),
            // A heading's tag names the source for its section, and for
            // the sections under it.
            (BODY + 9, strings(&["3496"]), vec!["C-S1"]),
            (BODY + 13, strings(&["64"]), vec!["C-S1"]),
        ]
    );
    assert_eq!(
        r.unverifiable[0].outside[0].url,
        "https://aws.example.test/quick/pricing"
    );
    assert_eq!(g.names(&r.unverifiable[0].sources), [PERSON]);
}

#[test]
fn still_reports_a_line_with_no_tag_a_tag_whose_entry_gives_no_address_an_undefined_tag_and_a_line_past_the_tagged_section()
 {
    let (_, r) = check(&index(), MAP);
    let problems = r.problems.iter();
    let problems = problems.map(|p| (p.kind, p.line, p.missing.clone()));
    let figure = |line: usize, missing: &str| {
        let line = Some(BODY + line);
        (ClaimProblemKind::Figure, line, strings(&[missing]))
    };
    assert_eq!(
        problems.collect::<Vec<_>>(),
        [
            figure(3, "40"),
            figure(4, "40"),
            figure(5, "40"),
            figure(17, "64"),
        ]
    );
}

#[test]
fn passes_what_the_linked_concepts_state_and_reports_nothing_for_a_tagged_line_they_bear_out() {
    let src = note(
        "sources/price.md",
        "# Price\n\nEnterprise costs $40 a user a month.\n",
    );
    let rep = note(
        "reports/r.md",
        "Enterprise costs $40 a user a month (S3) ([[price]]).\n\n\
         1. S3. Pricing. https://aws.example.test/quick/pricing\n",
    );
    let (_, r) = check(&[src, rep], "reports/r.md");
    assert_eq!(r.problems, []);
    assert_eq!(r.unverifiable, []);
}

#[test]
fn holds_a_tag_to_the_concepts_citations_when_it_lists_them() {
    let body = "Enterprise is $40 a user a month (S3), through [[Singh, Rakesh]].\n\n\
                1. S3. Pricing. https://aws.example.test/quick/pricing\n";
    let listed = |path, url| (path, body.to_string(), vec![url]);
    let kept = listed("a/kept.md", "https://aws.example.test/quick/pricing");
    let (_, kept) = check(&[person(), kept], "a/kept.md");
    assert_eq!((kept.unverifiable.len(), kept.problems.len()), (1, 0));
    let other = listed("a/other.md", "https://other.example.test/");
    let (_, other) = check(&[person(), other], "a/other.md");
    assert_eq!(other.unverifiable, []);
    let figures = other.problems.iter();
    let figures = figures.filter(|p| p.kind == ClaimProblemKind::Figure);
    let figures: Vec<_> = figures.map(|p| p.missing.clone()).collect();
    assert_eq!(figures, [strings(&["40"])]);
}

// Citation mismatches.

/// The plugin's `citationMismatches("x.md", { citations }, body)`, as the
/// kind and the address of each problem.
fn mismatches(cited: &[&str], body: &str) -> Vec<(ClaimProblemKind, String)> {
    let problems = citation_mismatches(&id(1), &strings(cited), body);
    assert!(problems.iter().all(|p| p.line.is_none()));
    problems.into_iter().map(|p| (p.kind, p.text)).collect()
}

#[test]
fn reports_a_cited_url_the_text_links_nowhere_and_a_linked_url_citations_lacks() {
    let cited = ["https://example.test/a", "https://example.test/b/"];
    let body = "See [A](https://example.test/a), and https://example.test/c.\n\n\
                ## Relationships\n\n- relates-to https://example.test/b\n";
    assert_eq!(
        mismatches(&cited, body),
        [
            (
                ClaimProblemKind::CitationNotLinked,
                "https://example.test/b".to_string()
            ),
            (
                ClaimProblemKind::CitationNotListed,
                "https://example.test/c".to_string()
            ),
        ]
    );
}

// "is always part of the bundle checks, as information" is not here: it
// is about the plugin's `bundleDiagnostics`, which this project has not.

#[test]
fn reads_a_url_with_a_parenthesis_whole_and_not_a_url_in_code_a_comment_or_a_citation_that_is_no_web_address()
 {
    let cites = ["https://en.wikipedia.org/wiki/Foo_(bar)", "doi:10.1000/xyz"];
    let body = "See [Foo](https://en.wikipedia.org/wiki/Foo_(bar)).\n\n```\ncurl https://y.test\n```\n\n\
                Run `curl https://z.test` %%https://w.test%% and doi:10.1000/xyz.\n";
    assert_eq!(mismatches(&cites, body), []);
    let body = "Bare (https://en.wikipedia.org/wiki/Foo_(bar)), done.";
    assert_eq!(mismatches(&cites, body), []);
}

#[test]
fn asks_nothing_of_a_concept_with_no_citations() {
    assert_eq!(mismatches(&[], "See https://example.test/c."), []);
}

/// The plugin's `checkClaims` reads every concept, also one whose body is
/// empty: each address it cites is then linked nowhere.
#[test]
fn checks_a_concept_that_has_citations_and_no_text() {
    let cited = vec!["https://example.test/a"];
    let (g, _, heads) = bundle(&[("notes/empty.md", String::new(), cited)]);
    let none = Texts::new(Vec::new());
    let only = [g.id("notes/empty.md").clone()];
    for only in [Some(only.as_slice()), None] {
        let report = g.graph.check_claims(&none, &heads, only);
        assert_eq!(report.concepts, 1);
        let kinds: Vec<_> = report.problems.iter().map(|p| p.kind).collect();
        assert_eq!(kinds, [ClaimProblemKind::CitationNotLinked]);
    }
}

// The relationship a text states.

/// The plugin's `stated(body, target)`: what `caps/orders.md`, whose
/// title is "orders", states toward `caps/billing.md`.
fn stated(body: &str) -> Option<StatedRelationship> {
    let list = [
        note("caps/orders.md", body),
        note("caps/billing.md", "# Billing\n"),
        note("caps/ledger.md", "# Ledger\n"),
    ];
    let (g, texts, _) = bundle(&list);
    let options = strings(&["bounded-by", "flows-to", "supersedes"]);
    let (from, to) = (g.id("caps/orders.md"), g.id("caps/billing.md"));
    g.graph.stated_relationship(&texts, from, to, &options)
}

fn stated_type(body: &str) -> Option<String> {
    stated(body).map(|stated| stated.edge_type)
}

#[test]
fn reads_a_type_named_at_the_start_of_a_clause_or_with_the_document_as_its_subject_in_any_inflection()
 {
    let flows = Some("flows-to".to_string());
    let bounded = Some("bounded-by".to_string());
    assert_eq!(
        stated_type("Flows to [[ledger]] (draft) and the [[billing]] (final)."),
        flows
    );
    assert_eq!(
        stated("Flows to [Billing](billing.md) each night."),
        Some(StatedRelationship {
            edge_type: "flows-to".to_string(),
            evidence: "Flows to [Billing](billing.md) each night.".to_string()
        })
    );
    assert_eq!(
        stated_type("**Flows to:** [[ledger]] and [[billing]]."),
        flows
    );
    assert_eq!(
        stated_type("- Scope: bounded by [[billing]]; the rest is ours."),
        bounded
    );
    assert_eq!(
        stated_type("This capability is bounded by [[billing]]."),
        bounded
    );
    assert_eq!(stated_type("It now flows to [[billing]]."), flows);
    assert_eq!(
        stated_type("Orders supersedes [[billing]]."),
        Some("supersedes".to_string())
    );
    assert_eq!(
        stated_type("| Output | flowing to [[billing]] | nightly |"),
        flows
    );
}

#[test]
fn states_nothing_when_the_type_is_negated_passive_about_another_subject_past_the_clause_or_absent()
{
    for body in [
        "This capability does not flow to [[billing]].",
        "Is not bounded by [[billing]].",
        "This record is superseded by [[billing]].",
        "[[ledger]] flows to [[billing]].",
        "The finance team flows to [[billing]].",
        "This week we superseded [[billing]].",
        "Flows to the warehouse; see [[billing]].",
        "| Flows to the warehouse | [[billing]] |",
        "It is bounded by the same rules as [[billing]].",
        "Related to [[billing]].",
        "Not true: supersedes [[billing]].",
        "Never mind. Supersedes [[billing]]?",
        "```\nflows to [[billing]]\n```",
        "## Relationships\n\n- flows-to [Billing](billing.md)",
    ] {
        assert_eq!(stated(body), None, "{body}");
    }
}

#[test]
fn states_nothing_when_the_text_names_two_different_types_for_the_same_target() {
    assert_eq!(
        stated("Flows to [[billing]].\nBounded by [[billing]]."),
        None
    );
}
