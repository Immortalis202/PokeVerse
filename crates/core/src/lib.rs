//! PokeVerse rules engine and domain model.
//!
//! This crate is deliberately free of desktop (Tauri) and network runtimes so
//! the same engine can run inside the desktop shell or a headless server.
pub mod battle;
pub mod catalog;
pub mod combat;
pub mod creation;
pub mod diagnostics;
pub mod encounter;
pub mod model;
pub mod points;
pub mod privacy;
pub mod rules;
pub mod shared;
pub mod store;
pub mod sync;
pub mod teams;
pub mod transfer;
