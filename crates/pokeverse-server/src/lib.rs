//! PokeVerse authoritative room: validates commands against the core engine,
//! persists accepted results and serves clients over WebSocket.
//!
//! The desktop shell embeds this crate to host LAN rooms; a standalone server
//! binary will reuse it unchanged.
pub mod room;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod workflow_tests;
