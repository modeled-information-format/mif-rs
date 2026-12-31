//! What a server says of the updates of its index while it runs.

use std::sync::{Arc, Mutex, PoisonError};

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
    /// written. The command
    /// `index`, with the arguments of its last run, updates it.
    NotPossible,
}

/// The state of the updates, which the one who updates sets and each answer has.
///
/// # Examples
///
/// ```
/// use mif_retrieval_mcp::{UpdateState, Updates};
///
/// let updates = Updates::default();
/// assert_eq!(updates.state(), None);
/// updates.clone().set(Some(UpdateState::Watching));
/// assert_eq!(updates.state(), Some(UpdateState::Watching));
/// ```
#[derive(Debug, Clone, Default)]
pub struct Updates(Arc<Mutex<Option<UpdateState>>>);

impl Updates {
    /// Sets the state; none when nothing keeps the index up to date.
    pub fn set(&self, state: Option<UpdateState>) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = state;
    }

    /// The state now.
    #[must_use]
    pub fn state(&self) -> Option<UpdateState> {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
