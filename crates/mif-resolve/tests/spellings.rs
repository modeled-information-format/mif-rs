//! How every form of an identifier is read, and where that is not how
//! `mif-cli` or `mif-retrieval` read it in release 0.21.0, when each had code
//! of its own. The columns for that release are a record of what it answered.

#[cfg(test)]
mod spellings {
    use mif_resolve::{Identifier, Kind, Note, Outcome, Reason, Reserved, Resolver};

    const LOWER: &str = "aaaaaaaa-0000-4000-8000-000000000001";

    /// How a relationship target is read.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum Read {
        /// A concept identifier.
        Concept,
        /// Valid, and no concept identifier.
        Other,
        /// Begins `urn:mif:` and is refused as an identifier.
        Malformed,
    }

    fn here(target: &str) -> Read {
        match Resolver::new().resolve(target).outcome {
            Outcome::Malformed(_) => Read::Malformed,
            Outcome::NotDereferenceable(_) => Read::Other,
            _ if target.to_ascii_lowercase().starts_with("urn:mif:entity:") => Read::Other,
            _ => Read::Concept,
        }
    }

    #[test]
    fn every_change_from_0_21_is_in_this_table() {
        use Read::{Concept, Malformed, Other};
        let upper = LOWER.to_uppercase();
        let with = |before: &str, uuid: &str, after: &str| format!("{before}{uuid}{after}");
        // (target, mif-cli in 0.21.0, mif-retrieval in 0.21.0, this crate)
        let table = [
            // The three agree.
            (with("urn:mif:", LOWER, ""), Concept, Concept, Concept),
            (with("urn:mif:", &upper, ""), Concept, Concept, Concept),
            (with("", LOWER, ""), Other, Other, Other),
            ("urn:mif:entity:person:ada".into(), Other, Other, Other),
            ("urn:mif:agent:writer".into(), Other, Other, Other),
            ("urn:isbn:0451450523".into(), Other, Other, Other),
            ("/semantic/a.md".into(), Other, Other, Other),
            ("https://example.org/a".into(), Other, Other, Other),
            // They differed, and this crate keeps what `mif-cli` did.
            ("urn:mif:my-note".into(), Malformed, Other, Malformed),
            (
                "urn:mif:Entity:person:ada".into(),
                Malformed,
                Other,
                Malformed,
            ),
            (with(" urn:mif:", LOWER, ""), Other, Concept, Other),
            // Intended changes of `mif-cli`.
            (with("URN:MIF:", LOWER, ""), Other, Concept, Concept),
            (
                with("urn:mif:", LOWER, "#part"),
                Malformed,
                Concept,
                Concept,
            ),
            (with("urn:mif:", LOWER, "?=page"), Malformed, Other, Concept),
            ("urn:mif:bundle:harbor".into(), Other, Other, Other),
            ("urn:mif:entity:ada".into(), Other, Other, Malformed),
            ("urn:mif:entity:person:a?b".into(), Other, Other, Malformed),
        ];
        let (mut changed, mut changed_index) = (Vec::new(), 0);
        for (target, rs, retrieval, expected) in &table {
            assert_eq!(here(target), *expected, "{target}");
            changed_index += usize::from(retrieval != expected);
            if rs != expected {
                changed.push(target);
            }
        }
        assert_eq!(changed.len(), 5, "{changed:?}");
        assert_eq!(changed_index, 6);
    }

    #[test]
    fn a_spelling_that_is_accepted_and_not_canonical_is_told() {
        let notes = |text: &str| Identifier::parse(text).notes;
        assert_eq!(notes(&format!("urn:mif:{LOWER}")), []);
        assert_eq!(notes(&format!("URN:MIF:{LOWER}")), [Note::PrefixCase]);
        assert_eq!(
            notes(&format!("Urn:Mif:{LOWER}?+r?=q#f")),
            [Note::PrefixCase, Note::ComponentIgnored]
        );
    }

    #[test]
    fn a_frontmatter_id_is_a_bare_uuid_or_the_urn() {
        let id = Some(Identifier::Concept(LOWER.to_owned()));
        for text in [LOWER, &LOWER.to_uppercase(), &format!("urn:mif:{LOWER}")] {
            assert_eq!(Identifier::of_frontmatter_id(text), id, "{text}");
        }
        assert_eq!(Identifier::of_frontmatter_id("my-note"), None);
    }

    #[test]
    fn every_reserved_form_is_valid_and_has_no_lookup() {
        for (name, space) in [
            ("agent", Reserved::Agent),
            ("activity", Reserved::Activity),
            ("conversation", Reserved::Conversation),
            ("vector", Reserved::Vector),
            ("bundle", Reserved::Bundle),
        ] {
            let answer = Resolver::new().resolve(&format!("urn:mif:{name}:a:b"));
            assert_eq!(
                answer.outcome,
                Outcome::NotDereferenceable(Kind::Reserved(space))
            );
            assert!(answer.trail.is_empty());
        }
    }

    #[test]
    fn the_letters_and_escapes_of_an_entity_are_kept() {
        let id = |text| Identifier::parse(text).identifier;
        assert_eq!(
            id("urn:mif:entity:person:a:b"),
            Ok(Identifier::entity("person", "a:b"))
        );
        assert_ne!(
            id("urn:mif:entity:person:Ada"),
            id("urn:mif:entity:person:ada")
        );
        assert_ne!(
            id("urn:mif:entity:person:a%62"),
            id("urn:mif:entity:person:ab")
        );
        assert_eq!(id("urn:mif:entity:person:"), Err(Reason::IncompleteEntity));
    }
}
