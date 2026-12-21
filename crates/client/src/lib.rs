//! PokeVerse room client: joins campaigns on a server (or a LAN room),
//! keeps the campaign view current from patches, reconnects, and sends
//! account requests. It shares only the core engine and the wire protocol
//! with the server.
use futures_util::{SinkExt, StreamExt};
pub use pokeverse_core::shared::{lock, Notify, SharedStore};
use pokeverse_core::{
    catalog::Catalog,
    model::*,
    store::{SavedScope, Store},
    tabletop::{LiveOp, TableOp},
};
use pokeverse_protocol::*;
use rusqlite::{params, OptionalExtension};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    net::IpAddr,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, OnceLock,
    },
    time::Duration,
};
use tokio::sync::{mpsc, oneshot};
use tokio_tungstenite::{connect_async, tungstenite::Message as ClientMessage};

fn hash(s: &str) -> String {
    format!("{:x}", Sha256::digest(s.as_bytes()))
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

/// Sends reads (older history) on the room connection; the reply is the
/// server's `History`, `CharacterHistory` or an error.
#[derive(Clone)]
pub struct ReadSender(mpsc::Sender<(ReadRequest, oneshot::Sender<Result<ServerMessage>>)>);

impl ReadSender {
    pub async fn read(&self, request: ReadRequest) -> Result<ServerMessage> {
        let (reply, response) = oneshot::channel();
        self.0
            .send((request, reply))
            .await
            .map_err(|_| AppError::new("disconnected", "Room connection stopped"))?;
        tokio::time::timeout(Duration::from_secs(15), response)
            .await
            .map_err(|_| AppError::new("timeout", "The server did not answer; try again"))?
            .map_err(|_| AppError::new("disconnected", "Connection stopped"))?
    }
}

/// Sends tabletop messages on the room connection. Nothing waits for an
/// answer: the server's table views, answers (`TableAccepted`,
/// `TableFailed`) and other players' drags reach the interface as
/// `room-message` events, like every other server message. While the room
/// is disconnected, changes fail at once and live operations are dropped:
/// nothing is queued, and the interface asks for the table again once
/// reconnected.
#[derive(Clone)]
pub struct TableSender {
    queue: mpsc::Sender<String>,
    connected: Arc<AtomicBool>,
}
impl TableSender {
    fn queue(&self, text: String) -> Result<()> {
        let disconnected = || AppError::new("disconnected", "Room disconnected; try again");
        if !self.connected.load(Ordering::Relaxed) {
            return Err(disconnected());
        }
        self.queue.try_send(text).map_err(|e| match e {
            mpsc::error::TrySendError::Full(_) => {
                AppError::new("rate_limited", "Too many tabletop messages; wait a moment")
            }
            mpsc::error::TrySendError::Closed(_) => disconnected(),
        })
    }
    /// Sends a saved change. Returns the request ID that its
    /// `TableAccepted` or `TableFailed` answer carries.
    pub fn change(&self, table: TableOp) -> Result<String> {
        let request_id = id();
        self.queue(serde_json::to_string(&RoomTable {
            request_id: request_id.clone(),
            table,
        })?)?;
        Ok(request_id)
    }
    /// Sends a drag or a ping; one that cannot go is dropped.
    pub fn live(&self, live: LiveOp) {
        if let Ok(text) = serde_json::to_string(&RoomLive { live }) {
            let _ = self.queue(text);
        }
    }
    /// Asks for this player's table view, which arrives as `Table`.
    pub fn refresh(&self) -> Result<()> {
        self.queue(serde_json::to_string(&RoomRead {
            request_id: id(),
            read: ReadRequest::Table,
        })?)
    }
}

pub struct Remote {
    pub sender: CommandSender,
    pub reader: ReadSender,
    pub table: TableSender,
    /// The room address and campaign this client is connected to.
    pub address: String,
    pub campaign_id: String,
    pub task: tokio::task::JoinHandle<()>,
    pub retry: RetryNow,
}

/// How long a client waits before reconnecting: `first` after losing the
/// server, doubling up to `max`.
#[derive(Debug, Clone, Copy)]
pub struct Retry {
    pub first: Duration,
    pub max: Duration,
}
impl Default for Retry {
    fn default() -> Self {
        Self {
            first: Duration::from_secs(2),
            max: Duration::from_secs(30),
        }
    }
}

/// "Try now": a reconnecting client attempts at once (keeping its growing
/// wait for later attempts); one stopped by an incompatible server tries
/// once more. Does nothing while connected or attempting.
#[derive(Clone, Default)]
pub struct RetryNow(Arc<tokio::sync::Notify>);
impl RetryNow {
    pub fn now(&self) {
        self.0.notify_waiters();
    }
}

/// Reports the connection state to the interface (`room-status`).
fn report(notify: &Notify, state: ConnectionState, message: &str, cleared: Vec<String>) {
    let status = RoomStatus {
        state,
        message: message.into(),
        cleared,
    };
    notify(
        "room-status",
        serde_json::to_value(status).unwrap_or_default(),
    );
}

/// Codes after which reconnecting cannot get back in: the device was
/// signed out (`revoked`) or the player removed from the campaign.
fn withdrawn_code(code: &str) -> bool {
    matches!(code, "revoked" | "removed" | "not_member")
}

fn unix_millis() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or_default()
}

/// Joins a campaign with its join token (an invitation, or a desktop LAN
/// room's token).
pub async fn join(
    store: SharedStore,
    catalog: Arc<Catalog>,
    request: JoinRequest,
    notify: Notify,
) -> Result<(Remote, Campaign)> {
    join_with(store, catalog, request, notify, Retry::default()).await
}

/// [`join`] with its own reconnect timing.
pub async fn join_with(
    store: SharedStore,
    catalog: Arc<Catalog>,
    request: JoinRequest,
    notify: Notify,
    retry: Retry,
) -> Result<(Remote, Campaign)> {
    connect_room(store, catalog, request, None, notify, retry).await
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
    open_with(
        store,
        catalog,
        address,
        campaign_id,
        notify,
        Retry::default(),
    )
    .await
}

/// [`open`] with its own reconnect timing.
pub async fn open_with(
    store: SharedStore,
    catalog: Arc<Catalog>,
    address: String,
    campaign_id: String,
    notify: Notify,
    retry: Retry,
) -> Result<(Remote, Campaign)> {
    if server_session(&*lock(&store)?, &address)?.is_none() {
        return Err(signed_out());
    }
    let request = JoinRequest {
        address,
        token: String::new(),
    };
    connect_room(store, catalog, request, Some(campaign_id), notify, retry).await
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
    retry: Retry,
) -> Result<(Remote, Campaign)> {
    check_join_address(&request.address)?;
    install_tls();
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
        match connect(&request.address, &hello).await {
            Ok(connected) => connected,
            Err(e) => {
                // Access withdrawn while away: its saved views go too.
                clear_withdrawn(
                    &store,
                    &e.code,
                    &request.address,
                    &hello.player_id,
                    hello.campaign_id.as_deref().unwrap_or_default(),
                );
                return Err(e);
            }
        };
    hello.credential = Some(new_credential.clone());
    {
        let s = lock(&store)?;
        s.replace_view(&campaign, &request.address, &hello.player_id)?;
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
    let (reader, mut reads) =
        mpsc::channel::<(ReadRequest, oneshot::Sender<Result<ServerMessage>>)>(8);
    let (tables, mut table_queue) = mpsc::channel::<String>(64);
    let connected = Arc::new(AtomicBool::new(true));
    let table = TableSender {
        queue: tables,
        connected: connected.clone(),
    };
    let mut current = campaign.clone();
    let address = request.address.clone();
    let retry_now = RetryNow::default();
    let wake = retry_now.0.clone();
    report(&notify, ConnectionState::Connected, "Connected", vec![]);
    let task = tokio::spawn(async move {
        // `current` is the view this client holds; server patches apply to it.
        let mut pending = BTreeMap::<String, oneshot::Sender<Result<Campaign>>>::new();
        let mut pending_reads = BTreeMap::<String, oneshot::Sender<Result<ServerMessage>>>::new();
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
                outgoing=table_queue.recv()=>match outgoing {
                    Some(text)=>socket.send(ClientMessage::Text(text.into())).await.is_err(),
                    None=>break
                },
                read=reads.recv()=>match read {
                    Some((read,response))=>{
                        let request_id=id();
                        let text=serde_json::to_string(&RoomRead{request_id:request_id.clone(),read}).unwrap_or_default();
                        pending_reads.insert(request_id,response);
                        socket.send(ClientMessage::Text(text.into())).await.is_err()
                    },
                    None=>false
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
                                // Replies to reads go to their requester only.
                                let answered=match &message {
                                    ServerMessage::WorkspaceResult{request_id,..}|ServerMessage::Portrait{request_id,..}|ServerMessage::History{request_id,..}|ServerMessage::CharacterHistory{request_id,..}|ServerMessage::ReadFailed{request_id,..}=>Some(request_id.clone()),
                                    _=>None
                                };
                                // A failed table read has no requester: it goes to the interface.
                                if let Some(reply)=answered.and_then(|request_id| pending_reads.remove(&request_id)) {
                                    let _=reply.send(match message {
                                        ServerMessage::ReadFailed{error,..}=>Err(error),
                                        other=>Ok(other)
                                    });
                                    false
                                } else if matches!(message,ServerMessage::WorkspaceResult{..}|ServerMessage::Portrait{..}|ServerMessage::History{..}|ServerMessage::CharacterHistory{..}) {
                                    // A late answer to a read that gave up.
                                    false
                                } else {
                                    !receive(message,&mut current,&mut pending,&store,&notify,(&request.address,&hello.player_id))
                                }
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
                connected.store(false, Ordering::Relaxed);
                for (_, r) in std::mem::take(&mut pending_reads) {
                    let _ = r.send(Err(AppError::new(
                        "disconnected",
                        "Room disconnected; try again",
                    )));
                }
                for (_, p) in std::mem::take(&mut pending) {
                    let _=p.send(Err(AppError::new("disconnected","Room disconnected; state retained. Retry the same command ID after reconnect.")));
                }
                if let Some(error) = withdrawn.take() {
                    let cleared = clear_withdrawn(
                        &store,
                        &error.code,
                        &request.address,
                        &hello.player_id,
                        &current.id,
                    );
                    let state = ConnectionState::Withdrawn { code: error.code };
                    report(&notify, state, &error.message, cleared);
                    return;
                }
                let mut message = "Server unavailable; battle paused.".to_string();
                let mut delay = retry.first;
                let mut attempt = 0;
                // Set while the server is incompatible: retrying cannot
                // help, so the next attempt waits for "Try now".
                let mut stopped = false;
                loop {
                    if stopped {
                        wake.notified().await;
                    } else {
                        attempt += 1;
                        let retry_at = unix_millis() + delay.as_millis() as u64;
                        report(
                            &notify,
                            ConnectionState::Reconnecting { attempt, retry_at },
                            &message,
                            vec![],
                        );
                        tokio::select! {
                            _ = tokio::time::sleep(delay) => {}
                            _ = wake.notified() => {}
                        }
                    }
                    match connect(&request.address, &hello).await {
                        Ok((new_socket, campaign, _, _)) => {
                            if let Err(e) = lock(&store).and_then(|s| {
                                s.replace_view(&campaign, &request.address, &hello.player_id)
                            }) {
                                pokeverse_core::diagnostics::record(&e.code);
                            }
                            current = campaign.clone();
                            socket = new_socket;
                            last_seen = std::time::Instant::now();
                            // Tabletop messages from before the outage are stale.
                            while table_queue.try_recv().is_ok() {}
                            connected.store(true, Ordering::Relaxed);
                            notify(
                                "room-message",
                                serde_json::to_value(ServerMessage::Snapshot { campaign })
                                    .unwrap_or_default(),
                            );
                            report(&notify, ConnectionState::Connected, "Reconnected", vec![]);
                            break;
                        }
                        // A signed-out device or a removed member cannot
                        // get back in by retrying: the client stops.
                        Err(e) if withdrawn_code(&e.code) => {
                            let cleared = clear_withdrawn(
                                &store,
                                &e.code,
                                &request.address,
                                &hello.player_id,
                                &current.id,
                            );
                            let state = ConnectionState::Withdrawn { code: e.code };
                            report(&notify, state, &e.message, cleared);
                            return;
                        }
                        Err(e) if e.code == "version" => {
                            let state = ConnectionState::Incompatible {
                                differs: e.conflicts,
                            };
                            report(&notify, state, &e.message, vec![]);
                            stopped = true;
                        }
                        Err(e) => {
                            message = e.message;
                            if stopped {
                                // The server changed: retry on the usual schedule.
                                stopped = false;
                            } else {
                                delay = (delay * 2).min(retry.max);
                            }
                        }
                    }
                }
            }
        }
    });
    Ok((
        Remote {
            sender: CommandSender(sender),
            reader: ReadSender(reader),
            table,
            address,
            campaign_id: campaign.id.clone(),
            task,
            retry: retry_now,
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
    (server, player): (&str, &str),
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
        if let Err(e) = lock(store).and_then(|s| s.save_view(current, server, player)) {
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
            _ => Err(AppError::new("connection", "Server closed the handshake")),
        }
    })
    .await
    .map_err(|_| AppError::new("timeout", "Server did not respond within 10 seconds"))?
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

/// Deletes this install's sign-in for `address` and every campaign view
/// saved from it, returning those campaigns' IDs. The device stays valid
/// on the server until revoked there.
pub fn forget_server(store: &Store, address: &str) -> Result<Vec<String>> {
    store.library.execute(
        "DELETE FROM metadata WHERE key=?1",
        [server_session_key(address)],
    )?;
    store.clear_saved(SavedScope::Server(address))
}

/// Deletes the saved views that a withdrawal with `code` ends (`revoked`:
/// the player's views from that server; `removed` or `not_member`: that
/// campaign's), and returns their campaign IDs. Other codes clear nothing.
fn clear_withdrawn(
    store: &SharedStore,
    code: &str,
    server: &str,
    player: &str,
    campaign_id: &str,
) -> Vec<String> {
    let scope = match code {
        "revoked" => SavedScope::Player { server, player },
        "removed" | "not_member" if !campaign_id.is_empty() => SavedScope::Campaign {
            server,
            campaign_id,
        },
        _ => return vec![],
    };
    lock(store)
        .and_then(|s| s.clear_saved(scope))
        .unwrap_or_else(|e| {
            pokeverse_core::diagnostics::record(&e.code);
            vec![]
        })
}

/// The saved campaign views this install may still read offline: those
/// whose server sign-in exists with the same player, and those from rooms
/// without accounts saved as this install.
pub fn visible_saved(store: &Store) -> Result<Vec<SavedCampaign>> {
    let sessions: BTreeMap<String, String> = known_servers(store)?
        .into_iter()
        .map(|s| (s.address, s.player_id))
        .collect();
    Ok(store
        .saved_views()?
        .into_iter()
        .filter(|v| match sessions.get(&v.server) {
            Some(signed_in) => signed_in == &v.player_id,
            None => v.player_id == store.player_id,
        })
        .collect())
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
    let (mut socket, reply) = match handshake(address, &hello).await {
        Ok(answer) => answer,
        Err(e) => {
            clear_withdrawn(store, &e.code, address, &hello.player_id, "");
            return Err(e);
        }
    };
    let _ = socket.close(None).await;
    if let ServerMessage::Paired {
        player_id,
        credential,
        ..
    } = &reply
    {
        // Pairing to another account: the previous one's saved views from
        // this server are no longer this install's to read.
        let previous = server_session(&*lock(store)?, address)?.map(|s| s.player_id);
        if let Some(previous) = previous.filter(|p| p != player_id) {
            lock(store)?.clear_saved(SavedScope::Player {
                server: address,
                player: &previous,
            })?;
        }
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

// ---- Tabletop images over HTTP (docs/VIRTUAL-TABLETOP.md, step 4). ----

/// Pins ring for wss:// and https://. rustls 0.23.48 deprecates it only for
/// lacking post-quantum key exchange; aws-lc-rs adds that but needs native
/// build tools that the Windows packaging machine has not been checked for.
fn install_tls() {
    #[allow(deprecated)]
    let _ = rustls::crypto::ring::default_provider().install_default();
}

/// The base URL of a server's tabletop images, from its room address:
/// `wss://host/room` gives `https://host/assets`. Plain HTTP only where
/// plain `ws://` is allowed, on local networks.
pub fn assets_url(address: &str) -> Result<String> {
    check_join_address(address)?;
    let base = address.strip_suffix("/room").unwrap_or(address);
    Ok(match base.strip_prefix("wss://") {
        Some(rest) => format!("https://{rest}/assets"),
        None => format!("http://{}/assets", base.trim_start_matches("ws://")),
    })
}

/// One HTTP client for every image, so connections are reused.
fn http() -> Result<&'static reqwest::Client> {
    static CLIENT: OnceLock<reqwest::Client> = OnceLock::new();
    if let Some(client) = CLIENT.get() {
        return Ok(client);
    }
    install_tls();
    let client = reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(10))
        .build()
        .map_err(|e| AppError::new("internal", format!("HTTP client unavailable: {e}")))?;
    Ok(CLIENT.get_or_init(|| client))
}

/// Ids that go into an image URL: no separators or other surprises.
fn url_part(value: &str, what: &str) -> Result<()> {
    if value.is_empty()
        || value.len() > 64
        || !value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-')
    {
        return Err(AppError::new("validation", format!("Invalid {what}")));
    }
    Ok(())
}

/// Sends an image request signed in as this install's account on the server
/// at `address`. A refusal comes back as the server's error.
async fn image_request(
    store: &SharedStore,
    address: &str,
    request: reqwest::RequestBuilder,
) -> Result<reqwest::Response> {
    let session = server_session(&*lock(store)?, address)?
        .ok_or_else(|| AppError::new("authentication", "Sign in to this server first"))?;
    let response = request
        .header(
            reqwest::header::AUTHORIZATION,
            format!("Bearer {}", session.credential),
        )
        .header("x-pokeverse-player", &session.player_id)
        .send()
        .await
        .map_err(unreachable)?;
    if response.status().is_success() {
        return Ok(response);
    }
    let status = response.status();
    let body = response.text().await.unwrap_or_default();
    Err(serde_json::from_str::<AppError>(&body)
        .unwrap_or_else(|_| AppError::new("http", format!("The server answered {status}"))))
}
fn unreachable(e: reqwest::Error) -> AppError {
    if e.is_timeout() {
        AppError::new("timeout", "The server did not answer; try again")
    } else {
        AppError::new("disconnected", "The server could not be reached; try again")
    }
}

/// Uploads an image to a campaign's tabletop (the GM only). The server
/// stores the bytes unchanged and answers with their hash and size.
pub async fn upload_image(
    store: &SharedStore,
    address: &str,
    campaign_id: &str,
    bytes: Vec<u8>,
) -> Result<ImageInfo> {
    url_part(campaign_id, "campaign")?;
    let url = format!("{}/{campaign_id}", assets_url(address)?);
    let request = http()?
        .post(url)
        .timeout(Duration::from_secs(60))
        .body(bytes);
    let response = image_request(store, address, request).await?;
    let text = response.text().await.map_err(unreachable)?;
    Ok(serde_json::from_str(&text)?)
}

pub async fn table_presence(
    store: &SharedStore,
    address: &str,
    campaign_id: &str,
) -> Result<Vec<String>> {
    url_part(campaign_id, "campaign")?;
    let url = format!("{}/{campaign_id}/presence", assets_url(address)?);
    let request = http()?.get(url).timeout(Duration::from_secs(30));
    let response = image_request(store, address, request).await?;
    Ok(serde_json::from_slice(
        &response.bytes().await.map_err(unreachable)?,
    )?)
}

pub async fn image_usage(
    store: &SharedStore,
    address: &str,
    campaign_id: &str,
) -> Result<ImageUsage> {
    url_part(campaign_id, "campaign")?;
    let url = format!("{}/{campaign_id}/usage", assets_url(address)?);
    let request = http()?.get(url).timeout(Duration::from_secs(30));
    let response = image_request(store, address, request).await?;
    Ok(serde_json::from_slice(
        &response.bytes().await.map_err(unreachable)?,
    )?)
}

pub async fn cleanup_images(
    store: &SharedStore,
    address: &str,
    campaign_id: &str,
    hashes: Vec<String>,
) -> Result<ImageCleanup> {
    url_part(campaign_id, "campaign")?;
    let url = format!("{}/{campaign_id}/cleanup", assets_url(address)?);
    let request = http()?
        .post(url)
        .header(reqwest::header::CONTENT_TYPE, "application/json")
        .timeout(Duration::from_secs(60))
        .body(serde_json::to_vec(
            &serde_json::json!({ "hashes": hashes }),
        )?);
    let response = image_request(store, address, request).await?;
    Ok(serde_json::from_slice(
        &response.bytes().await.map_err(unreachable)?,
    )?)
}

/// Downloads one of a campaign's tabletop images (members only).
pub async fn download_image(
    store: &SharedStore,
    address: &str,
    campaign_id: &str,
    hash: &str,
) -> Result<Vec<u8>> {
    url_part(campaign_id, "campaign")?;
    url_part(hash, "image")?;
    let url = format!("{}/{campaign_id}/{hash}", assets_url(address)?);
    let request = http()?.get(url).timeout(Duration::from_secs(30));
    let response = image_request(store, address, request).await?;
    Ok(response.bytes().await.map_err(unreachable)?.to_vec())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn image_urls_follow_the_room_address() {
        assert_eq!(
            assets_url("wss://pokeverse.example.com/room").unwrap(),
            "https://pokeverse.example.com/assets"
        );
        assert_eq!(
            assets_url("ws://192.168.1.20:39231/room").unwrap(),
            "http://192.168.1.20:39231/assets"
        );
        assert_eq!(
            assets_url("ws://[::1]:39231/room").unwrap(),
            "http://[::1]:39231/assets"
        );
        // Plain HTTP never crosses the internet, as plain ws:// does not.
        assert_eq!(
            assets_url("ws://pokeverse.example.com/room")
                .unwrap_err()
                .code,
            "address"
        );
        assert!(assets_url("https://pokeverse.example.com/room").is_err());
    }

    #[test]
    fn image_url_parts_are_plain_ids() {
        assert!(url_part("0d6c2a8e-5f1e-4c3b-9a2f-1b2c3d4e5f60", "campaign").is_ok());
        assert!(url_part(&"ab".repeat(32), "image").is_ok());
        for bad in ["", "../x", "a/b", "a?b", &"a".repeat(65)] {
            assert!(url_part(bad, "image").is_err(), "{bad}");
        }
    }
}
