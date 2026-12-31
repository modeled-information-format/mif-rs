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
use mif_retrieval_mcp::{UpdateState, Updates};
use mif_retrieval_store::{Index, StoreError};
use serde::Deserialize;

use crate::index::{Recipe, logged, turn};
use crate::log::Log;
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

/// When the files were first seen as they are, and the build of the index then.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Sight {
    at: Instant,
    built_at: Option<Instant>,
}

impl Sight {
    /// Whether another build, of `built_at`, has the files. One from the future was built
    /// by another clock, which says nothing. The build of then has them neither, whatever
    /// its time says: the clock may have been set back.
    fn is_in(self, built_at: Option<Instant>) -> bool {
        let recent = self.at..=Instant::now();
        built_at != self.built_at && built_at.is_some_and(|at| recent.contains(&at))
    }
}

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
    /// When the index was built at the last look.
    built_at: Option<Instant>,
    /// The first look that showed the files as they were at the last one.
    seen: Option<Sight>,
}

impl Looks {
    /// Takes in when the index was built. After a failure, another build is a reason to
    /// begin anew: what failed may work now.
    fn sees(&mut self, built_at: Option<Instant>) {
        if self.failed.is_some() && self.built_at != built_at {
            (self.held, self.changing, self.failed) = (None, None, None);
        }
        self.built_at = built_at;
    }

    /// The first look that showed the `files` as one that ended `now` does. A build that
    /// began later has them, whoever made it.
    fn first(&mut self, files: &Files, now: Instant) -> Sight {
        if self.last.as_ref() != Some(files) {
            self.seen = None;
        }
        let built_at = self.built_at;
        *self.seen.get_or_insert(Sight { at: now, built_at })
    }

    /// After a look that failed: the files may be changing, so the next look alone is
    /// no reason for an update.
    fn unsettled() -> Self {
        Self {
            last: Some(Files::new()),
            ..Self::default()
        }
    }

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
        let built_at = self.built_at();
        let run = move || match mode {
            UpdateMode::Watch => self.watch(),
            UpdateMode::Start | UpdateMode::Off => self.once(built_at),
        };
        let thread = std::thread::Builder::new().name("update".to_string());
        thread.spawn(run).map(|_| ())
    }

    /// Updates the index once. When that does not work, the answers say so until there
    /// is another build than the last one known, such as one by the command `index`.
    fn once(&self, mut last: Option<Instant>) {
        let started = Sight {
            at: Instant::now(),
            built_at: last,
        };
        let state = loop {
            last = self.built_at().or(last);
            match self.attempt(started) {
                Attempt::Done => break None,
                Attempt::Not(state) => break Some(state),
                Attempt::Busy => std::thread::sleep(EVERY),
            }
        };
        self.updates.set(state);
        while state.is_some() {
            std::thread::sleep(EVERY);
            let built_at = self.built_at();
            if built_at.is_some() && built_at != last {
                return self.updates.set(None);
            }
        }
    }

    /// Updates the index now, and then whenever its files have changed and been
    /// left alone from one look to the next.
    fn watch(&self) {
        let mut looks = Looks::default();
        // Whether the log already has why the files cannot be looked at.
        let mut told = false;
        loop {
            let started = Clock::now();
            let look = self.look();
            let ended = Instant::now();
            let pause = EVERY.max(started.elapsed() * REST);
            let was_told = std::mem::replace(&mut told, look.is_err());
            let state = match look {
                Ok((Some(files), built_at)) => {
                    looks.sees(built_at);
                    let first = looks.first(&files, ended);
                    looks.next(files, Clock::now(), || self.attempt(first))
                },
                // Once the index says again how it is made, it is updated at once.
                Ok((None, _)) => {
                    looks = Looks::default();
                    Some(UpdateState::NotPossible)
                },
                // A drive that is away for a moment is no change.
                Err(_) if was_told => Some(UpdateState::Failed),
                Err(error) => {
                    self.failed(error);
                    // Once it can be looked at again, that is to be said.
                    looks = Looks::unsettled();
                    Some(UpdateState::Failed)
                },
            };
            if state.is_some() {
                self.updates.set(state);
            }
            std::thread::sleep(pause);
        }
    }

    /// Logs `error`, which kept an update from running.
    fn failed(&self, error: CommandError) -> Attempt {
        let _ = logged(&self.log, || Err(error));
        Attempt::Not(UpdateState::Failed)
    }

    /// Updates the index, unless it has a later build than the look `first`.
    fn attempt(&self, first: Sight) -> Attempt {
        guarded(|| self.try_attempt(first))
    }

    fn try_attempt(&self, first: Sight) -> Attempt {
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
            Err(error) => return self.failed(error.into()),
        };
        if first.is_in(built_at) {
            return Attempt::Done;
        }
        // The built-in model of this program may be another than that of the index.
        if let Err(CommandError::Store(StoreError::ModelMismatch { .. })) =
            recipe.same_model(&self.file)
        {
            return refused;
        }
        self.updates.set(Some(UpdateState::Running));
        let run = || Ok((recipe.build(&self.file)?, self.file.clone()));
        logged(&self.log, run).map_or(Attempt::Not(UpdateState::Failed), |_| Attempt::Done)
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

    /// When the index was built, if it can be read.
    fn built_at(&self) -> Option<Instant> {
        self.recipe().ok()?.1
    }

    /// The files that the index is made from: the documents, and what the folder `.mif`
    /// holds. None when the index may not be updated. With them, when it was built.
    fn look(&self) -> Result<(Option<Files>, Option<Instant>), CommandError> {
        let (recipe, built_at) = self.recipe()?;
        let Some(recipe) = recipe else {
            return Ok((None, built_at));
        };
        let mut files = Files::new();
        gather(&self.root, "", &recipe.ignored()?, &mut files)
            .map_err(|e| CommandError::Settings(format!("the bundle cannot be read: {e}")))?;
        Ok((Some(files), built_at))
    }
}

/// Adds the files in `folder` of the bundle at `root` to `files`, without those
/// that the indexer does not read.
fn gather(root: &Path, folder: &str, ignore: &GlobSet, files: &mut Files) -> std::io::Result<()> {
    let entries = match std::fs::read_dir(root.join(folder)) {
        // One that is gone since the folder above was read is a change like any other.
        Err(e) if e.kind() == ErrorKind::NotFound && !folder.is_empty() => return Ok(()),
        entries => entries?,
    };
    for entry in entries {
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
    use crate::index::Rules;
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
        // Or another has made a build.
        assert_eq!(looks.next(files(3), at(70), NEVER), None);
        assert_eq!(looks.next(files(3), at(72), fails), failed);
        looks.sees(Instant::parse("2026-01-01").ok());
        let state = looks.next(files(3), at(74), || Attempt::Done);
        assert_eq!(state, Some(UpdateState::Watching));
    }

    /// Else each server of a bundle would do the same work after a change.
    #[test]
    fn a_build_since_the_files_were_first_seen_has_them() {
        let mut looks = Looks::default();
        let [first, second, third] =
            ["2026-01-01", "2026-01-02", "2026-01-03"].map(|day| Instant::parse(day).unwrap());
        let since = |looks: &mut Looks, size, at| looks.first(&files(size), at).at;
        assert_eq!(since(&mut looks, 1, first), first);
        looks.next(files(1), Clock::now(), || Attempt::Busy);
        assert_eq!(since(&mut looks, 1, second), first);
        looks.next(files(1), Clock::now(), || Attempt::Not(UpdateState::Failed));
        // Nor does what mends a failure make the files any newer.
        looks.sees(Some(second));
        assert_eq!(since(&mut looks, 1, third), first);
        assert_eq!(since(&mut looks, 2, third), third);

        // The build that was there before has no change, also when the clock was set back.
        let sight = looks.first(&files(2), third);
        assert_eq!(sight.built_at, Some(second));
        let seen = |built_at| Sight {
            at: first,
            built_at,
        };
        assert!(!seen(Some(second)).is_in(Some(second)));
        assert!(seen(Some(first)).is_in(Some(second)));
        assert!(!seen(None).is_in(None));
    }

    #[test]
    fn after_a_look_that_failed_the_files_have_to_settle() {
        let (mut looks, start) = (Looks::unsettled(), Clock::now());
        let at = |seconds| start + Duration::from_secs(seconds);
        assert_eq!(looks.next(files(1), at(0), NEVER), None);
        assert_eq!(looks.next(files(2), at(2), NEVER), None);
        let state = looks.next(files(2), at(4), || Attempt::Done);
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
        // A folder may go during a look, and the bundle may not.
        gather(dir.path(), "gone", &GlobSet::empty(), &mut Files::new()).unwrap();
        let root = dir.path().join("gone");
        gather(&root, "", &GlobSet::empty(), &mut Files::new()).unwrap_err();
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
            log: Log::to(LogLevel::Info, memory.clone()),
            updates: Updates::default(),
        }
    }

    /// A recipe for `root` with the built-in settings.
    fn recipe(root: &Path) -> Recipe {
        Recipe {
            root: root.to_path_buf(),
            ignore: Vec::new(),
            pii_check: mif_retrieval_ingest::PersonalDataCheck::Off,
            scopes: Rules {
                name: "test".to_string(),
                text: mif_retrieval_ingest::DEFAULT_SCOPES.to_string(),
            },
            models: None,
            calibration: mif_ontology::CalibrationConfig::default(),
        }
    }

    /// What the command `index` mends is not said to be broken any more.
    #[test]
    fn that_an_update_is_not_possible_is_over_with_the_next_build() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("kb");
        std::fs::create_dir(&root).unwrap();
        let text = "---\nid: 00000000-0000-4000-8000-000000000001\ntype: semantic\n\
                    created: 2026-01-01T00:00:00Z\ntitle: A\n---\n\n# A\n\nText.\n";
        std::fs::write(root.join("a.md"), text).unwrap();
        let file = dir.path().join("index.db");
        indexed(&root, &file, false).unwrap();
        let updater = updater(&root, &file, &Memory::default());
        let said = updater.updates.clone();
        let comes = |state: Option<UpdateState>| {
            let until = Clock::now() + Duration::from_secs(30);
            while said.state() != state && Clock::now() < until {
                std::thread::sleep(Duration::from_millis(20));
            }
            assert_eq!(said.state(), state);
        };
        updater.start(UpdateMode::Start).unwrap();
        comes(Some(UpdateState::NotPossible));
        indexed(&root, &file, false).unwrap();
        comes(None);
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
        let sight = |at| Sight { at, built_at: None };
        let before = sight(Instant::parse("2026-01-01").unwrap());
        let refused = Attempt::Not(UpdateState::NotPossible);
        assert_eq!(updater.attempt(before), refused);

        assert!(updater.look().unwrap().0.is_none());

        let mut recipe = recipe(&root.join("other"));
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
        assert_eq!(updater.attempt(sight(Instant::now())), refused);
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
