//! Cases the committed corpora do not contain, on corpora of a few documents.

#[cfg(test)]
mod templates {
    use std::fmt::Write as _;
    use std::iter::{once, repeat};

    use mif_retrieval_core::Instant;
    use mif_retrieval_eval::{AllowList, Corpus, GoldItem, Template, generate};

    const RULES: &str = r#"
[t]
max_per_template = 100
default_scope = "local/_local"
exclude_types = ["note"]

[[t.edges]]
type = "tended-by"
active = "is tended by"
passive = "tends"

[[t.edges]]
type = "uses"
active = "uses"
passive = "is used by"

[[t.edges]]
type = "conflicts-with"
active = "conflicts with"
passive = "conflicts with"
symmetric = true
"#;

    /// `(number, title, entity type, relationships, body)`
    type Doc<'t> = (u8, &'t str, &'t str, &'t [(&'t str, u8, &'t str)], &'t str);

    fn items(docs: &[Doc<'_>]) -> Vec<GoldItem> {
        let files = docs.iter().map(|(n, title, kind, edges, body)| {
            let mut text = format!(
                "---\nid: 00000000-0000-4000-8000-0000000000{n:02}\ntype: semantic\n\
                 created: 2024-01-01T00:00:00Z\ntitle: {title}\n\
                 entity:\n  name: {title}\n  entity_type: {kind}\n"
            );
            let start = once("relationships:\n").chain(repeat(""));
            for (start, (edge, to, validity)) in start.zip(edges.iter()) {
                let target = format!("    target: d{to}.md\n");
                write!(text, "{start}  - type: {edge}\n{target}{validity}").unwrap();
            }
            (format!("d{n}.md"), format!("{text}---\n\n{body}\n"))
        });
        let corpus = Corpus::from_files(files).unwrap();
        assert_eq!(corpus.skipped, []);
        let rules: AllowList = toml::from_str(RULES).unwrap();
        let now = Instant::parse("2026-06-01").unwrap();
        generate("t", &corpus, rules.rules("t").unwrap(), now)
            .unwrap()
            .items
    }

    fn asks(items: &[GoldItem], question: &str) -> bool {
        items.iter().any(|i| i.question == question)
    }

    #[test]
    fn a_renewed_edge_is_valid_in_each_of_its_periods() {
        let first = "    metadata:\n      validFrom: 2024-01-01\n      validUntil: 2025-01-01\n";
        let again = "    metadata:\n      validFrom: 2026-01-01\n";
        let items = items(&[
            (
                1,
                "Heron",
                "plot",
                &[("tended-by", 2, first), ("tended-by", 2, again)],
                "Wet.",
            ),
            (2, "Mill", "crew", &[], "Six growers."),
        ]);
        assert!(asks(&items, "Which crew tends Heron?"));
        assert!(items.iter().all(|i| i.template != Template::Temporal));
    }

    #[test]
    fn a_hidden_target_leaves_no_single_answer() {
        // Two documents titled Fork: neither can be named, either can answer.
        let items = items(&[
            (
                1,
                "Heron",
                "plot",
                &[("uses", 2, ""), ("uses", 3, "")],
                "Wet.",
            ),
            (2, "Spade", "tool", &[], "Digs."),
            (3, "Fork", "tool", &[], "Lifts."),
            (4, "Fork", "tool", &[], "Lifts too."),
        ]);
        assert!(!asks(&items, "Which tool is used by Heron?"));
    }

    #[test]
    fn a_hidden_source_leaves_no_complete_list() {
        let uses: &[(&str, u8, &str)] = &[("uses", 4, "")];
        let question = "List every document that uses Spade.";
        let third = |kind| {
            items(&[
                (1, "Heron", "plot", uses, "Wet."),
                (2, "Marsh", "plot", uses, "Wetter."),
                (3, "Scrap", kind, uses, "Damp."),
                (4, "Spade", "tool", &[], "Digs."),
            ])
        };
        assert!(asks(&third("plot"), question));
        assert!(!asks(&third("note"), question));
    }

    #[test]
    fn a_hidden_conflict_is_not_asked_as_a_negative() {
        let conflict: &[(&str, u8, &str)] = &[("conflicts-with", 2, "")];
        let docs = |kind| {
            items(&[
                (1, "Scrap", kind, conflict, "Damp."),
                (2, "Jar", "practice", &[], "Dry."),
                (3, "Shed", "practice", &[("conflicts-with", 4, "")], "Cool."),
                (4, "Loft", "practice", &[], "Warm."),
                (5, "Cellar", "practice", &[], "Dark."),
            ])
        };
        let found = docs("note");
        assert!(!asks(&found, "Which practice conflicts with Jar?"));
        assert!(asks(&found, "Which practice conflicts with Cellar?"));
    }

    #[test]
    fn a_bridge_whose_last_step_is_always_the_same_is_not_asked() {
        let docs = |other| {
            items(&[
                (1, "Heron", "plot", &[("tended-by", 2, "")], "Wet."),
                (2, "Mill", "crew", &[("uses", 4, "")], "Six growers."),
                (3, "Marsh", "crew", &[("uses", other, "")], "Nine growers."),
                (4, "Spade", "tool", &[], "Digs."),
                (5, "Rake", "tool", &[], "Scrapes."),
            ])
        };
        let question = "Which tool is used by the crew that tends Heron?";
        assert!(asks(&docs(5), question));
        assert!(!asks(&docs(4), question));
    }

    #[test]
    fn a_title_wrapped_in_the_top_passage_is_found() {
        let docs = |body| {
            items(&[
                (
                    1,
                    "Heron",
                    "plot",
                    &[("tended-by", 2, "")],
                    "Which crew tends Heron.",
                ),
                (2, "Mill", "crew", &[("uses", 3, "")], body),
                (3, "Long Spade", "tool", &[], "Digs."),
            ])
        };
        let question = "Which tool is used by the crew that tends Heron?";
        let wrapped = "The crew that tends Heron: a tool is used by the crew, the Long\nSpade.";
        assert!(asks(&docs("Six growers."), question));
        assert!(!asks(&docs(wrapped), question));
    }
}
