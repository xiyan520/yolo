//! Background job plumbing shared by the library / model actions.

use crate::engine::Shared;
use crate::models::ModelStore;

pub struct Message {
    pub text: String,
    pub error: bool,
}

/// Destructive actions need a second click on the same row.
#[derive(Clone, PartialEq)]
pub enum Pending {
    Delete(String),
}

/// Runs `f` against the model store without holding the lock across UI state
/// changes (which would double-borrow `self`).
pub fn with_store<T>(shared: &Shared, f: impl FnOnce(&mut ModelStore) -> T) -> Option<T> {
    shared.store.lock().ok().map(|mut store| f(&mut store))
}
