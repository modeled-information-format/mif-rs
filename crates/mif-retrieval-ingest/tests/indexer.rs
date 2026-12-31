//! An index that was brought up to date is the one a new build makes.

#[cfg(test)]
mod indexer {
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicBool, Ordering};

    use globset::{Glob, GlobSet};
    use mif_ontology::CalibrationConfig;
    use mif_retrieval_core::{AliasKind, DocId, Evidence, Instant, Merge, MergeStatus};
    use mif_retrieval_ingest::{
        Batch, Build, Change, Decision, Document, Extractor, Indexer, IngestError, Ontologies,
        PersonalDataCheck, Reader, ScopeRules, decide,
    };
    use mif_retrieval_models::{Embedder, ModelError, ModelId};
    use mif_retrieval_store::{DocRows, Index};

    const TAPE: &str = "_shared/tools/flower-tape.md";
    const POLLINATION: &str = "_shared/practices/hand-pollination.md";

    /// Counts words, and makes a vector that tells texts apart.
    struct Fake {
        id: ModelId,
        broken: AtomicBool,
    }

    impl Embedder for Fake {
        fn id(&self) -> &ModelId {
            &self.id
        }
        fn dims(&self) -> usize {
            4
        }
        fn count_tokens(&self, text: &str) -> usize {
            text.split_whitespace().count()
        }
        fn embed_passages(&self, texts: &[&str]) -> Result<Vec<Vec<f32>>, ModelError> {
            if self.broken.load(Ordering::Relaxed) && !texts.is_empty() {
                return Err(ModelError::Config("broken".to_string()));
            }
            texts.iter().map(|text| self.embed_query(text)).collect()
        }
        fn embed_query(&self, text: &str) -> Result<Vec<f32>, ModelError> {
            let mut vector = [1.0_f32; 4];
            for (i, byte) in text.bytes().enumerate() {
                vector[i % 4] = vector[i % 4].mul_add(1.01, f32::from(byte)) % 251.0;
            }
            Ok(vector.to_vec())
        }
    }

    /// A copy of the fixture corpus, and an index of it.
    struct Bench {
        folder: PathBuf,
        scopes: String,
        check: PersonalDataCheck,
        ignore: GlobSet,
        embedder: Fake,
    }

    fn copy(from: &Path, to: &Path) {
        std::fs::create_dir_all(to).unwrap();
        for entry in std::fs::read_dir(from).unwrap() {
            let entry = entry.unwrap();
            let target = to.join(entry.file_name());
            if entry.file_type().unwrap().is_dir() {
                copy(&entry.path(), &target);
            } else {
                std::fs::copy(entry.path(), target).unwrap();
            }
        }
    }

    impl Bench {
        fn new(name: &str) -> Self {
            let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("indexer-{name}"));
            let _ = std::fs::remove_dir_all(&folder);
            let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures");
            copy(&fixtures.join("corpus"), &folder.join("corpus"));
            Self {
                folder,
                scopes: std::fs::read_to_string(fixtures.join("scopes.toml")).unwrap(),
                check: PersonalDataCheck::Off,
                ignore: GlobSet::empty(),
                embedder: Fake {
                    id: ModelId {
                        repository: "fake".to_string(),
                        revision: "1".to_string(),
                    },
                    broken: AtomicBool::new(false),
                },
            }
        }

        fn path(&self, path: &str) -> PathBuf {
            self.folder.join("corpus").join(path)
        }

        fn edit(&self, path: &str, from: &str, to: &str) {
            let text = std::fs::read_to_string(self.path(path)).unwrap();
            assert!(text.contains(from), "{path} has no {from}");
            std::fs::write(self.path(path), text.replace(from, to)).unwrap();
        }

        fn indexer(&self, release: Option<&str>) -> Indexer<'_> {
            Indexer {
                reader: Reader {
                    personal_data: self.check,
                },
                extractor: Extractor {
                    scopes: ScopeRules::parse(&self.scopes, "test").unwrap(),
                    ontologies: Ontologies::default(),
                    release: release.map(str::to_string),
                    indexed_at: Instant::now(),
                },
                embedder: &self.embedder,
                ignore: self.ignore.clone(),
                calibration: CalibrationConfig::default(),
                made_by: None,
            }
        }

        /// Loads `documents` as the release `version`, or only tries to.
        fn load(
            &self,
            version: &str,
            documents: &[Document],
            trial: bool,
        ) -> Result<Build, IngestError> {
            self.load_with(version, documents, trial, None)
        }

        /// The same, with the relationship and entity types of `definitions`.
        fn load_with(
            &self,
            version: &str,
            documents: &[Document],
            trial: bool,
            definitions: Option<&Path>,
        ) -> Result<Build, IngestError> {
            let mut index = Index::open(&self.folder.join("index.db")).unwrap();
            let indexer = self.indexer(Some(version));
            let batch = Batch {
                documents,
                definitions,
                source_commit: None,
            };
            let build = if trial {
                indexer.try_load(batch, &mut index)
            } else {
                indexer.load(batch, &mut index)
            };
            index.check().unwrap();
            build
        }

        /// The documents of the corpus at `paths`, as a release has them.
        fn handed(&self, paths: &[&str]) -> Vec<Document> {
            let document = |path: &&str| Document {
                path: (*path).to_string(),
                markdown: std::fs::read_to_string(self.path(path)).unwrap(),
                retired: None,
            };
            paths.iter().map(document).collect()
        }

        fn try_run(&self, db: &str) -> Result<Build, IngestError> {
            let mut index = Index::open(&self.folder.join(db)).unwrap();
            let build = self
                .indexer(None)
                .run(&self.folder.join("corpus"), &mut index);
            // The full-text tables hold what the passages hold.
            index.check().unwrap();
            build
        }

        fn run(&self) -> Build {
            self.try_run("index.db").unwrap()
        }

        fn all(&self, db: &str) -> Vec<DocRows> {
            let mut index = Index::open(&self.folder.join(db)).unwrap();
            let writer = index.writer().unwrap();
            let documents = writer.documents().unwrap();
            let rows = documents
                .iter()
                .map(|(_, id)| writer.rows(id).unwrap().unwrap());
            rows.collect()
        }

        fn rows(&self, path: &str) -> Option<DocRows> {
            let mut all = self.all("index.db").into_iter();
            all.find(|rows| rows.meta.source == path)
        }

        fn headers(&self, path: &str) -> String {
            let rows = self.rows(path).unwrap();
            let headers: Vec<String> = rows.passages.into_iter().map(|p| p.header).collect();
            assert!(!headers.is_empty());
            headers.join("\n")
        }

        /// Brings the index up to date, and compares it with a new one.
        #[track_caller]
        fn update(&self) -> Build {
            let build = self.run();
            for suffix in ["", "-wal", "-shm"] {
                let _ = std::fs::remove_file(self.folder.join(format!("new.db{suffix}")));
            }
            let new = self.try_run("new.db").unwrap();
            assert_eq!(new.documents, build.documents);
            assert_eq!(new.dangling, build.dangling);
            assert_eq!(new.report, build.report);
            let (updated, new) = (self.all("index.db"), self.all("new.db"));
            assert_eq!(updated.len(), new.len());
            for (a, b) in updated.iter().zip(&new) {
                assert!(a.same(b), "{a:#?}\nis not\n{b:#?}");
                assert_eq!(a.vectors, b.vectors);
            }
            Self::assert_no_header_tells_too_much(&updated);

            let again = self.run();
            assert_eq!((again.added, again.updated, again.removed), (0, 0, 0));
            assert_eq!((again.unchanged, again.embedded), (build.documents, 0));
            build
        }

        /// Every document a header names is there and in the same scope.
        #[track_caller]
        fn assert_no_header_tells_too_much(all: &[DocRows]) {
            let mut named = 0;
            for rows in all {
                let mut titles: Vec<&str> = all
                    .iter()
                    .filter(|other| other.meta.acl_scope == rows.meta.acl_scope)
                    .filter_map(|other| other.meta.title.as_deref())
                    .collect();
                titles.sort_unstable();
                let headers = rows.passages.iter().map(|p| p.header.as_str());
                let lines = headers.filter_map(|h| h.lines().last()?.strip_prefix("Related: "));
                let relations = lines.flat_map(|line| line.split("; "));
                let named_here: Vec<&str> =
                    relations.map(|r| r.split_once(' ').unwrap().1).collect();
                let known = named_here.iter().all(|title| titles.contains(title));
                assert!(known, "{}: {named_here:?}", rows.meta.source);
                named += named_here.len();
            }
            assert!(named > 0);
        }
    }

    #[test]
    fn only_what_changed_is_embedded() {
        let bench = Bench::new("edit");
        let first = bench.update();
        assert_eq!(first.added, first.documents);
        assert!(first.embedded >= first.documents);

        bench.edit(POLLINATION, "red wool", "blue wool");
        let build = bench.update();
        assert_eq!((build.updated, build.embedded), (1, 1));
    }

    /// Rewrites every document of the bench as `change` gives it.
    fn rewrite(bench: &Bench, change: impl Fn(&str) -> String) {
        let mut files = vec![bench.path("")];
        while let Some(path) = files.pop() {
            if path.is_dir() {
                files.extend(std::fs::read_dir(&path).unwrap().map(|e| e.unwrap().path()));
            } else if path.extension().is_some_and(|e| e == "md") {
                let text = std::fs::read_to_string(&path).unwrap();
                std::fs::write(&path, change(&text)).unwrap();
            }
        }
    }

    #[test]
    fn line_endings_and_a_byte_order_mark_change_nothing() {
        let bench = Bench::new("line-endings");
        let first = bench.update();
        let same = |build: &Build| {
            assert_eq!(build.documents, first.documents);
            assert_eq!(
                (build.added, build.updated, build.removed, build.embedded),
                (0, 0, 0, 0)
            );
            assert_eq!(build.unchanged, first.documents);
        };

        // Every document, as a Windows checkout with `core.autocrlf` has it:
        // all are still read, and none is taken for a changed one.
        rewrite(&bench, |text| {
            assert!(!text.contains('\r'));
            text.replace('\n', "\r\n")
        });
        let build = bench.update();
        same(&build);
        assert_eq!(build.report, first.report);

        // A byte order mark is reported as cleaned, and changes nothing else.
        rewrite(&bench, |text| format!("\u{feff}{text}"));
        let build = bench.update();
        same(&build);
        assert_eq!(build.report.skipped, first.report.skipped);
        assert!(build.report.cleaned.len() >= first.documents);
    }

    #[test]
    fn a_new_title_reaches_the_headers_that_name_it() {
        let bench = Bench::new("title");
        bench.update();
        assert!(bench.headers(POLLINATION).contains("uses Flower Tape"));
        bench.edit(TAPE, "title: \"Flower Tape\"", "title: \"Petal Ribbon\"");
        let build = bench.update();
        assert!(bench.headers(POLLINATION).contains("uses Petal Ribbon"));
        assert!(build.updated > 1 && build.unchanged > 0);
    }

    /// The edges that `path` authors, as type, whether derived, and the file
    /// each leads from and to.
    fn edges(bench: &Bench, path: &str) -> Vec<(String, bool, String, String)> {
        let all = bench.all("index.db");
        let file = |id: &DocId| {
            let found = all.iter().find(|rows| rows.meta.id == *id);
            found.unwrap().meta.source.clone()
        };
        let edges = bench.rows(path).unwrap().edges.into_iter();
        edges
            .filter_map(|edge| {
                let dst = file(edge.dst.as_ref()?);
                Some((edge.edge_type, edge.derived, file(&edge.src), dst))
            })
            .collect()
    }

    #[test]
    fn an_edge_can_be_followed_back() {
        const BEAN: &str = "_shared/varieties/bluebell-drying-bean.md";
        let bench = Bench::new("inverse");
        bench.update();
        let edge = |kind: &str, derived, from: &str, to: &str| {
            (kind.to_string(), derived, from.to_string(), to.to_string())
        };
        let there = edge("uses", false, POLLINATION, TAPE);
        let back = edge("used-by", true, TAPE, POLLINATION);
        let found = edges(&bench, POLLINATION);
        assert!(found.contains(&there) && found.contains(&back), "{found:?}");

        // The configuration decides what the way back is called, but not for a core type.
        let ways_back = || -> Vec<String> {
            let of_bean = edges(&bench, BEAN).into_iter();
            of_bean.filter(|one| one.1).map(|one| one.0).collect()
        };
        assert!(ways_back().contains(&"seedlib:grows".to_string()));
        bench.edit(
            ".mif/config.yaml",
            "    inverse: Grows\n",
            "    inverse: Hosts\n",
        );
        let declared = "  - name: Uses\n    inverse: HelpsWith\n";
        bench.edit(
            ".mif/config.yaml",
            "namespaces:\n",
            &format!("{declared}namespaces:\n"),
        );
        let build = bench.update();
        assert!(build.updated > 0);
        assert_eq!(build.embedded, 0);
        let found = edges(&bench, POLLINATION);
        assert!(found.contains(&there) && found.contains(&back), "{found:?}");
        let found = ways_back();
        assert!(found.contains(&"seedlib:hosts".to_string()), "{found:?}");
        assert!(!found.contains(&"seedlib:grows".to_string()), "{found:?}");

        // There is no way back from a document that is gone.
        std::fs::remove_file(bench.path(TAPE)).unwrap();
        bench.update();
        let found = edges(&bench, POLLINATION);
        assert!(!found.iter().any(|(_, _, from, _)| from == TAPE));

        bench.edit(
            ".mif/config.yaml",
            "    inverse: HelpsWith",
            "    inverse: [",
        );
        let problem = bench.try_run("index.db").err().unwrap();
        assert!(matches!(problem, IngestError::BundleConfig { .. }));
    }

    /// What the proposals to the specification would add to ontologies and to
    /// relationships is read from where a bundle can say it today.
    #[test]
    fn what_is_proposed_is_read_from_the_bundle() {
        const BEAN: &str = "_shared/varieties/bluebell-drying-bean.md";
        let bench = Bench::new("proposals");
        bench.edit(
            ".mif/config.yaml",
            "    inverse: Grows\n",
            "    inverse: Grows\n    weight: 0.6\n",
        );
        bench.run();
        let index = Index::open(&bench.folder.join("index.db")).unwrap();
        let meta = index.index_meta().unwrap();
        let declared: Vec<_> = meta.type_weights.into_iter().collect();
        assert_eq!(declared, [("seedlib:grown-in".to_string(), 0.6)]);

        let rows = bench.rows(BEAN).unwrap();
        let grown = |derived: bool, kind: &str| {
            let mut edges = rows.edges.iter();
            let edge = edges.find(|e| e.derived == derived && e.edge_type == kind);
            edge.unwrap().valid_from.unwrap().to_string()
        };
        let there = grown(false, "seedlib:grown-in");
        assert!(there.starts_with("2025-04-01"), "{there}");
        assert_eq!(grown(true, "seedlib:grows"), there);

        bench.edit(".mif/config.yaml", "weight: 0.6", "weight: 6");
        let problem = bench.try_run("index.db").err().unwrap();
        assert!(matches!(problem, IngestError::BundleConfig { .. }));
    }

    #[test]
    fn each_document_keeps_what_it_says_of_an_entity() {
        const FAMILY: &str = "urn:mif:entity:crop-family:nightshades";
        let bench = Bench::new("entities");
        bench.update();
        let naming = |bench: &Bench| -> Vec<String> {
            let names = |rows: &DocRows| rows.names.entities.iter().any(|e| e.urn == FAMILY);
            let all = bench.all("index.db").into_iter();
            all.filter(names).map(|rows| rows.meta.source).collect()
        };
        let before = naming(&bench);
        assert!(before.len() > 1, "{before:?}");

        // A document defines one, names another, and has a name for each.
        let rows = bench.rows(POLLINATION).unwrap();
        let own = &rows.names.entities[0];
        assert!(own.defined && own.urn == rows.meta.id.to_string());
        assert!(own.text.starts_with("Hand Pollination"));
        let tomato = bench.rows(&before[0]).unwrap();
        let family = tomato
            .names
            .entities
            .iter()
            .find(|e| e.urn == FAMILY)
            .unwrap();
        assert!(!family.defined);
        assert_eq!(family.entity_type.as_deref(), Some("crop-family"));
        assert_eq!(tomato.names.mentions[0].entity, FAMILY);
        assert_eq!(tomato.names.mentions[0].role.as_deref(), Some("subject"));
        let called = |kind, target: &str| {
            let mut aliases = tomato.names.aliases.iter();
            aliases.any(|a| a.kind == kind && a.target == target)
        };
        assert!(called(AliasKind::Name, FAMILY));
        assert!(called(AliasKind::Name, tomato.meta.id.as_str()));

        // Removing one takes away only what it said.
        std::fs::remove_file(bench.path(&before[0])).unwrap();
        bench.update();
        assert_eq!(naming(&bench), before[1..]);
    }

    #[test]
    fn two_entities_are_one_only_while_a_maintainer_says_so() {
        let bench = Bench::new("merge");
        let copy = "_shared/tools/second-tape.md";
        let text = std::fs::read_to_string(bench.path(TAPE)).unwrap();
        let start = text.find("\nid: ").unwrap() + 1;
        let line = text[start..].lines().next().unwrap();
        let id = "id: 00000000-0000-4000-8000-0000000000aa";
        std::fs::write(bench.path(copy), text.replace(line, id)).unwrap();
        let build = bench.update();
        let named =
            |m: &&Merge| matches!(&m.evidence, Evidence::Alias(name) if name == "flower tape");
        let merge = build.merges.iter().find(named).unwrap().clone();
        assert_eq!(merge.status, MergeStatus::Proposed);

        let mut index = Index::open(&bench.folder.join("index.db")).unwrap();
        let mut now = |decision| decide(&mut index, &merge.merge_id, decision, Instant::now());
        // Turned down, and then accepted after all.
        let refused = now(Decision::Unmerge).unwrap();
        assert_eq!(refused.status, MergeStatus::Reversed);
        assert_eq!(refused.accepted_at, None);
        assert_eq!(now(Decision::Accept).unwrap().status, MergeStatus::Accepted);
        // The next run does not ask again, and forgets nothing.
        let again = bench.run();
        assert!(!again.merges.iter().any(|m| m.merge_id == merge.merge_id));
        let undone = now(Decision::Unmerge).unwrap();
        assert_eq!(undone.status, MergeStatus::Reversed);
        assert!(undone.accepted_at.is_some() && undone.reversed_at.is_some());
        assert!(decide(&mut index, "none", Decision::Accept, Instant::now()).is_err());
        // Neither decision changed what the documents say.
        assert_eq!(bench.update().merges, again.merges);
    }

    #[test]
    fn a_document_is_removed_and_restored() {
        let bench = Bench::new("remove");
        bench.update();
        let text = std::fs::read_to_string(bench.path(TAPE)).unwrap();
        std::fs::remove_file(bench.path(TAPE)).unwrap();
        let build = bench.update();
        assert_eq!(build.removed, 1);
        assert!(build.dangling.iter().any(|d| d.path == POLLINATION));
        assert!(!bench.headers(POLLINATION).contains("Flower Tape"));

        std::fs::write(bench.path(TAPE), text).unwrap();
        let build = bench.update();
        assert_eq!(build.added, 1);
        assert!(
            !build
                .dangling
                .iter()
                .any(|d| d.target.contains("flower-tape"))
        );
        assert!(bench.headers(POLLINATION).contains("Flower Tape"));
    }

    #[test]
    fn new_scope_rules_alone_reassign_and_rebuild() {
        let mut bench = Bench::new("scopes");
        bench.update();
        let rules = bench.scopes.clone();
        bench.scopes =
            format!("[[rules]]\npath = \"_shared/tools/**\"\nscope = \"local/board\"\n{rules}");
        let build = bench.update();
        assert!(build.updated > 0 && build.unchanged > 0);
        let tape = bench.rows(TAPE).unwrap();
        assert_eq!(tape.meta.acl_scope.to_string(), "local/board");
        assert!(!bench.headers(POLLINATION).contains("Flower Tape"));

        // Without a rule or a default, a document has no readers.
        bench.scopes = rules.replace("_shared/**", "_shared/practices/**");
        bench.update();
        assert!(bench.rows(TAPE).is_none());
    }

    #[test]
    fn documents_can_move_and_trade_places() {
        let bench = Bench::new("move");
        bench.update();
        std::fs::rename(bench.path(TAPE), bench.path("_shared/tools/ribbon.md")).unwrap();
        let build = bench.update();
        assert_eq!((build.added, build.removed), (0, 0));

        let other = bench.path("_shared/tools/broadfork.md");
        std::fs::rename(&other, bench.path(TAPE)).unwrap();
        std::fs::rename(bench.path("_shared/tools/ribbon.md"), &other).unwrap();
        let build = bench.update();
        assert_eq!((build.added, build.removed), (0, 0));
    }

    #[test]
    fn a_copy_does_not_take_the_place_of_the_original() {
        let bench = Bench::new("copy");
        bench.run();
        // It comes before the original in the order of paths.
        std::fs::copy(bench.path(TAPE), bench.path("_shared/copy.md")).unwrap();
        let build = bench.run();
        assert_eq!((build.added, build.updated, build.removed), (0, 0, 0));
        assert_eq!(build.report.skipped.len(), 1);
        assert_eq!(build.report.skipped[0].path, "_shared/copy.md");
        assert!(bench.rows(TAPE).is_some());
    }

    #[test]
    fn an_invalid_file_keeps_its_earlier_rows_but_not_its_scope() {
        let mut bench = Bench::new("invalid");
        bench.run();
        let before = bench.rows(POLLINATION).unwrap();
        bench.edit(POLLINATION, "type: \"procedural\"", "type: \"nonsense\"");
        bench.edit(POLLINATION, "red wool", "blue wool");
        let build = bench.run();
        assert_eq!(build.report.skipped.len(), 1);
        assert_eq!((build.updated, build.removed), (0, 0));
        assert!(bench.rows(POLLINATION).unwrap().same(&before));

        // The headers are still kept right, and so is the scope.
        std::fs::remove_file(bench.path(TAPE)).unwrap();
        bench.run();
        assert!(!bench.headers(POLLINATION).contains("Flower Tape"));
        bench.scopes = bench.scopes.replace("_shared/**", "_shared/varieties/**");
        bench.run();
        assert!(bench.rows(POLLINATION).is_none());
    }

    #[test]
    fn a_valid_file_beats_the_earlier_rows_of_an_invalid_one() {
        let bench = Bench::new("stub");
        bench.run();
        let moved = "_shared/practices/pollinating-by-hand.md";
        std::fs::rename(bench.path(POLLINATION), bench.path(moved)).unwrap();
        bench.edit(moved, "red wool", "blue wool");
        std::fs::write(bench.path(POLLINATION), "Moved.").unwrap();
        bench.update();
        assert!(bench.rows(POLLINATION).is_none() && bench.rows(moved).is_some());
    }

    #[test]
    fn an_invalid_file_keeps_its_citations_while_their_target_is_away() {
        const LOG: &str = "growers/observations/bean-moisture-log.md";
        let bench = Bench::new("citations");
        bench.run();
        let before = bench.rows(LOG).unwrap();
        bench.edit(LOG, "type: \"episodic\"", "type: \"nonsense\"");
        let jar = bench.path("_shared/practices/humidity-jar-practice.md");
        let text = std::fs::read_to_string(&jar).unwrap();
        std::fs::remove_file(&jar).unwrap();
        bench.run();
        assert!(!bench.rows(LOG).unwrap().same(&before));
        std::fs::write(&jar, text).unwrap();
        bench.run();
        assert!(bench.rows(LOG).unwrap().same(&before));
    }

    #[test]
    fn personal_data_that_is_to_be_blocked_does_not_stay() {
        let mut bench = Bench::new("personal");
        bench.run();
        bench.edit(POLLINATION, "red wool", "red wool from sam@example.com");
        bench.run();
        assert!(bench.rows(POLLINATION).is_some());
        // Even if the file is no longer valid, so that it cannot be checked.
        bench.edit(POLLINATION, "type: \"procedural\"", "type: \"nonsense\"");
        bench.check = PersonalDataCheck::Block;
        bench.run();
        assert!(bench.rows(POLLINATION).is_none());
    }

    #[test]
    fn a_failed_run_changes_nothing() {
        let bench = Bench::new("failure");
        bench.run();
        let before = bench.all("index.db");
        std::fs::remove_file(bench.path(TAPE)).unwrap();
        bench.edit(POLLINATION, "red wool", "blue wool");
        bench.embedder.broken.store(true, Ordering::Relaxed);
        bench.try_run("index.db").unwrap_err();
        assert_eq!(bench.all("index.db"), before);

        std::fs::remove_dir_all(bench.path("")).unwrap();
        bench.try_run("index.db").unwrap_err();
        std::fs::create_dir(bench.path("")).unwrap();
        let empty = bench.try_run("index.db").unwrap_err();
        assert!(matches!(empty, IngestError::NoDocuments { .. }));
        assert_eq!(bench.all("index.db"), before);
    }

    /// The words for a relationship come from the bundle's ontologies alone, and
    /// an index that has others is another index.
    #[test]
    fn the_index_keeps_the_words_for_each_relationship() {
        let bench = Bench::new("phrases");
        let held = || {
            let index = Index::open(&bench.folder.join("index.db")).unwrap();
            index.link_phrases().unwrap()
        };
        bench.run();
        assert!(held().is_empty());
        let said = "description: \"A variety is grown in a plot\"";
        let ontology = ".mif/ontologies/seed-library.ontology.yaml";
        let with = format!("{said}\n    phrases: {{forward: [stands in], backward: [holds]}}");
        bench.edit(ontology, said, &with);
        assert!(bench.run().index_changed);
        let expected = (vec!["stands in".to_string()], vec!["holds".to_string()]);
        assert_eq!(held().get("grown-in"), Some(&expected));
        assert!(!bench.run().index_changed);
        bench.edit(ontology, &with, said);
        assert!(bench.run().index_changed);
        assert!(held().is_empty());
    }

    /// What a relationship type means comes from its name and from the bundle's
    /// ontologies, and is embedded again only when that changes.
    #[test]
    fn the_index_keeps_what_each_relationship_type_means() {
        let bench = Bench::new("meanings");
        let meanings = || {
            let index = Index::open(&bench.folder.join("index.db")).unwrap();
            index.meanings().unwrap()
        };
        bench.run();
        let first = meanings();
        let grown: Vec<&String> = first["seedlib:grown-in"].keys().collect();
        assert_eq!(
            grown,
            ["grown in", "grown in: A variety is grown in a plot"]
        );
        // Only relationships have one, and not what a citation is.
        assert!(!first.contains_key("citation"), "{:?}", first.keys());

        bench.embedder.broken.store(true, Ordering::Relaxed);
        let same = bench.run();
        assert!(!same.index_changed);
        assert_eq!(meanings(), first);
        bench.embedder.broken.store(false, Ordering::Relaxed);

        bench.edit(
            ".mif/ontologies/seed-library.ontology.yaml",
            "A variety is grown in a plot",
            "Where a variety grows",
        );
        assert!(bench.run().index_changed);
        assert!(meanings()["seedlib:grown-in"].contains_key("grown in: Where a variety grows"));
    }

    #[test]
    fn another_model_embeds_everything_again() {
        let mut bench = Bench::new("model");
        let first = bench.run();
        bench.embedder.id.revision = "2".to_string();
        let build = bench.run();
        assert_eq!(
            (build.updated, build.embedded),
            (first.added, first.embedded)
        );
    }

    #[test]
    fn ignored_hidden_and_linked_files_are_left_out() {
        let mut bench = Bench::new("ignore");
        std::fs::create_dir(bench.path(".hidden")).unwrap();
        std::fs::copy(bench.path(TAPE), bench.path(".hidden/a.md")).unwrap();
        let all = bench.run().documents;
        let glob = Glob::new("_shared/tools/**").unwrap();
        bench.ignore = GlobSet::builder().add(glob).build().unwrap();
        let build = bench.run();
        assert!(build.removed > 0 && build.documents == all - build.removed);
        #[cfg(unix)]
        {
            let outside = bench.folder.join("outside");
            std::fs::create_dir(&outside).unwrap();
            std::os::unix::fs::symlink(&outside, bench.path("linked")).unwrap();
            assert_eq!(bench.run().report.skipped[0].path, "linked");
        }
        let _: DocId = bench.rows(POLLINATION).unwrap().meta.id;
    }

    fn counts(build: &Build) -> (usize, usize, usize, usize) {
        (build.added, build.updated, build.unchanged, build.removed)
    }

    #[test]
    fn a_release_is_loaded_and_what_it_does_not_hold_stays() {
        let bench = Bench::new("release");
        let mut documents = bench.handed(&[TAPE, POLLINATION]);
        // Trying it says what would happen, and does nothing.
        bench.embedder.broken.store(true, Ordering::Relaxed);
        let trial = bench.load("1.0.0", &documents, true).unwrap();
        bench.embedder.broken.store(false, Ordering::Relaxed);
        assert_eq!(counts(&trial), (2, 0, 0, 0));
        assert!(trial.index_changed);
        assert!(bench.all("index.db").is_empty());

        let first = bench.load("1.0.0", &documents, false).unwrap();
        assert!(
            first
                .changes
                .values()
                .all(|change| *change == Change::Added)
        );
        // The practice uses the tape: a target is found by its path.
        let rows = bench.all("index.db");
        let uses = rows
            .iter()
            .flat_map(|r| &r.edges)
            .find(|e| e.edge_type == "uses");
        assert!(uses.unwrap().dst.is_some());

        // The next release changes one, and does not hold the other.
        documents.remove(1);
        documents[0].markdown = documents[0]
            .markdown
            .replace("# Flower Tape", "# Flower Tape\n\nNew.");
        let second = bench.load("1.1.0", &documents, false).unwrap();
        assert_eq!(counts(&second), (0, 1, 1, 0));
        let release = |path: &str| {
            let rows = bench.all("index.db").into_iter();
            rows.map(|r| r.meta)
                .find(|m| m.source == path)
                .unwrap()
                .release
        };
        assert_eq!(release(TAPE).as_deref(), Some("1.1.0"));
        assert_eq!(release(POLLINATION).as_deref(), Some("1.0.0"));
        let mut index = Index::open(&bench.folder.join("index.db")).unwrap();
        let version = index
            .writer()
            .unwrap()
            .index_meta()
            .unwrap()
            .release_version;
        assert_eq!(version.as_deref(), Some("1.1.0"));

        // Nothing is written of what a release did not change.
        let third = bench.load("1.2.0", &documents, false).unwrap();
        assert_eq!(counts(&third), (0, 0, 2, 0));
        assert_eq!(release(TAPE).as_deref(), Some("1.1.0"));
    }

    /// The rules of whoever loads a release are for the release.
    #[test]
    fn a_load_leaves_the_scope_of_what_the_release_does_not_hold() {
        let mut bench = Bench::new("release-scope");
        bench.run();
        let scope = |bench: &Bench, path: &str| {
            let rows = bench.all("index.db").into_iter();
            rows.map(|r| r.meta)
                .find(|m| m.source == path)
                .unwrap()
                .acl_scope
        };
        assert_eq!(scope(&bench, POLLINATION).to_string(), "local/_shared");

        // Rules that match the release alone, and nothing else of the index.
        bench.scopes =
            "[[rules]]\npath = \"_shared/tools/**\"\nscope = \"local/tools\"\n".to_string();
        let documents = bench.handed(&[TAPE]);
        bench.load("1.0.0", &documents, true).unwrap();
        bench.load("1.0.0", &documents, false).unwrap();
        assert_eq!(scope(&bench, TAPE).to_string(), "local/tools");
        assert_eq!(scope(&bench, POLLINATION).to_string(), "local/_shared");
    }

    /// What a relationship type means is in no document, so a trial has to
    /// look at it too.
    #[test]
    fn a_trial_sees_that_a_relationship_type_is_described_anew() {
        const TOMATO: &str = "_shared/varieties/rosewater-tomato.md";
        const ONTOLOGY: &str = ".mif/ontologies/seed-library.ontology.yaml";
        let bench = Bench::new("release-meanings");
        let corpus = bench.folder.join("corpus");
        let documents = bench.handed(&[TOMATO]);
        let load = |trial| {
            bench
                .load_with("1.0.0", &documents, trial, Some(&corpus))
                .unwrap()
        };
        load(false);
        assert!(!load(true).index_changed);

        bench.edit(
            ONTOLOGY,
            "A variety is grown in a plot",
            "A variety is grown in a bed",
        );
        let trial = load(true);
        assert_eq!(counts(&trial), (0, 0, 1, 0));
        assert!(trial.index_changed);
        assert!(load(false).index_changed);
        assert!(!load(true).index_changed);

        // An entity type that is described anew, and one with a new name: a
        // trial and a load say the same of each.
        for (from, to) in [
            (
                "A variety of seed the library keeps and lends",
                "A variety of seed the library keeps",
            ),
            (
                "      - \"cultivar\"",
                "      - \"cultivar\"\n      - \"landrace\"",
            ),
        ] {
            bench.edit(ONTOLOGY, from, to);
            assert!(load(true).index_changed, "{to}");
            assert!(load(false).index_changed, "{to}");
            assert!(!load(true).index_changed, "{to}");
        }
    }

    /// A trial writes no document, and still knows which relationship types
    /// the index is to hold.
    #[test]
    fn a_trial_sees_a_relationship_type_that_a_document_brings() {
        const TOMATO: &str = "_shared/varieties/rosewater-tomato.md";
        let bench = Bench::new("release-new-type");
        let corpus = bench.folder.join("corpus");
        let mut documents = bench.handed(&[TOMATO]);
        let load = |documents: &[Document], trial| {
            bench
                .load_with("1.0.0", documents, trial, Some(&corpus))
                .unwrap()
        };
        load(&documents, false);
        let (old, new) = ("\"seedlib:grown-in\"", "\"seedlib:tended-by\"");
        assert!(documents[0].markdown.contains(old));
        documents[0].markdown = documents[0].markdown.replace(old, new);
        assert!(load(&documents, true).index_changed);
        assert!(load(&documents, false).index_changed);
        assert!(!load(&documents, true).index_changed);
    }

    /// A document whose text is not read again has no names after a migration.
    #[test]
    fn a_document_of_an_earlier_release_gets_its_title_as_a_name_again() {
        let bench = Bench::new("renamed");
        let documents = bench.handed(&[TAPE, POLLINATION]);
        bench.load("1.0.0", &documents, false).unwrap();
        let db = rusqlite::Connection::open(bench.folder.join("index.db")).unwrap();
        db.execute_batch("DELETE FROM aliases; DELETE FROM entities; DELETE FROM entity_types;")
            .unwrap();
        drop(db);
        let second = bench.load("1.1.0", &documents[..1], false).unwrap();
        assert_eq!(counts(&second), (0, 2, 0, 0));
        let kept = bench.all("index.db").into_iter();
        let kept = kept.filter(|rows| rows.meta.source == POLLINATION);
        let names: Vec<_> = kept.flat_map(|rows| rows.names.aliases).collect();
        assert_eq!(names.len(), 1);
        assert_eq!(names[0].kind, AliasKind::Title);
        // It has what it can have, and is not written again.
        let third = bench.load("1.2.0", &documents[..1], false).unwrap();
        assert_eq!(counts(&third), (0, 0, 2, 0));
    }

    /// Requirement 9.5.
    #[test]
    fn a_retired_document_stops_holding_when_it_was_first_retired() {
        let bench = Bench::new("retired");
        let mut documents = bench.handed(&[TAPE]);
        bench.load("1.0.0", &documents, false).unwrap();
        let day = |text: &str| Some(Instant::parse(text).unwrap());
        let until = || bench.all("index.db")[0].meta.valid_until;
        assert_eq!(until(), None);
        documents[0].retired = day("2026-05-01");
        bench.load("1.1.0", &documents, false).unwrap();
        assert_eq!(until(), day("2026-05-01"));
        // It is retired in the next release too, and that changes nothing.
        documents[0].retired = day("2026-06-01");
        let again = bench.load("1.2.0", &documents, false).unwrap();
        assert_eq!(counts(&again), (0, 0, 1, 0));
        assert_eq!(until(), day("2026-05-01"));
        // It is taken back into use.
        documents[0].retired = None;
        bench.load("1.3.0", &documents, false).unwrap();
        assert_eq!(until(), None);
    }

    #[test]
    fn a_release_is_loaded_whole_or_not_at_all() {
        let bench = Bench::new("whole");
        let mut documents = bench.handed(&[TAPE, POLLINATION]);
        documents[1].markdown = "no frontmatter".to_string();
        let error = bench.load("1.0.0", &documents, false).unwrap_err();
        assert!(
            matches!(error, IngestError::NotLoaded { count: 1, .. }),
            "{error}"
        );
        assert!(bench.all("index.db").is_empty());

        // One value in a wrong format is enough, also when only tried.
        let mut documents = bench.handed(&[TAPE, POLLINATION]);
        let markdown = &documents[1].markdown;
        let without_zone = markdown.replace("2026-04-01T00:00:00Z", "2026-04-01T00:00:00");
        assert_ne!(*markdown, without_zone);
        documents[1].markdown = without_zone;
        for trial in [true, false] {
            let error = bench.load("1.0.0", &documents, trial).unwrap_err();
            assert!(
                matches!(&error, IngestError::NotLoaded { count: 1, reason }
                    if reason.contains("2026-04-01T00:00:00")),
                "{error}"
            );
        }
        assert!(bench.all("index.db").is_empty());

        bench.load("1.0.0", &bench.handed(&[TAPE]), false).unwrap();
        let mut other = bench.handed(&[POLLINATION]);
        other[0].path = TAPE.to_string();
        let error = bench.load("1.1.0", &other, false).unwrap_err();
        assert!(matches!(error, IngestError::PathTaken { .. }), "{error}");
        assert_eq!(bench.all("index.db").len(), 1);
    }

    const ADA: &str = "id: ada\ntype: Person\nname: Ada\n";

    impl Bench {
        /// The bench with a scope for the records of entities, and the record of
        /// one in each of two folders whose names begin alike.
        fn with_records(name: &str) -> Self {
            let mut bench = Self::new(name);
            bench.scopes = format!("default = \"local/_shared\"\n{}", bench.scopes);
            bench.record("person/ada.yaml", ADA);
            bench.record("person-group/crew.yaml", "id: crew\ntype: PersonGroup\n");
            bench
        }

        fn record(&self, path: &str, text: &str) {
            let path = self.path(".mif/entities").join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        }

        /// The names of the records in the index, by path.
        fn recorded(&self) -> Vec<String> {
            let mut index = Index::open(&self.folder.join("index.db")).unwrap();
            let files = index.writer().unwrap().entity_files().unwrap();
            files.iter().map(|file| file.called().to_string()).collect()
        }
    }

    #[test]
    fn the_same_records_are_no_change() {
        let bench = Bench::with_records("records-same");
        assert!(bench.run().index_changed);
        assert_eq!(bench.recorded(), ["crew", "Ada"]);
        assert!(!bench.run().index_changed);
    }

    #[test]
    fn a_record_whose_file_cannot_be_used_stays_as_it_was() {
        let mut bench = Bench::with_records("records-broken");
        bench.run();
        bench.record("person/ada.yaml", "id: [\n");
        let build = bench.run();
        assert_eq!(bench.recorded(), ["crew", "Ada"]);
        let skipped = |skipped: &mif_retrieval_ingest::Skipped| skipped.path.ends_with("ada.yaml");
        assert!(build.report.skipped.iter().any(skipped));

        // Not one that the check for personal data now keeps out.
        bench.check = PersonalDataCheck::Block;
        bench.record("person/ada.yaml", &format!("{ADA}mail: ada@example.org\n"));
        bench.run();
        assert_eq!(bench.recorded(), ["crew"]);
    }

    #[test]
    fn a_record_whose_file_is_broken_gives_way_to_a_valid_one_of_the_same_entity() {
        let bench = Bench::with_records("records-moved");
        bench.run();
        bench.record("person/ada.yaml", "id: [\n");
        bench.record("people/ada.yaml", &ADA.replace("name: Ada", "name: Ada L."));
        bench.run();
        assert_eq!(bench.recorded(), ["Ada L.", "crew"]);
    }

    #[cfg(unix)]
    #[test]
    fn the_records_in_a_folder_that_cannot_be_read_stay_and_the_report_says_so() {
        use std::os::unix::fs::PermissionsExt;

        let bench = Bench::with_records("records-closed");
        bench.run();
        let folder = bench.path(".mif/entities/person");
        let mode = |mode| std::fs::Permissions::from_mode(mode);
        std::fs::set_permissions(&folder, mode(0o000)).unwrap();
        let build = bench.run();
        std::fs::set_permissions(&folder, mode(0o755)).unwrap();
        assert_eq!(bench.recorded(), ["crew", "Ada"]);
        let skipped = |skipped: &mif_retrieval_ingest::Skipped| skipped.path == ".mif/entities";
        assert!(build.report.skipped.iter().any(skipped));
        // A file that is gone is gone, once the folder can be read.
        std::fs::remove_file(folder.join("ada.yaml")).unwrap();
        bench.run();
        assert_eq!(bench.recorded(), ["crew"]);
    }

    #[test]
    fn hidden_text_that_is_removed_from_a_record_is_reported() {
        let bench = Bench::with_records("records-hidden");
        bench.record("person/ada.yaml", &ADA.replace("Ada", "A\u{200B}da"));
        let build = bench.run();
        assert_eq!(bench.recorded(), ["crew", "Ada"]);
        let cleaned = build.report.cleaned.iter();
        let mut cleaned = cleaned.filter(|cleaned| cleaned.path.ends_with("ada.yaml"));
        assert_eq!(cleaned.next().unwrap().removed_bytes, 3);
    }

    #[test]
    fn a_link_to_an_entity_that_two_files_describe_does_not_lead_nowhere() {
        let bench = Bench::with_records("records-twice");
        let links = "relationships:\n  - type: uses\n    target: urn:mif:entity:person:ada\n  \
                     - type: uses\n    target: urn:mif:entity:person:bo\n";
        let document = format!(
            "---\nid: 0e0e0e0e-0000-4000-8000-00000000000e\ntype: semantic\ncreated: \
             2026-01-01T00:00:00Z\ntitle: Crew list\n{links}---\n\n# Crew list\n\nNames.\n"
        );
        std::fs::write(bench.path("_shared/crew-list.md"), document).unwrap();
        bench.record("board/ada.yaml", ADA);
        let build = bench.run();
        let dangling = build.dangling.iter();
        let dangling = dangling.filter(|link| link.path == "_shared/crew-list.md");
        let targets: Vec<&str> = dangling.map(|link| link.target.as_str()).collect();
        assert_eq!(targets, ["urn:mif:entity:person:bo"]);
    }
}
