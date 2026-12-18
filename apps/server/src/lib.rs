//! PokeVerse authoritative room: validates commands against the core engine,
//! persists accepted results and serves clients over WebSocket.
//!
//! The `pokeverse-server` binary uses `service` to host many campaigns
//! headlessly; it is the only host. Clients, including the desktop app,
//! connect through the `pokeverse-client` crate.
pub mod accounts;
pub mod admin;
pub mod assets;
pub mod local;
pub mod room;
pub mod service;
pub mod table;
#[cfg(test)]
mod table_tests;
#[cfg(test)]
mod service_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod workflow_tests;
