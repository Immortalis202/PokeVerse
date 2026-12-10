use axum::{
    extract::{
        ws::{Message, WebSocket, WebSocketUpgrade},
        ConnectInfo, State,
    },
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    routing::get,
    Router,
};
use futures_util::{SinkExt, StreamExt};
use pokeverse_core::{battle, catalog::Catalog, model::*, store::Store};
use pokeverse_protocol::*;
use rand::Rng;
use rusqlite::{params, OptionalExtension};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    net::{IpAddr, SocketAddr},
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};
use tokio::sync::{broadcast, mpsc, oneshot};
use tokio_tungstenite::{connect_async, tungstenite::Message as ClientMessage};

pub type Notify = Arc<dyn Fn(&str, serde_json::Value) + Send + Sync>;
pub type SharedStore = Arc<Mutex<Store>>;
pub fn lock<T>(m: &Mutex<T>) -> Result<std::sync::MutexGuard<'_, T>> {
    m.lock().map_err(|_| {
        AppError::new(
            "internal",
            "State lock unavailable; restart the application",
        )
    })
}
pub(crate) fn hash(s: &str) -> String {
    format!("{:x}", Sha256::digest(s.as_bytes()))
}

pub struct Host {
    // No wire/API switch: deterministic rolls exist only in Rust test builds.
    #[cfg(test)]
    pub(crate) test_roll: Mutex<Option<(String, Vec<u8>)>>,
    pub store: SharedStore,
    pub catalog: Arc<Catalog>,
    pub campaign_id: String,
    pub token: String,
    pub changes: broadcast::Sender<Campaign>,
    pub notify: Notify,
    pub connected: Mutex<HashSet<String>>,
    pub shutdown: tokio::sync::watch::Sender<bool>,
    /// Headless servers also keep accounts and devices for their members.
    pub accounts: bool,
}
impl Host {
    pub fn members(&self) -> Result<Vec<String>> {
        let store = lock(&self.store)?;
        let mut members = vec![store.player_id.clone()];
        let mut query = store
            .campaigns
            .prepare("SELECT player_id FROM members WHERE campaign_id=?1 ORDER BY player_id")?;
        for member in query.query_map([&self.campaign_id], |row| row.get::<_, String>(0))? {
            members.push(member?);
        }
        Ok(members)
    }
    pub fn snapshot(&self) -> Result<Campaign> {
        lock(&self.store)?
            .campaign(&self.campaign_id)?
            .ok_or_else(|| AppError::new("missing", "Campaign not found"))
    }
    pub fn apply(&self, actor: &str, cmd: &Command) -> Result<Campaign> {
        self.apply_with_appearance(actor, cmd, None)
    }
    pub fn apply_with_appearance(
        &self,
        actor: &str,
        cmd: &Command,
        appearance: Option<&DiceAppearance>,
    ) -> Result<Campaign> {
        let mut store = lock(&self.store)?;
        let current = store
            .campaign(&self.campaign_id)?
            .ok_or_else(|| AppError::new("missing", "Campaign not found"))?;
        if cmd.id.is_empty() || cmd.id.len() > 100 {
            return Err(AppError::new("validation", "Invalid command ID"));
        }
        let receipt = store
            .campaigns
            .query_row(
                "SELECT actor_id FROM receipts WHERE campaign_id=?1 AND id=?2",
                params![self.campaign_id, cmd.id],
                |r| r.get::<_, String>(0),
            )
            .optional()?;
        if let Some(owner) = receipt {
            if owner != actor {
                return Err(AppError::new(
                    "ownership",
                    "Command ID belongs to another player",
                ));
            }
            return Ok(current);
        }
        if let Some(style) = appearance {
            if style.design != "classic"
                || style.color.len() != 7
                || !style.color.starts_with('#')
                || !style.color.as_bytes()[1..]
                    .iter()
                    .all(u8::is_ascii_hexdigit)
            {
                return Err(AppError::new("validation", "Invalid dice appearance"));
            }
        }
        if current.revision != cmd.expected_revision {
            return Err(AppError::new(
                "stale",
                "Campaign changed; review the latest state before retrying",
            ));
        }
        if let Action::AssignGm { player_id } = &cmd.action {
            if actor != current.host_id() {
                return Err(AppError::new(
                    "permission",
                    "Only the host can choose the GM",
                ));
            }
            let known = player_id == current.host_id()
                || store.campaigns.query_row(
                    "SELECT EXISTS(SELECT 1 FROM members WHERE campaign_id=?1 AND player_id=?2)",
                    params![current.id, player_id],
                    |r| r.get::<_, bool>(0),
                )?;
            if !known {
                return Err(AppError::new(
                    "validation",
                    "The GM must be the host or an authenticated room member",
                ));
            }
        }
        if current.catalog_hash != self.catalog.hash
            && !matches!(
                cmd.action,
                Action::AdoptCatalog
                    | Action::AssignGm { .. }
                    | Action::EndBattle
                    | Action::CancelDamage { .. }
                    | Action::CancelTraining { .. }
                    | Action::ApproveWorkflow { accept: false, .. }
            )
        {
            return Err(AppError::new("catalog_adoption","The appointed GM must adopt the installed catalog in Training encounters before shared changes"));
        }
        pokeverse_core::combat::information::authorize(&current, actor, &cmd.action)?;
        let count = pokeverse_core::rules::dice_count(&current, &cmd.action, &self.catalog)?;
        if count > pokeverse_core::combat::sequencing::roll_limit(&current, &cmd.action) {
            return Err(AppError::new(
                "validation",
                "Dice exceed the validated action/ability roll limit",
            ));
        }
        let dice: Vec<u8> = (0..count)
            .map(|_| rand::rng().random_range(1..=6))
            .collect();
        #[cfg(test)]
        let dice = match lock(&self.test_roll)?.take() {
            Some((command_id, faces)) => {
                if command_id != cmd.id
                    || faces.len() != count as usize
                    || faces.iter().any(|face| !(1..=6).contains(face))
                {
                    return Err(AppError::new(
                        "test_dice",
                        "Scripted roll does not match this command",
                    ));
                }
                faces
            }
            None => dice,
        };
        let (mut next, description) =
            battle::transition(&current, actor, &cmd.action, dice.clone(), &self.catalog)?;
        next.revision = current
            .revision
            .checked_add(1)
            .ok_or_else(|| AppError::new("limit", "Campaign revision exhausted"))?;
        next.events.push(Event {
            sequence: next.revision,
            command_id: cmd.id.clone(),
            actor_id: actor.into(),
            description,
            dice,
            dice_appearance: appearance.cloned(),
        });
        let tx = store.campaigns.transaction()?;
        tx.execute(
            "UPDATE campaigns SET data=?2 WHERE id=?1",
            params![next.id, serde_json::to_string(&next)?],
        )?;
        tx.execute(
            "INSERT INTO receipts VALUES (?1,?2,?3)",
            params![next.id, cmd.id, actor],
        )?;
        tx.commit()?;
        tracing::info!(campaign = %next.id, revision = next.revision, actor, command = %cmd.id, "command accepted");
        let viewer = store.player_id.clone();
        drop(store);
        let _ = self.changes.send(next.clone());
        (self.notify)(
            "room-message",
            serde_json::to_value(ServerMessage::Snapshot {
                campaign: pokeverse_core::privacy::for_player(&next, &viewer),
            })?,
        );
        Ok(next)
    }
    /// `enroll` is false for retired join tokens: they still admit existing
    /// members (whose saved token predates a rotation) but nobody new.
    /// Admits `hello` to this campaign, enrolling a new member when `enroll`
    /// allows it. Returns the credential to save and, on servers with
    /// accounts, the signed-in device.
    fn authenticate(
        &self,
        hello: &Hello,
        enroll: bool,
        max_members: usize,
    ) -> Result<(String, Option<String>)> {
        check_compatible(hello, &self.catalog)?;
        if uuid::Uuid::parse_str(&hello.player_id).is_err() {
            return Err(AppError::new(
                "authentication",
                "Invalid room token or player identity",
            ));
        }
        let mut store = lock(&self.store)?;
        if hello.player_id == store.player_id {
            return Err(AppError::new(
                "authentication",
                "The host identity cannot join as a remote player",
            ));
        }
        if self.accounts {
            return self.authenticate_device(&mut store, hello, enroll, max_members);
        }
        let existing = store
            .campaigns
            .query_row(
                "SELECT credential_hash FROM members WHERE campaign_id=?1 AND player_id=?2",
                params![self.campaign_id, hello.player_id],
                |r| r.get::<_, String>(0),
            )
            .optional()?;
        let credential = if let Some(expected) = existing {
            let supplied = hello.credential.as_deref().ok_or_else(|| {
                AppError::new(
                    "authentication",
                    "This identity needs its saved reconnect credential",
                )
            })?;
            if hash(supplied) != expected {
                return Err(AppError::new(
                    "authentication",
                    "Invalid reconnect credential",
                ));
            }
            supplied.into()
        } else {
            self.check_enrollment(&store, enroll, max_members)?;
            let credential = format!("{}{}", id(), id());
            store.campaigns.execute(
                "INSERT INTO members VALUES (?1,?2,?3)",
                params![self.campaign_id, hello.player_id, hash(&credential)],
            )?;
            credential
        };
        Ok((credential, None))
    }

    /// Server sign-in: the device credential proves the account, and the
    /// account's membership (or a join token) admits it to this campaign.
    fn authenticate_device(
        &self,
        store: &mut Store,
        hello: &Hello,
        enroll: bool,
        max_members: usize,
    ) -> Result<(String, Option<String>)> {
        let Some(credential) = hello.credential.clone() else {
            // Without this check anyone who learned a player ID and a join
            // token could add a device to that player's account.
            if crate::accounts::has_account(&store.campaigns, &hello.player_id)? {
                return Err(AppError::new(
                    "authentication",
                    "This identity needs its saved device credential",
                ));
            }
            self.check_enrollment(store, enroll, max_members)?;
            let credential = format!("{}{}", id(), id());
            // Membership, account and device are created together or not at all.
            let tx = store.campaigns.transaction()?;
            tx.execute(
                "INSERT INTO members VALUES (?1,?2,?3)",
                params![self.campaign_id, hello.player_id, hash(&credential)],
            )?;
            crate::accounts::record_enrollment(
                &tx,
                &hello.player_id,
                &hash(&credential),
                &self.campaign_id,
            )?;
            tx.commit()?;
            let device_id =
                crate::accounts::sign_in(&store.campaigns, &hello.player_id, &credential)?;
            return Ok((credential, Some(device_id)));
        };
        let device_id = crate::accounts::sign_in(&store.campaigns, &hello.player_id, &credential)?;
        let member: bool = store.campaigns.query_row(
            "SELECT EXISTS(SELECT 1 FROM members WHERE campaign_id=?1 AND player_id=?2)",
            params![self.campaign_id, hello.player_id],
            |r| r.get(0),
        )?;
        if !member {
            // A valid device is not guessing, so this refusal is not counted.
            if !enroll {
                return Err(AppError::new(
                    "not_member",
                    "This account is not a member of that campaign; ask its GM for the current join token",
                ));
            }
            // A signed-in account joins another campaign without a new device.
            self.check_enrollment(store, enroll, max_members)?;
            store.campaigns.execute(
                "INSERT INTO members VALUES (?1,?2,?3)",
                params![self.campaign_id, hello.player_id, hash(&credential)],
            )?;
        }
        Ok((credential, Some(device_id)))
    }

    fn check_enrollment(&self, store: &Store, enroll: bool, max_members: usize) -> Result<()> {
        if !enroll {
            return Err(AppError::new(
                "authentication",
                "This join token was replaced; ask the GM for the current one",
            ));
        }
        let members: i64 = store.campaigns.query_row(
            "SELECT count(*) FROM members WHERE campaign_id=?1",
            [&self.campaign_id],
            |r| r.get(0),
        )?;
        if usize::try_from(members).unwrap_or(usize::MAX) >= max_members {
            return Err(AppError::new(
                "campaign_full",
                "This campaign has reached its member limit",
            ));
        }
        Ok(())
    }
}
pub struct Hosting {
    pub host: Arc<Host>,
    pub info: RoomInfo,
    pub stop: Option<oneshot::Sender<()>>,
}
pub async fn start(
    store: SharedStore,
    catalog: Arc<Catalog>,
    campaign_id: String,
    port: u16,
    notify: Notify,
) -> Result<Hosting> {
    start_bound(store, catalog, campaign_id, port, notify, "0.0.0.0").await
}
#[cfg(test)]
pub(crate) async fn start_loopback(
    store: SharedStore,
    catalog: Arc<Catalog>,
    campaign_id: String,
    notify: Notify,
) -> Result<Hosting> {
    start_bound(store, catalog, campaign_id, 0, notify, "127.0.0.1").await
}
async fn start_bound(
    store: SharedStore,
    catalog: Arc<Catalog>,
    campaign_id: String,
    port: u16,
    notify: Notify,
    bind: &str,
) -> Result<Hosting> {
    let listener = tokio::net::TcpListener::bind((bind, port)).await?;
    let host = open_host(store, catalog.clone(), campaign_id.clone(), notify, false)?;
    let rooms = Arc::new(Rooms::new(catalog));
    rooms.insert(host.clone())?;
    let served = serve(listener, rooms)?;
    Ok(Hosting {
        info: RoomInfo {
            address: format!("ws://<host-ip>:{}/room", served.address.port()),
            token: host.token.clone(),
            campaign_id,
        },
        host,
        stop: Some(served.stop),
    })
}

/// Returns the persistent join token of a campaign, creating it on first use.
pub fn room_token(store: &Store, campaign_id: &str) -> Result<String> {
    let existing = store
        .campaigns
        .query_row(
            "SELECT token FROM room_tokens WHERE campaign_id=?1",
            [campaign_id],
            |r| r.get::<_, String>(0),
        )
        .optional()?;
    let token = existing.unwrap_or_else(id);
    store.campaigns.execute(
        "INSERT OR IGNORE INTO room_tokens VALUES (?1,?2)",
        params![campaign_id, token],
    )?;
    Ok(token)
}

/// Builds the authority for one stored campaign without binding a listener.
/// `accounts` is true only for headless servers, whose store has the
/// [`crate::accounts`] tables.
pub fn open_host(
    store: SharedStore,
    catalog: Arc<Catalog>,
    campaign_id: String,
    notify: Notify,
    accounts: bool,
) -> Result<Arc<Host>> {
    let token = room_token(&*lock(&store)?, &campaign_id)?;
    let (changes, _) = broadcast::channel(64);
    let (shutdown, _) = tokio::sync::watch::channel(false);
    let host = Arc::new(Host {
        #[cfg(test)]
        test_roll: Mutex::new(None),
        store,
        catalog,
        campaign_id,
        token,
        changes,
        notify,
        connected: Mutex::new(HashSet::new()),
        shutdown,
        accounts,
    });
    host.snapshot()?;
    Ok(host)
}

/// Connection limits for a listener. Defaults suit both desktop LAN hosting
/// and a server behind an internet-facing reverse proxy.
#[derive(Debug, Clone)]
pub struct Policy {
    /// Peers whose `X-Forwarded-For` header names the real client.
    pub trusted_proxies: Vec<IpAddr>,
    pub handshake_timeout: Duration,
    pub max_pending_handshakes: usize,
    pub max_connections_per_address: usize,
    /// Failed handshakes (bad token, credential or message) before an
    /// address is refused for the rest of `failure_window`.
    pub max_failures: u32,
    pub failure_window: Duration,
    /// Distinct players a campaign admits over its lifetime.
    pub max_members: usize,
    pub command_burst: u32,
    pub commands_per_second: u32,
}
impl Default for Policy {
    fn default() -> Self {
        Self {
            trusted_proxies: vec![],
            handshake_timeout: Duration::from_secs(5),
            max_pending_handshakes: 64,
            max_connections_per_address: 24,
            max_failures: 10,
            failure_window: Duration::from_secs(600),
            max_members: 32,
            command_burst: 20,
            commands_per_second: 5,
        }
    }
}

struct Route {
    host: Arc<Host>,
    enroll: bool,
}
#[derive(Default)]
struct Gate {
    pending: usize,
    per_address: HashMap<IpAddr, usize>,
    failures: HashMap<IpAddr, (u32, Instant)>,
}

/// Campaign hosts reachable through one listener, addressed by room token.
pub struct Rooms {
    catalog: Arc<Catalog>,
    policy: Policy,
    routes: Mutex<HashMap<String, Route>>,
    gate: Mutex<Gate>,
    /// Accounts and administration; `None` for desktop LAN rooms.
    server: Option<ServerSide>,
    /// Access just withdrawn; the affected connections close at once.
    kicks: broadcast::Sender<Kick>,
}
struct ServerSide {
    authority: crate::admin::Authority,
    /// Passed to campaigns created while the server runs.
    notify: Notify,
}
#[derive(Debug, Clone)]
enum Kick {
    Device(String),
    Member {
        campaign_id: String,
        player_id: String,
    },
}
impl Rooms {
    pub fn new(catalog: Arc<Catalog>) -> Self {
        Self::with_policy(catalog, Policy::default())
    }
    pub fn with_policy(catalog: Arc<Catalog>, policy: Policy) -> Self {
        Self {
            catalog,
            policy,
            routes: Mutex::new(HashMap::new()),
            gate: Mutex::new(Gate::default()),
            server: None,
            kicks: broadcast::channel(64).0,
        }
    }
    /// Enables accounts, administration and campaign IDs as routes.
    /// `authority.store` must be the one every hosted campaign uses, with
    /// the [`crate::accounts`] tables; `notify` goes to campaigns created
    /// remotely.
    pub fn with_server(mut self, authority: crate::admin::Authority, notify: Notify) -> Self {
        self.server = Some(ServerSide { authority, notify });
        self
    }
    fn store(&self) -> Result<&SharedStore> {
        Ok(&self
            .server
            .as_ref()
            .ok_or_else(unsupported)?
            .authority
            .store)
    }
    pub fn policy(&self) -> &Policy {
        &self.policy
    }
    pub fn insert(&self, host: Arc<Host>) -> Result<()> {
        if host.catalog.hash != self.catalog.hash {
            return Err(AppError::new(
                "version",
                "Every hosted campaign must use the listener's catalog",
            ));
        }
        let mut routes = lock(&self.routes)?;
        if routes
            .values()
            .any(|r| r.enroll && r.host.campaign_id == host.campaign_id)
        {
            return Err(AppError::new("session", "Campaign is already hosted"));
        }
        routes.insert(host.token.clone(), Route { host, enroll: true });
        Ok(())
    }
    /// Keeps a replaced join token working for existing members only.
    pub fn insert_retired(&self, host: Arc<Host>, token: String) -> Result<()> {
        let mut routes = lock(&self.routes)?;
        if token == host.token || routes.contains_key(&token) {
            return Err(AppError::new("session", "Token is already routed"));
        }
        routes.insert(
            token,
            Route {
                host,
                enroll: false,
            },
        );
        Ok(())
    }
    fn route(&self, token: &str) -> Option<(Arc<Host>, bool)> {
        let routes = self.routes.lock().ok()?;
        routes.get(token).map(|r| (r.host.clone(), r.enroll))
    }
    /// Where a handshake goes: its join token, or on servers the campaign ID,
    /// which admits existing members only.
    fn route_hello(&self, hello: &Hello) -> Option<(Arc<Host>, bool)> {
        match (&hello.campaign_id, self.server.is_some()) {
            (Some(campaign_id), true) if hello.token.is_empty() => self
                .hosts()
                .into_iter()
                .find(|host| host.campaign_id == *campaign_id)
                .map(|host| (host, false)),
            _ if hello.token.is_empty() => None,
            _ => self.route(&hello.token),
        }
    }
    /// Signs a device out and closes its open connections.
    pub fn revoke_device(&self, actor: &str, owner: Option<&str>, device_id: &str) -> Result<()> {
        crate::accounts::revoke_device(
            &mut lock(self.store()?)?.campaigns,
            actor,
            owner,
            device_id,
        )?;
        let _ = self.kicks.send(Kick::Device(device_id.into()));
        Ok(())
    }
    /// The live host of a campaign, if this server hosts it.
    fn hosted(&self, campaign_id: &str) -> Option<Arc<Host>> {
        self.hosts()
            .into_iter()
            .find(|host| host.campaign_id == campaign_id)
    }
    /// Makes `token` the campaign's join token; the current one keeps
    /// admitting existing members only.
    fn reroute(&self, campaign_id: &str, token: String) -> Result<()> {
        let mut routes = lock(&self.routes)?;
        let mut host = None;
        for route in routes.values_mut() {
            if route.enroll && route.host.campaign_id == campaign_id {
                route.enroll = false;
                host = Some(route.host.clone());
            }
        }
        if let Some(host) = host {
            routes.insert(token, Route { host, enroll: true });
        }
        Ok(())
    }
    /// Why a connection of `player_id`'s device to `campaign_id` must close,
    /// checked in the store when kick notices were missed.
    fn withdrawn(
        &self,
        device_id: &str,
        campaign_id: &str,
        player_id: &str,
    ) -> Option<(&'static str, &'static str)> {
        let check = || -> Result<Option<(&'static str, &'static str)>> {
            let store = lock(self.store()?)?;
            if crate::accounts::device_revoked(&store.campaigns, device_id)? {
                return Ok(Some(SIGNED_OUT));
            }
            let member: bool = store.campaigns.query_row(
                "SELECT EXISTS(SELECT 1 FROM members WHERE campaign_id=?1 AND player_id=?2)",
                params![campaign_id, player_id],
                |r| r.get(0),
            )?;
            Ok((!member).then_some(REMOVED))
        };
        check().unwrap_or(Some(SIGNED_OUT))
    }
    /// Server administration with live effects, recorded as `actor`. Room
    /// connections never reach this: only tools on the server machine may
    /// call it, and they decide who is allowed to.
    pub fn administer(&self, actor: &str, request: &AdminRequest) -> Result<AdminReply> {
        use crate::accounts;
        let server = self.server.as_ref().ok_or_else(unsupported)?;
        let authority = &server.authority;
        let store = &authority.store;
        match request {
            AdminRequest::Overview => {}
            AdminRequest::CreateCampaign { name } => {
                let hosted = authority.create_campaign(actor, name)?;
                let host = open_host(
                    store.clone(),
                    authority.catalog.clone(),
                    hosted.campaign.id.clone(),
                    server.notify.clone(),
                    true,
                )?;
                self.insert(host)?;
                tracing::info!(campaign = %hosted.campaign.id, name = %hosted.campaign.name, "hosting campaign");
            }
            AdminRequest::RotateToken { campaign_id } => {
                let (token, _) = authority.rotate_token(actor, campaign_id)?;
                self.reroute(campaign_id, token)?;
            }
            AdminRequest::AssignGm {
                campaign_id,
                player_id,
            } => {
                authority.campaign(campaign_id)?;
                let host = self.hosted(campaign_id).ok_or_else(|| {
                    AppError::new("version", "This server cannot host that campaign")
                })?;
                authority.assign_gm(actor, &host, player_id)?;
            }
            AdminRequest::RemoveMember {
                campaign_id,
                player_id,
            } => {
                authority.remove_member(actor, campaign_id, player_id)?;
                let _ = self.kicks.send(Kick::Member {
                    campaign_id: campaign_id.clone(),
                    player_id: player_id.clone(),
                });
            }
            AdminRequest::GrantAdmin { player_id } => {
                accounts::grant_admin(&mut lock(store)?.campaigns, actor, player_id)?
            }
            AdminRequest::RevokeAdmin { player_id } => {
                let mut store = lock(store)?;
                if accounts::is_admin(&store.campaigns, player_id)?
                    && accounts::admin_count(&store.campaigns)? <= 1
                {
                    return Err(AppError::new(
                        "validation",
                        "Keep at least one server administrator; grant another first",
                    ));
                }
                accounts::revoke_admin(&mut store.campaigns, actor, player_id)?;
            }
            AdminRequest::RevokeDevice { device_id } => {
                self.revoke_device(actor, None, device_id)?
            }
            AdminRequest::CreateRecoveryCode { player_id } => {
                let (code, expires_at) =
                    accounts::create_recovery_code(&mut lock(store)?.campaigns, actor, player_id)?;
                tracing::info!(actor, player = %player_id, "recovery code issued");
                return Ok(AdminReply::RecoveryCode { code, expires_at });
            }
        }
        if !matches!(request, AdminRequest::Overview) {
            tracing::info!(actor, ?request, "administration");
        }
        let mut overview = authority.overview(50)?;
        for campaign in &mut overview.campaigns {
            campaign.hosted = self.hosted(&campaign.id).is_some();
        }
        Ok(AdminReply::Overview { overview })
    }
    /// Answers an account request on a server with accounts.
    fn account(&self, hello: &Hello, request: &AccountRequest) -> Result<ServerMessage> {
        let store = self.store()?;
        if let AccountRequest::RedeemPairingCode { code, device_name } = request {
            let mut store = lock(store)?;
            let paired =
                crate::accounts::redeem_pairing_code(&mut store.campaigns, code, device_name)?;
            tracing::info!(player = %paired.player_id, device = %paired.device_id, "device paired");
            return Ok(ServerMessage::Paired {
                account: crate::accounts::view(
                    &store.campaigns,
                    &paired.player_id,
                    &paired.device_id,
                )?,
                player_id: paired.player_id,
                credential: paired.credential,
            });
        }
        let credential = hello.credential.as_deref().ok_or_else(|| {
            AppError::new(
                "authentication",
                "Sign in with this device's saved credential",
            )
        })?;
        // The server's own identity has no account, so it cannot sign in here.
        let device_id =
            crate::accounts::sign_in(&lock(store)?.campaigns, &hello.player_id, credential)?;
        match request {
            AccountRequest::Session => {}
            AccountRequest::CreatePairingCode => {
                let (code, expires_at) = crate::accounts::create_pairing_code(
                    &mut lock(store)?.campaigns,
                    &hello.player_id,
                )?;
                return Ok(ServerMessage::PairingCode { code, expires_at });
            }
            AccountRequest::SetDisplayName { name } => {
                crate::accounts::set_display_name(&lock(store)?.campaigns, &hello.player_id, name)?;
            }
            AccountRequest::RevokeDevice { device_id: target } => {
                self.revoke_device(&hello.player_id, Some(&hello.player_id), target)?;
                tracing::info!(player = %hello.player_id, device = %target, "device revoked");
            }
            AccountRequest::RedeemPairingCode { .. } => unreachable!("handled above"),
        }
        Ok(ServerMessage::Account {
            account: crate::accounts::view(&lock(store)?.campaigns, &hello.player_id, &device_id)?,
        })
    }
    pub fn get(&self, token: &str) -> Option<Arc<Host>> {
        self.route(token).map(|(host, _)| host)
    }
    pub fn hosts(&self) -> Vec<Arc<Host>> {
        self.routes
            .lock()
            .map(|routes| {
                routes
                    .values()
                    .filter(|r| r.enroll)
                    .map(|r| r.host.clone())
                    .collect()
            })
            .unwrap_or_default()
    }
    /// Closes every connected socket; the listener keeps running until stopped.
    pub fn disconnect_all(&self) {
        for host in self.hosts() {
            let _ = host.shutdown.send(true);
        }
    }
    fn admit(self: &Arc<Self>, address: IpAddr) -> Result<Ticket> {
        let mut gate = lock(&self.gate)?;
        if let Some((count, since)) = gate.failures.get(&address).copied() {
            if since.elapsed() >= self.policy.failure_window {
                gate.failures.remove(&address);
            } else if count >= self.policy.max_failures {
                return Err(AppError::new(
                    "rate_limited",
                    "Too many failed attempts from this address; try again later",
                ));
            }
        }
        if gate.pending >= self.policy.max_pending_handshakes
            || gate.per_address.get(&address).copied().unwrap_or(0)
                >= self.policy.max_connections_per_address
        {
            return Err(AppError::new(
                "rate_limited",
                "Too many connections; try again shortly",
            ));
        }
        gate.pending += 1;
        *gate.per_address.entry(address).or_default() += 1;
        Ok(Ticket {
            rooms: self.clone(),
            address,
            pending: true,
        })
    }
    fn record_failure(&self, address: IpAddr) {
        let Ok(mut gate) = self.gate.lock() else {
            return;
        };
        let window = self.policy.failure_window;
        if gate.failures.len() > 4096 {
            gate.failures
                .retain(|_, (_, since)| since.elapsed() < window);
        }
        let entry = gate.failures.entry(address).or_insert((0, Instant::now()));
        if entry.1.elapsed() >= window {
            *entry = (0, Instant::now());
        }
        entry.0 += 1;
    }
}

/// The client's address: the peer itself, or the address a trusted reverse
/// proxy appended to `X-Forwarded-For`.
pub fn client_address(policy: &Policy, peer: SocketAddr, headers: &HeaderMap) -> IpAddr {
    if !policy.trusted_proxies.contains(&peer.ip()) {
        return peer.ip();
    }
    headers
        .get_all("x-forwarded-for")
        .iter()
        .filter_map(|value| value.to_str().ok())
        .flat_map(|value| value.split(','))
        .filter_map(|part| part.trim().parse::<IpAddr>().ok())
        .next_back()
        .unwrap_or(peer.ip())
}

/// One admitted connection's share of the listener limits; released on drop.
struct Ticket {
    rooms: Arc<Rooms>,
    address: IpAddr,
    pending: bool,
}
impl Ticket {
    fn handshake_done(&mut self) {
        if std::mem::take(&mut self.pending) {
            if let Ok(mut gate) = self.rooms.gate.lock() {
                gate.pending -= 1;
            }
        }
    }
}
impl Drop for Ticket {
    fn drop(&mut self) {
        self.handshake_done();
        if let Ok(mut gate) = self.rooms.gate.lock() {
            if let Some(count) = gate.per_address.get_mut(&self.address) {
                *count -= 1;
                if *count == 0 {
                    gate.per_address.remove(&self.address);
                }
            }
        }
    }
}

/// Token bucket limiting how fast one connection may submit commands.
struct Bucket {
    tokens: f64,
    burst: f64,
    rate: f64,
    last: Instant,
}
impl Bucket {
    fn new(policy: &Policy) -> Self {
        Self {
            tokens: policy.command_burst as f64,
            burst: policy.command_burst as f64,
            rate: policy.commands_per_second as f64,
            last: Instant::now(),
        }
    }
    fn take(&mut self) -> bool {
        let now = Instant::now();
        self.tokens =
            (self.tokens + now.duration_since(self.last).as_secs_f64() * self.rate).min(self.burst);
        self.last = now;
        if self.tokens >= 1.0 {
            self.tokens -= 1.0;
            true
        } else {
            false
        }
    }
}

pub struct Served {
    pub address: std::net::SocketAddr,
    pub stop: oneshot::Sender<()>,
    pub task: tokio::task::JoinHandle<()>,
}
/// Serves `/room` for every campaign in `rooms` until `stop` fires.
pub fn serve(listener: tokio::net::TcpListener, rooms: Arc<Rooms>) -> Result<Served> {
    let address = listener.local_addr()?;
    let router = Router::new().route("/room", get(upgrade)).with_state(rooms);
    let (stop, stopped) = oneshot::channel();
    let task = tokio::spawn(async move {
        let _ = axum::serve(
            listener,
            router.into_make_service_with_connect_info::<SocketAddr>(),
        )
        .with_graceful_shutdown(async {
            let _ = stopped.await;
        })
        .await;
    });
    Ok(Served {
        address,
        stop,
        task,
    })
}

const SIGNED_OUT: (&str, &str) = ("revoked", "This device was signed out");
const REMOVED: (&str, &str) = ("removed", "You were removed from this campaign");

fn unsupported() -> AppError {
    AppError::new(
        "unsupported",
        "Accounts need a PokeVerse server; this room is hosted from a desktop app",
    )
}

/// Clients interoperate when they speak the same protocol, use the same
/// catalog and run the same rules engine. The application build is only
/// informational, so interface-only releases need no coordinated upgrade.
fn check_compatible(hello: &Hello, catalog: &Catalog) -> Result<()> {
    if hello.protocol != PROTOCOL || hello.catalog_hash != catalog.hash || hello.engine != ENGINE {
        return Err(AppError::new(
            "version",
            "Protocol, catalog, or rules-engine mismatch; install a compatible build",
        ));
    }
    Ok(())
}

/// Engines this build can host; historical campaigns keep their own engine.
pub const HOSTABLE_ENGINES: &[&str] = &[
    ENGINE,
    SCENE_OPS_ENGINE,
    ITEM_OPS_ENGINE,
    FIELD_OPS_ENGINE,
    TRIGGER_OPS_ENGINE,
    DELAYED_OPS_ENGINE,
    ALLIED_OPS_ENGINE,
    INITIATIVE_OPS_ENGINE,
    CONDITION_OPS_ENGINE,
    DAMAGE_OPS_ENGINE,
    TYPE_OPS_ENGINE,
    STAT_OPS_ENGINE,
    JUDGMENT_ENGINE,
    METRONOME_ENGINE,
    HOLD_HANDS_ENGINE,
    ORDER_UP_ENGINE,
    CRASH_MOVES_ENGINE,
    ELECTRIFY_ENGINE,
    NORMAL_ELECTRIC_ENGINE,
    MAGNET_RISE_ENGINE,
    MAGIC_POWDER_ENGINE,
    EXPLOSION_MOVES_ENGINE,
    FALSE_SWIPE_ENGINE,
    FICKLE_BEAM_ENGINE,
    TELEKINESIS_MOVES_ENGINE,
    DETECTION_MOVES_ENGINE,
    STAT_RESET_MOVES_ENGINE,
    SHELTER_ENGINE,
    DRAGON_CHEER_ENGINE,
    LASER_FOCUS_ENGINE,
    CHARGE_MOVE_ENGINE,
    SELF_AUXILIARY_MOVES_ENGINE,
    TAR_SHOT_ENGINE,
    SPORT_FIELDS_ENGINE,
    AURA_WHEEL_ENGINE,
    FIRST_IMPRESSION_ENGINE,
    TERRAIN_REACTION_ENGINE,
    SPIDER_WEB_ENGINE,
    BATTLEFIELD_SUPPORT_ENGINE,
    PARTNER_MOVES_ENGINE,
    EXISTING_MOVE_COMPLETION_ENGINE,
    RANGE_IMMUNITY_MOVES_ENGINE,
    BYPASS_ATTACKS_ENGINE,
    MOVE_HISTORY_ENGINE,
    MOVE_RESTRICTIONS_ENGINE,
    COST_STAT_MOVES_ENGINE,
    CONTEXT_DAMAGE_MOVES_ENGINE,
    FIELD_CLEANSE_MOVES_ENGINE,
    STACK_STAT_MOVES_ENGINE,
    ACCURACY_LOSS_MOVES_ENGINE,
    DAMAGE_RULE_ATTACKS_ENGINE,
    SUPPORT_STAT_MOVES_ENGINE,
    REMAINING_STAT_ATTACKS_ENGINE,
    ORDINARY_ATTACKS_ENGINE,
    ONGOING_EXCEPTIONS_ENGINE,
    ONGOING_MOVES_ENGINE,
    BASIC_BLOCK_ENGINE,
    ENTRY_HAZARDS_ENGINE,
    DAMAGING_STATS_ENGINE,
    BATTLEFIELD_REVIEW_ENGINE,
    CURE_PROTECTION_ENGINE,
    RECURRING_STATUS_ENGINE,
    COMPOUND_STATUS_ENGINE,
    CHANCE_STATUS_ENGINE,
    DIRECT_STATUS_ENGINE,
    WILL_ENGINE,
    SPITE_ENGINE,
    STATUS_ENGINE,
    IDENTITY_ENGINE,
    ENVIRONMENT_ENGINE,
    GROUP_RULES_ENGINE,
    ITEM_COMPLETION_ENGINE,
    INTERACTION_ENGINE,
    STANDALONE_ENGINE,
    INFORMATION_ENGINE,
    FORM_ENGINE,
    ITEM_ENGINE,
    EVENT_ENGINE,
    LEGACY_ENGINE,
];
pub fn check_hostable(campaign: &Campaign, player_id: &str) -> Result<()> {
    if campaign.host_id() != player_id || !HOSTABLE_ENGINES.contains(&campaign.engine.as_str()) {
        return Err(AppError::new(
            "version",
            "Only the campaign host can host this campaign with a supported rules engine",
        ));
    }
    Ok(())
}
async fn upgrade(
    State(rooms): State<Arc<Rooms>>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    ws: WebSocketUpgrade,
) -> Response {
    let address = client_address(&rooms.policy, peer, &headers);
    match rooms.admit(address) {
        Ok(ticket) => ws
            .max_message_size(512 * 1024)
            .on_upgrade(move |socket| serve_socket(rooms, socket, ticket))
            .into_response(),
        Err(e) => {
            tracing::warn!(%address, code = %e.code, "connection refused");
            (StatusCode::TOO_MANY_REQUESTS, e.message).into_response()
        }
    }
}
/// Closes the connection gracefully: sends a close frame, then reads until
/// the peer's arrives (at most two seconds). Dropping a socket that still
/// has unread client data makes the kernel reset the connection, and the
/// client then loses the messages sent just before, such as why it was
/// disconnected.
async fn close(socket: &mut WebSocket) {
    if socket.send(Message::Close(None)).await.is_err() {
        return;
    }
    let _ = tokio::time::timeout(Duration::from_secs(2), async {
        while let Some(Ok(message)) = socket.recv().await {
            if matches!(message, Message::Close(_)) {
                break;
            }
        }
    })
    .await;
}
async fn send(socket: &mut WebSocket, msg: ServerMessage) -> bool {
    socket
        .send(Message::Text(
            serde_json::to_string(&msg).unwrap_or_default().into(),
        ))
        .await
        .is_ok()
}
async fn serve_socket(rooms: Arc<Rooms>, mut socket: WebSocket, mut ticket: Ticket) {
    let address = ticket.address;
    let hello = match tokio::time::timeout(rooms.policy.handshake_timeout, socket.recv()).await {
        Ok(Some(Ok(Message::Text(t)))) => serde_json::from_str::<Hello>(&t)
            .map_err(|_| AppError::new("format", "Expected room handshake")),
        Ok(_) => return,
        Err(_) => Err(AppError::new("timeout", "No room handshake received")),
    };
    // Outdated builds, full rooms and signed-out devices are honest
    // mistakes; count the rest towards the address lockout.
    let refuse = |e: &AppError| {
        if matches!(e.code.as_str(), "authentication" | "format" | "timeout") {
            rooms.record_failure(address);
        }
        tracing::warn!(%address, code = %e.code, "room handshake refused: {}", e.message);
    };
    // Compatibility is reported before the token so mismatched builds learn why.
    let hello = hello.and_then(|hello| {
        check_compatible(&hello, &rooms.catalog)?;
        Ok(hello)
    });
    if let Some((hello, request)) = hello
        .as_ref()
        .ok()
        .and_then(|h| Some((h, h.request.as_ref()?)))
    {
        // An account request is answered, then the connection closes.
        let reply = rooms.account(hello, request).unwrap_or_else(|e| {
            refuse(&e);
            ServerMessage::Error {
                command_id: None,
                error: e,
            }
        });
        send(&mut socket, reply).await;
        close(&mut socket).await;
        return;
    }
    let admitted = hello.and_then(|hello| {
        let (host, enroll) = rooms.route_hello(&hello).ok_or_else(|| {
            AppError::new("authentication", "Invalid room token or player identity")
        })?;
        let (credential, device_id) =
            host.authenticate(&hello, enroll, rooms.policy.max_members)?;
        Ok((hello, host, credential, device_id))
    });
    let (hello, host, credential, device_id) = match admitted {
        Ok(admitted) => admitted,
        Err(e) => {
            refuse(&e);
            send(
                &mut socket,
                ServerMessage::Error {
                    command_id: None,
                    error: e,
                },
            )
            .await;
            return;
        }
    };
    ticket.handshake_done();
    let admitted = {
        let Ok(mut connected) = host.connected.lock() else {
            return;
        };
        connected.len() < 8 && connected.insert(hello.player_id.clone())
    };
    if !admitted {
        send(
            &mut socket,
            ServerMessage::Error {
                command_id: None,
                error: AppError::new("room_full", "Room full or player already connected"),
            },
        )
        .await;
        return;
    }
    tracing::info!(%address, campaign = %host.campaign_id, player = %hello.player_id, device = device_id.as_deref().unwrap_or("-"), build = %hello.build_version, "player connected");
    // Subscribe before snapshot so no committed update can fall between the two.
    let mut changes = host.changes.subscribe();
    let mut shutdown = host.shutdown.subscribe();
    let mut kicks = rooms.kicks.subscribe();
    let mut delivered = None;
    if let Ok(c) = host.snapshot() {
        let view = pokeverse_core::privacy::for_player(&c, &hello.player_id);
        delivered = Delivered::of(&view);
        if !send(
            &mut socket,
            ServerMessage::Welcome {
                campaign: view,
                credential,
                device_id: device_id.clone(),
            },
        )
        .await
        {
            if let Ok(mut set) = host.connected.lock() {
                set.remove(&hello.player_id);
            }
            return;
        }
    }
    let mut bucket = Bucket::new(&rooms.policy);
    let mut heartbeat = tokio::time::interval(Duration::from_secs(20));
    let mut last_seen = std::time::Instant::now();
    // Closed gracefully after the player's slot is released, so a waiting
    // reconnect is not refused while the close handshake runs.
    let mut farewell = false;
    loop {
        tokio::select! {
            _=shutdown.changed()=>{farewell=true;break;},
            kick=kicks.recv(), if device_id.is_some()=>{
                let device=device_id.as_deref().unwrap_or_default();
                let reason=match kick {
                    Ok(Kick::Device(id)) if id==device=>Some(SIGNED_OUT),
                    Ok(Kick::Member{campaign_id,player_id}) if campaign_id==host.campaign_id && player_id==hello.player_id=>Some(REMOVED),
                    Ok(_)|Err(broadcast::error::RecvError::Closed)=>None,
                    // Missed notices: ask the store instead.
                    Err(broadcast::error::RecvError::Lagged(_))=>rooms.withdrawn(device,&host.campaign_id,&hello.player_id),
                };
                if let Some((code,message))=reason {
                    send(&mut socket,ServerMessage::Error{command_id:None,error:AppError::new(code,message)}).await;
                    farewell=true;
                    break;
                }
            },
            message=socket.recv()=>match message {
                Some(Ok(Message::Text(text)))=>{
                    last_seen=std::time::Instant::now();
                    let msg=match serde_json::from_str::<RoomCommand>(&text) {
                        Ok(cmd) if !bucket.take()=>ServerMessage::Error{command_id:Some(cmd.command.id.clone()),error:AppError::new("rate_limited","Too many commands; wait a moment, then retry the same command ID")},
                        Ok(cmd)=>match host.apply_with_appearance(&hello.player_id,&cmd.command,cmd.dice_appearance.as_ref()) {
                            Ok(c)=>{
                                // The result travels as an update first, then a small acknowledgement.
                                let view=pokeverse_core::privacy::for_player(&c,&hello.player_id);
                                if let Some(update)=Delivered::next(&mut delivered,&view) {
                                    if !send(&mut socket,update).await {break;}
                                }
                                ServerMessage::Acknowledged{command_id:cmd.command.id.clone(),revision:c.revision}
                            },
                            Err(e)=>ServerMessage::Error{command_id:Some(cmd.command.id.clone()),error:e}
                        },
                        Err(_)=>ServerMessage::Error{command_id:None,error:AppError::new("format","Malformed command")}
                    };
                    if !send(&mut socket,msg).await {break;}
                },
                Some(Ok(Message::Pong(_)))|Some(Ok(Message::Ping(_)))=>{last_seen=std::time::Instant::now();},
                Some(Ok(Message::Close(_)))|None|Some(Err(_))=>break,
                _=>{}
            },
            update=changes.recv()=>{
                let c=match update {Ok(c)=>Ok(c),Err(broadcast::error::RecvError::Lagged(_))=>host.snapshot(),Err(_)=>break};
                if let Ok(c)=c {
                    let view=pokeverse_core::privacy::for_player(&c,&hello.player_id);
                    if let Some(update)=Delivered::next(&mut delivered,&view) {
                        if !send(&mut socket,update).await {break;}
                    }
                }
            },
            _=heartbeat.tick()=>{
                if last_seen.elapsed()>Duration::from_secs(65) || socket.send(Message::Ping(vec![].into())).await.is_err() {break;}
            }
        }
    }
    if let Ok(mut connected) = host.connected.lock() {
        connected.remove(&hello.player_id);
    };
    tracing::info!(campaign = %host.campaign_id, player = %hello.player_id, "player disconnected");
    if farewell {
        close(&mut socket).await;
    }
}

/// The privacy-filtered campaign view a connection last received, the base
/// for its next patch.
struct Delivered {
    revision: u32,
    view: serde_json::Value,
}
impl Delivered {
    fn of(view: &Campaign) -> Option<Self> {
        Some(Self {
            revision: view.revision,
            view: serde_json::to_value(view).ok()?,
        })
    }
    /// The message bringing the connection to `view`, or `None` when it
    /// already has that revision (for example its own command's broadcast).
    fn next(delivered: &mut Option<Self>, view: &Campaign) -> Option<ServerMessage> {
        match delivered.as_ref() {
            Some(last) if view.revision <= last.revision => None,
            Some(last) => {
                let (message, value) = pokeverse_protocol::update(&last.view, last.revision, view);
                *delivered = Some(Self {
                    revision: view.revision,
                    view: value,
                });
                Some(message)
            }
            None => {
                *delivered = Self::of(view);
                Some(ServerMessage::Snapshot {
                    campaign: view.clone(),
                })
            }
        }
    }
}

#[derive(Clone)]
pub struct CommandSender(mpsc::Sender<(RoomCommand, oneshot::Sender<Result<Campaign>>)>);

impl CommandSender {
    pub async fn send(
        &self,
        (command, reply): (impl Into<RoomCommand>, oneshot::Sender<Result<Campaign>>),
    ) -> std::result::Result<
        (),
        mpsc::error::SendError<(RoomCommand, oneshot::Sender<Result<Campaign>>)>,
    > {
        self.0.send((command.into(), reply)).await
    }
}

pub struct Remote {
    pub sender: CommandSender,
    pub task: tokio::task::JoinHandle<()>,
}
/// Joins a campaign with its join token (an invitation, or a desktop LAN
/// room's token).
pub async fn join(
    store: SharedStore,
    catalog: Arc<Catalog>,
    request: JoinRequest,
    notify: Notify,
) -> Result<(Remote, Campaign)> {
    connect_room(store, catalog, request, None, notify).await
}

/// Opens a campaign the account signed in at `address` already belongs to,
/// without a token.
pub async fn open(
    store: SharedStore,
    catalog: Arc<Catalog>,
    address: String,
    campaign_id: String,
    notify: Notify,
) -> Result<(Remote, Campaign)> {
    if server_session(&*lock(&store)?, &address)?.is_none() {
        return Err(signed_out());
    }
    let request = JoinRequest {
        address,
        token: String::new(),
    };
    connect_room(store, catalog, request, Some(campaign_id), notify).await
}

fn signed_out() -> AppError {
    AppError::new(
        "signed_out",
        "Join a campaign on this server or pair this device first",
    )
}

async fn connect_room(
    store: SharedStore,
    catalog: Arc<Catalog>,
    request: JoinRequest,
    campaign_id: Option<String>,
    notify: Notify,
) -> Result<(Remote, Campaign)> {
    check_join_address(&request.address)?;
    // Pin ring for wss:// joins. rustls 0.23.48 deprecates it only for lacking
    // post-quantum key exchange; aws-lc-rs adds that but needs native build
    // tools that the Windows packaging machine has not been checked for.
    #[allow(deprecated)]
    let _ = rustls::crypto::ring::default_provider().install_default();
    let player_id = lock(&store)?.player_id.clone();
    let credentials: Vec<(String, String)> = {
        let s = lock(&store)?;
        let mut q = s
            .library
            .prepare("SELECT campaign_id,credential FROM credentials")?;
        let rows = q
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        rows
    };
    // The persistent room token identifies the campaign even if its LAN/VPN address changes.
    let previous = lock(&store)?
        .library
        .query_row(
            "SELECT value FROM metadata WHERE key=?1",
            [format!("room-token:{}", hash(&request.token))],
            |r| r.get::<_, String>(0),
        )
        .optional()?;
    let credential = previous.and_then(|cid| {
        credentials
            .iter()
            .find(|(id, _)| *id == cid)
            .map(|(_, c)| c.clone())
    });
    // A server's device sign-in covers all of the account's campaigns and
    // may belong to another identity than this install's (after pairing).
    let session = server_session(&*lock(&store)?, &request.address)?;
    let (player_id, credential) = match session {
        Some(session) => (session.player_id, Some(session.credential)),
        None => (player_id, credential),
    };
    let mut hello = Hello {
        player_id,
        token: request.token.clone(),
        campaign_id,
        credential,
        request: None,
        protocol: PROTOCOL,
        build_version: env!("CARGO_PKG_VERSION").into(),
        catalog_hash: catalog.hash.clone(),
        engine: ENGINE.into(),
    };
    let (mut socket, campaign, new_credential, device_id) =
        connect(&request.address, &hello).await?;
    hello.credential = Some(new_credential.clone());
    {
        let s = lock(&store)?;
        s.cache_campaign(&campaign)?;
        if device_id.is_some() {
            save_server_session(
                &s,
                &request.address,
                &ServerSession {
                    player_id: hello.player_id.clone(),
                    credential: new_credential.clone(),
                },
            )?;
        }
        s.library.execute("INSERT INTO credentials VALUES (?1,?2) ON CONFLICT(campaign_id) DO UPDATE SET credential=excluded.credential",params![campaign.id,new_credential])?;
        if !request.token.is_empty() {
            s.library.execute("INSERT INTO metadata VALUES (?1,?2) ON CONFLICT(key) DO UPDATE SET value=excluded.value",params![format!("room-token:{}",hash(&request.token)),campaign.id])?;
        }
        // Who this install is in the campaign: its own identity, or after
        // pairing the account's. Cached views are filtered for that player.
        s.library.execute("INSERT INTO metadata VALUES (?1,?2) ON CONFLICT(key) DO UPDATE SET value=excluded.value",params![format!("{CAMPAIGN_PLAYER}{}",campaign.id),hello.player_id])?;
    }
    let (sender, mut receiver) =
        mpsc::channel::<(RoomCommand, oneshot::Sender<Result<Campaign>>)>(32);
    let mut current = campaign.clone();
    let task = tokio::spawn(async move {
        // `current` is the view this client holds; server patches apply to it.
        let mut pending = BTreeMap::<String, oneshot::Sender<Result<Campaign>>>::new();
        let mut heartbeat = tokio::time::interval(Duration::from_secs(20));
        let mut last_seen = std::time::Instant::now();
        // Set when the server withdraws access (the close follows): then
        // reconnecting would only undo a removal or fail.
        let mut withdrawn: Option<AppError> = None;
        loop {
            let disconnected = tokio::select! {
                request=receiver.recv()=>match request {
                    Some((cmd,response))=>{
                        let text=serde_json::to_string(&cmd).unwrap_or_default();
                        match pending.entry(cmd.command.id.clone()) {
                            std::collections::btree_map::Entry::Occupied(_)=>{let _=response.send(Err(AppError::new("pending","This command is already pending")));false},
                            std::collections::btree_map::Entry::Vacant(entry)=>{entry.insert(response);socket.send(ClientMessage::Text(text.into())).await.is_err()}
                        }
                    },None=>break
                },
                incoming=socket.next()=>match incoming {
                    Some(Ok(ClientMessage::Text(text)))=>{
                        last_seen=std::time::Instant::now();
                        match serde_json::from_str::<ServerMessage>(&text) {
                            // Out of step with the server: reconnect for a full view.
                            Ok(message)=>{
                                                if let ServerMessage::Error{command_id:None,error}=&message {
                                    if matches!(error.code.as_str(),"removed"|"revoked") {withdrawn=Some(error.clone());}
                                }
                                !receive(message,&mut current,&mut pending,&store,&notify)
                            },
                            Err(_)=>false
                        }
                    },
                    Some(Ok(ClientMessage::Ping(data)))=>{last_seen=std::time::Instant::now();socket.send(ClientMessage::Pong(data)).await.is_err()},
                    Some(Ok(ClientMessage::Pong(_)))=>{last_seen=std::time::Instant::now();false},
                    Some(Ok(ClientMessage::Close(_)))|None|Some(Err(_))=>true,
                    _=>false
                },
                _=heartbeat.tick()=>last_seen.elapsed()>Duration::from_secs(65) || socket.send(ClientMessage::Ping(vec![].into())).await.is_err()
            };
            if disconnected {
                for (_, p) in std::mem::take(&mut pending) {
                    let _=p.send(Err(AppError::new("disconnected","Room disconnected; state retained. Retry the same command ID after reconnect.")));
                }
                if let Some(error) = withdrawn.take() {
                    notify(
                        "room-status",
                        serde_json::json!({"connected":false,"message":error.message,"code":error.code}),
                    );
                    return;
                }
                notify(
                    "room-status",
                    serde_json::json!({"connected":false,"message":"Host unavailable; battle paused. Reconnecting…"}),
                );
                let mut delay = 2;
                loop {
                    tokio::time::sleep(Duration::from_secs(delay)).await;
                    match connect(&request.address, &hello).await {
                        Ok((new_socket, campaign, _, _)) => {
                            if let Err(e) = lock(&store).and_then(|s| s.cache_campaign(&campaign)) {
                                pokeverse_core::diagnostics::record(&e.code);
                            }
                            current = campaign.clone();
                            socket = new_socket;
                            last_seen = std::time::Instant::now();
                            notify(
                                "room-message",
                                serde_json::to_value(ServerMessage::Snapshot { campaign })
                                    .unwrap_or_default(),
                            );
                            notify(
                                "room-status",
                                serde_json::json!({"connected":true,"message":"Reconnected"}),
                            );
                            break;
                        }
                        Err(e) => {
                            // A signed-out device or a removed member cannot
                            // get back in by retrying; the code tells the
                            // interface that reconnecting stopped.
                            let ended = matches!(e.code.as_str(), "revoked" | "not_member");
                            notify(
                                "room-status",
                                if ended {
                                    serde_json::json!({"connected":false,"message":e.message,"code":e.code})
                                } else {
                                    serde_json::json!({"connected":false,"message":e.message})
                                },
                            );
                            if ended {
                                return;
                            }
                            delay = (delay * 2).min(30);
                        }
                    }
                }
            }
        }
    });
    Ok((
        Remote {
            sender: CommandSender(sender),
            task,
        },
        campaign,
    ))
}
/// `wss://` reaches servers anywhere; plain `ws://` is accepted only for
/// local-network hosts, so tokens and credentials never cross the internet
/// unencrypted.
pub fn check_join_address(address: &str) -> Result<()> {
    let refuse = || {
        AppError::new(
            "address",
            "Use wss://your-server/room for internet servers, or ws://host-ip:port/room on your local network",
        )
    };
    let (secure, rest) = if let Some(rest) = address.strip_prefix("wss://") {
        (true, rest)
    } else if let Some(rest) = address.strip_prefix("ws://") {
        (false, rest)
    } else {
        return Err(refuse());
    };
    let authority = rest.split('/').next().unwrap_or_default();
    if !address.ends_with("/room") || authority.is_empty() || authority.contains('@') {
        return Err(refuse());
    }
    if secure {
        return Ok(());
    }
    let host = match authority.strip_prefix('[') {
        Some(v6) => v6.split(']').next().unwrap_or_default(),
        None => authority
            .rsplit_once(':')
            .map_or(authority, |(host, _)| host),
    }
    .to_ascii_lowercase();
    let local = match host.parse::<IpAddr>() {
        Ok(IpAddr::V4(ip)) => {
            ip.is_loopback()
                || ip.is_private()
                || ip.is_link_local()
                // Carrier-grade NAT range used by overlay VPNs such as Tailscale.
                || (ip.octets()[0] == 100 && (64..128).contains(&ip.octets()[1]))
        }
        Ok(IpAddr::V6(ip)) => {
            ip.is_loopback()
                || (ip.segments()[0] & 0xfe00) == 0xfc00
                || (ip.segments()[0] & 0xffc0) == 0xfe80
        }
        Err(_) => {
            host == "localhost"
                || !host.contains('.')
                || [".local", ".lan", ".home.arpa", ".internal"]
                    .iter()
                    .any(|suffix| host.ends_with(suffix))
        }
    };
    if local {
        Ok(())
    } else {
        Err(AppError::new(
            "address",
            "Internet servers need wss:// (encrypted); plain ws:// is only for your local network",
        ))
    }
}

type Pending = BTreeMap<String, oneshot::Sender<Result<Campaign>>>;

/// Applies one server message to the client's view, settles pending commands
/// and forwards a full-campaign message to the interface, which never sees
/// patches. Returns false when the client must resynchronize.
fn receive(
    message: ServerMessage,
    current: &mut Campaign,
    pending: &mut Pending,
    store: &SharedStore,
    notify: &Notify,
) -> bool {
    let local = match message {
        ServerMessage::Patch {
            base_revision,
            revision,
            patch,
        } => match pokeverse_protocol::apply(current, base_revision, revision, &patch) {
            Ok(next) => {
                *current = next;
                ServerMessage::Snapshot {
                    campaign: current.clone(),
                }
            }
            Err(e) => {
                tracing::warn!(code = %e.code, "campaign update out of step: {}", e.message);
                return false;
            }
        },
        ServerMessage::Snapshot { campaign } => {
            *current = campaign;
            ServerMessage::Snapshot {
                campaign: current.clone(),
            }
        }
        ServerMessage::Accepted {
            command_id,
            campaign,
        } => {
            *current = campaign;
            if let Some(reply) = pending.remove(&command_id) {
                let _ = reply.send(Ok(current.clone()));
            }
            ServerMessage::Accepted {
                command_id,
                campaign: current.clone(),
            }
        }
        ServerMessage::Acknowledged {
            command_id,
            revision,
        } => {
            // The server sends a command's effects before acknowledging it.
            if current.revision < revision {
                return false;
            }
            if let Some(reply) = pending.remove(&command_id) {
                let _ = reply.send(Ok(current.clone()));
            }
            ServerMessage::Accepted {
                command_id,
                campaign: current.clone(),
            }
        }
        ServerMessage::Error {
            command_id: Some(command_id),
            error,
        } => {
            if let Some(reply) = pending.remove(&command_id) {
                let _ = reply.send(Err(error.clone()));
            }
            ServerMessage::Error {
                command_id: Some(command_id),
                error,
            }
        }
        other => other,
    };
    if matches!(
        local,
        ServerMessage::Snapshot { .. } | ServerMessage::Accepted { .. }
    ) {
        if let Err(e) = lock(store).and_then(|s| s.cache_campaign(current)) {
            pokeverse_core::diagnostics::record(&e.code);
        }
    }
    if let Ok(value) = serde_json::to_value(local) {
        notify("room-message", value);
    }
    true
}

type Socket =
    tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>;
/// Sends `hello` and returns the server's first reply; an `Error` reply
/// becomes `Err`.
async fn handshake(address: &str, hello: &Hello) -> Result<(Socket, ServerMessage)> {
    tokio::time::timeout(Duration::from_secs(10), async {
        let (mut socket, _) = connect_async(address)
            .await
            .map_err(|e| AppError::new("connection", e.to_string()))?;
        socket
            .send(ClientMessage::Text(serde_json::to_string(hello)?.into()))
            .await
            .map_err(|e| AppError::new("connection", e.to_string()))?;
        match socket.next().await {
            Some(Ok(ClientMessage::Text(text))) => {
                match serde_json::from_str::<ServerMessage>(&text)? {
                    ServerMessage::Error { error, .. } => Err(error),
                    reply => Ok((socket, reply)),
                }
            }
            _ => Err(AppError::new("connection", "Host closed the handshake")),
        }
    })
    .await
    .map_err(|_| AppError::new("timeout", "Host did not respond within 10 seconds"))?
}

async fn connect(
    address: &str,
    hello: &Hello,
) -> Result<(Socket, Campaign, String, Option<String>)> {
    match handshake(address, hello).await? {
        (
            socket,
            ServerMessage::Welcome {
                campaign,
                credential,
                device_id,
            },
        ) => Ok((socket, campaign, credential, device_id)),
        _ => Err(AppError::new("format", "Unexpected handshake response")),
    }
}

/// How this install signs in to one server: the account's identity and this
/// device's credential. Kept per server address in the library metadata.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
struct ServerSession {
    player_id: String,
    credential: String,
}
fn server_session_key(address: &str) -> String {
    format!("server-session:{address}")
}
fn server_session(store: &Store, address: &str) -> Result<Option<ServerSession>> {
    let text = store
        .library
        .query_row(
            "SELECT value FROM metadata WHERE key=?1",
            [server_session_key(address)],
            |r| r.get::<_, String>(0),
        )
        .optional()?;
    Ok(text.and_then(|t| serde_json::from_str(&t).ok()))
}
fn save_server_session(store: &Store, address: &str, session: &ServerSession) -> Result<()> {
    store.library.execute(
        "INSERT INTO metadata VALUES (?1,?2) ON CONFLICT(key) DO UPDATE SET value=excluded.value",
        params![server_session_key(address), serde_json::to_string(session)?],
    )?;
    Ok(())
}

const CAMPAIGN_PLAYER: &str = "campaign-player:";

/// The player this install acts as in each campaign it has joined, by
/// campaign ID. Campaigns it hosts or never joined are absent: there it is
/// its own identity.
pub fn campaign_players(store: &Store) -> Result<BTreeMap<String, String>> {
    let mut query = store
        .library
        .prepare("SELECT key,value FROM metadata WHERE key LIKE 'campaign-player:%'")?;
    let rows = query
        .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    Ok(rows
        .into_iter()
        .filter_map(|(key, player)| Some((key.strip_prefix(CAMPAIGN_PLAYER)?.to_owned(), player)))
        .collect())
}

/// Servers this install is signed in to, by address.
pub fn known_servers(store: &Store) -> Result<Vec<KnownServer>> {
    let mut query = store
        .library
        .prepare("SELECT key,value FROM metadata WHERE key LIKE 'server-session:%' ORDER BY key")?;
    let rows = query
        .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    Ok(rows
        .into_iter()
        .filter_map(|(key, value)| {
            let session: ServerSession = serde_json::from_str(&value).ok()?;
            Some(KnownServer {
                address: key.strip_prefix("server-session:")?.to_owned(),
                player_id: session.player_id,
            })
        })
        .collect())
}

/// Deletes this install's sign-in for `address`. The device stays valid on
/// the server until revoked there.
pub fn forget_server(store: &Store, address: &str) -> Result<()> {
    store.library.execute(
        "DELETE FROM metadata WHERE key=?1",
        [server_session_key(address)],
    )?;
    Ok(())
}

/// Sends one account request to the server at `address`, signed in with
/// this install's saved device session. Redeeming a pairing code needs no
/// session and replaces it with the paired account's.
pub async fn account(
    store: &SharedStore,
    catalog: &Catalog,
    address: &str,
    request: AccountRequest,
) -> Result<ServerMessage> {
    check_join_address(address)?;
    #[allow(deprecated)]
    let _ = rustls::crypto::ring::default_provider().install_default();
    let (player_id, credential) = {
        let s = lock(store)?;
        match (server_session(&s, address)?, &request) {
            (_, AccountRequest::RedeemPairingCode { .. }) => (s.player_id.clone(), None),
            (Some(session), _) => (session.player_id, Some(session.credential)),
            (None, _) => return Err(signed_out()),
        }
    };
    let hello = Hello {
        player_id,
        token: String::new(),
        campaign_id: None,
        credential,
        request: Some(request),
        protocol: PROTOCOL,
        build_version: env!("CARGO_PKG_VERSION").into(),
        catalog_hash: catalog.hash.clone(),
        engine: ENGINE.into(),
    };
    let (mut socket, reply) = handshake(address, &hello).await?;
    let _ = socket.close(None).await;
    if let ServerMessage::Paired {
        player_id,
        credential,
        ..
    } = &reply
    {
        save_server_session(
            &*lock(store)?,
            address,
            &ServerSession {
                player_id: player_id.clone(),
                credential: credential.clone(),
            },
        )?;
    }
    Ok(reply)
}
