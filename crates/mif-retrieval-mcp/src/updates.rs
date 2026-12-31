//! What a server says of the updates of its index while it runs.

use std::sync::{Arc, Mutex, PoisonError};

use mif_retrieval_core::Instant;
use schemars::JsonSchema;
use serde::Serialize;

/// How the server keeps its index up to date.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum UpdateState {
    /// An update is running. The answer is from the build before it.
    Running,
    /// The server looks for changes to the files, and updates the index soon
    /// after one.
    Watching,
    /// The last update failed. The answer is from the build before it.
    Failed,
    /// The server cannot update this index: it is not known how it was built, it
    /// is of another folder or model, its folder is not there, or it cannot be
    /// written. The command `index` updates it.
    NotPossible,
}

/// The state of the updates, which the one who updates sets and each answer has.
#[derive(Debug, Clone, Default)]
pub struct Updates(Arc<Mutex<Held>>);

/// A state, and the build of the index that it is about.
#[derive(Debug, Clone, Copy, Default)]
struct Held {
    state: Option<UpdateState>,
    build: Option<Instant>,
    is_watching: bool,
}

impl Updates {
    /// Sets the state; none when nothing keeps the index up to date. `build` says when
    /// the index was built that it is about; without it, that stays as it was.
    pub fn set(&self, state: Option<UpdateState>, build: Option<Instant>) {
        let mut held = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        held.state = state;
        held.build = build.or(held.build);
        held.is_watching |= state == Some(UpdateState::Watching);
    }

    /// The state now.
    #[must_use]
    pub fn state(&self) -> Option<UpdateState> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).state
    }

    /// The state now, for an answer from the index that was built at a time that is
    /// not known yet: the result gives it for that time. That an update failed or is
    /// not possible is over once there is a newer build, such as one by the command
    /// `index`.
    pub(crate) fn for_build(&self) -> impl FnOnce(Option<Instant>) -> Option<UpdateState> {
        let held = *self.0.lock().unwrap_or_else(PoisonError::into_inner);
        move |build| {
            let is_past = held.build.is_some() && held.build != build;
            match held.state {
                Some(UpdateState::Failed | UpdateState::NotPossible) if is_past => {
                    held.is_watching.then_some(UpdateState::Watching)
                },
                state => state,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_failure_is_over_with_the_next_build() {
        let [old, new] = ["2026-01-01", "2026-01-02"].map(|day| Instant::parse(day).ok());
        let updates = Updates::default();
        for state in [UpdateState::Failed, UpdateState::NotPossible] {
            let updates = Updates::default();
            // It is not known which build it is about.
            updates.set(Some(state), None);
            assert_eq!(updates.for_build()(new), Some(state));
            updates.set(Some(UpdateState::Running), old);
            updates.set(Some(state), None);
            assert_eq!(updates.for_build()(old), Some(state));
            assert_eq!(updates.for_build()(new), None);
        }
        updates.set(Some(UpdateState::Watching), old);
        assert_eq!(updates.for_build()(new), Some(UpdateState::Watching));
        // The server goes on watching.
        updates.set(Some(UpdateState::Failed), None);
        assert_eq!(updates.for_build()(new), Some(UpdateState::Watching));
    }
}
