//! Headless service: several campaigns on one listener, offline
//! administration, durable commands across restarts and backups.
use crate::{
    room::{self, Notify, Policy},
    service::{Config, DataDir, Service},
};
use pokeverse_core::{catalog::Catalog, model::*, store::Store};
use pokeverse_protocol::{Command, JoinRequest, ReadRequest, RoomRead};
use std::{
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};

fn catalog_path() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../resources/catalog.db")
}
fn config(data_dir: &Path) -> Config {
    Config {
        data_dir: data_dir.into(),
        catalog: catalog_path(),
        listen: "127.0.0.1:0".parse().unwrap(),
        backup_interval: None,
        keep_backups: 2,
        policy: Policy::default(),
    }
}
fn quiet() -> Notify {
    Arc::new(|_, _| {})
}
/// A desktop-style client: its own store, identity and saved credentials.
struct Client {
    store: room::SharedStore,
    catalog: Arc<Catalog>,
    _dir: tempfile::TempDir,
}
impl Client {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        Self {
            store: Arc::new(Mutex::new(Store::open(dir.path()).unwrap())),
            catalog: Arc::new(Catalog::bundled().unwrap()),
            _dir: dir,
        }
    }
    fn player_id(&self) -> String {
        self.store.lock().unwrap().player_id.clone()
    }
    async fn join(
        &self,
        service: &Service,
        token: &str,
    ) -> Result<(pokeverse_client::Remote, Campaign)> {
        pokeverse_client::join(
            self.store.clone(),
            self.catalog.clone(),
            JoinRequest {
                address: format!("ws://{}/room", service.address()),
                token: token.into(),
            },
            quiet(),
        )
        .await
    }
}

#[tokio::test]
async fn headless_service_hosts_several_campaigns_and_reloads_commands_after_restart() {
    let data = tempfile::tempdir().unwrap();
    let config = config(data.path());
    let (official, testing) = {
        let admin = DataDir::open(&config.data_dir, &config.catalog).unwrap();
        (
            admin.create_campaign("Official").unwrap(),
            admin.create_campaign("Testing").unwrap(),
        )
    };
    assert_ne!(official.token, testing.token);

    let service = Service::start(&config).await.unwrap();
    assert_eq!(service.rooms().hosts().len(), 2);
    let locked = DataDir::open(&config.data_dir, &config.catalog)
        .err()
        .unwrap();
    assert_eq!(locked.code, "locked");

    // One player joins both campaigns through the same listener.
    let player = Client::new();
    let (first, joined) = player.join(&service, &official.token).await.unwrap();
    assert_eq!(joined.id, official.campaign.id);
    let (second, joined) = player.join(&service, &testing.token).await.unwrap();
    assert_eq!(joined.id, testing.campaign.id);
    let unknown = player.join(&service, &id()).await.err().unwrap();
    assert_eq!(unknown.code, "authentication");
    first.task.abort();
    second.task.abort();
    service.shutdown().await;

    // Offline administration appoints the joined player as GM of one campaign.
    {
        let admin = DataDir::open(&config.data_dir, &config.catalog).unwrap();
        assert_eq!(
            admin.members(&official.campaign.id).unwrap(),
            vec![player.player_id()]
        );
        let stranger = admin.assign_gm(&official.campaign.id, &id()).err().unwrap();
        assert_eq!(stranger.code, "validation");
        let appointed = admin
            .assign_gm(&official.campaign.id, &player.player_id())
            .unwrap();
        assert_eq!(appointed.gm_id, player.player_id());
        assert_eq!(appointed.revision, 1);
    }

    // After a restart the saved credential still admits the player, who now
    // commits a GM command through the server.
    let service = Service::start(&config).await.unwrap();
    let (remote, current) = player.join(&service, &official.token).await.unwrap();
    assert_eq!(current.gm_id, player.player_id());
    let command = Command {
        id: id(),
        expected_revision: current.revision,
        action: Action::SetRulesProfile {
            profile: RulesProfile::default(),
            reason: "Headless server acceptance".into(),
        },
    };
    let (reply, response) = tokio::sync::oneshot::channel();
    remote.sender.send((command.clone(), reply)).await.unwrap();
    let accepted = response.await.unwrap().unwrap();
    assert_eq!(accepted.revision, current.revision + 1);
    remote.task.abort();
    service.shutdown().await;

    // The committed command and the untouched campaign reload from disk.
    let service = Service::start(&config).await.unwrap();
    let snapshot = |campaign_id: &str| {
        service
            .rooms()
            .hosts()
            .into_iter()
            .find(|host| host.campaign_id == campaign_id)
            .unwrap()
            .snapshot()
            .unwrap()
    };
    let reloaded = snapshot(&official.campaign.id);
    assert_eq!(reloaded.revision, accepted.revision);
    assert_eq!(reloaded.events.last().unwrap().command_id, command.id);
    assert_eq!(reloaded.gm_id, player.player_id());
    assert_eq!(snapshot(&testing.campaign.id).revision, 0);
    service.shutdown().await;
}

#[tokio::test]
async fn retried_command_after_restart_is_not_applied_twice() {
    let data = tempfile::tempdir().unwrap();
    let config = config(data.path());
    let official = DataDir::open(&config.data_dir, &config.catalog)
        .unwrap()
        .create_campaign("Official")
        .unwrap();
    let player = Client::new();
    let service = Service::start(&config).await.unwrap();
    player
        .join(&service, &official.token)
        .await
        .unwrap()
        .0
        .task
        .abort();
    service.shutdown().await;
    DataDir::open(&config.data_dir, &config.catalog)
        .unwrap()
        .assign_gm(&official.campaign.id, &player.player_id())
        .unwrap();

    let command = Command {
        id: id(),
        expected_revision: 1,
        action: Action::SetRulesProfile {
            profile: RulesProfile::default(),
            reason: "Lost acknowledgement".into(),
        },
    };
    let mut revisions = vec![];
    for _ in 0..2 {
        let service = Service::start(&config).await.unwrap();
        let (remote, _) = player.join(&service, &official.token).await.unwrap();
        let (reply, response) = tokio::sync::oneshot::channel();
        remote.sender.send((command.clone(), reply)).await.unwrap();
        revisions.push(response.await.unwrap().unwrap().revision);
        remote.task.abort();
        service.shutdown().await;
    }
    assert_eq!(revisions, vec![2, 2]);
}

#[test]
fn backups_are_written_and_pruned_to_the_retention_limit() {
    let data = tempfile::tempdir().unwrap();
    let config = config(data.path());
    let admin = DataDir::open(&config.data_dir, &config.catalog).unwrap();
    admin.create_campaign("Official").unwrap();
    // Unrelated folders in the backup directory are never pruned.
    std::fs::create_dir_all(data.path().join("backups/manual-copy")).unwrap();
    let mut written = vec![];
    for _ in 0..4 {
        written.push(admin.backup(2).unwrap());
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    let mut remaining: Vec<_> = std::fs::read_dir(data.path().join("backups"))
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    remaining.sort();
    let mut expected = vec![
        data.path().join("backups/manual-copy"),
        written[2].clone(),
        written[3].clone(),
    ];
    expected.sort();
    assert_eq!(remaining, expected);
    assert!(written[3].join("campaigns.db").is_file());
}

#[tokio::test]
async fn restoring_a_backup_brings_back_its_state_on_a_stopped_server() {
    let data = tempfile::tempdir().unwrap();
    let config = fixed_address_config(data.path());
    let official = DataDir::open(&config.data_dir, &config.catalog)
        .unwrap()
        .create_campaign("Official")
        .unwrap();
    let player = Client::new();
    let service = Service::start(&config).await.unwrap();
    player
        .join(&service, &official.token)
        .await
        .unwrap()
        .0
        .task
        .abort();
    // A running server holds the data directory: nothing can restore under it.
    assert_eq!(
        DataDir::open(&config.data_dir, &config.catalog)
            .err()
            .unwrap()
            .code,
        "locked"
    );
    service.shutdown().await;

    let admin = DataDir::open(&config.data_dir, &config.catalog).unwrap();
    let identity = room::lock(&admin.store).unwrap().player_id.clone();
    let backup = admin.backup(10).unwrap();
    let backup_id = backup.file_name().unwrap().to_str().unwrap().to_owned();
    admin.create_campaign("Later").unwrap();
    assert_eq!(admin.campaigns().unwrap().len(), 2);
    assert_eq!(
        admin.restore_backup("not-a-backup").err().unwrap().code,
        "validation"
    );
    admin.restore_backup(&backup_id).unwrap();

    // The backup's state, with the server's identity and accounts.
    let names: Vec<_> = admin
        .campaigns()
        .unwrap()
        .into_iter()
        .map(|c| c.campaign.name)
        .collect();
    assert_eq!(names, ["Official"]);
    assert_eq!(room::lock(&admin.store).unwrap().player_id, identity);
    assert!(admin
        .accounts()
        .unwrap()
        .iter()
        .any(|a| a.player_id == player.player_id()));
    let log = admin.admin_log(5).unwrap();
    assert_eq!(log.last().unwrap().action, "restore_backup");
    assert_eq!(log.last().unwrap().target, backup_id);
    // A safety backup of the replaced state was written first.
    let backups = std::fs::read_dir(data.path().join("backups"))
        .unwrap()
        .count();
    assert_eq!(backups, 2);
    drop(admin);

    // The restored server hosts the campaign and the player rejoins.
    let service = Service::start(&config).await.unwrap();
    let (remote, view) = player.open(&service, &official.campaign.id).await.unwrap();
    assert_eq!(view.name, "Official");
    remote.task.abort();
    service.shutdown().await;
}

#[test]
fn campaign_names_are_validated() {
    let data = tempfile::tempdir().unwrap();
    let admin = DataDir::open(data.path(), &catalog_path()).unwrap();
    assert_eq!(
        admin.create_campaign("  ").err().unwrap().code,
        "validation"
    );
    assert_eq!(
        admin.create_campaign(&"x".repeat(101)).err().unwrap().code,
        "validation"
    );
    assert_eq!(
        admin.create_campaign(" Spaced ").unwrap().campaign.name,
        "Spaced"
    );
}

// ---- Internet readiness: addresses, proxies, invites and limits. ----

use crate::service::HostedCampaign;
use pokeverse_protocol::{Hello, ServerMessage, PROTOCOL};

async fn serve_one(policy: Policy) -> (tempfile::TempDir, Config, HostedCampaign, Service) {
    let data = tempfile::tempdir().unwrap();
    let mut config = config(data.path());
    config.policy = policy;
    let official = DataDir::open(&config.data_dir, &config.catalog)
        .unwrap()
        .create_campaign("Official")
        .unwrap();
    let service = Service::start(&config).await.unwrap();
    (data, config, official, service)
}
fn hello(token: &str) -> Hello {
    Hello {
        player_id: id(),
        token: token.into(),
        campaign_id: None,
        credential: None,
        request: None,
        protocol: PROTOCOL,
        build_version: env!("CARGO_PKG_VERSION").into(),
        catalog_hash: Catalog::bundled().unwrap().hash,
        engine: ENGINE.into(),
    }
}
type Raw =
    tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>;
async fn open(service: &Service) -> std::result::Result<Raw, String> {
    tokio_tungstenite::connect_async(format!("ws://{}/room", service.address()))
        .await
        .map(|(socket, _)| socket)
        .map_err(|e| e.to_string())
}
async fn handshake(service: &Service, hello: &Hello) -> std::result::Result<ServerMessage, String> {
    use futures_util::{SinkExt, StreamExt};
    let mut socket = open(service).await?;
    socket
        .send(tokio_tungstenite::tungstenite::Message::Text(
            serde_json::to_string(hello).unwrap().into(),
        ))
        .await
        .unwrap();
    let text = socket.next().await.unwrap().unwrap().into_text().unwrap();
    Ok(serde_json::from_str(&text).unwrap())
}
fn refusal(message: &ServerMessage) -> &str {
    match message {
        ServerMessage::Error { error, .. } => &error.code,
        _ => "welcome",
    }
}

#[test]
fn plain_websocket_is_limited_to_local_networks() {
    for ok in [
        "wss://pokeverse.example.com/room",
        "wss://example.com:8443/games/room",
        "ws://192.168.1.10:39231/room",
        "ws://10.0.0.5:39231/room",
        "ws://127.0.0.1:39231/room",
        "ws://100.101.102.103:39231/room",
        "ws://[fd12::1]:39231/room",
        "ws://localhost:39231/room",
        "ws://homeserver:39231/room",
        "ws://nas.lan:39231/room",
        "ws://box.home.arpa:39231/room",
    ] {
        assert!(pokeverse_client::check_join_address(ok).is_ok(), "{ok}");
    }
    for bad in [
        "ws://pokeverse.example.com/room",
        "ws://8.8.8.8:39231/room",
        "ws://[2001:db8::1]:39231/room",
        "http://192.168.1.10:39231/room",
        "wss://example.com/other",
        "wss:///room",
        "wss://user@example.com/room",
    ] {
        assert_eq!(
            pokeverse_client::check_join_address(bad)
                .err()
                .unwrap()
                .code,
            "address",
            "{bad}"
        );
    }
}

#[test]
fn forwarded_client_address_is_trusted_only_from_configured_proxies() {
    use axum::http::HeaderMap;
    let proxy: std::net::SocketAddr = "127.0.0.1:50000".parse().unwrap();
    let mut headers = HeaderMap::new();
    headers.insert("x-forwarded-for", "10.9.9.9, 203.0.113.7".parse().unwrap());
    let open_policy = Policy::default();
    assert_eq!(
        room::client_address(&open_policy, proxy, &headers),
        proxy.ip(),
        "untrusted peers cannot choose their address"
    );
    let behind_proxy = Policy {
        trusted_proxies: vec![proxy.ip()],
        ..Policy::default()
    };
    assert_eq!(
        room::client_address(&behind_proxy, proxy, &headers),
        "203.0.113.7".parse::<std::net::IpAddr>().unwrap(),
        "the proxy's own append is the rightmost entry"
    );
    assert_eq!(
        room::client_address(&behind_proxy, proxy, &HeaderMap::new()),
        proxy.ip()
    );
    // Behind Cloudflare Tunnel the client's address arrives in its own
    // header, trusted only from the proxy and read before X-Forwarded-For.
    let tunnel = Policy {
        trusted_proxies: vec![proxy.ip()],
        client_ip_header: Some("cf-connecting-ip".into()),
        ..Policy::default()
    };
    headers.insert("cf-connecting-ip", "198.51.100.4".parse().unwrap());
    assert_eq!(
        room::client_address(&tunnel, proxy, &headers),
        "198.51.100.4".parse::<std::net::IpAddr>().unwrap()
    );
    let stranger: std::net::SocketAddr = "203.0.113.50:40000".parse().unwrap();
    assert_eq!(
        room::client_address(&tunnel, stranger, &headers),
        stranger.ip(),
        "nobody else chooses their address with it"
    );
    headers.insert("cf-connecting-ip", "not-an-address".parse().unwrap());
    assert_eq!(
        room::client_address(&tunnel, proxy, &headers),
        "203.0.113.7".parse::<std::net::IpAddr>().unwrap(),
        "an unreadable header falls back to X-Forwarded-For"
    );
}

#[tokio::test]
async fn rotated_tokens_admit_existing_members_only_and_survive_restart() {
    let (_data, config, official, service) = serve_one(Policy::default()).await;
    let member = Client::new();
    member
        .join(&service, &official.token)
        .await
        .unwrap()
        .0
        .task
        .abort();
    service.shutdown().await;
    let fresh = DataDir::open(&config.data_dir, &config.catalog)
        .unwrap()
        .rotate_token(&official.campaign.id)
        .unwrap();
    assert_ne!(fresh, official.token);

    let service = Service::start(&config).await.unwrap();
    // The member's saved (old) token still reconnects them.
    let (remote, c) = member.join(&service, &official.token).await.unwrap();
    assert_eq!(c.id, official.campaign.id);
    remote.task.abort();
    // A newcomer holding the leaked old token is refused…
    let refused = Client::new()
        .join(&service, &official.token)
        .await
        .err()
        .unwrap();
    assert_eq!(refused.code, "authentication");
    // …but can enroll with the new one.
    let (remote, c) = Client::new().join(&service, &fresh).await.unwrap();
    assert_eq!(c.id, official.campaign.id);
    remote.task.abort();
    service.shutdown().await;
}

#[tokio::test]
async fn removed_members_cannot_reconnect_and_the_gm_cannot_be_removed() {
    let (_data, config, official, service) = serve_one(Policy::default()).await;
    let (gm, player) = (Client::new(), Client::new());
    gm.join(&service, &official.token)
        .await
        .unwrap()
        .0
        .task
        .abort();
    player
        .join(&service, &official.token)
        .await
        .unwrap()
        .0
        .task
        .abort();
    service.shutdown().await;
    {
        let admin = DataDir::open(&config.data_dir, &config.catalog).unwrap();
        admin
            .assign_gm(&official.campaign.id, &gm.player_id())
            .unwrap();
        let gm_removal = admin
            .remove_member(&official.campaign.id, &gm.player_id())
            .err()
            .unwrap();
        assert_eq!(gm_removal.code, "validation");
        admin
            .remove_member(&official.campaign.id, &player.player_id())
            .unwrap();
        assert_eq!(
            admin
                .remove_member(&official.campaign.id, &player.player_id())
                .err()
                .unwrap()
                .code,
            "missing"
        );
        admin.rotate_token(&official.campaign.id).unwrap();
    }
    let service = Service::start(&config).await.unwrap();
    // Their device is still valid, so the refusal says why instead of
    // counting as a guess.
    let refused = player.join(&service, &official.token).await.err().unwrap();
    assert_eq!(refused.code, "not_member");
    gm.join(&service, &official.token)
        .await
        .unwrap()
        .0
        .task
        .abort();
    service.shutdown().await;
}

#[tokio::test]
async fn campaigns_stop_enrolling_at_the_member_limit() {
    let (_data, _config, official, service) = serve_one(Policy {
        max_members: 2,
        ..Policy::default()
    })
    .await;
    let members = [Client::new(), Client::new()];
    for member in &members {
        member
            .join(&service, &official.token)
            .await
            .unwrap()
            .0
            .task
            .abort();
    }
    let full = Client::new()
        .join(&service, &official.token)
        .await
        .err()
        .unwrap();
    assert_eq!(full.code, "campaign_full");
    // Existing members are unaffected by the limit.
    members[0]
        .join(&service, &official.token)
        .await
        .unwrap()
        .0
        .task
        .abort();
    service.shutdown().await;
}

#[tokio::test]
async fn repeated_failed_handshakes_lock_the_address_out() {
    let (_data, _config, official, service) = serve_one(Policy {
        max_failures: 3,
        ..Policy::default()
    })
    .await;
    // Outdated builds are not counted as attacks.
    let mut outdated = hello(&official.token);
    outdated.protocol -= 1;
    for _ in 0..5 {
        let message = handshake(&service, &outdated).await.unwrap();
        assert_eq!(refusal(&message), "version");
    }
    for _ in 0..3 {
        let message = handshake(&service, &hello(&id())).await.unwrap();
        assert_eq!(refusal(&message), "authentication");
    }
    let locked = handshake(&service, &hello(&official.token))
        .await
        .err()
        .unwrap();
    assert!(locked.contains("429"), "{locked}");
    service.shutdown().await;
}

#[tokio::test]
async fn idle_and_excess_connections_are_refused() {
    use futures_util::StreamExt;
    let (_data, _config, official, service) = serve_one(Policy {
        max_connections_per_address: 2,
        handshake_timeout: std::time::Duration::from_millis(300),
        max_failures: 1,
        ..Policy::default()
    })
    .await;
    let mut first = open(&service).await.unwrap();
    let _second = open(&service).await.unwrap();
    assert!(open(&service).await.err().unwrap().contains("429"));
    // A connection that never says hello is told why, closed and counted.
    let told = tokio::time::timeout(std::time::Duration::from_secs(3), first.next())
        .await
        .unwrap()
        .unwrap()
        .unwrap()
        .into_text()
        .unwrap();
    let told: ServerMessage = serde_json::from_str(&told).unwrap();
    assert_eq!(refusal(&told), "timeout");
    tokio::time::sleep(std::time::Duration::from_millis(500)).await;
    let locked = handshake(&service, &hello(&official.token))
        .await
        .err()
        .unwrap();
    assert!(locked.contains("429"), "{locked}");
    service.shutdown().await;
}

#[tokio::test]
async fn command_bursts_are_rate_limited_without_being_applied() {
    let policy = Policy {
        command_burst: 2,
        commands_per_second: 1,
        ..Policy::default()
    };
    let (_data, config, official, service) = serve_one(policy).await;
    let gm = Client::new();
    gm.join(&service, &official.token)
        .await
        .unwrap()
        .0
        .task
        .abort();
    service.shutdown().await;
    DataDir::open(&config.data_dir, &config.catalog)
        .unwrap()
        .assign_gm(&official.campaign.id, &gm.player_id())
        .unwrap();
    let service = Service::start(&config).await.unwrap();
    let (remote, mut current) = gm.join(&service, &official.token).await.unwrap();
    let send = |revision: u32, command_id: String| {
        let sender = remote.sender.clone();
        async move {
            let (reply, response) = tokio::sync::oneshot::channel();
            let command = Command {
                id: command_id,
                expected_revision: revision,
                action: Action::SetRulesProfile {
                    profile: RulesProfile::default(),
                    reason: "Rate limit check".into(),
                },
            };
            sender.send((command, reply)).await.unwrap();
            response.await.unwrap()
        }
    };
    for _ in 0..2 {
        current = send(current.revision, id()).await.unwrap();
    }
    let limited_id = id();
    let limited = send(current.revision, limited_id.clone())
        .await
        .err()
        .unwrap();
    assert_eq!(limited.code, "rate_limited");
    tokio::time::sleep(std::time::Duration::from_millis(1100)).await;
    let retried = send(current.revision, limited_id).await.unwrap();
    assert_eq!(retried.revision, current.revision + 1);
    remote.task.abort();
    service.shutdown().await;
}

#[tokio::test]
async fn other_application_builds_interoperate_when_protocol_catalog_and_engine_match() {
    let (_data, _config, official, service) = serve_one(Policy::default()).await;
    let mut other_build = hello(&official.token);
    other_build.build_version = "0.0.1-older-interface".into();
    let message = handshake(&service, &other_build).await.unwrap();
    assert_eq!(refusal(&message), "welcome");
    for mismatch in [
        Hello {
            protocol: PROTOCOL + 1,
            ..hello(&official.token)
        },
        Hello {
            engine: "0.0.0-unknown".into(),
            ..hello(&official.token)
        },
        Hello {
            catalog_hash: "other-catalog".into(),
            ..hello(&official.token)
        },
    ] {
        let message = handshake(&service, &mismatch).await.unwrap();
        assert_eq!(refusal(&message), "version");
    }
    service.shutdown().await;
}

// ---- Accounts (batch 3b): schema, enrollment, admins and audit. ----

use crate::accounts;

#[test]
fn a_fresh_data_directory_has_the_current_account_schema() {
    let data = tempfile::tempdir().unwrap();
    let admin = DataDir::open(data.path(), &catalog_path()).unwrap();
    let store = room::lock(&admin.store).unwrap();
    assert_eq!(
        accounts::schema_version(&store.campaigns).unwrap(),
        accounts::SCHEMA_VERSION
    );
    drop(store);
    drop(admin);
    // Opening it again changes nothing.
    DataDir::open(data.path(), &catalog_path()).unwrap();
}

#[test]
fn a_data_directory_from_before_accounts_is_refused() {
    let data = tempfile::tempdir().unwrap();
    {
        // Members enrolled without accounts, as servers did before batch 3.
        let store = Store::open(data.path()).unwrap();
        store
            .campaigns
            .execute(
                "INSERT INTO members VALUES ('campaign','player','hash')",
                [],
            )
            .unwrap();
    }
    let refused = DataDir::open(data.path(), &catalog_path()).err().unwrap();
    assert_eq!(refused.code, "version");
    assert!(refused.message.contains("earlier development build"));
}

#[test]
fn data_written_by_a_newer_server_is_refused() {
    let data = tempfile::tempdir().unwrap();
    {
        let admin = DataDir::open(data.path(), &catalog_path()).unwrap();
        room::lock(&admin.store)
            .unwrap()
            .campaigns
            .execute(
                "UPDATE server_meta SET value='99' WHERE key='schema_version'",
                [],
            )
            .unwrap();
    }
    let refused = DataDir::open(data.path(), &catalog_path()).err().unwrap();
    assert_eq!(refused.code, "version");
}

#[tokio::test]
async fn enrolling_creates_account_device_and_membership_together() {
    let (_data, _config, official, service) = serve_one(Policy::default()).await;
    let player = Client::new();
    player
        .join(&service, &official.token)
        .await
        .unwrap()
        .0
        .task
        .abort();
    let account = service
        .data()
        .accounts()
        .unwrap()
        .into_iter()
        .find(|a| a.player_id == player.player_id())
        .unwrap();
    assert_eq!(account.campaigns, vec![official.campaign.id.clone()]);
    assert_eq!(account.devices.len(), 1);
    assert_eq!(account.devices[0].name, "Joined Official");
    assert!(!account.admin);

    // If the device cannot be recorded, the membership is not kept either.
    room::lock(&service.data().store)
        .unwrap()
        .campaigns
        .execute_batch("DROP TABLE devices;")
        .unwrap();
    let late = Client::new();
    let failed = late.join(&service, &official.token).await.err().unwrap();
    assert_eq!(failed.code, "storage");
    let members: i64 = room::lock(&service.data().store)
        .unwrap()
        .campaigns
        .query_row(
            "SELECT count(*) FROM members WHERE player_id=?1",
            [late.player_id()],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(members, 0);
    service.shutdown().await;
}

#[tokio::test]
async fn admins_are_granted_to_existing_accounts_and_every_admin_action_is_logged() {
    let (_data, config, official, service) = serve_one(Policy::default()).await;
    let (gm, player) = (Client::new(), Client::new());
    gm.join(&service, &official.token)
        .await
        .unwrap()
        .0
        .task
        .abort();
    player
        .join(&service, &official.token)
        .await
        .unwrap()
        .0
        .task
        .abort();
    service.shutdown().await;

    let admin = DataDir::open(&config.data_dir, &config.catalog).unwrap();
    assert_eq!(admin.grant_admin(&id()).err().unwrap().code, "missing");
    admin.grant_admin(&gm.player_id()).unwrap();
    assert_eq!(
        admin.grant_admin(&gm.player_id()).err().unwrap().code,
        "validation"
    );
    assert!(admin
        .accounts()
        .unwrap()
        .iter()
        .any(|a| a.player_id == gm.player_id() && a.admin));
    admin
        .assign_gm(&official.campaign.id, &gm.player_id())
        .unwrap();
    admin.rotate_token(&official.campaign.id).unwrap();
    admin
        .remove_member(&official.campaign.id, &player.player_id())
        .unwrap();
    admin.revoke_admin(&gm.player_id()).unwrap();
    assert_eq!(
        admin.revoke_admin(&gm.player_id()).err().unwrap().code,
        "missing"
    );
    let log = admin.admin_log(50).unwrap();
    let actions: Vec<_> = log.iter().map(|e| e.action.as_str()).collect();
    assert_eq!(
        actions,
        vec![
            "create_campaign",
            "grant_admin",
            "assign_gm",
            "rotate_token",
            "remove_member",
            "revoke_admin"
        ]
    );
    assert!(log.iter().all(|e| e.actor == accounts::CLI_ACTOR));
    assert_eq!(log[4].detail, player.player_id());
    assert_eq!(admin.admin_log(2).unwrap().len(), 2);
}

#[tokio::test]
async fn account_less_rooms_never_create_server_account_tables() {
    let data = tempfile::tempdir().unwrap();
    let store = Store::open(data.path()).unwrap();
    let campaign = Campaign::new(
        "Table".into(),
        store.player_id.clone(),
        Catalog::bundled().unwrap().hash,
    );
    let mut store = store;
    store.put_campaign(&campaign).unwrap();
    let shared = Arc::new(Mutex::new(store));
    let mut hosting = room::start_loopback(
        shared.clone(),
        Arc::new(Catalog::bundled().unwrap()),
        campaign.id.clone(),
        quiet(),
    )
    .await
    .unwrap();
    let player = Client::new();
    let (remote, _) = pokeverse_client::join(
        player.store.clone(),
        player.catalog.clone(),
        JoinRequest {
            address: hosting.info.address.replace("<host-ip>", "127.0.0.1"),
            token: hosting.info.token.clone(),
        },
        quiet(),
    )
    .await
    .unwrap();
    remote.task.abort();
    let store = shared.lock().unwrap();
    assert_eq!(accounts::schema_version(&store.campaigns).unwrap(), 0);
    let tables: i64 = store
        .campaigns
        .query_row(
            "SELECT count(*) FROM sqlite_master WHERE name IN ('accounts','devices','admin_log')",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(tables, 0);
    drop(store);
    let _ = hosting.host.shutdown.send(true);
    let _ = hosting.stop.take().unwrap().send(());
}

// ---- Campaign updates travel as patches. ----

async fn connect_raw(service: &Service, hello: &Hello) -> (Raw, ServerMessage, usize) {
    use futures_util::SinkExt;
    let mut socket = open(service).await.unwrap();
    socket
        .send(tokio_tungstenite::tungstenite::Message::Text(
            serde_json::to_string(hello).unwrap().into(),
        ))
        .await
        .unwrap();
    let (message, size) = next_message(&mut socket).await.unwrap();
    (socket, message, size)
}
/// The next server message and its size on the wire, or `None` if nothing
/// arrives within 300 ms.
async fn next_message(socket: &mut Raw) -> Option<(ServerMessage, usize)> {
    use futures_util::StreamExt;
    loop {
        let frame = tokio::time::timeout(std::time::Duration::from_millis(300), socket.next())
            .await
            .ok()??
            .unwrap();
        if let tokio_tungstenite::tungstenite::Message::Text(text) = frame {
            return Some((serde_json::from_str(&text).unwrap(), text.len()));
        }
    }
}

#[tokio::test]
async fn campaign_changes_reach_each_connection_as_private_patches() {
    use futures_util::SinkExt;
    let (_data, config, official, service) = serve_one(Policy::default()).await;
    let gm_id = id();
    let gm_credential = match connect_raw(
        &service,
        &Hello {
            player_id: gm_id.clone(),
            ..hello(&official.token)
        },
    )
    .await
    .1
    {
        ServerMessage::Welcome { credential, .. } => credential,
        other => panic!("{other:?}"),
    };
    service.shutdown().await;
    DataDir::open(&config.data_dir, &config.catalog)
        .unwrap()
        .assign_gm(&official.campaign.id, &gm_id)
        .unwrap();
    let service = Service::start(&config).await.unwrap();

    let (mut gm, welcome, _) = connect_raw(
        &service,
        &Hello {
            player_id: gm_id.clone(),
            credential: Some(gm_credential),
            ..hello(&official.token)
        },
    )
    .await;
    let ServerMessage::Welcome {
        campaign: mut gm_view,
        ..
    } = welcome
    else {
        panic!("{welcome:?}")
    };
    let observer_id = id();
    let (mut observer, welcome, _) = connect_raw(
        &service,
        &Hello {
            player_id: observer_id.clone(),
            ..hello(&official.token)
        },
    )
    .await;
    let ServerMessage::Welcome {
        campaign: mut observer_view,
        ..
    } = welcome
    else {
        panic!("{welcome:?}")
    };

    for round in 0..3 {
        let command = Command {
            id: id(),
            expected_revision: gm_view.revision,
            action: Action::SetRulesProfile {
                profile: RulesProfile::default(),
                reason: format!("Patch round {round}"),
            },
        };
        gm.send(tokio_tungstenite::tungstenite::Message::Text(
            serde_json::to_string(&command).unwrap().into(),
        ))
        .await
        .unwrap();
        // The commander gets one patch, then a small acknowledgement, and no
        // second copy from the broadcast.
        let (update, update_size) = next_message(&mut gm).await.unwrap();
        let ServerMessage::Patch {
            base_revision,
            revision,
            patch,
        } = update
        else {
            panic!("{update:?}")
        };
        gm_view = pokeverse_protocol::apply(&gm_view, base_revision, revision, &patch).unwrap();
        let (ack, _) = next_message(&mut gm).await.unwrap();
        assert!(
            matches!(&ack, ServerMessage::Acknowledged { command_id, revision } if *command_id == command.id && *revision == gm_view.revision),
            "{ack:?}"
        );
        assert!(next_message(&mut gm).await.is_none(), "duplicate update");

        let (update, _) = next_message(&mut observer).await.unwrap();
        let ServerMessage::Patch {
            base_revision,
            revision,
            patch,
        } = update
        else {
            panic!("{update:?}")
        };
        observer_view =
            pokeverse_protocol::apply(&observer_view, base_revision, revision, &patch).unwrap();

        let truth = service.rooms().hosts()[0].snapshot().unwrap();
        for (player, view) in [(&gm_id, &gm_view), (&observer_id, &observer_view)] {
            assert_eq!(
                serde_json::to_value(view).unwrap(),
                serde_json::to_value(pokeverse_core::privacy::for_player(&truth, player)).unwrap(),
                "patched view must equal the player's private view"
            );
        }
        let full_size = serde_json::to_string(&ServerMessage::Snapshot {
            campaign: gm_view.clone(),
        })
        .unwrap()
        .len();
        assert!(
            update_size * 3 < full_size,
            "patch {update_size} bytes vs snapshot {full_size} bytes"
        );
    }
    service.shutdown().await;
}

// ---- Device sign-in, pairing and revocation (batch 3c). ----

use pokeverse_protocol::AccountRequest;

/// A service hosting "Official" and "Testing".
async fn serve_two() -> (tempfile::TempDir, HostedCampaign, HostedCampaign, Service) {
    let data = tempfile::tempdir().unwrap();
    let config = config(data.path());
    let (official, testing) = {
        let dir = DataDir::open(&config.data_dir, &config.catalog).unwrap();
        (
            dir.create_campaign("Official").unwrap(),
            dir.create_campaign("Testing").unwrap(),
        )
    };
    let service = Service::start(&config).await.unwrap();
    (data, official, testing, service)
}
/// A notify that records every `room-status` payload.
fn statuses() -> (Notify, Arc<Mutex<Vec<serde_json::Value>>>) {
    let seen = Arc::new(Mutex::new(vec![]));
    let sink = seen.clone();
    let notify: Notify = Arc::new(move |event, value| {
        if event == "room-status" {
            sink.lock().unwrap().push(value);
        }
    });
    (notify, seen)
}
fn last_code(seen: &Mutex<Vec<serde_json::Value>>) -> Option<String> {
    seen.lock().unwrap().last()?["code"]
        .as_str()
        .map(str::to_owned)
}
impl Client {
    async fn join_notified(
        &self,
        service: &Service,
        token: &str,
        notify: Notify,
    ) -> Result<(pokeverse_client::Remote, Campaign)> {
        pokeverse_client::join(
            self.store.clone(),
            self.catalog.clone(),
            JoinRequest {
                address: Self::address(service),
                token: token.into(),
            },
            notify,
        )
        .await
    }
    async fn open(
        &self,
        service: &Service,
        campaign_id: &str,
    ) -> Result<(pokeverse_client::Remote, Campaign)> {
        pokeverse_client::open(
            self.store.clone(),
            self.catalog.clone(),
            Self::address(service),
            campaign_id.into(),
            quiet(),
        )
        .await
    }
    fn address_of(config: &Config) -> String {
        format!("ws://{}/room", config.listen)
    }
    fn address(service: &Service) -> String {
        format!("ws://{}/room", service.address())
    }
    async fn account(&self, service: &Service, request: AccountRequest) -> Result<ServerMessage> {
        pokeverse_client::account(&self.store, &self.catalog, &Self::address(service), request)
            .await
    }
    async fn session(&self, service: &Service) -> pokeverse_protocol::AccountView {
        match self
            .account(service, AccountRequest::Session)
            .await
            .unwrap()
        {
            ServerMessage::Account { account } => account,
            other => panic!("{other:?}"),
        }
    }
    /// The device credential this install saved for `service`.
    fn session_credential(&self, service: &Service) -> Option<String> {
        let store = self.store.lock().unwrap();
        let text: String = store
            .library
            .query_row(
                "SELECT value FROM metadata WHERE key=?1",
                [format!("server-session:{}", Self::address(service))],
                |r| r.get(0),
            )
            .ok()?;
        serde_json::from_str::<serde_json::Value>(&text).ok()?["credential"]
            .as_str()
            .map(str::to_owned)
    }
    async fn pairing_code(&self, service: &Service) -> String {
        match self
            .account(service, AccountRequest::CreatePairingCode)
            .await
            .unwrap()
        {
            ServerMessage::PairingCode { code, .. } => code,
            other => panic!("{other:?}"),
        }
    }
}
fn redeem(code: &str) -> AccountRequest {
    AccountRequest::RedeemPairingCode {
        code: code.into(),
        device_name: "Laptop".into(),
    }
}

#[tokio::test]
async fn one_device_signs_in_to_every_campaign_of_its_account() {
    let (_data, official, testing, service) = serve_two().await;
    let player = Client::new();
    player
        .join(&service, &official.token)
        .await
        .unwrap()
        .0
        .task
        .abort();
    // The second campaign admits the same device: no new device, no new identity.
    player
        .join(&service, &testing.token)
        .await
        .unwrap()
        .0
        .task
        .abort();
    let account = player.session(&service).await;
    assert_eq!(account.player_id, player.player_id());
    assert_eq!(account.devices.len(), 1);
    assert_eq!(account.device_id, account.devices[0].id);
    let campaigns: Vec<_> = account.campaigns.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(campaigns, vec!["Official", "Testing"]);
    assert!(account.campaigns.iter().all(|c| !c.gm));

    // Members reconnect by campaign ID without any token.
    let credential = {
        let store = player.store.lock().unwrap();
        let text: String = store
            .library
            .query_row(
                "SELECT value FROM metadata WHERE key=?1",
                [format!("server-session:{}", Client::address(&service))],
                |r| r.get(0),
            )
            .unwrap();
        serde_json::from_str::<serde_json::Value>(&text).unwrap()["credential"]
            .as_str()
            .unwrap()
            .to_owned()
    };
    let by_id = |campaign_id: &str, credential: Option<String>| Hello {
        player_id: player.player_id(),
        campaign_id: Some(campaign_id.into()),
        credential,
        ..hello("")
    };
    let (_socket, welcome, _) = connect_raw(
        &service,
        &by_id(&testing.campaign.id, Some(credential.clone())),
    )
    .await;
    let ServerMessage::Welcome {
        campaign,
        device_id,
        ..
    } = welcome
    else {
        panic!("{welcome:?}")
    };
    assert_eq!(campaign.id, testing.campaign.id);
    assert_eq!(device_id.as_deref(), Some(account.device_id.as_str()));
    // A campaign ID never enrolls anyone, and never works without a credential.
    let stranger = Hello {
        campaign_id: Some(official.campaign.id.clone()),
        ..hello("")
    };
    assert_eq!(
        refusal(&handshake(&service, &stranger).await.unwrap()),
        "authentication"
    );
    assert_eq!(
        refusal(
            &handshake(&service, &by_id(&official.campaign.id, None))
                .await
                .unwrap()
        ),
        "authentication"
    );
    service.shutdown().await;
}

#[tokio::test]
async fn existing_accounts_gain_devices_only_by_pairing() {
    let (_data, official, testing, service) = serve_two().await;
    let player = Client::new();
    player
        .join(&service, &official.token)
        .await
        .unwrap()
        .0
        .task
        .abort();
    // Knowing the player ID and another campaign's token is not enough.
    let impostor = Hello {
        player_id: player.player_id(),
        ..hello(&testing.token)
    };
    assert_eq!(
        refusal(&handshake(&service, &impostor).await.unwrap()),
        "authentication"
    );
    assert_eq!(player.session(&service).await.campaigns.len(), 1);
    service.shutdown().await;
}

#[tokio::test]
async fn pairing_adds_a_device_that_signs_in_as_the_same_player() {
    let (_data, official, testing, service) = serve_two().await;
    let (phone, laptop) = (Client::new(), Client::new());
    phone
        .join(&service, &official.token)
        .await
        .unwrap()
        .0
        .task
        .abort();
    let replaced = phone.pairing_code(&service).await;
    let code = phone.pairing_code(&service).await;
    assert_eq!(code.len(), 9);
    assert_eq!(&code[4..5], "-");
    // Only the newest code works, and it accepts relaxed typing.
    assert_eq!(
        laptop
            .account(&service, redeem(&replaced))
            .await
            .err()
            .unwrap()
            .code,
        "authentication"
    );
    let typed = code.replace('-', " ").to_lowercase();
    let ServerMessage::Paired {
        player_id, account, ..
    } = laptop.account(&service, redeem(&typed)).await.unwrap()
    else {
        panic!("expected Paired")
    };
    assert_eq!(player_id, phone.player_id());
    assert_eq!(account.devices.len(), 2);
    assert_eq!(account.devices[1].name, "Laptop");
    assert_eq!(account.device_id, account.devices[1].id);
    // Codes are single-use.
    assert_eq!(
        Client::new()
            .account(&service, redeem(&code))
            .await
            .err()
            .unwrap()
            .code,
        "authentication"
    );
    // The laptop now acts as the phone's player, in any of its campaigns.
    let (remote, _) = laptop.join(&service, &testing.token).await.unwrap();
    remote.task.abort();
    let account = phone.session(&service).await;
    assert_eq!(account.campaigns.len(), 2);
    assert_eq!(account.devices.len(), 2);
    assert_eq!(laptop.session(&service).await.player_id, phone.player_id());

    // Expired codes are refused.
    let code = phone.pairing_code(&service).await;
    room::lock(&service.data().store)
        .unwrap()
        .campaigns
        .execute("UPDATE pairing_codes SET expires_at=0", [])
        .unwrap();
    assert_eq!(
        Client::new()
            .account(&service, redeem(&code))
            .await
            .err()
            .unwrap()
            .code,
        "authentication"
    );
    let unnamed = AccountRequest::RedeemPairingCode {
        code: phone.pairing_code(&service).await,
        device_name: "  ".into(),
    };
    assert_eq!(
        Client::new()
            .account(&service, unnamed)
            .await
            .err()
            .unwrap()
            .code,
        "validation"
    );
    service.shutdown().await;
}

#[tokio::test]
async fn revoking_a_device_disconnects_it_at_once() {
    let (_data, official, _testing, service) = serve_two().await;
    let (phone, laptop) = (Client::new(), Client::new());
    phone
        .join(&service, &official.token)
        .await
        .unwrap()
        .0
        .task
        .abort();
    let code = phone.pairing_code(&service).await;
    let ServerMessage::Paired {
        credential,
        account,
        ..
    } = laptop.account(&service, redeem(&code)).await.unwrap()
    else {
        panic!("expected Paired")
    };
    let laptop_device = account.device_id.clone();
    let phone_device = account.devices[0].id.clone();
    let laptop_hello = Hello {
        player_id: phone.player_id(),
        campaign_id: Some(official.campaign.id.clone()),
        credential: Some(credential),
        ..hello("")
    };
    let (mut socket, welcome, _) = connect_raw(&service, &laptop_hello).await;
    assert!(matches!(welcome, ServerMessage::Welcome { .. }));

    let ServerMessage::Account { account } = phone
        .account(
            &service,
            AccountRequest::RevokeDevice {
                device_id: laptop_device.clone(),
            },
        )
        .await
        .unwrap()
    else {
        panic!("expected Account")
    };
    assert!(account.devices[1].revoked_at.is_some());
    // The open connection is told and closed without waiting for a reconnect.
    let (closing, _) = next_message(&mut socket).await.unwrap();
    assert_eq!(refusal(&closing), "revoked");
    // The device cannot come back, and that refusal does not count as guessing.
    for _ in 0..12 {
        assert_eq!(
            refusal(&handshake(&service, &laptop_hello).await.unwrap()),
            "revoked"
        );
    }
    phone.session(&service).await;

    // A player cannot revoke someone else's device or their own last one.
    let other = Client::new();
    other
        .join(&service, &official.token)
        .await
        .unwrap()
        .0
        .task
        .abort();
    let foreign = AccountRequest::RevokeDevice {
        device_id: other.session(&service).await.device_id,
    };
    assert_eq!(
        phone.account(&service, foreign).await.err().unwrap().code,
        "missing"
    );
    let last = AccountRequest::RevokeDevice {
        device_id: phone_device.clone(),
    };
    assert_eq!(
        phone.account(&service, last).await.err().unwrap().code,
        "validation"
    );
    service.shutdown().await;
}

#[tokio::test]
async fn a_revoked_desktop_client_stops_reconnecting() {
    let (_data, official, testing, service) = serve_two().await;
    let (phone, laptop) = (Client::new(), Client::new());
    phone
        .join(&service, &official.token)
        .await
        .unwrap()
        .0
        .task
        .abort();
    let code = phone.pairing_code(&service).await;
    let ServerMessage::Paired { account, .. } =
        laptop.account(&service, redeem(&code)).await.unwrap()
    else {
        panic!("expected Paired")
    };
    let (notify, seen) = statuses();
    let (remote, _) = laptop
        .join_notified(&service, &testing.token, notify)
        .await
        .unwrap();
    phone
        .account(
            &service,
            AccountRequest::RevokeDevice {
                device_id: account.device_id,
            },
        )
        .await
        .unwrap();
    // The client stops at once and tells the interface why.
    tokio::time::timeout(std::time::Duration::from_secs(8), remote.task)
        .await
        .expect("the client gives up once its device is signed out")
        .unwrap();
    assert_eq!(last_code(&seen).as_deref(), Some("revoked"));
    assert_eq!(state(seen.lock().unwrap().last().unwrap()), "withdrawn");
    // The signed-out device keeps nothing of that account's campaigns.
    let cleared = seen.lock().unwrap().last().unwrap()["cleared"].clone();
    assert_eq!(cleared, serde_json::json!([testing.campaign.id]));
    assert!(laptop
        .store
        .lock()
        .unwrap()
        .saved_views()
        .unwrap()
        .is_empty());
    service.shutdown().await;
}

#[tokio::test]
async fn administrators_revoke_any_device_and_device_changes_are_logged() {
    let data = tempfile::tempdir().unwrap();
    let config = config(data.path());
    let official = DataDir::open(&config.data_dir, &config.catalog)
        .unwrap()
        .create_campaign("Official")
        .unwrap();
    let service = Service::start(&config).await.unwrap();
    let (phone, laptop) = (Client::new(), Client::new());
    phone
        .join(&service, &official.token)
        .await
        .unwrap()
        .0
        .task
        .abort();
    let code = phone.pairing_code(&service).await;
    laptop.account(&service, redeem(&code)).await.unwrap();
    let devices = phone.session(&service).await.devices;
    service.shutdown().await;

    let admin = DataDir::open(&config.data_dir, &config.catalog).unwrap();
    // Unlike a player, an administrator may sign out the last device.
    admin.revoke_device(&devices[0].id).unwrap();
    admin.revoke_device(&devices[1].id).unwrap();
    assert_eq!(
        admin.revoke_device(&devices[1].id).err().unwrap().code,
        "validation"
    );
    assert_eq!(admin.revoke_device(&id()).err().unwrap().code, "missing");
    let log = admin.admin_log(50).unwrap();
    let actions: Vec<_> = log
        .iter()
        .map(|e| (e.actor.as_str(), e.action.as_str()))
        .collect();
    let player = phone.player_id();
    assert_eq!(
        actions,
        vec![
            (accounts::CLI_ACTOR, "create_campaign"),
            (player.as_str(), "pair_device"),
            (accounts::CLI_ACTOR, "revoke_device"),
            (accounts::CLI_ACTOR, "revoke_device"),
        ]
    );
    assert_eq!(log[1].detail, "Laptop");
}

#[tokio::test]
async fn account_less_rooms_refuse_account_requests() {
    let data = tempfile::tempdir().unwrap();
    let mut store = Store::open(data.path()).unwrap();
    let campaign = Campaign::new(
        "Table".into(),
        store.player_id.clone(),
        Catalog::bundled().unwrap().hash,
    );
    store.put_campaign(&campaign).unwrap();
    let mut hosting = room::start_loopback(
        Arc::new(Mutex::new(store)),
        Arc::new(Catalog::bundled().unwrap()),
        campaign.id.clone(),
        quiet(),
    )
    .await
    .unwrap();
    let address = hosting.info.address.replace("<host-ip>", "127.0.0.1");
    let player = Client::new();
    let (remote, _) = pokeverse_client::join(
        player.store.clone(),
        player.catalog.clone(),
        JoinRequest {
            address: address.clone(),
            token: hosting.info.token.clone(),
        },
        quiet(),
    )
    .await
    .unwrap();
    remote.task.abort();
    // In a LAN room the install is itself.
    let players = pokeverse_client::campaign_players(&player.store.lock().unwrap()).unwrap();
    assert_eq!(players[&campaign.id], player.player_id());
    // A LAN room sends no device, so the client keeps no server session…
    let signed_out = pokeverse_client::account(
        &player.store,
        &player.catalog,
        &address,
        AccountRequest::Session,
    )
    .await
    .err()
    .unwrap();
    assert_eq!(signed_out.code, "signed_out");
    // …and the room refuses account requests outright.
    let refused = pokeverse_client::account(
        &player.store,
        &player.catalog,
        &address,
        redeem("ABCD-2345"),
    )
    .await
    .err()
    .unwrap();
    assert_eq!(refused.code, "unsupported");
    let _ = hosting.host.shutdown.send(true);
    let _ = hosting.stop.take().unwrap().send(());
}

// ---- Administration with live effects (batch 3e), server-local only. ----

use pokeverse_protocol::{AdminOverview, AdminReply, AdminRequest};

/// The actor a server-local tool records.
const TUI: &str = "server-tui";
async fn administer(service: &Service, request: AdminRequest) -> Result<AdminReply> {
    service.rooms().administer(TUI, &request)
}
async fn admin_overview(service: &Service, request: AdminRequest) -> AdminOverview {
    match administer(service, request).await.unwrap() {
        AdminReply::Overview { overview } => overview,
        other => panic!("{other:?}"),
    }
}

/// A running server hosting "Official" whose first member is an administrator.
async fn serve_with_admin() -> (tempfile::TempDir, HostedCampaign, Service, Client) {
    let (data, _config, official, service) = serve_one(Policy::default()).await;
    let admin = Client::new();
    admin
        .join(&service, &official.token)
        .await
        .unwrap()
        .0
        .task
        .abort();
    // The first administrator is granted on the server machine.
    service.data().grant_admin(&admin.player_id()).unwrap();
    (data, official, service, admin)
}

#[tokio::test]
async fn administration_takes_effect_on_the_running_server() {
    let (_data, official, service, admin) = serve_with_admin().await;
    let player = Client::new();
    player
        .join(&service, &official.token)
        .await
        .unwrap()
        .0
        .task
        .abort();
    // Room connections cannot administer, even an administrator's.
    let mut attempt = serde_json::to_value(Hello {
        player_id: admin.player_id(),
        credential: admin.session_credential(&service),
        ..hello("")
    })
    .unwrap();
    attempt["request"] = serde_json::json!({"type": "admin", "request": {"type": "overview"}});
    let (mut socket, _) = tokio_tungstenite::connect_async(Client::address(&service))
        .await
        .unwrap();
    {
        use futures_util::SinkExt;
        socket
            .send(tokio_tungstenite::tungstenite::Message::Text(
                attempt.to_string().into(),
            ))
            .await
            .unwrap();
    }
    assert_eq!(
        refusal(&next_message(&mut socket).await.unwrap().0),
        "format"
    );

    let overview = admin_overview(&service, AdminRequest::Overview).await;
    assert_eq!(overview.campaigns.len(), 1);
    assert_eq!(overview.campaigns[0].token, official.token);
    assert!(overview.campaigns[0].hosted);
    assert_eq!(overview.campaigns[0].gm_id, None);
    assert_eq!(overview.accounts.len(), 2);
    assert!(overview
        .accounts
        .iter()
        .any(|a| a.admin && a.player_id == admin.player_id()));

    // A new campaign is hosted at once.
    let AdminReply::Created { campaign: testing } = administer(
        &service,
        AdminRequest::CreateCampaign {
            name: "Testing".into(),
        },
    )
    .await
    .unwrap() else {
        panic!("expected Created")
    };
    assert_eq!(testing.name, "Testing");
    assert!(testing.hosted);
    let (remote, c) = Client::new().join(&service, &testing.token).await.unwrap();
    assert_eq!(c.id, testing.id);
    remote.task.abort();

    // A rotated token stops enrolling at once; members keep the old one.
    let overview = admin_overview(
        &service,
        AdminRequest::RotateToken {
            campaign_id: official.campaign.id.clone(),
        },
    )
    .await;
    let rotated = overview
        .campaigns
        .iter()
        .find(|c| c.id == official.campaign.id)
        .unwrap();
    assert_ne!(rotated.token, official.token);
    assert_eq!(rotated.retired_tokens, 1);
    let refused = Client::new()
        .join(&service, &official.token)
        .await
        .err()
        .unwrap();
    assert_eq!(refused.code, "authentication");
    Client::new()
        .join(&service, &rotated.token)
        .await
        .unwrap()
        .0
        .task
        .abort();
    player
        .join(&service, &official.token)
        .await
        .unwrap()
        .0
        .task
        .abort();

    // Appointing a GM reaches connected players as a campaign update.
    let watcher_id = id();
    let (mut watcher, welcome, _) = connect_raw(
        &service,
        &Hello {
            player_id: watcher_id.clone(),
            ..hello(&rotated.token)
        },
    )
    .await;
    let ServerMessage::Welcome {
        campaign,
        credential: watcher_credential,
        ..
    } = welcome
    else {
        panic!("{welcome:?}")
    };
    let overview = admin_overview(
        &service,
        AdminRequest::AssignGm {
            campaign_id: official.campaign.id.clone(),
            player_id: player.player_id(),
        },
    )
    .await;
    assert_eq!(
        overview
            .campaigns
            .iter()
            .find(|c| c.id == official.campaign.id)
            .unwrap()
            .gm_id,
        Some(player.player_id())
    );
    let (update, _) = next_message(&mut watcher).await.unwrap();
    let revision = match update {
        ServerMessage::Patch { revision, .. } => revision,
        ServerMessage::Snapshot { campaign } => campaign.revision,
        other => panic!("{other:?}"),
    };
    assert_eq!(revision, campaign.revision + 1);
    // A new GM changes what the tabletop shows: a fresh view follows.
    let (update, _) = next_message(&mut watcher).await.unwrap();
    assert!(matches!(update, ServerMessage::Table { .. }), "{update:?}");

    // Removing a member disconnects them at once, and they cannot return.
    admin_overview(
        &service,
        AdminRequest::RemoveMember {
            campaign_id: official.campaign.id.clone(),
            player_id: watcher_id.clone(),
        },
    )
    .await;
    let (closing, _) = next_message(&mut watcher).await.unwrap();
    assert_eq!(refusal(&closing), "removed");
    let back = Hello {
        player_id: watcher_id.clone(),
        credential: Some(watcher_credential),
        ..hello(&rotated.token)
    };
    let back = Hello {
        token: String::new(),
        campaign_id: Some(official.campaign.id.clone()),
        ..back
    };
    assert_eq!(
        refusal(&handshake(&service, &back).await.unwrap()),
        "not_member"
    );
    assert_eq!(
        administer(
            &service,
            AdminRequest::AssignGm {
                campaign_id: id(),
                player_id: watcher_id,
            },
        )
        .await
        .err()
        .unwrap()
        .code,
        "missing"
    );

    let log = admin_overview(&service, AdminRequest::Overview).await.log;
    let remote: Vec<_> = log
        .iter()
        .filter(|e| e.actor == TUI)
        .map(|e| e.action.as_str())
        .collect();
    assert_eq!(
        remote,
        vec![
            "create_campaign",
            "rotate_token",
            "assign_gm",
            "remove_member"
        ]
    );
    service.shutdown().await;
}

#[tokio::test]
async fn a_removed_desktop_client_stops_reconnecting() {
    let (_data, official, service, _admin) = serve_with_admin().await;
    let player = Client::new();
    let (notify, seen) = statuses();
    let (remote, _) = player
        .join_notified(&service, &official.token, notify)
        .await
        .unwrap();
    admin_overview(
        &service,
        AdminRequest::RemoveMember {
            campaign_id: official.campaign.id.clone(),
            player_id: player.player_id(),
        },
    )
    .await;
    tokio::time::timeout(std::time::Duration::from_secs(8), remote.task)
        .await
        .expect("the client gives up once it is no longer a member")
        .unwrap();
    assert_eq!(last_code(&seen).as_deref(), Some("removed"));
    assert_eq!(state(seen.lock().unwrap().last().unwrap()), "withdrawn");
    // That campaign's saved view goes with the membership.
    assert!(player
        .store
        .lock()
        .unwrap()
        .saved_views()
        .unwrap()
        .is_empty());
    service.shutdown().await;
}

#[tokio::test]
async fn pairing_to_another_account_deletes_the_previous_accounts_saved_views() {
    let (_data, official, _testing, service) = serve_two().await;
    let (phone, laptop) = (Client::new(), Client::new());
    phone
        .join(&service, &official.token)
        .await
        .unwrap()
        .0
        .task
        .abort();
    // The laptop first joins as itself, which saves its own view.
    laptop
        .join(&service, &official.token)
        .await
        .unwrap()
        .0
        .task
        .abort();
    let own = laptop.store.lock().unwrap().saved_views().unwrap();
    assert_eq!(own.len(), 1);
    assert_eq!(own[0].player_id, laptop.player_id());
    let code = phone.pairing_code(&service).await;
    laptop.account(&service, redeem(&code)).await.unwrap();
    assert!(laptop
        .store
        .lock()
        .unwrap()
        .saved_views()
        .unwrap()
        .is_empty());
    // Opening the campaign again saves it as the paired account.
    let (remote, _) = laptop.open(&service, &official.campaign.id).await.unwrap();
    remote.task.abort();
    let paired = laptop.store.lock().unwrap().saved_views().unwrap();
    assert_eq!(paired[0].player_id, phone.player_id());
    service.shutdown().await;
}

// ---- Saved views per account (batch 5a). ----

fn sign_in(store: &Store, server: &str, player: &str) {
    store
        .library
        .execute(
            "INSERT INTO metadata VALUES (?1,?2) ON CONFLICT(key) DO UPDATE SET value=excluded.value",
            rusqlite::params![
                format!("server-session:{server}"),
                serde_json::json!({"player_id": player, "credential": "secret"}).to_string()
            ],
        )
        .unwrap();
}
fn saved(store: &Store) -> Vec<(String, String, String)> {
    let mut views: Vec<_> = store
        .saved_views()
        .unwrap()
        .into_iter()
        .map(|v| (v.name, v.server, v.player_id))
        .collect();
    views.sort();
    views
}

#[test]
fn saved_views_record_where_they_came_from_and_clear_by_scope() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path()).unwrap();
    let campaign = |name: &str| {
        let mut c = Campaign::new(name.into(), "gm".into(), Catalog::bundled().unwrap().hash);
        c.revision = 5;
        c
    };
    let (a, b, c, d) = (campaign("A"), campaign("B"), campaign("C"), campaign("D"));
    store.save_view(&a, "ws://one", "p1").unwrap();
    store.save_view(&b, "ws://one", "p2").unwrap();
    store.save_view(&c, "ws://two", "p1").unwrap();
    store.save_view(&d, "ws://three", "p3").unwrap();
    let row = |name: &str, server: &str, player: &str| (name.into(), server.into(), player.into());
    assert_eq!(
        saved(&store),
        vec![
            row("A", "ws://one", "p1"),
            row("B", "ws://one", "p2"),
            row("C", "ws://two", "p1"),
            row("D", "ws://three", "p3"),
        ]
    );
    // An older view never replaces a newer one.
    let mut older = a.clone();
    older.revision = 1;
    older.name = "Old A".into();
    store.save_view(&older, "ws://one", "p1").unwrap();
    assert_eq!(saved(&store)[0], row("A", "ws://one", "p1"));
    // A full view from the server replaces it whatever its revision (after
    // the server restored a backup).
    store.replace_view(&older, "ws://one", "p1").unwrap();
    assert!(saved(&store).contains(&row("Old A", "ws://one", "p1")));

    use pokeverse_core::store::SavedScope;
    let clear = |scope| store.clear_saved(scope).unwrap();
    assert_eq!(
        clear(SavedScope::Campaign {
            server: "ws://one",
            campaign_id: &a.id
        }),
        vec![a.id.clone()]
    );
    assert_eq!(
        clear(SavedScope::Player {
            server: "ws://one",
            player: "p2"
        }),
        vec![b.id.clone()]
    );
    assert_eq!(clear(SavedScope::Server("ws://two")), vec![c.id.clone()]);
    assert_eq!(clear(SavedScope::One(&d.id)), vec![d.id.clone()]);
    assert!(store.saved_views().unwrap().is_empty());
}

#[test]
fn only_views_of_current_sign_ins_are_listed() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path()).unwrap();
    let me = store.player_id.clone();
    let campaign =
        |name: &str| Campaign::new(name.into(), "gm".into(), Catalog::bundled().unwrap().hash);
    let (one, alone, own, gone) = (
        campaign("One"),
        campaign("Alone"),
        campaign("Own"),
        campaign("Gone"),
    );
    sign_in(&store, "ws://a", "p1");
    sign_in(&store, "ws://c", "p3");
    store.save_view(&one, "ws://a", "p1").unwrap();
    store.save_view(&alone, "ws://c", "p3").unwrap();
    // Views of rooms without accounts count when saved as this install.
    store.save_view(&own, "ws://lan", &me).unwrap();
    // Saved as another player than the one signed in now: not listed.
    store.save_view(&gone, "ws://a", "p2").unwrap();
    let names = |store: &Store| {
        let mut names: Vec<_> = pokeverse_client::visible_saved(store)
            .unwrap()
            .into_iter()
            .map(|v| v.name)
            .collect();
        names.sort();
        names
    };
    assert_eq!(names(&store), ["Alone", "One", "Own"]);
    // Another player now signed in to ws://c: its earlier view is hidden.
    sign_in(&store, "ws://c", "p9");
    assert!(!names(&store).contains(&"Alone".to_string()));
    // Forgetting a server deletes its views and says which.
    let mut forgotten = pokeverse_client::forget_server(&store, "ws://a").unwrap();
    forgotten.sort();
    let mut expected = vec![one.id.clone(), gone.id.clone()];
    expected.sort();
    assert_eq!(forgotten, expected);
}

#[tokio::test]
async fn recovery_codes_devices_and_administrators_are_managed_on_the_server() {
    let (_data, official, service, admin) = serve_with_admin().await;
    let player = Client::new();
    player
        .join(&service, &official.token)
        .await
        .unwrap()
        .0
        .task
        .abort();
    let player_device = player.session(&service).await.device_id;

    // Signing out a player's last device is allowed for an administrator.
    let (mut socket, _, _) = connect_raw(
        &service,
        &Hello {
            player_id: player.player_id(),
            campaign_id: Some(official.campaign.id.clone()),
            credential: player.session_credential(&service),
            ..hello("")
        },
    )
    .await;
    let overview = admin_overview(
        &service,
        AdminRequest::RevokeDevice {
            device_id: player_device,
        },
    )
    .await;
    let account = overview
        .accounts
        .iter()
        .find(|a| a.player_id == player.player_id())
        .unwrap();
    assert!(account.devices[0].revoked_at.is_some());
    assert_eq!(
        refusal(&next_message(&mut socket).await.unwrap().0),
        "revoked"
    );

    // A recovery code brings the player back on a new device.
    let AdminReply::RecoveryCode { code, expires_at } = administer(
        &service,
        AdminRequest::CreateRecoveryCode {
            player_id: player.player_id(),
        },
    )
    .await
    .unwrap() else {
        panic!("expected a code")
    };
    assert!(expires_at - accounts::now() > accounts::PAIRING_TTL);
    let replacement = Client::new();
    let ServerMessage::Paired { player_id, .. } =
        replacement.account(&service, redeem(&code)).await.unwrap()
    else {
        panic!("expected Paired")
    };
    assert_eq!(player_id, player.player_id());
    replacement
        .join(&service, &official.token)
        .await
        .unwrap()
        .0
        .task
        .abort();
    assert_eq!(
        administer(
            &service,
            AdminRequest::CreateRecoveryCode { player_id: id() }
        )
        .await
        .err()
        .unwrap()
        .code,
        "missing"
    );

    // Administration is local-only, so the role carries no lockout risk:
    // any administrator, the last included, can be revoked.
    let step_down = AdminRequest::RevokeAdmin {
        player_id: admin.player_id(),
    };
    admin_overview(
        &service,
        AdminRequest::GrantAdmin {
            player_id: player.player_id(),
        },
    )
    .await;
    admin_overview(&service, step_down).await;
    let admins: Vec<_> = admin_overview(&service, AdminRequest::Overview)
        .await
        .accounts
        .into_iter()
        .filter(|a| a.admin)
        .map(|a| a.player_id)
        .collect();
    assert_eq!(admins, vec![player.player_id()]);
    let overview = admin_overview(
        &service,
        AdminRequest::RevokeAdmin {
            player_id: player.player_id(),
        },
    )
    .await;
    assert!(overview.accounts.iter().all(|a| !a.admin));
    let actions: Vec<_> = overview.log.iter().map(|e| e.action.as_str()).collect();
    assert_eq!(
        &actions[actions.len() - 6..],
        [
            "revoke_device",
            "recovery_code",
            "pair_device",
            "grant_admin",
            "revoke_admin",
            "revoke_admin"
        ]
    );
    service.shutdown().await;
}

#[test]
fn the_command_line_issues_recovery_codes() {
    let data = tempfile::tempdir().unwrap();
    let config = config(data.path());
    let dir = DataDir::open(&config.data_dir, &config.catalog).unwrap();
    assert_eq!(dir.recovery_code(&id()).err().unwrap().code, "missing");
}

// ---- Desktop plumbing for the player screens (batch 3f). ----

#[tokio::test]
async fn members_open_campaigns_by_id_and_installs_remember_who_they_are() {
    let (_data, official, testing, service) = serve_two().await;
    let (phone, laptop) = (Client::new(), Client::new());
    phone
        .join(&service, &official.token)
        .await
        .unwrap()
        .0
        .task
        .abort();
    // Opening by ID needs a sign-in on that server.
    assert_eq!(
        laptop
            .open(&service, &official.campaign.id)
            .await
            .err()
            .unwrap()
            .code,
        "signed_out"
    );
    let code = phone.pairing_code(&service).await;
    laptop.account(&service, redeem(&code)).await.unwrap();
    let (remote, campaign) = laptop.open(&service, &official.campaign.id).await.unwrap();
    assert_eq!(campaign.id, official.campaign.id);
    remote.task.abort();
    // A campaign the account never joined is not opened by ID.
    assert_eq!(
        laptop
            .open(&service, &testing.campaign.id)
            .await
            .err()
            .unwrap()
            .code,
        "not_member"
    );

    // The laptop remembers that it is the phone's player there and on the server.
    let (players, servers) = {
        let store = laptop.store.lock().unwrap();
        (
            pokeverse_client::campaign_players(&store).unwrap(),
            pokeverse_client::known_servers(&store).unwrap(),
        )
    };
    assert_eq!(players[&official.campaign.id], phone.player_id());
    assert_ne!(phone.player_id(), laptop.player_id());
    assert_eq!(
        servers,
        vec![pokeverse_protocol::KnownServer {
            address: Client::address(&service),
            player_id: phone.player_id(),
        }]
    );

    // Forgetting the server is local: the sign-in goes, the device stays.
    pokeverse_client::forget_server(&laptop.store.lock().unwrap(), &Client::address(&service))
        .unwrap();
    assert!(
        pokeverse_client::known_servers(&laptop.store.lock().unwrap())
            .unwrap()
            .is_empty()
    );
    assert_eq!(
        laptop
            .open(&service, &official.campaign.id)
            .await
            .err()
            .unwrap()
            .code,
        "signed_out"
    );
    assert_eq!(phone.session(&service).await.devices.len(), 2);
    service.shutdown().await;
}

#[tokio::test]
async fn players_set_display_names_that_the_server_shows() {
    let (_data, official, _testing, service) = serve_two().await;
    let player = Client::new();
    player
        .join(&service, &official.token)
        .await
        .unwrap()
        .0
        .task
        .abort();
    let rename = |name: &str| AccountRequest::SetDisplayName { name: name.into() };
    let ServerMessage::Account { account } =
        player.account(&service, rename("  Ash  ")).await.unwrap()
    else {
        panic!("expected Account")
    };
    assert_eq!(account.display_name.as_deref(), Some("Ash"));
    let stored = |service: &Service| {
        service
            .data()
            .accounts()
            .unwrap()
            .into_iter()
            .find(|a| a.player_id == player.player_id())
            .unwrap()
            .display_name
    };
    assert_eq!(stored(&service).as_deref(), Some("Ash"));
    for bad in ["x".repeat(41), "Ash\nKetchum".into()] {
        assert_eq!(
            player
                .account(&service, rename(&bad))
                .await
                .err()
                .unwrap()
                .code,
            "validation"
        );
    }
    assert_eq!(stored(&service).as_deref(), Some("Ash"));
    player.account(&service, rename("")).await.unwrap();
    assert_eq!(stored(&service), None);
    service.shutdown().await;
}

// ---- The local admin channel. ----

/// One raw line on the admin socket and the server's answer.
#[cfg(unix)]
fn raw_admin(socket: &Path, line: &str) -> pokeverse_protocol::AdminResponse {
    use std::io::{BufRead, BufReader, Write};
    let mut stream = std::os::unix::net::UnixStream::connect(socket).unwrap();
    stream.write_all(line.as_bytes()).unwrap();
    let mut answer = String::new();
    BufReader::new(&stream).read_line(&mut answer).unwrap();
    serde_json::from_str(&answer).unwrap()
}

#[cfg(unix)]
#[tokio::test]
async fn the_admin_socket_acts_on_the_running_server() {
    use std::os::unix::fs::PermissionsExt;
    let (_data, config, official, service) = serve_one(Policy::default()).await;
    let socket = crate::local::socket_path(&config.data_dir);
    let mode = std::fs::metadata(&socket).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o600, "only the server's user may administer");
    // The CLI's path, run off the async threads as the real CLI would.
    let run = |request: AdminRequest| {
        let config = config.clone();
        async move {
            tokio::task::spawn_blocking(move || {
                crate::local::administer(&config, "server-cli", &request)
            })
            .await
            .unwrap()
        }
    };

    // A campaign created while the server runs is joinable at once.
    let AdminReply::Created { campaign } = run(AdminRequest::CreateCampaign {
        name: "Live".into(),
    })
    .await
    .unwrap() else {
        panic!("expected Created")
    };
    assert!(campaign.hosted);
    Client::new()
        .join(&service, &campaign.token)
        .await
        .unwrap()
        .0
        .task
        .abort();

    // Removing a member disconnects them at once.
    let player_id = id();
    let (mut player, _, _) = connect_raw(
        &service,
        &Hello {
            player_id: player_id.clone(),
            ..hello(&official.token)
        },
    )
    .await;
    run(AdminRequest::RemoveMember {
        campaign_id: official.campaign.id.clone(),
        player_id,
    })
    .await
    .unwrap();
    assert_eq!(
        refusal(&next_message(&mut player).await.unwrap().0),
        "removed"
    );

    // Backups and imports work without stopping the server.
    let AdminReply::Backup { path } = run(AdminRequest::Backup { keep: 2 }).await.unwrap() else {
        panic!("expected Backup")
    };
    assert!(Path::new(&path).join("campaigns.db").exists());

    // Only server-side tools may act, and only with well-formed requests.
    assert_eq!(
        crate::local::administer(&config, "player", &AdminRequest::Overview)
            .err()
            .unwrap()
            .code,
        "validation"
    );
    let (forged, malformed) = {
        let socket = socket.clone();
        tokio::task::spawn_blocking(move || {
            (
                raw_admin(
                    &socket,
                    "{\"actor\":\"someone\",\"request\":{\"type\":\"overview\"}}\n",
                ),
                raw_admin(&socket, "not json\n"),
            )
        })
        .await
        .unwrap()
    };
    for (response, code) in [(forged, "validation"), (malformed, "format")] {
        match response {
            pokeverse_protocol::AdminResponse::Error { error } => assert_eq!(error.code, code),
            other => panic!("{other:?}"),
        }
    }
    let AdminReply::Overview { overview } = run(AdminRequest::Overview).await.unwrap() else {
        panic!("expected Overview")
    };
    let actors: std::collections::BTreeSet<_> =
        overview.log.iter().map(|e| e.actor.as_str()).collect();
    assert_eq!(actors.into_iter().collect::<Vec<_>>(), vec!["server-cli"]);

    // Once the server stops, the socket is gone and commands run in-process.
    service.shutdown().await;
    assert!(!socket.exists());
    let AdminReply::Overview { overview } = run(AdminRequest::Overview).await.unwrap() else {
        panic!("expected Overview")
    };
    assert_eq!(overview.campaigns.len(), 2);
}

#[cfg(unix)]
#[tokio::test]
async fn admin_commands_without_a_running_server_run_in_process() {
    let data = tempfile::tempdir().unwrap();
    let config = config(data.path());
    std::fs::create_dir_all(&config.data_dir).unwrap();
    // A socket left by a server that was killed accepts no connection.
    drop(
        std::os::unix::net::UnixListener::bind(crate::local::socket_path(&config.data_dir))
            .unwrap(),
    );
    let AdminReply::Created { campaign } = crate::local::administer(
        &config,
        "server-cli",
        &AdminRequest::CreateCampaign {
            name: "Offline".into(),
        },
    )
    .unwrap() else {
        panic!("expected Created")
    };
    assert!(campaign.hosted);

    // While something holds the data directory without a socket, commands
    // say so instead of waiting.
    {
        let _held = DataDir::open(&config.data_dir, &config.catalog).unwrap();
        assert_eq!(
            crate::local::administer(&config, "server-cli", &AdminRequest::Overview)
                .err()
                .unwrap()
                .code,
            "locked"
        );
    }

    // The server replaces the stale socket and hosts the campaign.
    let service = Service::start(&config).await.unwrap();
    Client::new()
        .join(&service, &campaign.token)
        .await
        .unwrap()
        .0
        .task
        .abort();
    service.shutdown().await;
}

// ---- Batch 3 acceptance: the final shape, end to end. ----

/// Sends one command through a client connection and waits for the result.
async fn command(
    remote: &pokeverse_client::Remote,
    revision: u32,
    action: Action,
) -> Result<Campaign> {
    let (reply, response) = tokio::sync::oneshot::channel();
    remote
        .sender
        .send((
            Command {
                id: id(),
                expected_revision: revision,
                action,
            },
            reply,
        ))
        .await
        .unwrap();
    tokio::time::timeout(std::time::Duration::from_secs(10), response)
        .await
        .expect("no answer within 10 seconds")
        .unwrap()
}

#[cfg(unix)]
#[tokio::test]
async fn batch_3_acceptance_server_admin_and_clients_end_to_end() {
    let data = tempfile::tempdir().unwrap();
    let mut config = config(data.path());
    // A real server keeps its address across restarts, and installs keep
    // their sign-in per address: reserve one port for both runs.
    config.listen = std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap();
    let config = config;
    let service = Service::start(&config).await.unwrap();
    let admin = |request: AdminRequest| {
        let config = config.clone();
        async move {
            tokio::task::spawn_blocking(move || {
                crate::local::administer(&config, "server-cli", &request)
            })
            .await
            .unwrap()
        }
    };

    // 1. The administrator creates the campaign on the running server.
    let AdminReply::Created { campaign: official } = admin(AdminRequest::CreateCampaign {
        name: "Official".into(),
    })
    .await
    .unwrap() else {
        panic!("expected Created")
    };

    // 2. Three installs accept the invitation: the future GM and two players.
    let (gm, player, other) = (Client::new(), Client::new(), Client::new());
    for install in [&gm, &player, &other] {
        install
            .join(&service, &official.token)
            .await
            .unwrap()
            .0
            .task
            .abort();
    }

    // 3. The administrator appoints the GM; only the GM may act as one.
    admin(AdminRequest::AssignGm {
        campaign_id: official.id.clone(),
        player_id: gm.player_id(),
    })
    .await
    .unwrap();
    let rules = || Action::SetRulesProfile {
        profile: RulesProfile::default(),
        reason: "Acceptance".into(),
    };
    let (player_remote, view) = player.open(&service, &official.id).await.unwrap();
    assert_eq!(view.gm_id, gm.player_id());
    let refused = command(&player_remote, view.revision, rules())
        .await
        .err()
        .unwrap();
    assert_eq!(refused.code, "permission");
    let (gm_remote, view) = gm.open(&service, &official.id).await.unwrap();
    let after_rules = command(&gm_remote, view.revision, rules()).await.unwrap();

    // 4. The player creates a trainer in the campaign; its equipment stays
    // private to its owner.
    let trainer = private_trainer(&player.player_id());
    let synced = command(&player_remote, after_rules.revision, create(&trainer))
        .await
        .unwrap();
    gm_remote.task.abort();
    assert!(synced.sheets[&trainer.id].stored_items.is_some());
    player_remote.task.abort();
    let (other_remote, seen) = other.open(&service, &official.id).await.unwrap();
    assert!(seen.sheets.contains_key(&trainer.id));
    assert!(
        seen.sheets[&trainer.id].stored_items.is_none(),
        "another player never receives the owner's equipment"
    );
    other_remote.task.abort();

    // 5. The player pairs a laptop, which plays as the same player.
    let laptop = Client::new();
    let code = player.pairing_code(&service).await;
    laptop.account(&service, redeem(&code)).await.unwrap();
    let (notify, statuses) = statuses();
    let (laptop_remote, own) = pokeverse_client::open(
        laptop.store.clone(),
        laptop.catalog.clone(),
        Client::address(&service),
        official.id.clone(),
        notify,
    )
    .await
    .unwrap();
    assert!(own.sheets[&trainer.id].stored_items.is_some());

    // 6. Signing the laptop out from the phone disconnects it for good.
    let laptop_device = laptop.session(&service).await.device_id;
    player
        .account(
            &service,
            AccountRequest::RevokeDevice {
                device_id: laptop_device,
            },
        )
        .await
        .unwrap();
    tokio::time::timeout(std::time::Duration::from_secs(8), laptop_remote.task)
        .await
        .expect("the laptop stops once signed out")
        .unwrap();
    assert_eq!(last_code(&statuses).as_deref(), Some("revoked"));

    // 7. After a restart everything accepted is still there.
    service.shutdown().await;
    let service = Service::start(&config).await.unwrap();
    let (gm_remote, reloaded) = gm.open(&service, &official.id).await.unwrap();
    assert_eq!(reloaded.revision, synced.revision);
    assert_eq!(reloaded.gm_id, gm.player_id());
    assert!(reloaded.sheets.contains_key(&trainer.id));
    gm_remote.task.abort();
    assert_eq!(
        laptop
            .open(&service, &official.id)
            .await
            .err()
            .unwrap()
            .code,
        "revoked"
    );
    let (player_remote, _) = player.open(&service, &official.id).await.unwrap();
    player_remote.task.abort();
    let AdminReply::Overview { overview } = admin(AdminRequest::Overview).await.unwrap() else {
        panic!("expected Overview")
    };
    let actions: Vec<_> = overview.log.iter().map(|e| e.action.as_str()).collect();
    assert_eq!(
        actions,
        vec![
            "create_campaign",
            "assign_gm",
            "pair_device",
            "revoke_device"
        ]
    );
    service.shutdown().await;
}

/// Sends a command with a chosen ID, to retry it as a lost acknowledgement
/// would.
async fn command_with_id(
    remote: &pokeverse_client::Remote,
    command_id: &str,
    revision: u32,
    action: Action,
) -> Result<Campaign> {
    let (reply, response) = tokio::sync::oneshot::channel();
    remote
        .sender
        .send((
            Command {
                id: command_id.into(),
                expected_revision: revision,
                action,
            },
            reply,
        ))
        .await
        .unwrap();
    tokio::time::timeout(std::time::Duration::from_secs(10), response)
        .await
        .expect("no answer within 10 seconds")
        .unwrap()
}
fn acceptance_request(sheet: &Sheet, kind: &str, trainer: Option<&Sheet>) -> WorkflowRequest {
    WorkflowRequest {
        operation_id: id(),
        expected_revision: sheet.revision,
        trainer_revision: trainer.map(|t| t.revision),
        rules_version: 1,
        catalog_hash: Catalog::bundled().unwrap().hash,
        kind: kind.into(),
        sheet: sheet.clone(),
        move_name: String::new(),
        replacement: String::new(),
        method: "ordinary".into(),
        target_species: String::new(),
        amount: 0,
        reason: "Acceptance".into(),
    }
}

/// Batch 4: modifying a client's database cannot modify official state, and
/// every accepted operation is authorized, validated, persistent and
/// retry-safe.
#[cfg(unix)]
#[tokio::test]
async fn batch_4_acceptance_characters_live_on_the_server() {
    let data = tempfile::tempdir().unwrap();
    let mut config = config(data.path());
    config.listen = std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap();
    let config = config;
    let service = Service::start(&config).await.unwrap();
    let admin = |request: AdminRequest| {
        let config = config.clone();
        async move {
            tokio::task::spawn_blocking(move || {
                crate::local::administer(&config, "server-cli", &request)
            })
            .await
            .unwrap()
        }
    };

    // 1. A campaign, a GM and two players.
    let AdminReply::Created { campaign: official } = admin(AdminRequest::CreateCampaign {
        name: "Official".into(),
    })
    .await
    .unwrap() else {
        panic!("expected Created")
    };
    let (gm, player, other) = (Client::new(), Client::new(), Client::new());
    for install in [&gm, &player, &other] {
        install
            .join(&service, &official.token)
            .await
            .unwrap()
            .0
            .task
            .abort();
    }
    admin(AdminRequest::AssignGm {
        campaign_id: official.id.clone(),
        player_id: gm.player_id(),
    })
    .await
    .unwrap();

    // 2. A player creates a trainer and a Pokémon on the server; the GM's
    // open view receives them.
    let views = Arc::new(Mutex::new(Vec::<Campaign>::new()));
    let sink = views.clone();
    let notify: Notify = Arc::new(move |event, value| {
        if event == "room-message" {
            if let Some(campaign) = value.get("campaign") {
                sink.lock()
                    .unwrap()
                    .push(serde_json::from_value(campaign.clone()).unwrap());
            }
        }
    });
    let (gm_remote, _) = pokeverse_client::open(
        gm.store.clone(),
        gm.catalog.clone(),
        Client::address(&service),
        official.id.clone(),
        notify,
    )
    .await
    .unwrap();
    let (player_remote, view) = player.open(&service, &official.id).await.unwrap();
    let mut trainer = crate::workflow_tests::trainer("Rookie");
    trainer.owner_id = player.player_id();
    trainer.revision = 0;
    trainer.workflow.as_mut().unwrap().ledger.clear();
    let created = command(
        &player_remote,
        view.revision,
        Action::CommitWorkflow {
            request: Box::new(acceptance_request(&trainer, "create", None)),
        },
    )
    .await
    .unwrap();
    let mut pokemon = crate::workflow_tests::pokemon(&created.sheets[&trainer.id], "Pikachu");
    pokemon.revision = 0;
    pokemon.workflow.as_mut().unwrap().ledger.clear();
    let created = command(
        &player_remote,
        created.revision,
        Action::CommitWorkflow {
            request: Box::new(acceptance_request(
                &pokemon,
                "create",
                Some(&created.sheets[&trainer.id]),
            )),
        },
    )
    .await
    .unwrap();
    let seen = async {
        while !views
            .lock()
            .unwrap()
            .iter()
            .any(|c| c.sheets.contains_key(&pokemon.id))
        {
            tokio::time::sleep(std::time::Duration::from_millis(20)).await;
        }
    };
    tokio::time::timeout(std::time::Duration::from_secs(5), seen)
        .await
        .expect("the GM sees the new characters live");

    // 3. Tampering with the player's own database changes nothing official.
    let points = |c: &Campaign, id: &str| {
        c.sheets[id]
            .workflow
            .as_ref()
            .map_or(0, |b| b.training_points)
    };
    let mut forged = created.sheets[&trainer.id].clone();
    forged.workflow.as_mut().unwrap().training_points = 9999;
    forged.stats.insert("Strength".into(), 5);
    {
        let mut cached = created.clone();
        cached.sheets.insert(forged.id.clone(), forged.clone());
        player
            .store
            .lock()
            .unwrap()
            .library
            .execute(
                "UPDATE campaign_cache SET data=?2 WHERE id=?1",
                rusqlite::params![official.id, serde_json::to_string(&cached).unwrap()],
            )
            .unwrap();
    }
    player_remote.task.abort();
    let (player_remote, view) = player.open(&service, &official.id).await.unwrap();
    assert_eq!(points(&view, &trainer.id), 0, "the server's view wins");
    let cached = player
        .store
        .lock()
        .unwrap()
        .available_campaigns()
        .unwrap()
        .into_iter()
        .find(|c| c.id == official.id)
        .unwrap();
    assert_eq!(points(&cached, &trainer.id), 0, "and replaces the cache");
    let code = |result: Result<Campaign>| result.err().unwrap().code;
    assert_eq!(
        code(
            command(
                &player_remote,
                view.revision,
                Action::EditSheet {
                    sheet: Box::new(forged.clone()),
                    reason: "Forged".into(),
                },
            )
            .await
        ),
        "workflow_required"
    );
    // Nor can the player award the points to themselves.
    let mut self_award = acceptance_request(&forged, "award", None);
    self_award.amount = 9999;
    assert_eq!(
        code(
            command(
                &player_remote,
                view.revision,
                Action::GmAdjust {
                    request: Box::new(self_award),
                },
            )
            .await
        ),
        "permission"
    );
    // No command was accepted (the history did not grow) and the GM's live
    // view still holds the characters as created.
    let ServerMessage::History { total, .. } = gm_remote
        .reader
        .read(ReadRequest::History {
            before: None,
            limit: 1,
        })
        .await
        .unwrap()
    else {
        panic!("campaign history")
    };
    assert_eq!(total, view.revision);
    let unchanged = views.lock().unwrap().last().unwrap().clone();
    assert_eq!(unchanged.revision, view.revision);
    assert_eq!(
        serde_json::to_value(&unchanged.sheets).unwrap(),
        serde_json::to_value(&created.sheets).unwrap()
    );

    // 4. The GM awards points; the player distributes some, and a retried
    // distribution applies once.
    let mut award = acceptance_request(&unchanged.sheets[&trainer.id], "award", None);
    award.amount = 30;
    let awarded = command(
        &gm_remote,
        unchanged.revision,
        Action::GmAdjust {
            request: Box::new(award),
        },
    )
    .await
    .unwrap();
    let (t, p) = (&awarded.sheets[&trainer.id], &awarded.sheets[&pokemon.id]);
    let transfer = Action::TransferPoints {
        request: PointTransferRequest {
            kind: "point_transfer".into(),
            operation_id: id(),
            trainer_id: t.id.clone(),
            pokemon_id: p.id.clone(),
            trainer_revision: t.revision,
            pokemon_revision: p.revision,
            catalog_hash: player.catalog.hash.clone(),
            amount: 10,
            reason: "Acceptance".into(),
        },
    };
    let transfer_id = id();
    let moved = command_with_id(
        &player_remote,
        &transfer_id,
        awarded.revision,
        transfer.clone(),
    )
    .await
    .unwrap();
    let retried = command_with_id(&player_remote, &transfer_id, awarded.revision, transfer)
        .await
        .unwrap();
    assert_eq!(retried.revision, moved.revision);
    assert_eq!(
        (points(&retried, &trainer.id), points(&retried, &pokemon.id)),
        (20, points(&awarded, &pokemon.id) + 10)
    );

    // 5. The other player creates a trainer; it belongs to that player.
    let newcomer = private_trainer(&other.player_id());
    let (other_remote, _) = other.open(&service, &official.id).await.unwrap();
    let joined = command(&other_remote, moved.revision, create(&newcomer))
        .await
        .unwrap();
    assert_eq!(joined.sheets[&newcomer.id].owner_id, other.player_id());
    other_remote.task.abort();

    // 6. Characters in a battle are locked until it ends.
    let fighting = command(
        &gm_remote,
        joined.revision,
        Action::StartBattle {
            environment: None,
            sheet_ids: vec![pokemon.id.clone()],
            sides: Default::default(),
        },
    )
    .await
    .unwrap();
    let mut renamed = fighting.sheets[&pokemon.id].clone();
    renamed.name = "Sparky".into();
    let rename = |c: &Campaign, sheet: &Sheet| Action::CommitWorkflow {
        request: Box::new(acceptance_request(
            sheet,
            "describe",
            Some(&c.sheets[&trainer.id]),
        )),
    };
    assert_eq!(
        code(
            command(
                &player_remote,
                fighting.revision,
                rename(&fighting, &renamed)
            )
            .await
        ),
        "battle_locked"
    );
    let ended = command(&gm_remote, fighting.revision, Action::EndBattle)
        .await
        .unwrap();
    let mut renamed = ended.sheets[&pokemon.id].clone();
    renamed.name = "Sparky".into();
    let last = command(&player_remote, ended.revision, rename(&ended, &renamed))
        .await
        .unwrap();
    gm_remote.task.abort();
    player_remote.task.abort();

    // 7. After a restart everything is still there, with its history.
    service.shutdown().await;
    let service = Service::start(&config).await.unwrap();
    let (gm_remote, reloaded) = gm.open(&service, &official.id).await.unwrap();
    assert_eq!(reloaded.revision, last.revision);
    assert_eq!(reloaded.sheets[&pokemon.id].name, "Sparky");
    assert_eq!(points(&reloaded, &trainer.id), 20);
    let ServerMessage::History { total, .. } = gm_remote
        .reader
        .read(ReadRequest::History {
            before: None,
            limit: 200,
        })
        .await
        .unwrap()
    else {
        panic!("campaign history")
    };
    assert_eq!(total, reloaded.revision);
    let ServerMessage::CharacterHistory { entries, .. } = gm_remote
        .reader
        .read(ReadRequest::CharacterHistory {
            sheet_id: trainer.id.clone(),
            before: None,
            limit: 100,
        })
        .await
        .unwrap()
    else {
        panic!("character history")
    };
    // Created, the GM's award and the distribution (the retry not twice).
    assert_eq!(entries.len(), 3);
    gm_remote.task.abort();

    // 8. Without the server the player still reads the last view, and
    // nothing can change.
    let address = Client::address(&service);
    service.shutdown().await;
    let cached = player
        .store
        .lock()
        .unwrap()
        .available_campaigns()
        .unwrap()
        .into_iter()
        .find(|c| c.id == official.id)
        .unwrap();
    assert_eq!(cached.sheets[&pokemon.id].name, "Sparky");
    assert!(pokeverse_client::open(
        player.store.clone(),
        player.catalog.clone(),
        address,
        official.id.clone(),
        quiet(),
    )
    .await
    .is_err());
}

// ---- Campaign storage split (batch 4a). ----

/// A campaign with three characters and three history entries.
fn stored_campaign(owner: &str) -> Campaign {
    let mut campaign = Campaign::new(
        "Stored".into(),
        owner.into(),
        Catalog::bundled().unwrap().hash,
    );
    for name in ["Maya", "Rin", "Kai"] {
        let mut sheet = crate::workflow_tests::trainer("Rookie");
        sheet.owner_id = owner.into();
        sheet.name = name.into();
        campaign.sheets.insert(sheet.id.clone(), sheet);
    }
    for sequence in 1..=3 {
        campaign.events.push(Event {
            trainer_roll: None,
            sequence,
            command_id: id(),
            actor_id: owner.into(),
            description: format!("Step {sequence}"),
            dice: vec![1, 6],
            dice_appearance: None,
        });
    }
    campaign.revision = 3;
    campaign
}
fn same(a: &Campaign, b: &Campaign) -> bool {
    serde_json::to_value(a).unwrap() == serde_json::to_value(b).unwrap()
}
fn count(store: &Store, sql: &str, campaign_id: &str) -> i64 {
    store
        .campaigns
        .query_row(sql, [campaign_id], |r| r.get(0))
        .unwrap()
}

#[test]
fn campaigns_are_stored_as_rows_and_reassembled_exactly() {
    let dir = tempfile::tempdir().unwrap();
    let original = stored_campaign(&id());
    Store::open(dir.path())
        .unwrap()
        .put_campaign(&original)
        .unwrap();
    let store = Store::open(dir.path()).unwrap();
    assert!(same(
        &store.campaign(&original.id).unwrap().unwrap(),
        &original
    ));
    assert!(same(&store.campaigns().unwrap()[0], &original));
    assert_eq!(
        count(
            &store,
            "SELECT count(*) FROM characters WHERE campaign_id=?1",
            &original.id
        ),
        3
    );
    assert_eq!(
        count(
            &store,
            "SELECT count(*) FROM events WHERE campaign_id=?1",
            &original.id
        ),
        3
    );
    // The campaign's own row no longer carries characters or history.
    let row_sheets = count(
        &store,
        "SELECT json_array_length(json_extract(data,'$.events'))+(SELECT count(*) FROM json_each(json_extract(data,'$.sheets'))) FROM campaigns WHERE id=?1",
        &original.id,
    );
    assert_eq!(row_sheets, 0);
    let header = &store.campaign_headers().unwrap()[0];
    assert_eq!((header.name.as_str(), header.revision), ("Stored", 3));
    assert!(header.sheets.is_empty() && header.events.is_empty());
}

#[test]
fn a_command_writes_only_what_changed() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = Store::open(dir.path()).unwrap();
    let previous = stored_campaign(&id());
    store.put_campaign(&previous).unwrap();
    let ids: Vec<String> = previous.sheets.keys().cloned().collect();
    let mut next = previous.clone();
    next.revision = 4;
    next.sheets.get_mut(&ids[0]).unwrap().hp -= 1;
    next.events.push(Event {
        trainer_roll: None,
        sequence: 4,
        command_id: id(),
        actor_id: previous.gm_id.clone(),
        description: "Hit".into(),
        dice: vec![3],
        dice_appearance: None,
    });
    let before = store.campaigns.total_changes();
    {
        let tx = store.campaigns.transaction().unwrap();
        pokeverse_core::store::save_campaign_change(&tx, &previous, &next).unwrap();
        tx.commit().unwrap();
    }
    // The campaign row, the one changed character and the one new event.
    assert_eq!(store.campaigns.total_changes() - before, 3);
    assert!(same(&store.campaign(&next.id).unwrap().unwrap(), &next));

    // Removed characters go; a history that did not simply grow is rewritten.
    let mut later = next.clone();
    later.revision = 5;
    later.sheets.remove(&ids[1]);
    later.events.truncate(2);
    {
        let tx = store.campaigns.transaction().unwrap();
        pokeverse_core::store::save_campaign_change(&tx, &next, &later).unwrap();
        tx.commit().unwrap();
    }
    assert!(same(&store.campaign(&later.id).unwrap().unwrap(), &later));
    assert_eq!(
        count(
            &store,
            "SELECT count(*) FROM characters WHERE campaign_id=?1",
            &later.id
        ),
        2
    );
    assert_eq!(
        count(
            &store,
            "SELECT count(*) FROM events WHERE campaign_id=?1",
            &later.id
        ),
        2
    );
}

// ---- The battle in its own rows (batch 4e). ----

use std::collections::BTreeMap;
fn battle(round: u32, active: bool) -> Battle {
    Battle {
        flow: None,
        slots_per_side: 1,
        trainer_switches: BTreeMap::new(),
        trainer_actions: BTreeMap::new(),
        id: "battle-1".into(),
        active,
        round,
        phase: "actions".into(),
        combatants: vec![],
        automatic_validation: true,
    }
}
fn checkpoint(event_sequence: u32) -> BattleCheckpoint {
    BattleCheckpoint {
        form_memory: BTreeMap::new(),
        ability_inheritance: None,
        event_sequence,
        description: format!("Step {event_sequence}"),
        battle: battle(event_sequence, true),
        resources: BTreeMap::new(),
        finished_count: 0,
    }
}
/// A stored campaign in an active battle with `steps` rollback checkpoints.
fn battling_campaign(steps: u32) -> Campaign {
    let mut c = stored_campaign(&id());
    c.battle = Some(battle(steps + 1, true));
    c.battle_undo = (1..=steps).map(checkpoint).collect();
    c.battle_revision = steps;
    c
}
fn save_change(store: &mut Store, previous: &Campaign, next: &Campaign) -> u64 {
    let before = store.campaigns.total_changes();
    let tx = store.campaigns.transaction().unwrap();
    pokeverse_core::store::save_campaign_change(&tx, previous, next).unwrap();
    tx.commit().unwrap();
    store.campaigns.total_changes() - before
}

#[test]
fn the_battle_and_its_checkpoints_are_stored_as_their_own_rows() {
    let dir = tempfile::tempdir().unwrap();
    let original = battling_campaign(3);
    Store::open(dir.path())
        .unwrap()
        .put_campaign(&original)
        .unwrap();
    let store = Store::open(dir.path()).unwrap();
    assert!(same(
        &store.campaign(&original.id).unwrap().unwrap(),
        &original
    ));
    let rows = |sql: &str| count(&store, sql, &original.id);
    assert_eq!(rows("SELECT count(*) FROM battles WHERE campaign_id=?1"), 1);
    assert_eq!(rows("SELECT revision FROM battles WHERE campaign_id=?1"), 3);
    assert_eq!(
        rows("SELECT count(*) FROM battle_checkpoints WHERE campaign_id=?1"),
        3
    );
    // The campaign's own row carries neither.
    assert_eq!(
        rows(
            "SELECT (json_extract(data,'$.battle') IS NULL)+json_array_length(json_extract(data,'$.battle_undo')) FROM campaigns WHERE id=?1"
        ),
        1
    );
}

#[test]
fn battle_commands_write_the_battle_rows_that_changed() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = Store::open(dir.path()).unwrap();
    let previous = battling_campaign(20);
    store.put_campaign(&previous).unwrap();
    let checkpoints = |store: &Store, id: &str| {
        count(
            store,
            "SELECT count(*) FROM battle_checkpoints WHERE campaign_id=?1",
            id,
        )
    };

    // A battle step: the oldest of 20 checkpoints drops, one is added.
    let mut next = previous.clone();
    next.revision += 1;
    next.battle.as_mut().unwrap().round += 1;
    next.battle_revision += 1;
    next.battle_undo.remove(0);
    next.battle_undo.push(checkpoint(21));
    next.events.push(Event {
        trainer_roll: None,
        sequence: next.revision,
        command_id: id(),
        actor_id: next.gm_id.clone(),
        description: "Attack".into(),
        dice: vec![4],
        dice_appearance: None,
    });
    // The (small) campaign row, the battle, one checkpoint out, one in,
    // one event; no character.
    assert_eq!(save_change(&mut store, &previous, &next), 5);
    assert!(same(&store.campaign(&next.id).unwrap().unwrap(), &next));

    // Adjusting the newest checkpoint rewrites only that one.
    let mut adjusted = next.clone();
    adjusted.revision += 1;
    adjusted.battle_undo.last_mut().unwrap().description = "Repaired".into();
    assert_eq!(save_change(&mut store, &next, &adjusted), 2);
    assert!(same(
        &store.campaign(&adjusted.id).unwrap().unwrap(),
        &adjusted
    ));

    // A rollback drops the newest and restores the battle.
    let mut rolled = adjusted.clone();
    rolled.revision += 1;
    let step = rolled.battle_undo.pop().unwrap();
    rolled.battle = Some(step.battle);
    rolled.battle_revision += 1;
    assert_eq!(save_change(&mut store, &adjusted, &rolled), 3);
    assert!(same(&store.campaign(&rolled.id).unwrap().unwrap(), &rolled));
    assert_eq!(checkpoints(&store, &rolled.id), 19);

    // Ending the battle deletes its checkpoints and keeps the ended battle.
    let mut ended = rolled.clone();
    ended.revision += 1;
    ended.battle.as_mut().unwrap().active = false;
    ended.battle_undo.clear();
    ended.battle_revision += 1;
    save_change(&mut store, &rolled, &ended);
    assert_eq!(checkpoints(&store, &ended.id), 0);
    assert!(same(&store.campaign(&ended.id).unwrap().unwrap(), &ended));

    // Checkpoints out of order are rewritten whole, still correctly.
    let mut odd = previous.clone();
    odd.battle_undo.reverse();
    let mut store = Store::open(dir.path()).unwrap();
    store.put_campaign(&previous).unwrap();
    save_change(&mut store, &previous, &odd);
    assert!(same(&store.campaign(&odd.id).unwrap().unwrap(), &odd));
}

#[test]
fn views_carry_a_rollback_summary_instead_of_checkpoints() {
    let c = battling_campaign(4);
    for viewer in [c.gm_id.clone(), "player".to_string()] {
        let view = pokeverse_core::privacy::for_player(&c, &viewer);
        assert!(view.battle_undo.is_empty(), "{viewer} gets no checkpoints");
        assert_eq!(
            view.rollback,
            Some(RollbackStep {
                event_sequence: 4,
                description: "Step 4".into(),
                steps: 4,
            })
        );
        assert!(view.battle.is_some(), "{viewer} still sees the battle");
    }
    let mut calm = c.clone();
    calm.battle_undo.clear();
    assert_eq!(
        pokeverse_core::privacy::for_player(&calm, "player").rollback,
        None
    );
    // The server's own copy never stores a summary.
    let dir = tempfile::tempdir().unwrap();
    let mut store = Store::open(dir.path()).unwrap();
    let mut seen = pokeverse_core::privacy::for_player(&c, &c.gm_id);
    seen.battle_undo = c.battle_undo.clone();
    store.put_campaign(&seen).unwrap();
    assert_eq!(store.campaign(&c.id).unwrap().unwrap().rollback, None);
}

// ---- History paging (batch 4f). ----

/// A stored campaign with a history `events` long.
fn long_campaign(events: u32) -> Campaign {
    let mut c = stored_campaign(&id());
    for sequence in 4..=events {
        c.events.push(Event {
            trainer_roll: None,
            sequence,
            command_id: id(),
            actor_id: c.gm_id.clone(),
            description: format!("Step {sequence}"),
            dice: vec![],
            dice_appearance: None,
        });
    }
    c.revision = events;
    c
}
fn opened(c: &Campaign) -> (tempfile::TempDir, Arc<Mutex<Store>>, Arc<crate::room::Host>) {
    let dir = tempfile::tempdir().unwrap();
    let mut store = Store::open(dir.path()).unwrap();
    store.put_campaign(c).unwrap();
    let store = Arc::new(Mutex::new(store));
    let host = crate::room::open_host(
        store.clone(),
        Arc::new(Catalog::bundled().unwrap()),
        c.id.clone(),
        Arc::new(|_, _| {}),
        false,
    )
    .unwrap();
    (dir, store, host)
}

#[test]
fn long_histories_load_and_travel_as_a_recent_window() {
    let original = long_campaign(250);
    let (_dir, store, host) = opened(&original);
    let recent = store
        .lock()
        .unwrap()
        .campaign_recent(&original.id)
        .unwrap()
        .unwrap();
    assert_eq!((recent.events.len(), recent.history_start), (100, 150));
    assert_eq!(recent.events.last().unwrap().sequence, 250);
    let full = store
        .lock()
        .unwrap()
        .campaign(&original.id)
        .unwrap()
        .unwrap();
    assert_eq!((full.events.len(), full.history_start), (250, 0));
    for c in [&full, &recent] {
        let view = pokeverse_core::privacy::for_player(c, "player");
        assert_eq!((view.events.len(), view.history_start), (100, 150));
        assert_eq!(view.events[0].sequence, 151);
    }

    // A command works on the window and appends at the right position.
    let applied = host
        .apply(
            &original.gm_id,
            &Command {
                id: id(),
                expected_revision: 250,
                action: Action::SetRulesProfile {
                    profile: RulesProfile::default(),
                    reason: "New arc".into(),
                },
            },
        )
        .unwrap();
    assert_eq!((applied.events.len(), applied.history_start), (101, 150));
    let full = store
        .lock()
        .unwrap()
        .campaign(&original.id)
        .unwrap()
        .unwrap();
    assert_eq!(full.events.len(), 251);
    assert_eq!(full.events[250].sequence, 251);
    assert_eq!(
        serde_json::to_value(&full.events[..250]).unwrap(),
        serde_json::to_value(&original.events).unwrap()
    );

    // Nothing can rewrite or drop the history it did not load.
    let mut store = store.lock().unwrap();
    assert_eq!(store.put_campaign(&recent).unwrap_err().code, "internal");
    let mut cut = recent.clone();
    cut.events.truncate(10);
    let tx = store.campaigns.transaction().unwrap();
    assert_eq!(
        pokeverse_core::store::save_campaign_change(&tx, &recent, &cut)
            .unwrap_err()
            .code,
        "internal"
    );
}

#[test]
fn history_pages_cover_the_whole_history() {
    let original = long_campaign(250);
    let (_dir, store, host) = opened(&original);
    let page = |before: Option<u32>, limit: u32| {
        let store = store.lock().unwrap();
        let (events, first, total) =
            pokeverse_core::store::history_page(&store.campaigns, &original.id, before, limit)
                .unwrap();
        let sequences: Vec<u32> = events.iter().map(|e| e.sequence).collect();
        (sequences, first, total)
    };
    let (newest, first, total) = page(None, 100);
    assert_eq!(
        (newest[0], *newest.last().unwrap(), first, total),
        (151, 250, 150, 250)
    );
    let (older, first, _) = page(Some(150), 100);
    assert_eq!((older[0], *older.last().unwrap(), first), (51, 150, 50));
    let (oldest, first, _) = page(Some(50), 100);
    assert_eq!((oldest.len(), oldest[0], first), (50, 1, 0));
    assert_eq!(page(Some(0), 100), (vec![], 0, 250));
    assert_eq!(page(Some(9999), 10).0[0], 241, "clamped to the end");

    let read = |limit: u32| {
        host.read(
            "player",
            &RoomRead {
                request_id: "r".into(),
                read: ReadRequest::History {
                    before: None,
                    limit,
                },
            },
        )
    };
    assert!(matches!(
        read(200),
        ServerMessage::History {
            first_position: 50,
            total: 250,
            ..
        }
    ));
    for limit in [0, 201] {
        assert!(matches!(
            read(limit),
            ServerMessage::ReadFailed { error, .. } if error.code == "validation"
        ));
    }
}

#[test]
fn character_history_is_paged_for_its_owner_and_the_gm() {
    let campaign = Campaign::new(
        "Journal".into(),
        "gm".into(),
        Catalog::bundled().unwrap().hash,
    );
    let (_dir, _store, host) = opened(&campaign);
    let send = |actor: &str, action: Action| {
        host.apply(
            actor,
            &Command {
                id: id(),
                expected_revision: host.recent().unwrap().revision,
                action,
            },
        )
        .unwrap()
    };
    let mut t = crate::workflow_tests::trainer("Rookie");
    t.revision = 0;
    t.workflow.as_mut().unwrap().ledger.clear();
    let request = |sheet: &Sheet, kind: &str| WorkflowRequest {
        operation_id: id(),
        expected_revision: sheet.revision,
        trainer_revision: None,
        rules_version: 1,
        catalog_hash: Catalog::bundled().unwrap().hash,
        kind: kind.into(),
        sheet: sheet.clone(),
        move_name: String::new(),
        replacement: String::new(),
        method: "ordinary".into(),
        target_species: String::new(),
        amount: 0,
        reason: "Journal".into(),
    };
    send(
        "player",
        Action::CommitWorkflow {
            request: Box::new(request(&t, "create")),
        },
    );
    for name in ["Ash", "Red", "Gold"] {
        let mut renamed = host.recent().unwrap().sheets[&t.id].clone();
        renamed.name = name.into();
        send(
            "player",
            Action::CommitWorkflow {
                request: Box::new(request(&renamed, "describe")),
            },
        );
    }
    let read = |player: &str, sheet_id: &str, before: Option<i64>| {
        host.read(
            player,
            &RoomRead {
                request_id: "r".into(),
                read: ReadRequest::CharacterHistory {
                    sheet_id: sheet_id.into(),
                    before,
                    limit: 2,
                },
            },
        )
    };
    let ServerMessage::CharacterHistory { entries, more, .. } = read("player", &t.id, None) else {
        panic!("the owner reads the history")
    };
    let revisions = |entries: &[CharacterHistoryEntry]| {
        entries.iter().map(|e| e.entry.revision).collect::<Vec<_>>()
    };
    assert_eq!((revisions(&entries), more), (vec![4, 3], true));
    assert_eq!(entries[0].entry.after.name, "Gold");
    assert_eq!(entries[0].actor_id, "player");
    let ServerMessage::CharacterHistory { entries, more, .. } =
        read("player", &t.id, Some(entries[1].cursor))
    else {
        panic!("the next page")
    };
    assert_eq!((revisions(&entries), more), (vec![2, 1], false));
    assert!(matches!(
        read("gm", &t.id, None),
        ServerMessage::CharacterHistory { .. }
    ));
    for (who, sheet) in [("other", t.id.as_str()), ("player", "unknown")] {
        assert!(matches!(
            read(who, sheet, None),
            ServerMessage::ReadFailed { error, .. } if error.code == "permission"
        ));
    }
}

/// Rerun with `--ignored --nocapture` to see what a long history costs
/// (recorded in the migration plan, batch 4f).
#[test]
#[ignore]
fn measure_long_history() {
    let original = long_campaign(5000);
    let (_dir, store, host) = opened(&original);
    let time = |f: &dyn Fn()| {
        let start = std::time::Instant::now();
        for _ in 0..20 {
            f();
        }
        start.elapsed().as_secs_f64() * 1000.0 / 20.0
    };
    let full_load = time(&|| {
        store.lock().unwrap().campaign(&original.id).unwrap();
    });
    let recent_load = time(&|| {
        store.lock().unwrap().campaign_recent(&original.id).unwrap();
    });
    let full = store
        .lock()
        .unwrap()
        .campaign(&original.id)
        .unwrap()
        .unwrap();
    let mut whole_view = full.clone();
    whole_view.battle_undo.clear();
    let before = serde_json::to_string(&whole_view).unwrap().len();
    let after = serde_json::to_string(&pokeverse_core::privacy::for_player(&full, "player"))
        .unwrap()
        .len();
    let command = time(&|| {
        host.apply(
            &original.gm_id,
            &Command {
                id: id(),
                expected_revision: host.recent().unwrap().revision,
                action: Action::SetRulesProfile {
                    profile: RulesProfile::default(),
                    reason: "Measure".into(),
                },
            },
        )
        .unwrap();
    });
    eprintln!(
        "5000-event campaign: welcome {} KB before 4f, {} KB since; loading for a command {:.1} ms whole, {:.1} ms recent; a command now {:.1} ms",
        before / 1024,
        after / 1024,
        full_load,
        recent_load,
        command
    );
}

// ---- Characters on the server, live (batch 4b). ----

#[cfg(unix)]
#[tokio::test]
async fn a_players_character_changes_reach_the_gm_live() {
    let (_data, config, official, service) = serve_one(Policy::default()).await;
    let (gm, player) = (Client::new(), Client::new());
    for install in [&gm, &player] {
        install
            .join(&service, &official.token)
            .await
            .unwrap()
            .0
            .task
            .abort();
    }
    let assign = AdminRequest::AssignGm {
        campaign_id: official.campaign.id.clone(),
        player_id: gm.player_id(),
    };
    let admin_config = config.clone();
    tokio::task::spawn_blocking(move || {
        crate::local::administer(&admin_config, "server-cli", &assign)
    })
    .await
    .unwrap()
    .unwrap();

    // The GM has the campaign open and records every view it receives.
    let views = Arc::new(Mutex::new(Vec::<Campaign>::new()));
    let sink = views.clone();
    let notify: Notify = Arc::new(move |event, value| {
        if event == "room-message" {
            if let Some(campaign) = value.get("campaign") {
                sink.lock()
                    .unwrap()
                    .push(serde_json::from_value(campaign.clone()).unwrap());
            }
        }
    });
    let (gm_remote, _) = pokeverse_client::open(
        gm.store.clone(),
        gm.catalog.clone(),
        Client::address(&service),
        official.campaign.id.clone(),
        notify,
    )
    .await
    .unwrap();

    // The player creates a trainer on the server.
    let mut trainer = crate::workflow_tests::trainer("Rookie");
    trainer.owner_id = player.player_id();
    trainer.revision = 0;
    trainer.workflow.as_mut().unwrap().ledger.clear();
    let request = WorkflowRequest {
        operation_id: id(),
        expected_revision: 0,
        trainer_revision: None,
        rules_version: 1,
        catalog_hash: player.catalog.hash.clone(),
        kind: "create".into(),
        sheet: trainer.clone(),
        move_name: String::new(),
        replacement: String::new(),
        method: "ordinary".into(),
        target_species: String::new(),
        amount: 0,
        reason: "New trainer".into(),
    };
    let (player_remote, view) = player.open(&service, &official.campaign.id).await.unwrap();
    let created = command(
        &player_remote,
        view.revision,
        Action::CommitWorkflow {
            request: Box::new(request),
        },
    )
    .await
    .unwrap();
    assert_eq!(created.sheets[&trainer.id].owner_id, player.player_id());

    // Without reopening anything, the GM's view now holds the new trainer.
    let seen = async {
        loop {
            if views
                .lock()
                .unwrap()
                .iter()
                .any(|c| c.sheets.contains_key(&trainer.id))
            {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(20)).await;
        }
    };
    tokio::time::timeout(std::time::Duration::from_secs(5), seen)
        .await
        .expect("the GM receives the new character live");

    // Batch 4c: the player adds a Pokémon, the GM awards the trainer from
    // their own connection, and the player distributes the points.
    let mut pokemon = crate::workflow_tests::pokemon(&created.sheets[&trainer.id], "Pikachu");
    pokemon.revision = 0;
    pokemon.workflow.as_mut().unwrap().ledger.clear();
    let request_for = |sheet: &Sheet, kind: &str, trainer: Option<&Sheet>| WorkflowRequest {
        operation_id: id(),
        expected_revision: sheet.revision,
        trainer_revision: trainer.map(|t| t.revision),
        rules_version: 1,
        catalog_hash: player.catalog.hash.clone(),
        kind: kind.into(),
        sheet: sheet.clone(),
        move_name: String::new(),
        replacement: String::new(),
        method: "ordinary".into(),
        target_species: String::new(),
        amount: 0,
        reason: "Live change".into(),
    };
    let with_pokemon = command(
        &player_remote,
        created.revision,
        Action::CommitWorkflow {
            request: Box::new(request_for(
                &pokemon,
                "create",
                Some(&created.sheets[&trainer.id]),
            )),
        },
    )
    .await
    .unwrap();
    let mut award = request_for(&with_pokemon.sheets[&trainer.id], "award", None);
    award.amount = 30;
    let awarded = command(
        &gm_remote,
        with_pokemon.revision,
        Action::GmAdjust {
            request: Box::new(award),
        },
    )
    .await
    .unwrap();
    let (t, p) = (&awarded.sheets[&trainer.id], &awarded.sheets[&pokemon.id]);
    let distributed = command(
        &player_remote,
        awarded.revision,
        Action::TransferPoints {
            request: PointTransferRequest {
                kind: "point_transfer".into(),
                operation_id: id(),
                trainer_id: t.id.clone(),
                pokemon_id: p.id.clone(),
                trainer_revision: t.revision,
                pokemon_revision: p.revision,
                catalog_hash: player.catalog.hash.clone(),
                amount: 10,
                reason: "Live distribution".into(),
            },
        },
    )
    .await
    .unwrap();
    let balance = |c: &Campaign, id: &str| c.sheets[id].workflow.as_ref().unwrap().training_points;
    assert_eq!(balance(&distributed, &trainer.id), 20);
    let seen = async {
        loop {
            if views.lock().unwrap().iter().any(|c| {
                c.revision == distributed.revision
                    && balance(c, &trainer.id) == 20
                    && balance(c, &pokemon.id) == balance(&distributed, &pokemon.id)
            }) {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(20)).await;
        }
    };
    tokio::time::timeout(std::time::Duration::from_secs(5), seen)
        .await
        .expect("the GM receives both sides of the transfer live");
    gm_remote.task.abort();
    player_remote.task.abort();
    service.shutdown().await;
}

/// A config whose address stays the same across restarts.
fn fixed_address_config(data_dir: &Path) -> Config {
    let mut config = config(data_dir);
    config.listen = std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap();
    config
}
/// Reconnects quickly, so tests see several attempts.
const FAST: pokeverse_client::Retry = pokeverse_client::Retry {
    first: std::time::Duration::from_millis(100),
    max: std::time::Duration::from_millis(400),
};
impl Client {
    async fn join_retrying(
        &self,
        service: &Service,
        token: &str,
        retry: pokeverse_client::Retry,
    ) -> (pokeverse_client::Remote, Arc<Mutex<Vec<serde_json::Value>>>) {
        let (notify, seen) = statuses();
        let (remote, _) = pokeverse_client::join_with(
            self.store.clone(),
            self.catalog.clone(),
            JoinRequest {
                address: Self::address(service),
                token: token.into(),
            },
            notify,
            retry,
        )
        .await
        .unwrap();
        (remote, seen)
    }
}
/// Waits for a status matching `wanted`, reported as the
/// `from`th or later, and returns it.
async fn status_where(
    seen: &Mutex<Vec<serde_json::Value>>,
    from: usize,
    wanted: impl Fn(&serde_json::Value) -> bool,
) -> serde_json::Value {
    // Refused TCP connections on Windows can still be completing when a
    // restarted listener opens. Allow that attempt and the next retry to finish.
    let timeout = std::time::Duration::from_secs(if cfg!(windows) { 20 } else { 5 });
    let deadline = tokio::time::Instant::now() + timeout;
    while tokio::time::Instant::now() < deadline {
        if let Some(found) = seen.lock().unwrap().iter().skip(from).find(|s| wanted(s)) {
            return found.clone();
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    panic!("no such status in {:?}", seen.lock().unwrap());
}
fn state(status: &serde_json::Value) -> &str {
    status["state"].as_str().unwrap_or_default()
}
fn statuses_since(seen: &Mutex<Vec<serde_json::Value>>, from: usize) -> Vec<serde_json::Value> {
    seen.lock().unwrap()[from..].to_vec()
}

#[tokio::test]
async fn a_desktop_client_reports_each_reconnect_attempt_until_the_server_returns() {
    let data = tempfile::tempdir().unwrap();
    let config = fixed_address_config(data.path());
    let official = DataDir::open(&config.data_dir, &config.catalog)
        .unwrap()
        .create_campaign("Official")
        .unwrap();
    let service = Service::start(&config).await.unwrap();
    let player = Client::new();
    let (remote, seen) = player.join_retrying(&service, &official.token, FAST).await;
    assert_eq!(state(&seen.lock().unwrap()[0]), "connected");

    service.shutdown().await;
    let started = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_millis() as u64;
    status_where(&seen, 0, |s| s["attempt"] == 3).await;
    // Each attempt is numbered and says when it starts.
    let attempts: Vec<_> = statuses_since(&seen, 1)
        .into_iter()
        .filter(|s| state(s) == "reconnecting")
        .collect();
    assert_eq!(attempts[0]["attempt"], 1);
    assert_eq!(attempts[1]["attempt"], 2);
    assert!(attempts[0]["retry_at"].as_u64().unwrap() >= started);
    assert!(attempts[1]["retry_at"].as_u64() > attempts[0]["retry_at"].as_u64());

    let from = seen.lock().unwrap().len();
    let service = Service::start(&config).await.unwrap();
    status_where(&seen, from, |s| state(s) == "connected").await;
    assert!(statuses_since(&seen, from)
        .iter()
        .all(|s| matches!(state(s), "reconnecting" | "connected")));
    remote.task.abort();
    service.shutdown().await;
}

#[tokio::test]
async fn an_incompatible_server_stops_reconnecting_until_try_now() {
    use futures_util::{SinkExt, StreamExt};
    use std::sync::atomic::{AtomicUsize, Ordering};
    let data = tempfile::tempdir().unwrap();
    let config = fixed_address_config(data.path());
    let official = DataDir::open(&config.data_dir, &config.catalog)
        .unwrap()
        .create_campaign("Official")
        .unwrap();
    let service = Service::start(&config).await.unwrap();
    let player = Client::new();
    let (remote, seen) = player.join_retrying(&service, &official.token, FAST).await;
    service.shutdown().await;

    // A server with another catalog takes the address: it refuses every
    // handshake, as a real one would.
    let attempts = Arc::new(AtomicUsize::new(0));
    let listener = tokio::net::TcpListener::bind(config.listen).await.unwrap();
    let mut newer = Catalog::bundled().unwrap();
    newer.hash = "newer".into();
    let counted = attempts.clone();
    let stub = tokio::spawn(async move {
        while let Ok((stream, _)) = listener.accept().await {
            let Ok(mut socket) = tokio_tungstenite::accept_async(stream).await else {
                continue;
            };
            counted.fetch_add(1, Ordering::SeqCst);
            let Some(Ok(message)) = socket.next().await else {
                continue;
            };
            let hello: pokeverse_protocol::Hello =
                serde_json::from_str(message.to_text().unwrap()).unwrap();
            let error = room::check_compatible(&hello, &newer).unwrap_err();
            let reply = pokeverse_protocol::ServerMessage::Error {
                command_id: None,
                error,
            };
            let _ = socket
                .send(tokio_tungstenite::tungstenite::Message::Text(
                    serde_json::to_string(&reply).unwrap().into(),
                ))
                .await;
        }
    });

    let incompatible = status_where(&seen, 0, |s| state(s) == "incompatible").await;
    assert_eq!(incompatible["differs"], serde_json::json!(["catalog"]));
    assert!(incompatible["message"]
        .as_str()
        .unwrap()
        .contains("another catalog"));
    // Retrying cannot help, so the client stops.
    let tried = attempts.load(Ordering::SeqCst);
    tokio::time::sleep(std::time::Duration::from_millis(1200)).await;
    assert_eq!(attempts.load(Ordering::SeqCst), tried);

    // Try now makes one attempt, and the client stays stopped.
    let from = seen.lock().unwrap().len();
    remote.retry.now();
    status_where(&seen, from, |s| state(s) == "incompatible").await;
    tokio::time::sleep(std::time::Duration::from_millis(800)).await;
    assert_eq!(attempts.load(Ordering::SeqCst), tried + 1);

    // The compatible server is back: Try now reconnects.
    stub.abort();
    let _ = stub.await;
    let service = Service::start(&config).await.unwrap();
    let from = seen.lock().unwrap().len();
    remote.retry.now();
    status_where(&seen, from, |s| state(s) == "connected").await;
    remote.task.abort();
    service.shutdown().await;
}

#[tokio::test]
async fn try_now_reconnects_before_the_next_scheduled_attempt() {
    let data = tempfile::tempdir().unwrap();
    let config = fixed_address_config(data.path());
    let official = DataDir::open(&config.data_dir, &config.catalog)
        .unwrap()
        .create_campaign("Official")
        .unwrap();
    let service = Service::start(&config).await.unwrap();
    let player = Client::new();
    let slow = pokeverse_client::Retry {
        first: std::time::Duration::from_secs(60),
        max: std::time::Duration::from_secs(60),
    };
    let (remote, seen) = player.join_retrying(&service, &official.token, slow).await;
    service.shutdown().await;
    status_where(&seen, 0, |s| state(s) == "reconnecting").await;
    let service = Service::start(&config).await.unwrap();
    let from = seen.lock().unwrap().len();
    remote.retry.now();
    status_where(&seen, from, |s| state(s) == "connected").await;
    remote.task.abort();
    service.shutdown().await;
}

#[tokio::test]
async fn a_member_removed_while_away_is_withdrawn_on_reconnect() {
    let data = tempfile::tempdir().unwrap();
    let config = fixed_address_config(data.path());
    let official = DataDir::open(&config.data_dir, &config.catalog)
        .unwrap()
        .create_campaign("Official")
        .unwrap();
    let service = Service::start(&config).await.unwrap();
    let player = Client::new();
    let (remote, seen) = player.join_retrying(&service, &official.token, FAST).await;
    service.shutdown().await;
    {
        // Removed, and the token they joined with no longer admits anyone.
        let admin = DataDir::open(&config.data_dir, &config.catalog).unwrap();
        admin
            .remove_member(&official.campaign.id, &player.player_id())
            .unwrap();
        admin.rotate_token(&official.campaign.id).unwrap();
    }
    let service = Service::start(&config).await.unwrap();
    tokio::time::timeout(std::time::Duration::from_secs(8), remote.task)
        .await
        .expect("the client stops once it is no longer a member")
        .unwrap();
    let last = seen.lock().unwrap().last().unwrap().clone();
    assert_eq!(state(&last), "withdrawn");
    assert_eq!(last["code"], "not_member");
    assert_eq!(last["cleared"], serde_json::json!([official.campaign.id]));
    service.shutdown().await;
}

// ---- Batch 5 acceptance: several desktop clients and offline views. ----

/// One install's open campaign: its connection, and every campaign view
/// and connection status it reported.
struct Watched {
    remote: pokeverse_client::Remote,
    views: Arc<Mutex<Vec<Campaign>>>,
    statuses: Arc<Mutex<Vec<serde_json::Value>>>,
}
impl Watched {
    /// Waits up to 5 s for a view at `revision`, and returns it.
    async fn reaches(&self, revision: u32) -> Campaign {
        for _ in 0..250 {
            if let Some(view) = self.views.lock().unwrap().last() {
                if view.revision == revision {
                    return view.clone();
                }
            }
            tokio::time::sleep(std::time::Duration::from_millis(20)).await;
        }
        panic!(
            "no view at revision {revision}; last {:?}",
            self.views.lock().unwrap().last().map(|v| v.revision)
        );
    }
    /// Waits for a connection status after the `from`th matching `state`.
    async fn reports(&self, from: usize, wanted: &str) -> serde_json::Value {
        status_where(&self.statuses, from, |s| state(s) == wanted).await
    }
    fn reported(&self) -> usize {
        self.statuses.lock().unwrap().len()
    }
}
impl Client {
    /// Opens a campaign this install belongs to, recording what it
    /// reports. A connection of the same player that just closed may still
    /// be held for a moment, so `room_full` is retried briefly.
    async fn open_watched(&self, service: &Service, campaign_id: &str) -> Watched {
        let views = Arc::new(Mutex::new(Vec::<Campaign>::new()));
        let (sink, statuses) = (views.clone(), Arc::new(Mutex::new(vec![])));
        let status_sink = statuses.clone();
        let notify: Notify = Arc::new(move |event, value| match event {
            "room-message" => {
                if let Some(campaign) = value.get("campaign") {
                    sink.lock()
                        .unwrap()
                        .push(serde_json::from_value(campaign.clone()).unwrap());
                }
            }
            "room-status" => status_sink.lock().unwrap().push(value),
            _ => {}
        });
        for _ in 0..50 {
            match pokeverse_client::open_with(
                self.store.clone(),
                self.catalog.clone(),
                Self::address(service),
                campaign_id.into(),
                notify.clone(),
                FAST,
            )
            .await
            {
                Ok((remote, view)) => {
                    views.lock().unwrap().push(view);
                    return Watched {
                        remote,
                        views,
                        statuses,
                    };
                }
                Err(e) if e.code == "room_full" => {
                    tokio::time::sleep(std::time::Duration::from_millis(100)).await
                }
                Err(e) => panic!("{e:?}"),
            }
        }
        panic!("the previous connection was never released");
    }
    /// The saved copy of `campaign_id` this install may read offline.
    fn saved_copy(&self, campaign_id: &str) -> Option<Campaign> {
        let store = self.store.lock().unwrap();
        let listed = pokeverse_client::visible_saved(&store)
            .unwrap()
            .iter()
            .any(|v| v.campaign_id == campaign_id);
        listed
            .then(|| store.available_campaigns().unwrap())
            .and_then(|all| all.into_iter().find(|c| c.id == campaign_id))
    }
}
/// A new trainer for `owner` through the creation workflow, with equipment
/// only its owner may see.
fn private_trainer(owner: &str) -> Sheet {
    let mut trainer = crate::workflow_tests::trainer("Rookie");
    trainer.id = id();
    trainer.owner_id = owner.into();
    trainer.revision = 0;
    trainer.stored_items = Some(vec![]);
    trainer.workflow.as_mut().unwrap().ledger.clear();
    trainer
}
fn create(sheet: &Sheet) -> Action {
    Action::CommitWorkflow {
        request: Box::new(acceptance_request(sheet, "create", None)),
    }
}

/// Batch 5: desktop clients on several machines observe the same accepted
/// revisions, and permitted saved views stay usable without a connection.
#[tokio::test]
async fn batch_5_acceptance_several_desktop_clients() {
    let data = tempfile::tempdir().unwrap();
    let config = fixed_address_config(data.path());
    let official = DataDir::open(&config.data_dir, &config.catalog)
        .unwrap()
        .create_campaign("Official")
        .unwrap();
    let campaign_id = official.campaign.id.clone();
    let service = Service::start(&config).await.unwrap();

    // 1. A GM and two players, Alice and Bob, join; Alice also pairs her
    // phone. Each install opens the campaign.
    let (gm, alice, bob, phone) = (Client::new(), Client::new(), Client::new(), Client::new());
    for install in [&gm, &alice, &bob] {
        install
            .join(&service, &official.token)
            .await
            .unwrap()
            .0
            .task
            .abort();
    }
    admin_overview(
        &service,
        AdminRequest::AssignGm {
            campaign_id: campaign_id.clone(),
            player_id: gm.player_id(),
        },
    )
    .await;
    let code = alice.pairing_code(&service).await;
    phone.account(&service, redeem(&code)).await.unwrap();
    let gm_view = gm.open_watched(&service, &campaign_id).await;
    let alice_view = alice.open_watched(&service, &campaign_id).await;
    let bob_view = bob.open_watched(&service, &campaign_id).await;
    let everyone = [&gm_view, &alice_view, &bob_view];
    for install in everyone {
        install.reports(0, "connected").await;
    }

    // 2. Alice and Bob each create a trainer from the same revision: the
    // server accepts one and refuses the other as stale; retried on the
    // new revision, it is accepted too.
    let start = alice_view.views.lock().unwrap()[0].revision;
    let (alice_trainer, bob_trainer) = (
        private_trainer(&alice.player_id()),
        private_trainer(&bob.player_id()),
    );
    let (by_alice, by_bob) = tokio::join!(
        command(&alice_view.remote, start, create(&alice_trainer)),
        command(&bob_view.remote, start, create(&bob_trainer)),
    );
    let (accepted, (late, late_trainer)) = match (by_alice, by_bob) {
        (Ok(accepted), Err(refused)) => {
            assert_eq!(refused.code, "stale");
            (accepted, (&bob_view, &bob_trainer))
        }
        (Err(refused), Ok(accepted)) => {
            assert_eq!(refused.code, "stale");
            (accepted, (&alice_view, &alice_trainer))
        }
        other => panic!("exactly one of two simultaneous commands applies: {other:?}"),
    };
    assert_eq!(accepted.revision, start + 1);
    let both = command(&late.remote, accepted.revision, create(late_trainer))
        .await
        .unwrap();

    // 3. The GM awards Alice's trainer; every install reaches the same
    // revision with the same characters in the same state.
    let mut award = acceptance_request(&both.sheets[&alice_trainer.id], "award", None);
    award.amount = 30;
    let awarded = command(
        &gm_view.remote,
        both.revision,
        Action::GmAdjust {
            request: Box::new(award),
        },
    )
    .await
    .unwrap();
    let points = |c: &Campaign| {
        c.sheets[&alice_trainer.id]
            .workflow
            .as_ref()
            .map(|w| w.training_points)
    };
    let mut seen = vec![];
    for install in everyone {
        seen.push(install.reaches(awarded.revision).await);
    }
    for view in &seen {
        let ids: Vec<_> = view.sheets.keys().collect();
        assert_eq!(ids, awarded.sheets.keys().collect::<Vec<_>>());
        assert_eq!(
            view.sheets[&bob_trainer.id].name,
            awarded.sheets[&bob_trainer.id].name
        );
    }
    assert_eq!(points(&seen[0]), Some(30));
    assert_eq!(points(&seen[1]), Some(30));
    // Each sees only what is theirs to see.
    assert!(seen[1].sheets[&alice_trainer.id].stored_items.is_some());
    assert!(seen[2].sheets[&alice_trainer.id].stored_items.is_none());
    assert!(seen[1].sheets[&bob_trainer.id].stored_items.is_none());

    // 4. One device per player: Alice's phone is refused while her laptop
    // is connected, and gets in once it leaves, as Alice.
    let refused = pokeverse_client::open(
        phone.store.clone(),
        phone.catalog.clone(),
        Client::address(&service),
        campaign_id.clone(),
        quiet(),
    )
    .await
    .err()
    .unwrap();
    assert_eq!(refused.code, "room_full");
    alice_view.remote.task.abort();
    let phone_view = phone.open_watched(&service, &campaign_id).await;
    let on_phone = phone_view.views.lock().unwrap()[0].clone();
    assert_eq!(on_phone.revision, awarded.revision);
    assert!(on_phone.sheets[&alice_trainer.id].stored_items.is_some());
    phone_view.remote.task.abort();
    let alice_view = alice.open_watched(&service, &campaign_id).await;
    let everyone = [&gm_view, &alice_view, &bob_view];

    // 5. The server restarts: every install reports its reconnect attempts,
    // then is connected again at the same revision, with nothing applied
    // twice; the next command reaches everyone.
    let marks: Vec<_> = everyone.iter().map(|w| w.reported()).collect();
    service.shutdown().await;
    for (install, &from) in everyone.iter().zip(&marks) {
        install.reports(from, "reconnecting").await;
    }
    let service = Service::start(&config).await.unwrap();
    for (install, &from) in everyone.iter().zip(&marks) {
        install.reports(from, "connected").await;
        assert_eq!(install.reaches(awarded.revision).await.sheets.len(), 2);
    }
    let mut award = acceptance_request(&awarded.sheets[&alice_trainer.id], "award", None);
    award.amount = 5;
    let last = command(
        &gm_view.remote,
        awarded.revision,
        Action::GmAdjust {
            request: Box::new(award),
        },
    )
    .await
    .unwrap();
    for install in everyone {
        install.reaches(last.revision).await;
    }

    // 6. Without the server each install still reads its saved copy at the
    // last revision, with only what it was allowed to see; opening the
    // campaign fails, so the copy is read-only.
    service.shutdown().await;
    for install in [&gm, &alice, &bob] {
        let copy = install.saved_copy(&campaign_id).expect("a saved copy");
        assert_eq!(copy.revision, last.revision);
        assert!(pokeverse_client::open(
            install.store.clone(),
            install.catalog.clone(),
            Client::address_of(&config),
            campaign_id.clone(),
            quiet(),
        )
        .await
        .is_err());
    }
    assert_eq!(points(&alice.saved_copy(&campaign_id).unwrap()), Some(35));
    let bobs = bob.saved_copy(&campaign_id).unwrap();
    assert!(bobs.sheets[&alice_trainer.id].stored_items.is_none());

    // 7. Bob is removed while connected: he is told at once and his saved
    // copy goes; the others keep theirs.
    let marks: Vec<_> = everyone.iter().map(|w| w.reported()).collect();
    let service = Service::start(&config).await.unwrap();
    for (install, &from) in everyone.iter().zip(&marks) {
        install.reports(from, "connected").await;
    }
    admin_overview(
        &service,
        AdminRequest::RemoveMember {
            campaign_id: campaign_id.clone(),
            player_id: bob.player_id(),
        },
    )
    .await;
    let withdrawn = bob_view.reports(marks[2], "withdrawn").await;
    assert_eq!(withdrawn["code"], "removed");
    assert_eq!(withdrawn["cleared"], serde_json::json!([campaign_id]));
    assert!(bob.saved_copy(&campaign_id).is_none());
    assert!(gm.saved_copy(&campaign_id).is_some());
    assert!(alice.saved_copy(&campaign_id).is_some());
    gm_view.remote.task.abort();
    alice_view.remote.task.abort();
    service.shutdown().await;
}

// ---- Batch 7 acceptance: the complete workflow on the real server. ----

impl Watched {
    /// The newest view this install received.
    fn latest(&self) -> Campaign {
        self.views.lock().unwrap().last().unwrap().clone()
    }
    /// Waits up to 5 s for a view matching `wanted`, and returns it.
    async fn view_where(&self, wanted: impl Fn(&Campaign) -> bool) -> Campaign {
        for _ in 0..250 {
            if let Some(view) = self.views.lock().unwrap().iter().rev().find(|v| wanted(v)) {
                return view.clone();
            }
            tokio::time::sleep(std::time::Duration::from_millis(20)).await;
        }
        panic!("no such view");
    }
}
fn notes(sheet: &Sheet, text: &str) -> Action {
    let mut edited = sheet.clone();
    edited.notes = text.into();
    Action::EditSheet {
        sheet: Box::new(edited),
        reason: "Notes".into(),
    }
}

/// Batch 7: separate clients, a server restart, a dropped acknowledgement,
/// a stale proposal, a role change, private views, rollback and backup
/// restoration, end to end on the real server.
#[tokio::test]
async fn batch_7_acceptance_complete_workflow() {
    let data = tempfile::tempdir().unwrap();
    let config = fixed_address_config(data.path());
    let official = DataDir::open(&config.data_dir, &config.catalog)
        .unwrap()
        .create_campaign("Official")
        .unwrap();
    let campaign_id = official.campaign.id.clone();
    let service = Service::start(&config).await.unwrap();

    // 1. A GM and two players join; the players create their characters.
    let (gm, alice, bob) = (Client::new(), Client::new(), Client::new());
    for install in [&gm, &alice, &bob] {
        install
            .join(&service, &official.token)
            .await
            .unwrap()
            .0
            .task
            .abort();
    }
    admin_overview(
        &service,
        AdminRequest::AssignGm {
            campaign_id: campaign_id.clone(),
            player_id: gm.player_id(),
        },
    )
    .await;
    let gm_view = gm.open_watched(&service, &campaign_id).await;
    let alice_view = alice.open_watched(&service, &campaign_id).await;
    let mut bob_view = bob.open_watched(&service, &campaign_id).await;
    let (alice_trainer, bob_trainer) = (
        private_trainer(&alice.player_id()),
        private_trainer(&bob.player_id()),
    );
    let c = command(
        &alice_view.remote,
        alice_view.latest().revision,
        create(&alice_trainer),
    )
    .await
    .unwrap();
    let c = command(&bob_view.remote, c.revision, create(&bob_trainer))
        .await
        .unwrap();
    let mut pokemon = crate::workflow_tests::pokemon(&c.sheets[&alice_trainer.id], "Pikachu");
    pokemon.revision = 0;
    pokemon.workflow.as_mut().unwrap().ledger.clear();
    let c = command(
        &alice_view.remote,
        c.revision,
        Action::CommitWorkflow {
            request: Box::new(acceptance_request(
                &pokemon,
                "create",
                Some(&c.sheets[&alice_trainer.id]),
            )),
        },
    )
    .await
    .unwrap();

    // 2. A stale proposal: Alice asks the GM for points, then changes the
    // trainer before the GM decides. The GM's acceptance is refused; asked
    // again on the current trainer, it is accepted.
    let points = |c: &Campaign| {
        c.sheets[&alice_trainer.id]
            .workflow
            .as_ref()
            .map_or(0, |w| w.training_points)
    };
    let ask = |c: &Campaign| {
        let mut request = acceptance_request(&c.sheets[&alice_trainer.id], "award", None);
        request.amount = 5;
        request
    };
    let approve = |proposal_id: String| Action::ApproveWorkflow {
        proposal_id,
        accept: true,
        reason: "Earned in the session".into(),
    };
    let first = ask(&c);
    let c = command(
        &alice_view.remote,
        c.revision,
        Action::ProposeWorkflow {
            request: Box::new(first.clone()),
        },
    )
    .await
    .unwrap();
    let c = command(
        &alice_view.remote,
        c.revision,
        notes(
            &c.sheets[&alice_trainer.id],
            "Changed before the GM decided",
        ),
    )
    .await
    .unwrap();
    let refused = command(&gm_view.remote, c.revision, approve(first.operation_id))
        .await
        .unwrap_err();
    assert_eq!(refused.code, "stale");
    assert!(
        refused.message.contains("revision changed"),
        "{}",
        refused.message
    );
    let second = ask(&c);
    let c = command(
        &alice_view.remote,
        c.revision,
        Action::ProposeWorkflow {
            request: Box::new(second.clone()),
        },
    )
    .await
    .unwrap();
    let c = command(&gm_view.remote, c.revision, approve(second.operation_id))
        .await
        .unwrap();
    assert_eq!(points(&c), 5);

    // 3. A dropped acknowledgement: Bob's command reaches the server, but
    // his connection closes before the reply. Resent with the same ID after
    // reconnecting, it is not applied again.
    bob_view.remote.task.abort();
    let lost = Command {
        id: id(),
        expected_revision: c.revision,
        action: notes(&c.sheets[&bob_trainer.id], "Sent as the connection dropped"),
    };
    let bob_hello = Hello {
        player_id: bob.player_id(),
        credential: bob.session_credential(&service),
        campaign_id: Some(campaign_id.clone()),
        ..hello("")
    };
    let applied = {
        use futures_util::{SinkExt, StreamExt};
        let mut socket = None;
        for _ in 0..50 {
            let mut raw = open(&service).await.unwrap();
            raw.send(tokio_tungstenite::tungstenite::Message::Text(
                serde_json::to_string(&bob_hello).unwrap().into(),
            ))
            .await
            .unwrap();
            let text = raw.next().await.unwrap().unwrap().into_text().unwrap();
            if refusal(&serde_json::from_str(&text).unwrap()) == "welcome" {
                socket = Some(raw);
                break;
            }
            // The aborted connection may still be held for a moment.
            tokio::time::sleep(std::time::Duration::from_millis(100)).await;
        }
        let mut socket = socket.expect("Bob reconnects");
        socket
            .send(tokio_tungstenite::tungstenite::Message::Text(
                serde_json::to_string(&lost).unwrap().into(),
            ))
            .await
            .unwrap();
        // Wait until another client observes the commit, without reading Bob's
        // acknowledgement. Closing immediately after send can discard the frame.
        gm_view.reaches(c.revision + 1).await
    };
    assert_eq!(
        applied.sheets[&bob_trainer.id].notes,
        "Sent as the connection dropped"
    );
    bob_view = bob.open_watched(&service, &campaign_id).await;
    let retried = command_with_id(
        &bob_view.remote,
        &lost.id,
        lost.expected_revision,
        lost.action,
    )
    .await
    .unwrap();
    assert_eq!(retried.revision, applied.revision, "applied once");

    // A command lost before delivery has no receipt. Its first retry applies
    // it, and a second retry with that same ID must return the receipt.
    let unsent_id = id();
    let unsent_action = notes(
        &retried.sheets[&bob_trainer.id],
        "Retried after being lost before delivery",
    );
    let delivered = command_with_id(
        &bob_view.remote,
        &unsent_id,
        retried.revision,
        unsent_action.clone(),
    )
    .await
    .unwrap();
    assert_eq!(delivered.revision, retried.revision + 1);
    assert_eq!(
        delivered.sheets[&bob_trainer.id].notes,
        "Retried after being lost before delivery"
    );
    let duplicate = command_with_id(
        &bob_view.remote,
        &unsent_id,
        retried.revision,
        unsent_action,
    )
    .await
    .unwrap();
    assert_eq!(duplicate.revision, delivered.revision);

    // 4. A role change while everyone is connected: Bob becomes GM. His GM
    // command goes through, the former GM's is refused, and each view
    // follows: the new GM sees Alice's private equipment, the former one no
    // longer does. Then the role is handed back.
    let assign = |player_id: String| AdminRequest::AssignGm {
        campaign_id: campaign_id.clone(),
        player_id,
    };
    admin_overview(&service, assign(bob.player_id())).await;
    let bob_gm = bob_view.view_where(|v| v.gm_id == bob.player_id()).await;
    let former = gm_view.view_where(|v| v.gm_id == bob.player_id()).await;
    assert!(bob_gm.sheets[&alice_trainer.id].stored_items.is_some());
    assert!(former.sheets[&alice_trainer.id].stored_items.is_none());
    let mut award = acceptance_request(&bob_gm.sheets[&alice_trainer.id], "award", None);
    award.amount = 1;
    let by_bob = command(
        &bob_view.remote,
        bob_gm.revision,
        Action::GmAdjust {
            request: Box::new(award.clone()),
        },
    )
    .await
    .unwrap();
    award.operation_id = id();
    let by_former = command(
        &gm_view.remote,
        by_bob.revision,
        Action::GmAdjust {
            request: Box::new(award),
        },
    )
    .await
    .unwrap_err();
    assert_eq!(by_former.code, "permission");
    admin_overview(&service, assign(gm.player_id())).await;
    let handed_back = |v: &Campaign| v.gm_id == gm.player_id() && v.revision > by_bob.revision;
    let c = gm_view.view_where(handed_back).await;
    assert!(c.sheets[&alice_trainer.id].stored_items.is_some());
    assert!(
        bob_view.view_where(handed_back).await.sheets[&alice_trainer.id]
            .stored_items
            .is_none()
    );

    // 5. Rollback: the GM starts a battle, Alice acts, and the GM rolls the
    // step back; every client receives the same state. The fighting Pokémon
    // is locked until the battle ends, which is final.
    let fighting = command(
        &gm_view.remote,
        c.revision,
        Action::StartBattle {
            environment: None,
            sheet_ids: vec![pokemon.id.clone()],
            sides: Default::default(),
        },
    )
    .await
    .unwrap();
    let combatant = fighting.battle.as_ref().unwrap().combatants[0].id.clone();
    let acted = command(
        &alice_view.remote,
        fighting.revision,
        Action::Initiative {
            combatant_id: combatant.clone(),
        },
    )
    .await
    .unwrap();
    assert!(acted.battle.as_ref().unwrap().combatants[0].initiative_rolled);
    assert_eq!(
        command(
            &alice_view.remote,
            acted.revision,
            notes(&acted.sheets[&pokemon.id], "Mid-battle"),
        )
        .await
        .unwrap_err()
        .code,
        "battle_locked"
    );
    let step = acted.rollback.clone().expect("a step to roll back");
    let rolled = command(
        &gm_view.remote,
        acted.revision,
        Action::RollbackBattle {
            event_sequence: step.event_sequence,
            reason: "Wrong roll".into(),
        },
    )
    .await
    .unwrap();
    for install in [&gm_view, &alice_view, &bob_view] {
        let view = install.reaches(rolled.revision).await;
        assert!(!view.battle.as_ref().unwrap().combatants[0].initiative_rolled);
    }
    let ended = command(&gm_view.remote, rolled.revision, Action::EndBattle)
        .await
        .unwrap();
    crate::tests::assert_ending_is_final(&ended);
    let c = command(
        &alice_view.remote,
        ended.revision,
        notes(&ended.sheets[&pokemon.id], "After the battle"),
    )
    .await
    .unwrap();

    // 6. Private views hold on a fresh connection too, not only in updates.
    bob_view.remote.task.abort();
    bob_view = bob.open_watched(&service, &campaign_id).await;
    let fresh = bob_view.views.lock().unwrap()[0].clone();
    assert_eq!(fresh.revision, c.revision);
    assert!(fresh.sheets[&alice_trainer.id].stored_items.is_none());
    assert!(fresh.sheets[&bob_trainer.id].stored_items.is_some());

    // 7. Backup and restore: the server backs up, the session goes on, then
    // the backup is restored on the stopped server. Everyone reconnects to
    // the backup's state, and saved copies follow it back. A command from
    // after the backup is unknown to the restored server, so resending it
    // applies it again.
    let AdminReply::Backup { path } = administer(&service, AdminRequest::Backup { keep: 10 })
        .await
        .unwrap()
    else {
        panic!("expected Backup")
    };
    let backup_id = Path::new(&path)
        .file_name()
        .unwrap()
        .to_str()
        .unwrap()
        .to_owned();
    let later = Command {
        id: id(),
        expected_revision: c.revision,
        action: notes(&c.sheets[&alice_trainer.id], "After the backup"),
    };
    let after = command_with_id(
        &alice_view.remote,
        &later.id,
        later.expected_revision,
        later.action.clone(),
    )
    .await
    .unwrap();
    for install in [&gm_view, &alice_view, &bob_view] {
        install.reaches(after.revision).await;
    }
    assert_eq!(
        alice.saved_copy(&campaign_id).unwrap().revision,
        after.revision
    );
    let everyone = [&gm_view, &alice_view, &bob_view];
    let marks: Vec<_> = everyone.iter().map(|w| w.reported()).collect();
    service.shutdown().await;
    DataDir::open(&config.data_dir, &config.catalog)
        .unwrap()
        .restore_backup(&backup_id)
        .unwrap();
    let service = Service::start(&config).await.unwrap();
    for (install, &from) in everyone.iter().zip(&marks) {
        install.reports(from, "connected").await;
        install.reaches(c.revision).await;
    }
    for install in [&gm, &alice, &bob] {
        assert_eq!(
            install.saved_copy(&campaign_id).unwrap().revision,
            c.revision,
            "the saved copy follows the server back"
        );
    }
    let again = command_with_id(
        &alice_view.remote,
        &later.id,
        later.expected_revision,
        later.action,
    )
    .await
    .unwrap();
    assert_eq!(again.revision, c.revision + 1);
    assert_eq!(again.sheets[&alice_trainer.id].notes, "After the backup");

    for install in everyone {
        install.remote.task.abort();
    }
    service.shutdown().await;
}
#[tokio::test]
async fn workspace_loopback_routes_private_results_and_reassignment() {
    use pokeverse_protocol::{ServerMessage, WorkspaceRequest};
    let (_data, config, official, service) = serve_one(Policy::default()).await;
    let first = Client::new();
    let second = Client::new();
    let (a, _) = first.join(&service, &official.token).await.unwrap();
    let (b, _) = second.join(&service, &official.token).await.unwrap();
    a.task.abort();
    b.task.abort();
    service.shutdown().await;
    DataDir::open(&config.data_dir, &config.catalog)
        .unwrap()
        .assign_gm(&official.campaign.id, &first.player_id())
        .unwrap();
    let service = Service::start(&config).await.unwrap();
    let (a, _) = first.join(&service, &official.token).await.unwrap();
    let (b, _) = second.join(&service, &official.token).await.unwrap();
    let mut request = WorkspaceRequest {
        operation: "put".into(),
        campaign_id: official.campaign.id.clone(),
        id: "private".into(),
        revision: 0,
        kind: "note".into(),
        title: "hidden".into(),
        body: "private body".into(),
        archived: false,
        operation_id: "operation".into(),
    };
    let answer = a
        .reader
        .read(ReadRequest::Workspace {
            request: request.clone(),
        })
        .await
        .unwrap();
    assert!(matches!(answer,ServerMessage::WorkspaceResult { records,.. } if records.len()==1));
    request.operation = "list".into();
    request.id.clear();
    let answer = b
        .reader
        .read(ReadRequest::Workspace {
            request: request.clone(),
        })
        .await
        .unwrap();
    assert!(matches!(answer,ServerMessage::WorkspaceResult { records,.. } if records.is_empty()));
    a.task.abort();
    b.task.abort();
    service.shutdown().await;
    DataDir::open(&config.data_dir, &config.catalog)
        .unwrap()
        .assign_gm(&official.campaign.id, &second.player_id())
        .unwrap();
    let service = Service::start(&config).await.unwrap();
    let (a, _) = first.join(&service, &official.token).await.unwrap();
    let (b, _) = second.join(&service, &official.token).await.unwrap();
    assert!(
        matches!(a.reader.read(ReadRequest::Workspace {request:request.clone()}).await.unwrap(),ServerMessage::WorkspaceResult {records,..} if records.is_empty())
    );
    assert!(
        matches!(b.reader.read(ReadRequest::Workspace {request}).await.unwrap(),ServerMessage::WorkspaceResult {records,..} if records.len()==1 && records[0].body=="private body")
    );
    a.task.abort();
    b.task.abort();
    service.shutdown().await;
}

#[test]
fn restores_legacy_server_schema_within_rollback_protection() {
    for version in [2, 3] {
        let data = tempfile::tempdir().unwrap();
        let admin = DataDir::open(data.path(), &catalog_path()).unwrap();
        let backup = {
            let mut store = room::lock(&admin.store).unwrap();
            store
                .campaigns
                .execute_batch("DROP TABLE table_assets;")
                .unwrap();
            if version == 2 {
                store.campaigns.execute_batch("DROP TABLE tabletops; UPDATE server_meta SET value='2' WHERE key='schema_version';").unwrap();
            }
            let backup = PathBuf::from(store.backup().unwrap());
            crate::accounts::ensure_schema(&mut store.campaigns).unwrap();
            backup
        };
        let backup_id = backup.file_name().unwrap().to_str().unwrap();
        admin.restore_backup(backup_id).unwrap();
        let store = room::lock(&admin.store).unwrap();
        assert_eq!(
            crate::accounts::schema_version(&store.campaigns).unwrap(),
            3
        );
        assert!(store
            .campaigns
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE name='table_assets')",
                [],
                |r| r.get::<_, bool>(0)
            )
            .unwrap());
        assert_eq!(
            store
                .campaigns
                .query_row(
                    "SELECT count(*) FROM admin_log WHERE action='restore_backup'",
                    [],
                    |r| r.get::<_, i64>(0)
                )
                .unwrap(),
            1
        );
    }
}
