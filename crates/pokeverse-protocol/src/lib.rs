//! Wire messages exchanged between room hosts and clients.
//!
//! Gameplay meaning lives in `pokeverse_core`; this crate only defines the
//! envelopes, handshake and compatibility constants that cross the network.
use pokeverse_core::model::{Action, AppError, Campaign, DiceAppearance};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Bump whenever anything exchanged over a room changes shape or meaning:
/// handshake, server messages, commands/actions or the campaign snapshot.
/// Rule changes bump the engine version instead. Peers must match exactly;
/// the application build version is informational only.
pub const PROTOCOL: u32 = 104;

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct Command {
    pub id: String,
    pub expected_revision: u32,
    pub action: Action,
}

// Presentation metadata travels with the command without changing gameplay actions.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RoomCommand {
    #[serde(flatten)]
    pub command: Command,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dice_appearance: Option<DiceAppearance>,
}

impl From<Command> for RoomCommand {
    fn from(command: Command) -> Self {
        Self {
            command,
            dice_appearance: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct Hello {
    pub player_id: String,
    pub token: String,
    pub credential: Option<String>,
    pub protocol: u32,
    #[serde(default)]
    pub build_version: String,
    pub catalog_hash: String,
    pub engine: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
#[ts(export, export_to = "../../../src/bindings/")]
pub enum ServerMessage {
    Welcome {
        campaign: Campaign,
        credential: String,
    },
    Snapshot {
        campaign: Campaign,
    },
    Accepted {
        command_id: String,
        campaign: Campaign,
    },
    Error {
        command_id: Option<String>,
        error: AppError,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct RoomInfo {
    pub address: String,
    pub token: String,
    pub campaign_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct JoinRequest {
    pub address: String,
    pub token: String,
}
