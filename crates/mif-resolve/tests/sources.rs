//! One trait for three kinds of source: files, `mif-store`, and a stand-in
//! for the retrieval index, which shows each principal another part.

#[cfg(test)]
mod sources {
    use std::collections::{BTreeMap, BTreeSet};
    use std::path::PathBuf;

    use mif_resolve::{
        BundleRecords, Identifier, Located, Outcome, Record, Resolution, Resolver, Role, Source,
        SourceError, Told, type_token,
    };
    use mif_store::VectorStore;

    const OPEN: &str = "aaaaaaaa-0000-4000-8000-000000000001";
    const HIDDEN: &str = "aaaaaaaa-0000-4000-8000-000000000002";
    const ABSENT: &str = "aaaaaaaa-0000-4000-8000-000000000003";

    /// `mif-store` as a source: only its public interface.
    struct Stored(VectorStore);

    impl Source for Stored {
        fn name(&self) -> &'static str {
            "store"
        }

        fn find(&self, id: &Identifier) -> Result<Vec<Located>, SourceError> {
            let Some(id) = id.urn() else {
                return Ok(Vec::new());
            };
            let origin = self.0.origin(&id);
            let origin = origin.map_err(|_| SourceError::Unreadable)?;
            Ok(origin
                .map(|origin| Located {
                    source: self.name().to_owned(),
                    record: Record::Concept,
                    id: Identifier::parse(&id).identifier.unwrap(),
                    place: origin.source.map(PathBuf::from),
                    name: None,
                    entity_type: None,
                    ontology: None,
                    rank: 0,
                })
                .into_iter()
                .collect())
        }
    }

    fn store(dir: &tempfile::TempDir, ids: &[&str]) -> Stored {
        let store = VectorStore::open(&dir.path().join("vectors.db")).unwrap();
        for id in ids {
            store
                .upsert(id, &[1.0, 0.0], "hash", "2026-01-01T00:00:00Z")
                .unwrap();
        }
        Stored(store)
    }

    /// A row of `doc_meta` with the entity its `entity` block defines and those
    /// it mentions.
    #[derive(Clone)]
    struct Doc {
        id: &'static str,
        scope: &'static str,
        path: &'static str,
        defines: Option<&'static str>,
        mentions: Vec<&'static str>,
    }

    /// The whole index, which no caller sees.
    #[derive(Clone, Default)]
    struct Rows {
        docs: Vec<Doc>,
        /// Accepted merges: what was merged, and into what.
        merges: BTreeMap<String, String>,
    }

    /// The index as one principal sees it.
    struct Seen {
        held: BTreeMap<String, Located>,
        merges: BTreeMap<String, String>,
    }

    impl Rows {
        /// What `into` leads to, past those that are not in `named`.
        fn seen_end(&self, into: &str, named: &BTreeSet<String>) -> String {
            let next = self.merges.get(into).filter(|_| !named.contains(into));
            next.map_or_else(|| into.to_owned(), |next| self.seen_end(next, named))
        }

        /// What a principal with `scopes` may see: the rule of
        /// `mif-retrieval-store` at d6c59b2, where a document is seen if its
        /// scope is one of the principal's (`meta.rs`), and `merged` in
        /// `rank.rs` keeps a merge only between two that are named in what is
        /// seen, passing over those on the way that are not.
        fn seen_by(&self, scopes: &[&str]) -> Seen {
            let docs = || self.docs.iter().filter(|doc| scopes.contains(&doc.scope));
            let mut held = BTreeMap::new();
            let mut named = BTreeSet::new();
            for doc in docs() {
                let record = |record| Located {
                    source: "index".into(),
                    record,
                    id: Identifier::Concept(doc.id.to_owned()),
                    place: Some(PathBuf::from(doc.path)),
                    name: None,
                    entity_type: None,
                    ontology: None,
                    rank: 0,
                };
                let id = format!("urn:mif:{}", doc.id);
                named.insert(id.clone());
                named.extend(doc.mentions.iter().map(ToString::to_string));
                named.extend(doc.defines.map(str::to_owned));
                held.insert(id, record(Record::Concept));
                let defined = doc.defines.map(str::to_owned);
                held.extend(defined.map(|urn| (urn, record(Record::ConceptOfEntity))));
            }
            let ends = self.merges.iter();
            let ends = ends.map(|(from, into)| (from.clone(), self.seen_end(into, &named)));
            let shown = |from: &String, into: &String| {
                from != into && named.contains(from) && named.contains(into)
            };
            let merges = ends.filter(|(from, into)| shown(from, into)).collect();
            Seen { held, merges }
        }
    }

    impl Source for Seen {
        fn name(&self) -> &'static str {
            "index"
        }

        fn find(&self, id: &Identifier) -> Result<Vec<Located>, SourceError> {
            let held = id.urn().and_then(|id| self.held.get(&id).cloned());
            Ok(held.into_iter().collect())
        }

        fn merged_into(&self, id: &Identifier) -> Result<Option<Identifier>, SourceError> {
            let into = id.urn().and_then(|id| self.merges.get(&id).cloned());
            Ok(into.and_then(|into| Identifier::parse(&into).identifier.ok()))
        }
    }

    const ADA: &str = "urn:mif:entity:person:ada";
    const LOVELACE: &str = "urn:mif:entity:person:lovelace";
    const COUNTESS: &str = "urn:mif:entity:person:countess";
    const SECRET: &str = "urn:mif:entity:person:secret";

    fn rows() -> Rows {
        let doc = |id, scope, path, defines, mentions| Doc {
            id,
            scope,
            path,
            defines,
            mentions,
        };
        Rows {
            docs: vec![
                doc(OPEN, "local/_shared", "ada.md", Some(ADA), vec![LOVELACE]),
                doc(
                    HIDDEN,
                    "local/board",
                    "secret.md",
                    Some(SECRET),
                    vec![COUNTESS],
                ),
            ],
            merges: BTreeMap::new(),
        }
    }

    fn index(rows: &Rows, scopes: &[&str]) -> Resolver<'static> {
        Resolver::new().with(Role::Own, rows.seen_by(scopes))
    }

    /// An answer with the identifier asked for taken out.
    fn shape(answer: &Resolution, asked: &str) -> String {
        let name = asked.rsplit(':').next().unwrap();
        format!("{answer:?}").replace(name, "<asked>")
    }

    #[test]
    fn what_is_hidden_has_the_answer_of_what_is_not_there() {
        let mut rows = rows();
        // Every way a hidden document could show: it is a merge's end, its
        // middle, and its start.
        for (from, into) in [(ADA, SECRET), (SECRET, LOVELACE), (COUNTESS, ADA)] {
            rows.merges.insert(from.into(), into.into());
        }
        let mut without = rows.clone();
        without.docs.retain(|doc| doc.scope != "local/board");
        let (guest, never) = (
            index(&rows, &["local/_shared"]),
            index(&without, &["local/_shared"]),
        );

        let hidden = [format!("urn:mif:{HIDDEN}"), SECRET.into(), COUNTESS.into()];
        let absent = [
            format!("urn:mif:{ABSENT}"),
            "urn:mif:entity:person:nobody".into(),
            "urn:mif:entity:person:no-one".into(),
        ];
        for (hidden, absent) in hidden.iter().zip(&absent) {
            let hidden_answer = guest.resolve(hidden);
            assert_eq!(hidden_answer.outcome, Outcome::Unresolved);
            assert_eq!(
                shape(&hidden_answer, hidden),
                shape(&guest.resolve(absent), absent)
            );
        }
        // Nor does any answer about what is seen tell of it.
        for asked in [ADA, LOVELACE, SECRET, COUNTESS, &format!("urn:mif:{OPEN}")] {
            assert_eq!(guest.resolve(asked), never.resolve(asked), "{asked}");
        }
        // And one who may see it, does.
        let board = index(&rows, &["local/_shared", "local/board"]);
        assert!(matches!(board.resolve(SECRET).outcome, Outcome::Found(_)));
    }

    #[test]
    fn a_merged_entity_is_found_with_what_replaced_it() {
        let mut rows = rows();
        rows.docs[0].mentions.push(COUNTESS);
        rows.merges.insert(ADA.into(), LOVELACE.into());
        rows.merges.insert(LOVELACE.into(), COUNTESS.into());
        let answer = index(&rows, &["local/_shared"]).resolve(ADA);
        assert!(matches!(&answer.outcome, Outcome::Found(at) if at.place == Some("ada.md".into())));
        let replaced: Vec<_> = answer
            .replaced_by
            .iter()
            .filter_map(Identifier::urn)
            .collect();
        assert_eq!(replaced, [LOVELACE, COUNTESS]);
        assert!(!answer.merge_cycle);
    }

    #[test]
    fn merges_that_lead_in_a_circle_end_and_are_told() {
        let mut rows = rows();
        rows.docs[0].mentions.push(COUNTESS);
        for (from, into) in [(ADA, LOVELACE), (LOVELACE, COUNTESS), (COUNTESS, ADA)] {
            rows.merges.insert(from.into(), into.into());
        }
        let answer = index(&rows, &["local/_shared"]).resolve(ADA);
        assert!(answer.merge_cycle);
        assert_eq!(answer.replaced_by.len(), 2);
    }

    #[test]
    fn a_store_finds_an_id_in_either_letter_case() {
        let dir = tempfile::tempdir().unwrap();
        let upper = format!("urn:mif:{}", OPEN.to_uppercase());
        let resolver = Resolver::new().with(Role::Own, store(&dir, &[&upper]));
        let answer = resolver.resolve(&format!("urn:mif:{OPEN}"));
        assert!(matches!(answer.outcome, Outcome::Found(_)), "{answer:?}");
        let answer = resolver.resolve(&format!("urn:mif:{ABSENT}"));
        assert_eq!(answer.outcome, Outcome::Unresolved);
    }

    #[test]
    fn files_a_store_and_an_index_answer_together_in_order() {
        let dir = tempfile::tempdir().unwrap();
        let bundle = dir.path().join("bundle");
        std::fs::create_dir_all(&bundle).unwrap();
        std::fs::write(
            bundle.join("a.md"),
            format!("---\nid: {OPEN}\n---\n\nText.\n"),
        )
        .unwrap();
        let records = BundleRecords::read(&bundle).unwrap();
        let resolver = records
            .resolver()
            .with(Role::Own, store(&dir, &[&format!("urn:mif:{OPEN}")]))
            .with(Role::Own, rows().seen_by(&["local/_shared"]));

        let answer = resolver.resolve(&format!("urn:mif:{OPEN}"));
        assert!(matches!(&answer.outcome, Outcome::Found(at) if at.source == "own bundle"));
        let others: Vec<&str> = answer.also_in.iter().map(|at| at.source.as_str()).collect();
        assert_eq!(others, ["store", "index"]);

        let ada = resolver.resolve(ADA);
        assert!(matches!(&ada.outcome, Outcome::Found(at) if at.source == "index"));
        let told: Vec<&Told> = ada.trail.iter().map(|step| &step.told).collect();
        assert_eq!(told, [&Told::HoldsNone, &Told::HoldsNone, &Told::Holds(1)]);
        assert_eq!(type_token("Person"), "person");
    }

    /// An error is one of a few kinds, and says nothing of what was asked for.
    #[test]
    fn a_source_that_fails_answers_alike_for_every_identifier() {
        struct Closed;
        impl Source for Closed {
            fn name(&self) -> &'static str {
                "closed"
            }
            fn find(&self, _id: &Identifier) -> Result<Vec<Located>, SourceError> {
                Err(SourceError::Unreadable)
            }
        }
        let resolver = Resolver::new().with(Role::Own, Closed);
        let answer = resolver.resolve(&format!("urn:mif:{HIDDEN}"));
        assert_eq!(answer.outcome, Outcome::Unresolved);
        assert_eq!(answer.trail[0].told, Told::Failed(SourceError::Unreadable));
        let absent = resolver.resolve(&format!("urn:mif:{ABSENT}"));
        assert_eq!(answer.trail, absent.trail);
        assert_eq!(
            answer.trail[0].told.to_string(),
            "not asked: it cannot be read"
        );
    }
}
