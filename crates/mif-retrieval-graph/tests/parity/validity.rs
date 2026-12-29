//! The plugin's `tests/validity.test.ts`, at the commit in
//! `eval/plugin.lock`: the same records and the same expectations.

use mif_retrieval_core::{DocId, Window, lapse};
use mif_retrieval_graph::{
    Change, ChangeKind, EndReason, FoldOptions, Folded, MAX_SUPERSEDED_NOTES, Standing,
};
use mif_retrieval_store::{Filter, GraphDoc};

use crate::support::{FIRST, Named, at, doc, edge, id};

/// Name, valid from, valid until, created, and what it replaces; an empty
/// date is none.
type Record<'a> = (&'a str, &'a str, &'a str, &'a str, &'a [&'a str]);

fn vault(records: &[Record<'_>], when: &str) -> Named {
    let place = |name: &str| records.iter().position(|r| r.0 == name);
    let date = |text: &str| (!text.is_empty()).then(|| at(text));
    let mut docs = Vec::new();
    let mut edges = Vec::new();
    for (n, (name, from, until, created, replaces)) in records.iter().enumerate() {
        let started = date(created).or_else(|| date(from));
        docs.push(GraphDoc {
            created: started.or_else(|| date("2020-01-01")),
            valid_from: date(from),
            valid_until: date(until),
            ..doc(n, name)
        });
        for (ord, old) in replaces.iter().enumerate() {
            let old_id = place(old).map(id);
            edges.push(edge(&id(n), "supersedes", old_id.as_ref(), old, ord));
        }
    }
    Named::new(docs, edges, when)
}

/// A value in three versions, each ending when the next begins.
const CHAIN: [Record<'_>; 6] = [
    ("v1", "2025-01-01", "2025-07-01", "", &[]),
    ("v2", "2025-07-01", "2026-01-01", "", &["v1"]),
    ("v3", "2026-01-01", "", "", &["v2"]),
    ("ended", "2024-01-01", "2025-10-01", "", &[]),
    ("future", "2099-01-01", "", "", &[]),
    ("plain", "", "", "2025-02-01", &[]),
];
const LOOP: [Record<'_>; 2] = [
    ("x", "", "", "2025-01-01", &["y"]),
    ("y", "", "", "2025-01-01", &["x"]),
];
const GAP: [Record<'_>; 2] = [
    ("a", "2025-01-01", "2025-05-01", "", &[]),
    ("b", "2025-06-15", "", "", &["a"]),
];

fn standings(g: &Named, names: &[&str]) -> Vec<Standing> {
    let standing = |name: &&str| g.graph.standing(g.id(name)).unwrap();
    names.iter().map(standing).collect()
}

#[test]
fn a_document_stands_as_its_dates_say() {
    use Standing::{Current, Expired, NotYetValid};
    let names = ["v1", "v2", "v3", "ended", "future", "plain"];
    assert_eq!(
        standings(&vault(&CHAIN, "2026-06-15"), &names),
        [Expired, Expired, Current, Expired, NotYetValid, Current]
    );
    assert_eq!(
        standings(&vault(&CHAIN, "2025-03-01"), &names[..4]),
        [Current, NotYetValid, NotYetValid, Current]
    );
    assert_eq!(vault(&CHAIN, "2026-06-15").graph.standing(&id(99)), None);
}

#[test]
fn a_document_is_superseded_by_one_in_force() {
    let loose: [Record<'_>; 3] = [
        ("old", "", "", "2025-01-01", &[]),
        ("next", "", "", "2026-03-01", &["old"]),
        ("alone", "", "", "2026-03-01", &[]),
    ];
    assert_eq!(
        standings(&vault(&loose, "2026-06-15"), &["old", "next"]),
        [Standing::Superseded, Standing::Current]
    );
    // One that replaces another begins when it was created, if it does not
    // say; one that replaces nothing is timeless.
    assert_eq!(
        standings(&vault(&loose, "2025-06-01"), &["old", "next", "alone"]),
        [Standing::Current, Standing::NotYetValid, Standing::Current]
    );
}

fn version(records: &[Record<'_>], name: &str, when: &str) -> Option<String> {
    let g = vault(records, when);
    let found = g.graph.current_version(g.id(name));
    found.map(|id| g.name(id).to_string())
}

#[test]
fn the_current_version_is_the_nearest_current_end_of_the_chain() {
    assert_eq!(version(&CHAIN, "v1", "2026-06-15").as_deref(), Some("v3"));
    assert_eq!(version(&CHAIN, "v2", "2026-06-15").as_deref(), Some("v3"));
    assert_eq!(version(&CHAIN, "v1", "2025-09-01").as_deref(), Some("v2"));
    assert_eq!(version(&CHAIN, "ended", "2026-06-15"), None);
    // Nothing while the replacement has not begun, nor in a circle.
    assert_eq!(version(&GAP, "a", "2025-06-01"), None);
    assert_eq!(version(&GAP, "a", "2025-07-01").as_deref(), Some("b"));
    assert_eq!(version(&LOOP, "x", "2026-01-01"), None);
    let branch: [Record<'_>; 3] = [
        ("old", "2025-01-01", "2025-06-01", "", &[]),
        ("b-second", "2025-06-01", "", "", &["old"]),
        ("a-first", "2025-06-01", "", "", &["old"]),
    ];
    assert_eq!(
        version(&branch, "old", "2026-01-01").as_deref(),
        Some("a-first")
    );
}

fn fold(g: &Named, hits: &[&str], options: &FoldOptions) -> Folded<String> {
    let hits = hits
        .iter()
        .map(|hit| (g.id(hit).clone(), (*hit).to_string()));
    g.graph.fold(hits.collect(), options)
}

/// The rows as "name hit: older versions"; a row without a hit has `-`.
fn shape(g: &Named, folded: &Folded<String>) -> Vec<String> {
    let row = |row: &mif_retrieval_graph::FoldRow<String>| {
        let hit = row.hit.as_deref().unwrap_or("-");
        let older = g.names(row.superseded.iter().map(|(id, _)| id)).join(" ");
        format!("{} {hit}: {older}", g.name(&row.id))
            .trim_end()
            .to_string()
    };
    folded.rows.iter().map(row).collect()
}

#[test]
fn history_is_folded_into_the_current_version_at_the_best_rank() {
    let g = vault(&CHAIN, "2026-06-15");
    let folded = |hits: &[&str]| fold(&g, hits, &FoldOptions::default());
    let f = folded(&["v1", "v2", "ended", "future", "v3", "plain"]);
    assert_eq!(shape(&g, &f), ["v3 v3: v2 v1", "plain plain:"]);
    assert_eq!((f.excluded, f.folded, f.own), (2, 2, 0));
    assert_eq!(f.rows[0].standing, Some(Standing::Current));
    assert_eq!(
        shape(&g, &folded(&["v3", "plain", "v1"])),
        ["v3 v3: v1", "plain plain:"]
    );
    assert_eq!(
        shape(&g, &folded(&["plain", "v2"])),
        ["plain plain:", "v3 -: v2"]
    );
}

#[test]
fn folding_at_a_past_instant_has_the_version_valid_then() {
    let options = FoldOptions::default();
    let g = vault(&CHAIN, "2025-03-01");
    let f = fold(
        &g,
        &["v1", "v2", "v3", "ended", "future", "plain"],
        &options,
    );
    assert_eq!(shape(&g, &f), ["v1 v1:", "ended ended:", "plain plain:"]);
    assert_eq!(f.excluded, 3);
    let g = vault(&CHAIN, "2025-09-01");
    let f = fold(&g, &["v1", "v2", "v3", "ended"], &options);
    assert_eq!(shape(&g, &f), ["v2 v2: v1", "ended ended:"]);
    assert_eq!((f.excluded, f.folded), (1, 1));
}

#[test]
fn with_history_every_hit_is_a_row_that_says_what_replaces_it() {
    let g = vault(&CHAIN, "2026-06-15");
    let options = FoldOptions {
        include_expired: true,
        anchor: None,
    };
    let f = fold(&g, &["v1", "v2", "ended", "future", "v3"], &options);
    let rows = f.rows.iter().map(|r| {
        let replaced = r.replaced_by.as_ref().map(|id| g.name(id));
        (g.name(&r.id), r.standing.unwrap(), replaced)
    });
    assert_eq!(
        rows.collect::<Vec<_>>(),
        [
            ("v1", Standing::Expired, Some("v3")),
            ("v2", Standing::Expired, Some("v3")),
            ("ended", Standing::Expired, None),
            ("future", Standing::NotYetValid, None),
            ("v3", Standing::Current, None),
        ]
    );
    assert_eq!((f.excluded, f.folded), (0, 0));
}

#[test]
fn a_row_carries_a_few_older_versions_and_counts_the_rest() {
    let records: [Record<'_>; 6] = [
        ("w1", "2021-01-01", "2022-01-01", "", &[]),
        ("w2", "2022-01-01", "2023-01-01", "", &["w1"]),
        ("w3", "2023-01-01", "2024-01-01", "", &["w2"]),
        ("w4", "2024-01-01", "2025-01-01", "", &["w3"]),
        ("w5", "2025-01-01", "2026-01-01", "", &["w4"]),
        ("w6", "2026-01-01", "", "", &["w5"]),
    ];
    let g = vault(&records, "2026-06-15");
    let f = fold(&g, &["w1", "w2", "w3", "w4", "w5"], &FoldOptions::default());
    assert_eq!(shape(&g, &f), ["w6 -: w5 w4 w3"]);
    assert_eq!(f.rows[0].superseded.len(), MAX_SUPERSEDED_NOTES);
    assert_eq!((f.rows[0].superseded_more, f.folded), (2, 5));
}

#[test]
fn unknown_and_repeated_hits_and_circles_are_kept_once() {
    let options = FoldOptions::default();
    let g = vault(&CHAIN, "2026-06-15");
    let plain = || (g.id("plain").clone(), "plain");
    let f = g
        .graph
        .fold(vec![(id(99), "gone"), plain(), plain()], &options);
    let rows: Vec<(&DocId, _, _)> = f.rows.iter().map(|r| (&r.id, r.hit, r.standing)).collect();
    assert_eq!(
        rows,
        [
            (&id(99), Some("gone"), None),
            (g.id("plain"), Some("plain"), Some(Standing::Current)),
        ]
    );
    let g = vault(&LOOP, "2026-01-01");
    let f = fold(&g, &["x", "y"], &options);
    assert_eq!(shape(&g, &f), ["x x:", "y y:"]);
}

#[test]
fn a_document_is_not_its_own_neighbor() {
    let g = vault(&CHAIN, "2026-06-15");
    let options = FoldOptions {
        include_expired: false,
        anchor: Some(g.id("v3").clone()),
    };
    let f = fold(&g, &["v1", "plain", "v2"], &options);
    assert_eq!(shape(&g, &f), ["plain plain:"]);
    assert_eq!((f.own, f.folded, f.excluded), (2, 0, 0));
}

/// The changes as "kind date from to|reason others".
fn changes(g: &Named, since: &str, until: &str) -> Vec<String> {
    let found = g
        .graph
        .changes(at(since), at(until), &Filter::default(), FIRST);
    let shown = |c: &Change| {
        let what = match (c.kind, c.reason) {
            (ChangeKind::Superseded, None) => g.name(c.to.as_ref().unwrap()),
            (ChangeKind::Ended, Some(EndReason::ValidUntil)) => "validUntil",
            (ChangeKind::Ended, Some(EndReason::Ttl)) => "ttl",
            (_, reason) => unreachable!("{reason:?}"),
        };
        let others = g.names(&c.replaced_by).join(" ");
        let date = c.at.to_string();
        let line = format!("{} {} {what} {others}", &date[..10], g.name(&c.from));
        line.trim_end().to_string()
    };
    found.changes.iter().map(shown).collect()
}

#[test]
fn changes_are_supersessions_and_endings_oldest_first() {
    let g = vault(&CHAIN, "2026-06-15");
    assert_eq!(
        changes(&g, "2025-06-01", "2026-02-01"),
        [
            "2025-07-01 v1 v2",
            "2025-10-01 ended validUntil",
            "2026-01-01 v2 v3"
        ]
    );
    // Both ends of the period are in it.
    assert_eq!(
        changes(&g, "2026-01-01", "2026-01-01"),
        ["2026-01-01 v2 v3"]
    );
    assert!(changes(&g, "2025-08-01", "2025-09-30").is_empty());
    assert!(changes(&g, "2026-02-01", "2026-06-15").is_empty());
}

#[test]
fn an_ending_names_a_replacement_that_began_outside_the_period() {
    let g = vault(&GAP, "2026-01-01");
    assert_eq!(
        changes(&g, "2025-04-01", "2025-05-31"),
        ["2025-05-01 a validUntil b"]
    );
    assert_eq!(changes(&g, "2025-06-01", "2025-06-30"), ["2025-06-15 a b"]);
    assert_eq!(changes(&g, "2025-04-01", "2025-06-30"), ["2025-06-15 a b"]);
}

#[test]
fn a_supersession_is_dated_by_creation_and_a_ttl_runs_out() {
    let loose: [Record<'_>; 2] = [
        ("old", "", "", "2025-01-01", &[]),
        ("next", "", "", "2026-03-01", &["old", "missing"]),
    ];
    let g = vault(&loose, "2026-06-15");
    assert_eq!(
        changes(&g, "2026-01-01", "2026-12-31"),
        ["2026-03-01 old next"]
    );

    let projection = serde_json::json!({
        "created": "2025-01-01T00:00:00Z",
        "temporal": {"recordedAt": "2025-01-01T00:00:00Z", "ttl": "P30D"},
    });
    let note = GraphDoc {
        recorded_at: Some(at("2025-01-01")),
        lapses_at: lapse(&projection),
        ..doc(1, "note")
    };
    assert_eq!(note.window(), Window::of_document(&projection));
    let g = Named::new(vec![note], Vec::new(), "2026-01-01");
    assert_eq!(
        changes(&g, "2025-01-01", "2025-12-31"),
        ["2025-01-31 note ttl"]
    );
}

/// Not in the plugin (D60): what was created and what was changed.
#[test]
fn a_period_has_what_was_created_and_what_was_changed_in_it() {
    use mif_retrieval_graph::ChangeKind::{Created, Modified};
    let note = |n: usize, name: &str, created: &str, modified: &str, entity: &str| GraphDoc {
        created: Some(at(created)),
        modified: Some(at(modified)),
        entity_type: Some(entity.to_string()),
        ..doc(n, name)
    };
    let docs = vec![
        note(1, "old", "2025-01-01", "2025-01-01", "rule"),
        note(2, "edited", "2025-01-01", "2025-06-10", "rule"),
        // One that is created and changed in the period is listed once.
        note(3, "new", "2025-06-02", "2025-06-20", "pump"),
    ];
    let g = Named::new(docs, Vec::new(), "2026-01-01");
    let (since, until) = (at("2025-06-01"), at("2025-06-30"));
    let found = g
        .graph
        .changes_of(since, until, &[], &Filter::default(), FIRST);
    let listed = found.changes.iter().map(|c| (c.kind, g.name(&c.from)));
    assert_eq!(
        listed.collect::<Vec<_>>(),
        [(Created, "new"), (Modified, "edited")]
    );
    assert_eq!((found.total, found.created, found.modified), (2, 1, 1));
    assert_eq!(found.entity_types["rule"], 1);
    let only = g
        .graph
        .changes_of(since, until, &[Modified], &Filter::default(), FIRST);
    assert_eq!((only.total, only.created, only.modified), (1, 0, 1));
    // The plugin's list has neither.
    let plugin = g.graph.changes(since, until, &Filter::default(), FIRST);
    assert_eq!(plugin.total, 0);
}
