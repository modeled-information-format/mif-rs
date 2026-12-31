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

/// A state, and the build of the index that it was found with.
#[derive(Debug, Clone, Copy, Default)]
struct Held {
    state: Option<UpdateState>,
    build: Option<Instant>,
}

impl Updates {
    /// Sets the state; none when nothing keeps the index up to date. `build` says when
    /// the index was built that it is about, if that is known.
    pub fn set(&self, state: Option<UpdateState>, build: Option<Instant>) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = Held { state, build };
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
            held.state.filter(|state| {
                !is_past || !matches!(state, UpdateState::Failed | UpdateState::NotPossible)
            })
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
            updates.set(Some(state), old);
            assert_eq!(updates.for_build()(old), Some(state));
            assert_eq!(updates.for_build()(new), None);
            // It is not known which build it was about.
            updates.set(Some(state), None);
            assert_eq!(updates.for_build()(new), Some(state));
        }
        updates.set(Some(UpdateState::Watching), old);
        assert_eq!(updates.for_build()(new), Some(UpdateState::Watching));
    }
}
