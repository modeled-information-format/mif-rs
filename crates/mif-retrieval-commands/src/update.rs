//! Keeping an index up to date while a server answers from it.

use std::collections::BTreeMap;
use std::fs::{File, TryLockError};
use std::io::ErrorKind;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant as Clock, SystemTime};

use clap::ValueEnum;
use globset::GlobSet;
use mif_retrieval_core::Instant;
use mif_retrieval_ingest::Build;
use mif_retrieval_mcp::{UpdateState, Updates};
use mif_retrieval_store::{Index, StoreError};
use serde::Deserialize;

use crate::index::{Model, Recipe, logged, turn};
use crate::log::Log;
use crate::options::Options;
use crate::settings::{CommandError, Config, Folders, must_exist};

/// How often the files are looked at.
const EVERY: Duration = Duration::from_secs(2);

/// How much longer than a look the pause after it is at least, so that a slow
/// drive is not kept busy.
const REST: u32 = 20;

/// How long files that go on changing hold an update back at most.
const LONGEST: Duration = Duration::from_secs(30);

/// When an update that failed is tried again, if no file changes before.
const AGAIN: Duration = Duration::from_mins(1);

/// When a server updates its index.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, ValueEnum, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum UpdateMode {
    /// Never.
    Off,
    /// Once, when it starts.
    #[default]
    Start,
    /// When it starts, and after each change to the files.
    Watch,
}

/// Updates the index of a bundle, in the way that the command `index` last did.
pub struct Updater {
    /// The folder of the bundle, whole.
    pub root: PathBuf,
    /// The index.
    pub file: PathBuf,
    /// What the calling program says for all commands.
    pub options: Options,
    /// Where each run is logged.
    pub log: Log,
    /// What the answers say.
    pub updates: Updates,
}

/// What became of an attempt.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Attempt {
    /// The index holds the files as they are, or as they were when it began.
    Done,
    /// Another process is updating the index.
    Busy,
    /// It did not work, or may not be done.
    Not(UpdateState),
}

/// The files of a bundle that an index is made from, with the size of each and
/// when it was written.
type Files = BTreeMap<PathBuf, (u64, Option<SystemTime>)>;

/// What the looks at the files have shown so far.
#[derive(Debug, Default)]
struct Looks {
    /// The files at the last attempt that ended.
    held: Option<Files>,
    /// The files at the last look.
    last: Option<Files>,
    /// Since when they differ from those of the last attempt.
    changing: Option<Clock>,
    /// When the last attempt failed.
    failed: Option<Clock>,
}

impl Looks {
    /// Takes in the `files` as they are `now`, makes an `attempt` when it is
    /// time for one, and returns the state when there is another to show.
    fn next(
        &mut self,
        files: Files,
        now: Clock,
        attempt: impl FnOnce() -> Attempt,
    ) -> Option<UpdateState> {
        let since = |at: Option<Clock>| at.map(|at| now.saturating_duration_since(at));
        let again = since(self.failed).is_some_and(|time| time >= AGAIN);
        if self.held.as_ref() == Some(&files) && !again {
            self.changing = None;
            self.last = Some(files);
            return self.failed.is_none().then_some(UpdateState::Watching);
        }
        let began = *self.changing.get_or_insert(now);
        // The first look comes with the start, which waits for nothing.
        let quiet = self.last.as_ref().is_none_or(|last| *last == files);
        let due = quiet || again || since(Some(began)) >= Some(LONGEST);
        self.last = Some(files);
        if !due {
            return None;
        }
        let (state, failed) = match attempt() {
            // Whoever has the turn may have read the files before they changed.
            Attempt::Busy => return None,
            Attempt::Done => (UpdateState::Watching, None),
            Attempt::Not(state) => (state, Some(now)),
        };
        self.held.clone_from(&self.last);
        (self.changing, self.failed) = (None, failed);
        Some(state)
    }
}

impl Updater {
    /// Updates the index as `mode` says, on a thread of its own that ends with
    /// the process: an update that is cut off changes nothing.
    pub fn start(self, mode: UpdateMode) -> std::io::Result<()> {
        if mode == UpdateMode::Off {
            return Ok(());
        }
        // Said before the first question can come.
        let build = self.recipe().ok().and_then(|(_, built_at)| built_at);
        self.updates.set(Some(UpdateState::Running), build);
        let run = move || match mode {
            UpdateMode::Watch => self.watch(),
            UpdateMode::Start | UpdateMode::Off => self.once(),
        };
        let thread = std::thread::Builder::new().name("update".to_string());
        thread.spawn(run).map(|_| ())
    }

    /// Updates the index once.
    fn once(&self) {
        let since = Instant::now();
        let state = loop {
            match self.attempt(since) {
                Attempt::Done => break None,
                Attempt::Not(state) => break Some(state),
                Attempt::Busy => std::thread::sleep(EVERY),
            }
        };
        self.updates.set(state, None);
    }

    /// Updates the index now, and then whenever its files have changed and been
    /// left alone from one look to the next.
    fn watch(&self) {
        let mut looks = Looks::default();
        // Whether the log already has why the files cannot be looked at.
        let mut told = false;
        loop {
            let started = Clock::now();
            let files = self.look();
            let since = Instant::now();
            let pause = EVERY.max(started.elapsed() * REST);
            let was_told = std::mem::replace(&mut told, files.is_err());
            let state = match files {
                Ok((Some(files), _)) => looks.next(files, Clock::now(), || self.attempt(since)),
                // Once the index says again how it is made, it is updated at once.
                Ok((None, built_at)) => {
                    looks = Looks::default();
                    self.updates.set(Some(UpdateState::NotPossible), built_at);
                    Some(UpdateState::NotPossible)
                },
                // A drive that is away for a moment is no change.
                Err(_) if was_told => Some(UpdateState::Failed),
                Err(error) => {
                    self.failed(error);
                    Some(UpdateState::Failed)
                },
            };
            if state.is_some() {
                self.updates.set(state, None);
            }
            std::thread::sleep(pause);
        }
    }

    /// Logs `error`, which kept an update from running.
    fn failed(&self, error: CommandError) -> Attempt {
        let _ = logged(&self.log, || Err(error));
        Attempt::Not(UpdateState::Failed)
    }

    /// Updates the index, unless a build that began after `since` is there.
    fn attempt(&self, since: Instant) -> Attempt {
        guarded(|| self.try_attempt(since))
    }

    fn try_attempt(&self, since: Instant) -> Attempt {
        let refused = Attempt::Not(UpdateState::NotPossible);
        let Ok(turn) = turn(&self.file) else {
            return refused;
        };
        match File::try_lock(&turn) {
            Ok(()) => {},
            Err(TryLockError::WouldBlock) => {
                self.updates.set(Some(UpdateState::Running), None);
                return Attempt::Busy;
            },
            // A drive that knows no locks: `SQLite` still keeps two runs apart.
            Err(TryLockError::Error(e)) if e.kind() == ErrorKind::Unsupported => {},
            Err(TryLockError::Error(_)) => return refused,
        }
        // Only now, since another process may just have written it.
        let (recipe, built_at) = match self.recipe() {
            Ok((Some(recipe), built_at)) => (recipe, built_at),
            Ok((None, built_at)) => {
                self.updates.set(Some(UpdateState::NotPossible), built_at);
                return refused;
            },
            Err(error) => return self.failed(error.into()),
        };
        // One from the future was built by another clock, which says nothing.
        let recent = since..=Instant::now();
        if built_at.is_some_and(|built_at| recent.contains(&built_at)) {
            return Attempt::Done;
        }
        // Before the model is loaded and the log has a line, since it is tried often.
        if let Err(CommandError::Store(StoreError::ModelMismatch { .. })) = self.same_model(&recipe)
        {
            self.updates.set(Some(UpdateState::NotPossible), built_at);
            return refused;
        }
        self.updates.set(Some(UpdateState::Running), built_at);
        match logged(&self.log, || self.build(&recipe)) {
            Ok(_) => Attempt::Done,
            Err(CommandError::Store(StoreError::ModelMismatch { .. })) => refused,
            Err(_) => Attempt::Not(UpdateState::Failed),
        }
    }

    /// How the index was made, when that was from this folder, and when.
    fn recipe(&self) -> Result<(Option<Recipe>, Option<Instant>), StoreError> {
        let index = Index::open_read_only(&self.file)?;
        // One of another version of this program may say it in another way.
        let recipe = index
            .made_by()?
            .and_then(|text| serde_json::from_str::<Recipe>(&text).ok())
            .filter(|recipe| recipe.root == self.root);
        Ok((recipe, index.index_meta()?.built_at))
    }

    /// The settings that `recipe` was made with, as they are now.
    fn configuration(&self, recipe: &Recipe) -> Result<(Folders, Config), CommandError> {
        let usual = recipe.settings.join("config.toml");
        if recipe.config.is_none() && recipe.had.contains(&usual) {
            must_exist(usual)?;
        }
        let mut folders = Folders::of_environment(self.options.data_dir.clone())?;
        folders.config.clone_from(&recipe.settings);
        self.options
            .configuration_in(folders, recipe.config.as_deref())
    }

    /// Fails when the settings name another embedding model than the index has.
    fn same_model(&self, recipe: &Recipe) -> Result<(), CommandError> {
        let (_, config) = self.configuration(recipe)?;
        let models = config.search_models(recipe.models.as_ref())?;
        let model = models.selected_embedder()?.id();
        let index = Index::open_read_only(&self.file)?;
        // How many dimensions it has is known only once it is loaded.
        let dims = index.index_meta()?.dims.unwrap_or_default();
        Ok(index.check_embedder(&model.repository, &model.revision, dims)?)
    }

    fn build(&self, recipe: &Recipe) -> Result<(Build, PathBuf), CommandError> {
        let (folders, config) = self.configuration(recipe)?;
        let build = recipe.build(&config, &folders, &self.file, Model::AsBuilt)?;
        Ok((build, self.file.clone()))
    }

    /// The files that the index is made from: the documents, what the folder
    /// `.mif` holds, and the settings. None when the index may not be updated. With them, when it was built.
    fn look(&self) -> Result<(Option<Files>, Option<Instant>), CommandError> {
        let (recipe, built_at) = self.recipe()?;
        let Some(recipe) = recipe else {
            return Ok((None, built_at));
        };
        // Settings that cannot be used are for the attempt to report.
        let (ignore, settings) = self.settings(&recipe).unwrap_or_default();
        let about = settings.into_iter().filter_map(|file| {
            let about = file.metadata().ok()?;
            Some((file, (about.len(), about.modified().ok())))
        });
        let mut files: Files = about.collect();
        gather(&self.root, "", &ignore, &mut files)
            .map_err(|e| CommandError::Settings(format!("the bundle cannot be read: {e}")))?;
        Ok((Some(files), built_at))
    }

    /// The paths that `recipe` leaves out, and the files with its settings.
    fn settings(&self, recipe: &Recipe) -> Result<(GlobSet, Vec<PathBuf>), CommandError> {
        let (folders, config) = self.configuration(recipe)?;
        let mut files = recipe.files(&config, &folders)?.to_vec();
        files.extend(recipe.models.clone().or_else(|| config.models.clone()));
        Ok((recipe.ignored(&config)?, files))
    }
}

/// Adds the files in `folder` of the bundle at `root` to `files`, without those
/// that the indexer does not read.
fn gather(root: &Path, folder: &str, ignore: &GlobSet, files: &mut Files) -> std::io::Result<()> {
    for entry in std::fs::read_dir(root.join(folder))? {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().into_owned();
        if folder.is_empty() && name == ".mif" {
            gather_own(&entry.path(), true, files);
        }
        if name.starts_with('.') {
            continue;
        }
        let path = match folder {
            "" => name,
            _ => format!("{folder}/{name}"),
        };
        let kind = entry.file_type()?;
        if ignore.is_match(&path) {
            continue;
        }
        if kind.is_dir() {
            gather(root, &path, ignore, files)?;
        } else if Path::new(&path).extension().is_some_and(|e| e == "md") {
            // One that is gone since the folder was read is seen the next time.
            if let Ok(about) = entry.metadata() {
                files.insert(entry.path(), (about.len(), about.modified().ok()));
            }
        }
    }
    Ok(())
}

/// Adds the YAML files in `folder` to `files`: the folder `.mif`, when it `is_top`, or
/// one in it. As for the indexer, `.mif` and the ontologies in it may be links, a file
/// may be hidden, and a folder that is closed keeps nothing else from being read.
fn gather_own(folder: &Path, is_top: bool, files: &mut Files) {
    let Ok(entries) = std::fs::read_dir(folder) else {
        // So that a change is seen when it opens.
        files.insert(folder.to_path_buf(), (0, None));
        return;
    };
    for entry in entries.flatten() {
        let (path, name) = (entry.path(), entry.file_name());
        let Ok(about) = std::fs::metadata(&path) else {
            continue;
        };
        if about.is_dir() {
            // No other link is followed, so none can lead round in a circle.
            let is_real = entry.file_type().is_ok_and(|kind| kind.is_dir());
            let is_hidden = name.to_string_lossy().starts_with('.');
            if !is_hidden && (is_real || is_top && name == "ontologies") {
                gather_own(&path, false, files);
            }
        } else if path.extension().is_some_and(|e| e == "yaml" || e == "yml") {
            files.insert(path, (about.len(), about.modified().ok()));
        }
    }
}

/// What `attempt` gives. One that panics has failed, and the thread goes on: else the
/// answers would say for ever that an update is running. The log has the panic.
fn guarded(attempt: impl FnOnce() -> Attempt) -> Attempt {
    catch_unwind(AssertUnwindSafe(attempt)).unwrap_or(Attempt::Not(UpdateState::Failed))
}

#[cfg(test)]
mod tests {
    use mif_retrieval_store::Index;

    use super::*;
    use crate::index::tests::indexed;
    use crate::log::{LogLevel, Memory};

    /// Files with one document, whose size tells one state from another.
    fn files(size: u64) -> Files {
        Files::from([(PathBuf::from("a.md"), (size, None))])
    }

    /// For a look after which no attempt is due: its state is in no expectation.
    const NEVER: fn() -> Attempt = || Attempt::Not(UpdateState::NotPossible);

    #[test]
    fn a_change_is_taken_in_once_the_files_are_left_alone() {
        let (mut looks, start) = (Looks::default(), Clock::now());
        let at = |seconds| start + Duration::from_secs(seconds);
        let done = || Attempt::Done;
        let watching = Some(UpdateState::Watching);
        assert_eq!(looks.next(files(1), at(0), done), watching);
        assert_eq!(looks.next(files(1), at(2), NEVER), watching);
        assert_eq!(looks.next(files(2), at(4), NEVER), None);
        assert_eq!(looks.next(files(3), at(6), NEVER), None);
        assert_eq!(looks.next(files(3), at(8), done), watching);
        assert_eq!(looks.next(files(3), at(10), NEVER), watching);
    }

    #[test]
    fn files_that_go_on_changing_do_not_hold_an_update_back_for_ever() {
        let (mut looks, start) = (Looks::default(), Clock::now());
        looks.next(files(0), start, || Attempt::Done);
        let mut attempts = Vec::new();
        for second in 1..=70 {
            let now = start + Duration::from_secs(second);
            looks.next(files(second), now, || {
                attempts.push(second);
                Attempt::Done
            });
        }
        assert_eq!(attempts, [31, 62]);
    }

    #[test]
    fn another_that_updates_is_waited_for_and_a_failure_is_tried_again() {
        let (mut looks, start) = (Looks::default(), Clock::now());
        let at = |seconds| start + Duration::from_secs(seconds);
        let failed = Some(UpdateState::Failed);
        assert_eq!(looks.next(files(1), at(0), || Attempt::Busy), None);
        let fails = || Attempt::Not(UpdateState::Failed);
        assert_eq!(looks.next(files(1), at(2), fails), failed);
        // What is shown stays, and nothing is tried, until a file changes
        assert_eq!(looks.next(files(1), at(4), NEVER), None);
        assert_eq!(looks.next(files(2), at(6), NEVER), None);
        assert_eq!(looks.next(files(2), at(8), fails), failed);
        // or a minute has passed.
        assert_eq!(looks.next(files(2), at(60), NEVER), None);
        let state = looks.next(files(2), at(68), || Attempt::Done);
        assert_eq!(state, Some(UpdateState::Watching));
    }

    #[test]
    fn only_files_that_an_index_is_made_from_are_looked_at() {
        let dir = tempfile::tempdir().unwrap();
        let kept = [
            ".mif/config.yaml",
            ".mif/ontologies/.b.yaml",
            ".mif/ontologies/a.yaml",
            "a.md",
            "b/c.md",
        ];
        let left = [
            ".mif/.DS_Store",
            ".mif/.old/c.yaml",
            ".git/x.md",
            "b/.hidden.md",
            "b/c.png",
            "drafts/d.md",
        ];
        for path in kept.iter().chain(&left) {
            let file = dir.path().join(path);
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(file, "Invented.").unwrap();
        }
        let glob = globset::Glob::new("drafts/**").unwrap();
        let ignore = GlobSet::builder().add(glob).build().unwrap();
        let mut files = Files::new();
        gather(dir.path(), "", &ignore, &mut files).unwrap();
        let expected: Vec<PathBuf> = kept.iter().map(|path| dir.path().join(path)).collect();
        assert_eq!(files.into_keys().collect::<Vec<_>>(), expected);
    }

    /// The indexer follows these links, and goes on when a folder is closed.
    #[cfg(unix)]
    #[test]
    fn linked_ontologies_are_looked_at_and_a_closed_folder_stops_nothing() {
        use std::os::unix::fs::{PermissionsExt as _, symlink};
        let dir = tempfile::tempdir().unwrap();
        let (kb, shared) = (dir.path().join("kb"), dir.path().join("shared"));
        let closed = kb.join(".mif/entities/closed");
        std::fs::create_dir_all(&closed).unwrap();
        std::fs::create_dir(&shared).unwrap();
        // One that leads round in a circle ends too.
        symlink(&shared, shared.join("ontologies")).unwrap();
        symlink(&shared, kb.join(".mif/ontologies")).unwrap();
        std::fs::write(kb.join("a.md"), "Invented.").unwrap();
        std::fs::set_permissions(&closed, std::fs::Permissions::from_mode(0o000)).unwrap();
        let look = |text: &str| {
            std::fs::write(shared.join("a.yaml"), text).unwrap();
            let mut files = Files::new();
            gather(&kb, "", &GlobSet::empty(), &mut files).unwrap();
            files
        };
        let (before, after) = (look("a"), look("a: 1"));
        std::fs::set_permissions(&closed, std::fs::Permissions::from_mode(0o700)).unwrap();
        assert!(before.contains_key(&kb.join("a.md")));
        let ontology = kb.join(".mif/ontologies/a.yaml");
        assert_ne!(before[&ontology], after[&ontology]);
    }

    #[test]
    fn an_attempt_that_panics_has_failed() {
        let failed = Attempt::Not(UpdateState::Failed);
        assert_eq!(guarded(|| unreachable!("invented")), failed);
        assert_eq!(guarded(|| Attempt::Done), Attempt::Done);
    }

    /// An updater for the index `file` of `root`.
    fn updater(root: &Path, file: &Path, memory: &Memory) -> Updater {
        Updater {
            root: root.to_path_buf(),
            file: file.to_path_buf(),
            options: Options::default(),
            log: Log::to(LogLevel::Info, memory.clone()),
            updates: Updates::default(),
        }
    }

    /// A recipe for `root` with the folder `settings`, and no more.
    fn recipe(root: &Path, settings: &Path) -> Recipe {
        Recipe {
            root: root.to_path_buf(),
            settings: settings.to_path_buf(),
            had: Vec::new(),
            config: None,
            scopes: None,
            models: None,
            ignore: Vec::new(),
            pii_check: None,
        }
    }

    /// The program that starts a server may give it another environment, in which
    /// the settings that kept something out of the index are not there.
    #[test]
    fn an_update_goes_by_the_settings_of_the_run_before_it() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path();
        std::fs::write(folder.join("config.toml"), "[pii]\ncheck = 'block'").unwrap();
        let updater = updater(folder, &folder.join("index.db"), &Memory::default());
        let mut recipe = recipe(folder, folder);
        let (folders, config) = updater.configuration(&recipe).unwrap();
        assert_eq!(folders.config, folder);
        assert_eq!(
            config.pii.check,
            mif_retrieval_ingest::PersonalDataCheck::Block
        );
        let (_, files) = updater.settings(&recipe).unwrap();
        let expected = ["config.toml", "scopes.toml", "calibration.json"];
        assert_eq!(files, expected.map(|name| folder.join(name)));

        // What was there and is gone does not count as saying nothing.
        let config_file = folder.join("config.toml");
        let there = |recipe: &Recipe| {
            let (folders, config) = updater.configuration(recipe)?;
            recipe.there(&config, &folders)
        };
        assert_eq!(there(&recipe).unwrap(), std::slice::from_ref(&config_file));
        let rules = ["a.toml", "scopes.toml"].map(|name| folder.join(name));
        for file in &rules {
            std::fs::write(file, "default = 'local/_local'").unwrap();
        }
        recipe.had = there(&recipe).unwrap();
        assert_eq!(recipe.had, [config_file.clone(), rules[1].clone()]);
        std::fs::remove_file(&rules[1]).unwrap();
        there(&recipe).unwrap_err();
        // The settings name another file in place of the one that is gone.
        std::fs::write(&config_file, "scopes = 'a.toml'").unwrap();
        assert_eq!(
            there(&recipe).unwrap(),
            [config_file.clone(), rules[0].clone()]
        );
        std::fs::remove_file(&config_file).unwrap();
        updater.configuration(&recipe).unwrap_err();
        recipe.had.clear();
        updater.configuration(&recipe).unwrap();
        recipe.config = Some(folder.join("gone.toml"));
        updater.configuration(&recipe).unwrap_err();
    }

    /// An index that does not say how it was made, as one of before, or that was
    /// made from another folder, stays as it is: an update could let in what its
    /// maker kept out, or take out what is not in the folder.
    #[test]
    fn an_index_that_was_made_in_another_way_is_left_alone() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("kb").canonicalize();
        assert!(root.is_err());
        std::fs::create_dir(dir.path().join("kb")).unwrap();
        let root = dir.path().join("kb").canonicalize().unwrap();
        let text = "---\nid: 00000000-0000-4000-8000-000000000001\ntype: semantic\n\
                    created: 2026-01-01T00:00:00Z\ntitle: A\n---\n\n# A\n\nText.\n";
        std::fs::write(root.join("a.md"), text).unwrap();
        let file = dir.path().join("index.db");
        indexed(&root, &file, false).unwrap();
        let memory = Memory::default();
        let updater = updater(&root, &file, &memory);
        let before = Instant::parse("2026-01-01").unwrap();
        let refused = Attempt::Not(UpdateState::NotPossible);
        assert_eq!(updater.attempt(before), refused);

        assert!(updater.look().unwrap().0.is_none());

        let mut recipe = recipe(&root.join("other"), &dir.path().join("settings"));
        let says = |recipe: &Recipe| {
            let mut index = Index::open(&file).unwrap();
            let writer = index.writer().unwrap();
            let text = serde_json::to_string(recipe).unwrap();
            writer.put_made_by(&text).unwrap();
            writer.commit().unwrap();
        };
        says(&recipe);
        assert_eq!(updater.attempt(before), refused);
        // Nothing ran, so nothing is logged.
        assert_eq!(memory.text(), "");

        recipe.root = root;
        says(&recipe);
        // The index is newer than the look at the files: another has updated it.
        assert_eq!(updater.attempt(before), Attempt::Done);
        assert!(updater.look().unwrap().0.is_some());
        // It is of another model, which is seen without loading the one of the settings.
        assert_eq!(updater.attempt(Instant::now()), refused);
        assert_eq!(memory.text(), "");
        // A build of a clock that is ahead says nothing about what has changed.
        let mut index = Index::open(&file).unwrap();
        let writer = index.writer().unwrap();
        let ahead = mif_retrieval_core::IndexMeta {
            built_at: Some(Instant::parse("2999-01-01").unwrap()),
            ..writer.index_meta().unwrap()
        };
        writer.put_index_meta(&ahead).unwrap();
        // That took the recipe away.
        let text = serde_json::to_string(&recipe).unwrap();
        writer.put_made_by(&text).unwrap();
        writer.commit().unwrap();
        assert_eq!(updater.attempt(before), refused);
        // Another has the turn.
        let held = turn(&file).unwrap();
        held.lock().unwrap();
        assert_eq!(updater.attempt(before), Attempt::Busy);
        assert_eq!(updater.updates.state(), Some(UpdateState::Running));
    }
}
