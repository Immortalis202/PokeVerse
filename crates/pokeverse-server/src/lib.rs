//! PokeVerse authoritative room: validates commands against the core engine,
//! persists accepted results and serves clients over WebSocket.
//!
//! The desktop shell embeds `room` to host one LAN campaign; the
//! `pokeverse-server` binary uses `service` to host many campaigns headlessly.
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
