//! Checks the committed gold sets, and the fixture's against its corpus.

#[cfg(test)]
mod gold_set {
    use std::collections::{BTreeMap, BTreeSet};
    use std::path::{Path, PathBuf};

    use mif_retrieval_core::{DocId, Edge, Instant, Scope, Window};
    use mif_retrieval_eval::{
        AllowList, Corpus, EntityLink, GoldItem, GoldLock, ReviewStatus, Split, Template,
        apply_reviews, generate, mark_stale, read_gold, read_reviews, to_jsonl,
    };

    fn root() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
    }

    /// The corpora kept in this repository, by name and folder.
    const CORPORA: [(&str, &str); 2] = [
        ("fixture", "fixtures/corpus"),
        ("proving", "fixtures/proving/corpus"),
    ];

    /// Each corpus kept here, with its committed gold set.
    fn kept() -> impl Iterator<Item = (&'static str, Corpus, Vec<GoldItem>)> {
        CORPORA.into_iter().map(|(name, folder)| {
            let corpus = Corpus::from_dir(&root().join(folder)).unwrap();
            (name, corpus, gold(&format!("{name}.jsonl")))
        })
    }

    fn gold(file: &str) -> Vec<GoldItem> {
        read_gold(&root().join("eval/gold").join(file)).unwrap()
    }

    fn now(name: &str) -> Instant {
        let lock = GoldLock::load(&root().join("eval/gold.lock")).unwrap();
        lock.corpus(name).unwrap().now
    }

    /// Every committed gold file: those of the corpora kept here, and the
    /// pinned vault's.
    fn all() -> Vec<(String, Vec<GoldItem>)> {
        let lock = GoldLock::load(&root().join("eval/gold.lock")).unwrap();
        let commit = lock
            .corpus("design-patterns-for-ai")
            .unwrap()
            .commit
            .clone();
        let vault = format!("design-patterns-for-ai-{}.jsonl", &commit.unwrap()[..12]);
        vec![
            ("fixture".to_string(), gold("fixture.jsonl")),
            ("proving".to_string(), gold("proving.jsonl")),
            ("vault".to_string(), gold(&vault)),
        ]
    }

    /// Edge types that read the same from either end.
    const SYMMETRIC: [&str; 2] = ["conflicts-with", "seedlib:pollinates-with"];

    /// The documents `src` has a `kind` edge to, read straight from the
    /// corpus, where the edge and both its ends are valid at `at`.
    fn targets(corpus: &Corpus, src: &DocId, kind: &str, at: Instant) -> BTreeSet<DocId> {
        let valid =
            |id: &DocId| Window::of_document(&corpus.get(id).unwrap().projection).contains(at);
        let holds = |e: &&Edge| {
            let own = Window {
                from: e.valid_from,
                until: e.valid_until,
            };
            e.edge_type == kind && own.contains(at)
        };
        corpus
            .edges()
            .filter(holds)
            .filter_map(|e| {
                let dst = e.dst.as_ref()?;
                let back = dst == src && SYMMETRIC.contains(&kind);
                let forward = (e.src == *src).then_some(dst);
                forward.or_else(|| back.then_some(&e.src)).cloned()
            })
            .filter(|dst| valid(src) && valid(dst))
            .collect()
    }

    #[test]
    fn the_committed_sets_are_current() {
        let rules = AllowList::load(&root().join("eval/allow-list.toml")).unwrap();
        for (name, folder) in CORPORA {
            let corpus = Corpus::from_dir(&root().join(folder)).unwrap();
            let mut made = generate(name, &corpus, rules.rules(name).unwrap(), now(name)).unwrap();
            let reviews = root().join(format!("eval/reviews/{name}.jsonl"));
            let mut reviews = read_reviews(&reviews).unwrap();
            mark_stale(&mut reviews, &made.items);
            apply_reviews(&mut made.items, &reviews);
            let file = root().join(format!("eval/gold/{name}.jsonl"));
            assert!(
                to_jsonl(&made.items).unwrap() == std::fs::read_to_string(file).unwrap(),
                "eval/gold/{name}.jsonl is out of date: run \
                 `mif-retrieval eval generate --corpus {folder} --name {name}`"
            );
        }
    }

    #[test]
    fn items_are_well_formed() {
        for (name, items) in all() {
            let ids: BTreeSet<_> = items.iter().map(|i| &i.id).collect();
            assert_eq!(ids.len(), items.len(), "{name}");
            for item in &items {
                let what = format!("{name}: {}", item.question);
                assert!(!item.entities.is_empty(), "{what}");
                let named = |l: &EntityLink| item.question.contains(&l.mention);
                assert!(item.entities.iter().all(named), "{what}");
                assert_eq!(item.question_type, item.template.question_type(), "{what}");
                assert_eq!(item.abstain, item.template == Template::Negative, "{what}");
                assert_eq!(item.abstain, item.answer.is_empty(), "{what}");
                assert_eq!(item.abstain, item.hops.is_empty(), "{what}");
                assert_eq!(
                    item.as_of.is_some(),
                    item.template == Template::Temporal,
                    "{what}"
                );
                assert!(item.path.len() <= 3 || item.hops.len() == 2, "{what}");
            }
        }
    }

    #[test]
    fn one_split_per_key_and_about_a_third_held_out() {
        for (name, items) in all() {
            let mut splits: BTreeMap<&str, BTreeSet<Split>> = BTreeMap::new();
            for item in &items {
                splits
                    .entry(&item.split_key)
                    .or_default()
                    .insert(item.split);
            }
            for (key, split) in splits {
                assert_eq!(split.len(), 1, "{name}: {key}");
            }
            let held = items.iter().filter(|i| i.split == Split::HeldOut).count();
            let percent = held * 100 / items.len();
            assert!((25..=45).contains(&percent), "{name}: {percent}%");
        }
    }

    #[test]
    fn each_set_has_enough_of_every_template() {
        for (name, all, held) in [("fixture", 10, 1), ("proving", 60, 20)] {
            let items = gold(&format!("{name}.jsonl"));
            for template in Template::ALL {
                let of: Vec<_> = items.iter().filter(|i| i.template == template).collect();
                let out = of.iter().filter(|i| i.split == Split::HeldOut).count();
                let what = format!("{name} {}: {}, {out} held out", template.as_str(), of.len());
                assert!(of.len() >= all && out >= held, "{what}");
            }
        }
    }

    #[test]
    fn the_owner_has_accepted_the_pinned_vaults_set() {
        let file = root().join("eval/reviews/design-patterns-for-ai.jsonl");
        let records = read_reviews(&file).unwrap();
        let (_, items) = all().pop().unwrap();
        let status = ReviewStatus::new(&records);
        assert_eq!(status.open(), Vec::<String>::new());
        let mut marked = items.clone();
        apply_reviews(&mut marked, &records);
        assert!(marked == items, "the gold file does not carry the reviews");
    }

    /// The proving vault exists to measure temporal retrieval.
    #[test]
    fn the_proving_set_can_measure_temporal_questions() {
        let items = gold("proving.jsonl");
        let temporal: Vec<_> = items
            .iter()
            .filter(|i| i.template == Template::Temporal)
            .collect();
        let held = temporal.iter().filter(|i| i.split == Split::HeldOut);
        assert!(held.count() >= 80);
        let keys: BTreeSet<_> = temporal.iter().map(|i| &i.split_key).collect();
        assert!(keys.len() >= 10, "{keys:?}");
    }

    #[test]
    fn bridges_follow_real_edges_and_have_one_answer() {
        for (name, corpus, items) in kept() {
            check_bridges(&corpus, &items, now(name));
        }
    }

    fn check_bridges(corpus: &Corpus, items: &[GoldItem], now: Instant) {
        for item in items.iter().filter(|i| i.template == Template::Bridge) {
            assert_eq!(item.hops.len(), item.path.len() + 1, "{}", item.question);
            for edge in &item.path {
                let found = targets(corpus, &edge.src, &edge.edge_type, now);
                assert!(found.contains(&edge.dst), "{}", item.question);
            }
            let last = &item.hops[item.hops.len() - 1];
            let answer = &corpus.get(&last[0]).unwrap().title;
            assert_eq!((last.len(), &item.answer), (1, answer));
        }
    }

    #[test]
    fn temporal_answers_hold_at_the_instant_and_not_now() {
        for (name, corpus, items) in kept() {
            check_temporal(&corpus, &items, now(name));
        }
    }

    fn check_temporal(corpus: &Corpus, items: &[GoldItem], now: Instant) {
        let mut versions = 0;
        for item in items.iter().filter(|i| i.template == Template::Temporal) {
            let at = item.as_of.unwrap();
            assert!(at < now, "{}", item.question);
            assert!(
                item.question.contains(&at.to_string()[..10]),
                "{}",
                item.question
            );
            if item.path.iter().all(|e| e.edge_type == "supersedes") {
                versions += 1;
                let last = &item.hops[item.hops.len() - 1][0];
                let window = |id| Window::of_document(&corpus.get(id).unwrap().projection);
                assert!(window(last).contains(at) && !window(last).contains(now));
                assert!(!window(&item.hops[0][0]).contains(at));
                continue;
            }
            let held = |at| -> BTreeSet<_> {
                item.path
                    .iter()
                    .flat_map(|e| targets(corpus, &e.src, &e.edge_type, at))
                    .collect()
            };
            assert!(
                item.path.iter().all(|e| held(at).contains(&e.dst)),
                "{}",
                item.question
            );
        }
        assert!(versions >= 3, "{versions}");
    }

    #[test]
    fn negatives_have_no_edge_to_find() {
        for (name, corpus, items) in kept() {
            check_negatives(&corpus, &items, now(name));
        }
    }

    /// Nothing answers a negative at `now`; a path that once held may.
    fn check_negatives(corpus: &Corpus, items: &[GoldItem], now: Instant) {
        for item in items.iter().filter(|i| i.template == Template::Negative) {
            let types: Vec<&str> = item.split_key.split('>').collect();
            let start = &item.entities[0].target;
            let firsts = targets(corpus, start, types[0], now);
            let Some(second) = types.get(1) else {
                let edges = &corpus.get(start).unwrap().edges;
                let any = edges.iter().any(|e| e.edge_type == types[0]);
                assert!(!any, "{}", item.question);
                continue;
            };
            let end = &item.entities[1].target;
            let reached = firsts
                .iter()
                .any(|middle| targets(corpus, middle, second, now).contains(end));
            assert!(!firsts.is_empty() && !reached, "{}", item.question);
        }
    }

    #[test]
    fn each_principal_can_read_its_evidence() {
        let rules = AllowList::load(&root().join("eval/allow-list.toml")).unwrap();
        let board: Scope = "local/board".parse().unwrap();
        for (name, corpus, items) in kept() {
            let rules = rules.rules(name).unwrap();
            let reads = |item: &GoldItem, id: &DocId| {
                let scope = rules.scope(&corpus.get(id).unwrap().path);
                item.principal.holds(scope)
            };
            for item in &items {
                let mut evidence = item.hops.iter().flatten();
                assert!(evidence.all(|id| reads(item, id)), "{}", item.question);
                let named = item.entities.iter().all(|e| reads(item, &e.target));
                assert!(named, "{}", item.question);
            }
            let with_board = items.iter().filter(|i| i.principal.holds(&board)).count();
            assert!(with_board > 0 && with_board < items.len(), "{name}");
        }
    }
}
