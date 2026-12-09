//! Headless service: several campaigns on one listener, offline
//! administration, durable commands across restarts and backups.
use crate::{
    room::{self, Notify, Policy},
    service::{Config, DataDir, Service},
};
use pokeverse_core::{catalog::Catalog, model::*, store::Store};
use pokeverse_protocol::{Command, JoinRequest};
use std::{
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};

fn catalog_path() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../src-tauri/resources/catalog.db")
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
    async fn join(&self, service: &Service, token: &str) -> Result<(room::Remote, Campaign)> {
        room::join(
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
        credential: None,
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
        assert!(room::check_join_address(ok).is_ok(), "{ok}");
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
            room::check_join_address(bad).err().unwrap().code,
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
    let refused = player.join(&service, &official.token).await.err().unwrap();
    assert_eq!(refused.code, "authentication");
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
