//! Handles shared by the room authority (server) and its clients.
use crate::{
    model::{AppError, Result},
    store::Store,
};
use std::sync::{Arc, Mutex, MutexGuard};

/// The local store, shared between commands and background tasks.
pub type SharedStore = Arc<Mutex<Store>>;

/// Delivers an event to the interface (for example `room-message` or
/// `room-status`) with its JSON payload.
pub type Notify = Arc<dyn Fn(&str, serde_json::Value) + Send + Sync>;

pub fn lock<T>(m: &Mutex<T>) -> Result<MutexGuard<'_, T>> {
    m.lock().map_err(|_| {
        AppError::new(
            "internal",
            "State lock unavailable; restart the application",
        )
    })
}
