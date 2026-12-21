//! Wire messages exchanged between room hosts and clients.
//!
//! Gameplay meaning lives in `pokeverse_core`; this crate only defines the
//! envelopes, handshake and compatibility constants that cross the network.
use pokeverse_core::model::{
    Action, AppError, Campaign, CharacterHistoryEntry, DiceAppearance, Event,
};
use pokeverse_core::tabletop::{LiveOp, TableOp, Tabletop};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Bump whenever anything exchanged over a room changes shape or meaning:
/// handshake, server messages, commands/actions or the campaign snapshot.
/// Rule changes bump the engine version instead. Peers must match exactly;
/// the application build version is informational only.
pub const PROTOCOL: u32 = 127;

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../apps/desktop/src/bindings/")]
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

/// A request on a room connection, answered only to its sender. Most requests
/// are reads; workspace puts persist separately from gameplay commands.
/// `request_id` matches the reply.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../apps/desktop/src/bindings/")]
pub struct RoomRead {
    pub request_id: String,
    pub read: ReadRequest,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
#[ts(export, export_to = "../../../apps/desktop/src/bindings/")]
pub enum ReadRequest {
    Workspace {
        request: WorkspaceRequest,
    },
    Portrait {
        trainer_id: String,
        version: u32,
    },
    /// Up to `limit` (1–200) history events before position `before`, the
    /// end when absent. Views carry only the most recent ones.
    History {
        #[serde(default)]
        before: Option<u32>,
        limit: u32,
    },
    /// Up to `limit` (1–100) entries of one character's history, newest
    /// first, before the cursor `before`. For its owner and the GM only:
    /// entries hold the whole sheet before and after each change.
    CharacterHistory {
        sheet_id: String,
        #[serde(default)]
        #[ts(type = "number | null")]
        before: Option<i64>,
        limit: u32,
    },
    /// The tabletop as this player sees it, answered with `Table`.
    Table,
}

/// A saved change to the campaign's tabletop, sent instead of a command.
/// Kept apart from commands: it never changes the campaign's revision or
/// history. Answered with `TableAccepted` or `TableFailed`; not retried
/// automatically after a disconnect.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../apps/desktop/src/bindings/")]
pub struct RoomTable {
    pub request_id: String,
    pub table: TableOp,
}

/// A momentary tabletop action (a drag, a ping), relayed to the players who
/// may see it and never saved or answered. Excess ones are dropped.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../apps/desktop/src/bindings/")]
pub struct RoomLive {
    pub live: LiveOp,
}

/// A tabletop image on the server: what an upload answers. Images are named
/// by the SHA-256 of their bytes and never change.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../apps/desktop/src/bindings/")]
pub struct ImageInfo {
    pub hash: String,
    /// MIME type: `image/png`, `image/jpeg` or `image/webp`.
    pub format: String,
    #[ts(type = "number")]
    pub size: u64,
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../apps/desktop/src/bindings/")]
pub struct ImageUsage {
    #[ts(type = "number")]
    pub used_bytes: u64,
    #[ts(type = "number")]
    pub limit_bytes: u64,
    #[ts(type = "number")]
    pub reclaimable_bytes: u64,
    pub unused: Vec<ImageInfo>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../apps/desktop/src/bindings/")]
pub struct ImageCleanup {
    pub removed: Vec<String>,
    #[ts(type = "number")]
    pub reclaimed_bytes: u64,
}

/// A workspace operation travels separately from gameplay revisions.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../apps/desktop/src/bindings/")]
pub struct WorkspaceRequest {
    pub operation: String,
    pub campaign_id: String,
    pub id: String,
    pub revision: u32,
    pub kind: String,
    pub title: String,
    pub body: String,
    pub archived: bool,
    pub operation_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../apps/desktop/src/bindings/")]
pub struct WorkspaceRecord {
    pub id: String,
    pub revision: u32,
    pub kind: String,
    pub title: String,
    pub body: String,
    pub archived: bool,
    pub author_id: String,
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
#[ts(export, export_to = "../../../apps/desktop/src/bindings/")]
pub struct Hello {
    pub player_id: String,
    /// A campaign's join token. Empty when `campaign_id` or `request` is set.
    #[serde(default)]
    pub token: String,
    /// On servers: reconnect to a campaign the device's account already
    /// belongs to, without its token.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub campaign_id: Option<String>,
    /// On servers this is the device credential, valid for every campaign of
    /// the account; desktop LAN rooms keep one credential per campaign.
    pub credential: Option<String>,
    /// On servers: an account request answered on this connection instead of
    /// joining a campaign. The server closes the connection after replying.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub request: Option<AccountRequest>,
    pub protocol: u32,
    #[serde(default)]
    pub build_version: String,
    pub catalog_hash: String,
    pub engine: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
#[ts(export, export_to = "../../../apps/desktop/src/bindings/")]
pub enum ServerMessage {
    WorkspaceResult {
        request_id: String,
        records: Vec<WorkspaceRecord>,
        #[serde(default)]
        recipient_ids: Vec<String>,
    },
    Portrait {
        request_id: String,
        rgba: String,
    },
    Welcome {
        campaign: Campaign,
        credential: String,
        /// The signed-in device; only servers with accounts send it. Its
        /// credential then signs in to every campaign of the account.
        #[serde(default)]
        device_id: Option<String>,
    },
    /// The complete campaign view. Sent when a patch would not be smaller.
    Snapshot {
        campaign: Campaign,
    },
    /// A full result for one command. Clients still raise it locally for the
    /// interface; the network now sends `Patch` plus `Acknowledged` instead.
    Accepted {
        command_id: String,
        campaign: Campaign,
    },
    Error {
        command_id: Option<String>,
        error: AppError,
    },
    /// RFC 6902 JSON Patch turning the view at `base_revision`, the last one
    /// sent on this connection, into the view at `revision`.
    Patch {
        base_revision: u32,
        revision: u32,
        // The interface only ever receives full campaigns, never patches.
        #[ts(type = "unknown")]
        patch: serde_json::Value,
    },
    /// The command was applied. Its effects reached this connection in an
    /// earlier `Patch` or `Snapshot` at `revision` or later.
    Acknowledged {
        command_id: String,
        revision: u32,
    },
    /// Reply to a `History` read: events from position `first_position`, of
    /// a history `total` events long.
    History {
        request_id: String,
        events: Vec<Event>,
        first_position: u32,
        total: u32,
    },
    /// Reply to a `CharacterHistory` read; `more` when older entries remain.
    CharacterHistory {
        request_id: String,
        sheet_id: String,
        entries: Vec<CharacterHistoryEntry>,
        more: bool,
    },
    /// A read that could not be answered.
    ReadFailed {
        request_id: String,
        error: AppError,
    },
    /// The tabletop as this player sees it: in reply to a `Table` read,
    /// after every saved change and when the GM changes.
    Table { view: Tabletop },
    /// A `RoomTable` change was saved at table revision `revision`; the new
    /// view was sent just before.
    TableAccepted { request_id: String, revision: u32 },
    /// A `RoomTable` change was refused.
    TableFailed { request_id: String, error: AppError },
    /// Another player's drag or ping.
    TableLive { actor_id: String, op: LiveOp },
    /// Reply to `Session` and `RevokeDevice`.
    Account {
        account: AccountView,
    },
    /// Reply to `CreatePairingCode`: give the code to the new device.
    PairingCode {
        code: String,
        #[ts(type = "number")]
        expires_at: i64,
    },
    /// Reply to `RedeemPairingCode`: this device now signs in as `player_id`.
    Paired {
        player_id: String,
        credential: String,
        account: AccountView,
    },
}

/// Account operations of a server, sent in [`Hello::request`].
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
#[ts(export, export_to = "../../../apps/desktop/src/bindings/")]
pub enum AccountRequest {
    /// The signed-in account with its campaigns and devices.
    Session,
    /// A one-time code that adds another device to this account. It replaces
    /// any earlier unused code and expires after ten minutes.
    CreatePairingCode,
    /// Adds this device to the account that created `code`. Needs no
    /// credential; the reply carries the new device credential.
    RedeemPairingCode { code: String, device_name: String },
    /// Signs out one of this account's devices and disconnects it at once.
    RevokeDevice { device_id: String },
    /// Sets the name the server shows for this account (up to 40
    /// characters); an empty name clears it.
    SetDisplayName { name: String },
}

/// Server administration for tools on the server machine: the CLI, or a
/// TUI, through the server's local admin socket (or in-process when the
/// server is stopped). Never accepted from a room connection. Every change
/// takes effect on the running server and is logged.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum AdminRequest {
    /// Campaigns, accounts and the latest log entries, changing nothing.
    Overview,
    /// Creates and starts hosting a campaign. Replies `Created`.
    CreateCampaign {
        name: String,
    },
    /// Issues a new join token; old tokens then admit existing members only.
    RotateToken {
        campaign_id: String,
    },
    /// Appoints a member as GM, recorded as a host command in the campaign.
    AssignGm {
        campaign_id: String,
        player_id: String,
    },
    /// Revokes a member's access and disconnects them from the campaign.
    RemoveMember {
        campaign_id: String,
        player_id: String,
    },
    GrantAdmin {
        player_id: String,
    },
    RevokeAdmin {
        player_id: String,
    },
    /// Signs out any device, including an account's last one.
    RevokeDevice {
        device_id: String,
    },
    /// A pairing code valid for 24 hours, for a player who lost every
    /// device. It replaces the account's unused pairing code.
    CreateRecoveryCode {
        player_id: String,
    },
    /// Writes a backup now, keeping the newest `keep` generated backups.
    /// Replies `Backup`.
    Backup {
        keep: u32,
    },
}

/// One request on the local admin socket: who is acting (recorded in the
/// administration log, such as `server-cli` or `server-tui`) and what.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AdminEnvelope {
    pub actor: String,
    pub request: AdminRequest,
}

/// The answer to an [`AdminEnvelope`].
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum AdminResponse {
    Ok { reply: AdminReply },
    Error { error: AppError },
}

/// The result of an [`AdminRequest`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum AdminReply {
    /// The server after the change (or unchanged, for `Overview`).
    Overview {
        overview: AdminOverview,
    },
    /// The campaign just created, now hosted.
    Created {
        campaign: AdminCampaign,
    },
    RecoveryCode {
        code: String,
        expires_at: i64,
    },
    /// Where the backup was written.
    Backup {
        path: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AdminOverview {
    /// The identity that hosts this server's campaigns (never a player).
    pub server_id: String,
    pub campaigns: Vec<AdminCampaign>,
    pub accounts: Vec<AdminAccount>,
    /// The latest entries, oldest first.
    pub log: Vec<AdminLogEntry>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AdminCampaign {
    pub id: String,
    pub name: String,
    /// The current join token: the invitation for new players.
    pub token: String,
    /// Older tokens that still admit existing members.
    pub retired_tokens: u32,
    /// `None` until a GM is appointed.
    pub gm_id: Option<String>,
    pub revision: u32,
    pub engine: String,
    /// False when this build cannot host the campaign's rules engine.
    pub hosted: bool,
    pub members: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AdminAccount {
    pub player_id: String,
    pub display_name: Option<String>,
    pub admin: bool,
    pub created_at: i64,
    pub disabled_at: Option<i64>,
    /// Campaign IDs the account belongs to.
    pub campaigns: Vec<String>,
    pub devices: Vec<DeviceView>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AdminLogEntry {
    pub at: i64,
    pub actor: String,
    pub action: String,
    pub target: String,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../apps/desktop/src/bindings/")]
pub struct AccountView {
    pub player_id: String,
    pub display_name: Option<String>,
    pub admin: bool,
    /// The device this reply was sent to.
    pub device_id: String,
    pub campaigns: Vec<AccountCampaign>,
    pub devices: Vec<DeviceView>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../apps/desktop/src/bindings/")]
pub struct AccountCampaign {
    pub id: String,
    pub name: String,
    pub gm: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../apps/desktop/src/bindings/")]
pub struct DeviceView {
    pub id: String,
    pub name: String,
    #[ts(type = "number")]
    pub created_at: i64,
    #[ts(type = "number | null")]
    pub last_seen_at: Option<i64>,
    #[ts(type = "number | null")]
    pub revoked_at: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../apps/desktop/src/bindings/")]
pub struct RoomInfo {
    pub address: String,
    pub token: String,
    pub campaign_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../apps/desktop/src/bindings/")]
pub struct JoinRequest {
    pub address: String,
    pub token: String,
}

/// A server this install is signed in to, and the player it acts as there.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../apps/desktop/src/bindings/")]
pub struct KnownServer {
    pub address: String,
    pub player_id: String,
}

/// Where a client's connection to its campaign stands, as the client
/// reports it to the interface (the `room-status` event). Not sent over
/// the network.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "state", rename_all = "snake_case")]
#[ts(export, export_to = "../../../apps/desktop/src/bindings/")]
pub enum ConnectionState {
    /// Joining or opening the campaign.
    Connecting,
    Connected,
    /// Lost the server; attempt `attempt` starts at `retry_at` (Unix
    /// milliseconds) unless "Try now" starts it sooner.
    Reconnecting {
        attempt: u32,
        #[ts(type = "number")]
        retry_at: u64,
    },
    /// Access ended (`revoked`, `removed`, `not_member`): the client stopped.
    Withdrawn {
        code: String,
    },
    /// The server runs another protocol, catalog or rules engine (`differs`
    /// names which): retrying cannot help, so the client waits for "Try now".
    Incompatible {
        differs: Vec<String>,
    },
}

/// The `room-status` event: the connection state, the server's or client's
/// explanation, and the campaigns whose saved views a withdrawal deleted.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../apps/desktop/src/bindings/")]
pub struct RoomStatus {
    #[serde(flatten)]
    pub state: ConnectionState,
    pub message: String,
    #[serde(default)]
    pub cleared: Vec<String>,
}

/// Message carrying the change from `previous` (the view last sent at
/// `base_revision`) to `next`: a patch when it is smaller than the full view,
/// otherwise a snapshot. Also returns `next` as JSON, the new `previous`.
pub fn update(
    previous: &serde_json::Value,
    base_revision: u32,
    next: &Campaign,
) -> (ServerMessage, serde_json::Value) {
    let snapshot = || ServerMessage::Snapshot {
        campaign: next.clone(),
    };
    let Ok(value) = serde_json::to_value(next) else {
        return (snapshot(), serde_json::Value::Null);
    };
    let patch = serde_json::Value::Array(diff(previous, &value));
    let smaller = match (serde_json::to_string(&patch), serde_json::to_string(&value)) {
        (Ok(patch), Ok(full)) => patch.len() < full.len(),
        _ => false,
    };
    let message = if smaller {
        ServerMessage::Patch {
            base_revision,
            revision: next.revision,
            patch,
        }
    } else {
        snapshot()
    };
    (message, value)
}

/// RFC 6902 operations turning `from` into `to`. Like a plain structural
/// diff, except that a list whose oldest entries were dropped and newest
/// appended (a capped history, such as battle rollback checkpoints) becomes
/// "remove the first k, add the new ones" instead of rewriting every entry.
pub fn diff(from: &serde_json::Value, to: &serde_json::Value) -> Vec<serde_json::Value> {
    let mut ops = vec![];
    diff_into(&mut String::new(), from, to, &mut ops);
    ops
}

fn diff_into(
    path: &mut String,
    from: &serde_json::Value,
    to: &serde_json::Value,
    ops: &mut Vec<serde_json::Value>,
) {
    use serde_json::{json, Value};
    if from == to {
        return;
    }
    match (from, to) {
        (Value::Object(old), Value::Object(new)) => {
            for (key, old_value) in old {
                let length = path.len();
                push_segment(path, key);
                match new.get(key) {
                    Some(new_value) => diff_into(path, old_value, new_value, ops),
                    None => ops.push(json!({"op": "remove", "path": path.as_str()})),
                }
                path.truncate(length);
            }
            for (key, new_value) in new {
                if !old.contains_key(key) {
                    let length = path.len();
                    push_segment(path, key);
                    ops.push(json!({"op": "add", "path": path.as_str(), "value": new_value}));
                    path.truncate(length);
                }
            }
        }
        (Value::Array(old), Value::Array(new)) => diff_array(path, old, new, ops),
        _ => ops.push(json!({"op": "replace", "path": path.as_str(), "value": to})),
    }
}

fn diff_array(
    path: &mut String,
    old: &[serde_json::Value],
    new: &[serde_json::Value],
    ops: &mut Vec<serde_json::Value>,
) {
    use serde_json::json;
    // A capped history drops its oldest entries: align the lists on the first
    // surviving entry, then diff the aligned pairs (the newest entry may also
    // have changed in place). Without such an entry, compare by position.
    // The bound keeps lists of repeated values from quadratic comparisons.
    let dropped = new
        .first()
        .and_then(|first| (1..old.len().min(MAX_DROPPED + 1)).find(|&k| old[k] == *first))
        .filter(|_| old.first() != new.first())
        .unwrap_or(0);
    let length = path.len();
    path.push_str("/0");
    for _ in 0..dropped {
        ops.push(json!({"op": "remove", "path": path.as_str()}));
    }
    path.truncate(length);
    let old = &old[dropped..];
    let common = old.len().min(new.len());
    for (index, (old_value, new_value)) in old.iter().zip(new).enumerate() {
        path.push_str(&format!("/{index}"));
        diff_into(path, old_value, new_value, ops);
        path.truncate(length);
    }
    for index in (common..old.len()).rev() {
        ops.push(json!({"op": "remove", "path": format!("{path}/{index}")}));
    }
    for value in &new[common..] {
        ops.push(json!({"op": "add", "path": format!("{path}/-"), "value": value}));
    }
}

const MAX_DROPPED: usize = 64;

/// Appends one RFC 6901 pointer segment.
fn push_segment(path: &mut String, key: &str) {
    path.push('/');
    path.push_str(&key.replace('~', "~0").replace('/', "~1"));
}

/// Applies a `Patch` message to the view it was computed from. Fails when
/// the base revision differs or the result is not the announced campaign;
/// the client should then resynchronize with a full snapshot.
pub fn apply(
    current: &Campaign,
    base_revision: u32,
    revision: u32,
    patch: &serde_json::Value,
) -> Result<Campaign, AppError> {
    let resync = |why: &str| AppError::new("resync", why.to_string());
    if current.revision != base_revision {
        return Err(resync("Update does not follow the local campaign revision"));
    }
    let operations: json_patch::Patch =
        serde_json::from_value(patch.clone()).map_err(|_| resync("Malformed campaign update"))?;
    let mut value = serde_json::to_value(current)?;
    json_patch::patch(&mut value, &operations)
        .map_err(|_| resync("Campaign update does not apply"))?;
    let next: Campaign = serde_json::from_value(value)?;
    if next.revision != revision {
        return Err(resync("Campaign update ended at an unexpected revision"));
    }
    Ok(next)
}

#[cfg(test)]
mod tests {
    use super::*;
    use pokeverse_core::model::Event;

    #[test]
    fn old_workspace_response_defaults_recipient_ids() {
        let message: ServerMessage = serde_json::from_str(
            r#"{"type":"workspace_result","request_id":"old","records":[]}"#,
        ).unwrap();
        assert!(matches!(message, ServerMessage::WorkspaceResult { recipient_ids, .. } if recipient_ids.is_empty()));
    }

    fn campaign() -> Campaign {
        Campaign::new("Delta".into(), "host".into(), "catalog".into())
    }

    #[test]
    fn appended_history_travels_as_a_small_patch_and_round_trips() {
        let mut before = campaign();
        for n in 0..200 {
            before.events.push(Event {
                trainer_roll: None,
                sequence: n,
                command_id: format!("command-{n}"),
                actor_id: "player".into(),
                description: "A long-ago roll with a fairly descriptive history line".into(),
                dice: vec![1, 2, 3, 4, 5, 6],
                dice_appearance: None,
            });
        }
        before.revision = 200;
        let mut after = before.clone();
        after.revision = 201;
        after.events.push(Event {
            trainer_roll: None,
            sequence: 201,
            command_id: "command-201".into(),
            actor_id: "player".into(),
            description: "Fresh roll".into(),
            dice: vec![6],
            dice_appearance: None,
        });
        let (message, value) = update(&serde_json::to_value(&before).unwrap(), 200, &after);
        assert_eq!(value, serde_json::to_value(&after).unwrap());
        let ServerMessage::Patch {
            base_revision,
            revision,
            patch,
        } = &message
        else {
            panic!("expected a patch, got {message:?}");
        };
        let patch_size = serde_json::to_string(&message).unwrap().len();
        let full_size = serde_json::to_string(&after).unwrap().len();
        assert!(patch_size * 20 < full_size, "{patch_size} vs {full_size}");
        let rebuilt = apply(&before, *base_revision, *revision, patch).unwrap();
        assert_eq!(
            serde_json::to_value(&rebuilt).unwrap(),
            serde_json::to_value(&after).unwrap()
        );
    }

    #[test]
    fn diffs_rebuild_the_target_and_shifted_histories_stay_small() {
        use serde_json::json;
        let checkpoint =
            |n: u32| json!({"n": n, "battle": {"log": vec!["a long checkpoint line"; 40]}});
        let cases = [
            (
                json!({"a": 1, "b": [1, 2]}),
                json!({"a": 2, "b": [1, 2, 3], "c": null}),
            ),
            (
                json!({"k/with~chars": 1}),
                json!({"k/with~chars": 2, "x": {"y": [1]}}),
            ),
            (json!([1, 2, 3, 4]), json!([3, 4, 5])),
            (json!([1, 2, 3]), json!([1, 2])),
            (json!([1, 2, 3]), json!([9, 1, 2, 3])),
            (json!([1, 2, 3]), json!([])),
            (json!([]), json!([1])),
            (json!([[1, 2], {"a": [1]}]), json!([[1, 3], {"a": [1, 2]}])),
            (json!({"a": [1, 1, 1]}), json!({"a": [1, 1]})),
            (json!([5, 1, 2]), json!([1, 2, 3, 4])),
            (json!([5, 6, 1]), json!([1, 7])),
            (json!([1, 2]), json!([2, 2, 2])),
            (json!("scalar"), json!({"now": "object"})),
        ];
        for (from, to) in cases {
            let mut rebuilt = from.clone();
            let operations: json_patch::Patch =
                serde_json::from_value(serde_json::Value::Array(diff(&from, &to))).unwrap();
            json_patch::patch(&mut rebuilt, &operations).unwrap();
            assert_eq!(rebuilt, to, "{from} -> {to}");
        }
        // A capped list of 20 checkpoints that drops its oldest entry.
        let before = json!({"undo": (0..20).map(checkpoint).collect::<Vec<_>>()});
        let after = json!({"undo": (1..21).map(checkpoint).collect::<Vec<_>>()});
        let ops = diff(&before, &after);
        assert_eq!(ops.len(), 2, "{ops:?}");
        let mut touched = after.clone();
        touched["undo"][18]["battle"]["log"][0] = json!("edited in place");
        let touched_ops = diff(&before, &touched);
        assert_eq!(touched_ops.len(), 3, "{touched_ops:?}");
        let mut rebuilt = before.clone();
        let operations: json_patch::Patch =
            serde_json::from_value(serde_json::Value::Array(touched_ops)).unwrap();
        json_patch::patch(&mut rebuilt, &operations).unwrap();
        assert_eq!(rebuilt, touched);
        assert_eq!(ops[0], json!({"op": "remove", "path": "/undo/0"}));
        let mut rebuilt = before.clone();
        let operations: json_patch::Patch =
            serde_json::from_value(serde_json::Value::Array(ops)).unwrap();
        json_patch::patch(&mut rebuilt, &operations).unwrap();
        assert_eq!(rebuilt, after);
    }

    #[test]
    fn a_patch_larger_than_the_view_becomes_a_snapshot() {
        let before = serde_json::json!({"unrelated": "document"});
        let next = campaign();
        assert!(matches!(
            update(&before, 0, &next).0,
            ServerMessage::Snapshot { .. }
        ));
    }

    #[test]
    fn mismatched_or_broken_updates_ask_for_a_resync() {
        let current = campaign();
        let mut next = current.clone();
        next.revision = 1;
        next.name = "Renamed".into();
        let (ServerMessage::Patch { patch, .. }, _) =
            update(&serde_json::to_value(&current).unwrap(), 0, &next)
        else {
            panic!("expected a patch");
        };
        for error in [
            apply(&current, 7, 1, &patch),
            apply(&current, 0, 2, &patch),
            apply(
                &current,
                0,
                1,
                &serde_json::json!([{"op": "remove", "path": "/missing"}]),
            ),
            apply(&current, 0, 1, &serde_json::json!({"not": "a patch"})),
        ] {
            assert_eq!(error.err().unwrap().code, "resync");
        }
        assert_eq!(apply(&current, 0, 1, &patch).unwrap().name, "Renamed");
    }
}
