//! Keeping an index up to date while a server answers from it.

use std::collections::BTreeMap;
use std::fs::{File, TryLockError};
use std::io::ErrorKind;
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
use crate::settings::CommandError;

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
        self.updates.set(Some(UpdateState::Running));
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
        self.updates.set(state);
    }

    /// Updates the index now, and then whenever its files have changed and been
    /// left alone from one look to the next.
    fn watch(&self) {
        let mut looks = Looks::default();
        loop {
            let started = Clock::now();
            let files = self.look();
            let since = Instant::now();
            let pause = EVERY.max(started.elapsed() * REST);
            // A drive that is away for a moment is no change.
            let state = files.map_or(Some(UpdateState::Failed), |files| {
                looks.next(files, Clock::now(), || self.attempt(since))
            });
            if state.is_some() {
                self.updates.set(state);
            }
            std::thread::sleep(pause);
        }
    }

    /// Updates the index, unless a build that began after `since` is there.
    fn attempt(&self, since: Instant) -> Attempt {
        let refused = Attempt::Not(UpdateState::NotPossible);
        let Ok(turn) = turn(&self.file) else {
            return refused;
        };
        match File::try_lock(&turn) {
            Ok(()) => {},
            Err(TryLockError::WouldBlock) => {
                self.updates.set(Some(UpdateState::Running));
                return Attempt::Busy;
            },
            // A drive that knows no locks: `SQLite` still keeps two runs apart.
            Err(TryLockError::Error(e)) if e.kind() == ErrorKind::Unsupported => {},
            Err(TryLockError::Error(_)) => return refused,
        }
        // Only now, since another process may just have written it.
        let (recipe, built_at) = match self.recipe() {
            Ok((Some(recipe), built_at)) => (recipe, built_at),
            Ok((None, _)) => return refused,
            Err(_) => return Attempt::Not(UpdateState::Failed),
        };
        if built_at.is_some_and(|built_at| built_at > since) {
            return Attempt::Done;
        }
        self.updates.set(Some(UpdateState::Running));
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

    fn build(&self, recipe: &Recipe) -> Result<(Build, PathBuf), CommandError> {
        let (folders, config) = self.options.configuration(recipe.config.as_deref())?;
        let build = recipe.build(&config, &folders, &self.file, Model::AsBuilt)?;
        Ok((build, self.file.clone()))
    }

    /// The files that the index is made from: the documents, what the folder
    /// `.mif` holds, and the settings.
    fn look(&self) -> std::io::Result<Files> {
        let recipe = self.recipe().ok().and_then(|(recipe, _)| recipe);
        let (ignore, settings) = recipe
            .and_then(|recipe| self.settings(&recipe).ok())
            .unwrap_or_default();
        let about = settings.into_iter().filter_map(|file| {
            let about = file.metadata().ok()?;
            Some((file, (about.len(), about.modified().ok())))
        });
        let mut files: Files = about.collect();
        gather(&self.root, "", &ignore, &mut files)?;
        Ok(files)
    }

    /// The paths that `recipe` leaves out, and the files with its settings.
    fn settings(&self, recipe: &Recipe) -> Result<(GlobSet, [PathBuf; 2]), CommandError> {
        let (folders, config) = self.options.configuration(recipe.config.as_deref())?;
        let named = recipe.config.clone();
        let file = named.unwrap_or_else(|| folders.config.join("config.toml"));
        let scopes = recipe.scope_rules(&config, &folders)?;
        Ok((recipe.ignored(&config)?, [file, scopes]))
    }
}

/// Adds the files in `folder` of the bundle at `root` to `files`, without those
/// that the indexer does not read.
fn gather(root: &Path, folder: &str, ignore: &GlobSet, files: &mut Files) -> std::io::Result<()> {
    for entry in std::fs::read_dir(root.join(folder))? {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().into_owned();
        let own = folder == ".mif" || folder.starts_with(".mif/");
        if name.starts_with('.') && !(folder.is_empty() && name == ".mif") {
            continue;
        }
        let path = match folder {
            "" => name,
            _ => format!("{folder}/{name}"),
        };
        let kind = entry.file_type()?;
        if !own && ignore.is_match(&path) {
            continue;
        }
        if kind.is_dir() {
            gather(root, &path, ignore, files)?;
        } else if own || Path::new(&path).extension().is_some_and(|e| e == "md") {
            // One that is gone since the folder was read is seen the next time.
            if let Ok(about) = entry.metadata() {
                files.insert(entry.path(), (about.len(), about.modified().ok()));
            }
        }
    }
    Ok(())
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
            ".mif/ontologies/a.yaml",
            "a.md",
            "b/c.md",
        ];
        let left = [".git/x.md", "b/.hidden.md", "b/c.png", "drafts/d.md"];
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
        let updater = Updater {
            root: root.clone(),
            file: file.clone(),
            options: Options::default(),
            log: Log::to(LogLevel::Info, memory.clone()),
            updates: Updates::default(),
        };
        let before = Instant::parse("2026-01-01").unwrap();
        let refused = Attempt::Not(UpdateState::NotPossible);
        assert_eq!(updater.attempt(before), refused);

        let mut recipe = Recipe {
            root: root.join("other"),
            config: None,
            scopes: None,
            models: None,
            ignore: Vec::new(),
            pii_check: None,
        };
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
        // Another has the turn.
        let held = turn(&file).unwrap();
        held.lock().unwrap();
        assert_eq!(updater.attempt(before), Attempt::Busy);
        assert_eq!(updater.updates.state(), Some(UpdateState::Running));
    }
}
