//! PokeVerse authoritative room: validates commands against the core engine,
//! persists accepted results and serves clients over WebSocket.
//!
//! The `pokeverse-server` binary uses `service` to host many campaigns
//! headlessly. The desktop shell still embeds `room` to host one LAN
//! campaign; clients connect through the `pokeverse-client` crate.
pub mod accounts;
pub mod admin;
pub mod room;
pub mod service;
#[cfg(test)]
mod service_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod workflow_tests;
