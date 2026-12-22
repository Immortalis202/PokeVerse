//! The tabletop over the room connection: saved changes, per-player views,
//! live relays and their limits (docs/VIRTUAL-TABLETOP.md, step 2).
use crate::{
    room::Policy,
    service::{Config, DataDir, Service},
};
use futures_util::{SinkExt, StreamExt};
use pokeverse_core::{catalog::Catalog, model::*, tabletop::*};
use pokeverse_protocol::{Hello, ServerMessage, PROTOCOL};
use std::path::Path;

type Raw =
    tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>;

fn config(data_dir: &Path, policy: Policy) -> Config {
    Config {
        data_dir: data_dir.into(),
        catalog: Path::new(env!("CARGO_MANIFEST_DIR")).join("../../resources/catalog.db"),
        listen: "127.0.0.1:0".parse().unwrap(),
        backup_interval: None,
        keep_backups: 2,
        policy,
    }
}

/// One player's raw room connection.
struct Player {
    id: String,
    credential: Option<String>,
    socket: Option<Raw>,
}
impl Player {
    fn new() -> Self {
        Self {
            id: id(),
            credential: None,
            socket: None,
        }
    }
    async fn connect(&mut self, service: &Service, token: &str) {
        let (mut socket, _) =
            tokio_tungstenite::connect_async(format!("ws://{}/room", service.address()))
                .await
                .unwrap();
        let hello = Hello {
            player_id: self.id.clone(),
            token: token.into(),
            campaign_id: None,
            credential: self.credential.clone(),
            request: None,
            protocol: PROTOCOL,
            build_version: env!("CARGO_PKG_VERSION").into(),
            catalog_hash: Catalog::bundled().unwrap().hash,
            engine: ENGINE.into(),
        };
        send(&mut socket, serde_json::to_value(&hello).unwrap()).await;
        self.socket = Some(socket);
        match self.next().await {
            Some(ServerMessage::Welcome { credential, .. }) => self.credential = Some(credential),
            other => panic!("{other:?}"),
        }
    }
    fn socket(&mut self) -> &mut Raw {
        self.socket.as_mut().unwrap()
    }
    /// The next message, or `None` if nothing arrives within 300 ms.
    async fn next(&mut self) -> Option<ServerMessage> {
        loop {
            let frame =
                tokio::time::timeout(std::time::Duration::from_millis(300), self.socket().next())
                    .await
                    .ok()??
                    .unwrap();
            if let tokio_tungstenite::tungstenite::Message::Text(text) = frame {
                return Some(serde_json::from_str(&text).unwrap());
            }
        }
    }
    /// Everything that arrives until the connection is quiet.
    async fn drain(&mut self) -> Vec<ServerMessage> {
        let mut seen = vec![];
        while let Some(message) = self.next().await {
            seen.push(message);
        }
        seen
    }
    /// Sends a saved change and returns the view sent before its answer and
    /// the answer: the new revision or the error code.
    async fn table(&mut self, op: TableOp) -> (Option<Tabletop>, std::result::Result<u32, String>) {
        let request_id = id();
        let message = serde_json::json!({ "request_id": request_id, "table": op });
        send(self.socket(), message).await;
        let mut view = None;
        loop {
            match self.next().await.expect("an answer") {
                ServerMessage::Table { view: v } => view = Some(v),
                ServerMessage::TableAccepted {
                    request_id: r,
                    revision,
                } if r == request_id => return (view, Ok(revision)),
                ServerMessage::TableFailed {
                    request_id: r,
                    error,
                } if r == request_id => return (view, Err(error.code)),
                _ => {}
            }
        }
    }
    async fn ok(&mut self, op: TableOp) -> Tabletop {
        match self.table(op).await {
            (Some(view), Ok(_)) => view,
            other => panic!("{other:?}"),
        }
    }
    async fn refused(&mut self, op: TableOp) -> String {
        self.table(op).await.1.unwrap_err()
    }
    async fn live(&mut self, op: LiveOp) {
        send(self.socket(), serde_json::json!({ "live": op })).await;
    }
    async fn read_table(&mut self) -> Tabletop {
        let message = serde_json::json!({ "request_id": id(), "read": { "type": "table" } });
        send(self.socket(), message).await;
        loop {
            if let Some(ServerMessage::Table { view }) = self.next().await {
                return view;
            }
        }
    }
}
async fn send(socket: &mut Raw, value: serde_json::Value) {
    socket
        .send(tokio_tungstenite::tungstenite::Message::Text(
            value.to_string().into(),
        ))
        .await
        .unwrap();
}

/// A served campaign whose GM, Ash and Misty are connected. The GM has
/// shown scene `scene` with Ash's token `ash_token` and a hidden `foe`.
struct Table {
    _data: tempfile::TempDir,
    service: Service,
    config: Config,
    token: String,
    campaign_id: String,
    gm: Player,
    ash: Player,
    misty: Player,
    scene: String,
    ash_token: String,
    foe: String,
}
fn settings(label: &str, owner: Option<&str>, hidden: bool) -> TokenSettings {
    TokenSettings {
        label: label.into(),
        size: 1,
        image: TokenImage::Species {
            species_id: "0025:pikachu".into(),
        },
        sheet_id: None,
        owner_id: owner.map(Into::into),
        hidden,
    }
}
async fn table(policy: Policy) -> Table {
    let data = tempfile::tempdir().unwrap();
    let config = config(data.path(), policy);
    let campaign = DataDir::open(&config.data_dir, &config.catalog)
        .unwrap()
        .create_campaign("Official")
        .unwrap();
    let token = campaign.token.clone();
    let mut gm = Player::new();
    let service = Service::start(&config).await.unwrap();
    gm.connect(&service, &token).await;
    service.shutdown().await;
    DataDir::open(&config.data_dir, &config.catalog)
        .unwrap()
        .assign_gm(&campaign.campaign.id, &gm.id)
        .unwrap();
    let service = Service::start(&config).await.unwrap();
    let (mut ash, mut misty) = (Player::new(), Player::new());
    for player in [&mut gm, &mut ash, &mut misty] {
        player.connect(&service, &token).await;
    }

    let view = gm
        .ok(TableOp::CreateScene {
            scene: SceneSettings {
                name: "Route 1".into(),
                map: None,
                grid: Grid::default(),
            },
        })
        .await;
    let scene = view.scenes[0].id.clone();
    gm.ok(TableOp::ActivateScene {
        scene_id: Some(scene.clone()),
    })
    .await;
    let add = |label: &str, owner: Option<&str>, hidden: bool| TableOp::AddToken {
        scene_id: scene.clone(),
        x: 100.0,
        y: 100.0,
        token: settings(label, owner, hidden),
    };
    let view = gm.ok(add("Ash", Some(&ash.id), false)).await;
    let ash_token = view.scenes[0].tokens[0].id.clone();
    let view = gm.ok(add("Foe", None, true)).await;
    let foe = view.scenes[0].tokens[1].id.clone();
    ash.drain().await;
    misty.drain().await;
    Table {
        _data: data,
        service,
        config,
        token,
        campaign_id: campaign.campaign.id.clone(),
        gm,
        ash,
        misty,
        scene,
        ash_token,
        foe,
    }
}
fn move_to(t: &Table, token_id: &str, x: f64) -> TableOp {
    TableOp::MoveToken {
        scene_id: t.scene.clone(),
        token_id: token_id.into(),
        x,
        y: 50.0,
    }
}
fn token_ids(view: &Tabletop) -> Vec<&str> {
    view.scenes
        .iter()
        .flat_map(|s| s.tokens.iter().map(|t| t.id.as_str()))
        .collect()
}
fn campaign_changes(messages: &[ServerMessage]) -> usize {
    messages
        .iter()
        .filter(|m| {
            matches!(
                m,
                ServerMessage::Patch { .. } | ServerMessage::Snapshot { .. }
            )
        })
        .count()
}

#[tokio::test]
async fn players_see_their_own_view_and_move_only_their_own_tokens() {
    let mut t = table(Policy::default()).await;
    let campaign = t.service.rooms().hosts()[0].recent().unwrap();

    let view = t.ash.read_table().await;
    assert_eq!(view.scenes.len(), 1);
    assert_eq!(token_ids(&view), [t.ash_token.as_str()]);
    assert_eq!(token_ids(&t.gm.read_table().await).len(), 2);

    let op = move_to(&t, &t.ash_token, 400.0);
    let view = t.ash.ok(op).await;
    assert_eq!(view.scenes[0].tokens[0].x, 400.0);
    // Everyone else receives their own view of the move.
    let seen = t.gm.drain().await;
    let Some(ServerMessage::Table { view }) = seen.last() else {
        panic!("{seen:?}")
    };
    assert_eq!(view.scenes[0].tokens[0].x, 400.0);
    assert_eq!(token_ids(view).len(), 2);
    let seen = t.misty.drain().await;
    let Some(ServerMessage::Table { view }) = seen.last() else {
        panic!("{seen:?}")
    };
    assert_eq!(token_ids(view), [t.ash_token.as_str()]);
    assert_eq!(campaign_changes(&seen), 0);

    let (foe, ash_token) = (t.foe.clone(), t.ash_token.clone());
    assert_eq!(t.ash.refused(move_to(&t, &foe, 0.0)).await, "permission");
    assert_eq!(
        t.misty.refused(move_to(&t, &ash_token, 0.0)).await,
        "permission"
    );
    let add = TableOp::AddToken {
        scene_id: t.scene.clone(),
        x: 0.0,
        y: 0.0,
        token: settings("Mine", None, false),
    };
    assert_eq!(t.misty.refused(add).await, "permission");

    // None of this touched the campaign: same revision, no new events.
    let after = t.service.rooms().hosts()[0].recent().unwrap();
    assert_eq!(after.revision, campaign.revision);
    assert_eq!(after.events.len(), campaign.events.len());
    t.service.shutdown().await;
}

#[tokio::test]
async fn observers_receive_a_saved_drop_even_at_its_starting_point() {
    let mut t = table(Policy::default()).await;
    t.ash
        .live(LiveOp::Drag {
            scene_id: t.scene.clone(),
            token_id: t.ash_token.clone(),
            x: 190.0,
            y: 190.0,
        })
        .await;
    let seen = t.misty.drain().await;
    assert!(seen
        .iter()
        .any(|m| matches!(m, ServerMessage::TableLive { .. })));
    let saved = t
        .ash
        .ok(TableOp::MoveToken {
            scene_id: t.scene.clone(),
            token_id: t.ash_token.clone(),
            x: 100.0,
            y: 100.0,
        })
        .await;
    let seen = t.misty.drain().await;
    let Some(ServerMessage::Table { view }) = seen.last() else {
        panic!("{seen:?}")
    };
    let token = &view.scenes[0].tokens[0];
    assert_eq!((token.x, token.y), (100.0, 100.0));
    assert_eq!(token.move_revision, saved.revision);
    assert!(token.move_revision > 0);
    assert_eq!(token_ids(view), [t.ash_token.as_str()]);
    t.service.shutdown().await;
    // The marker survives persistence and reconnect, not only live relays.
    let service = Service::start(&t.config).await.unwrap();
    t.misty.connect(&service, &t.token).await;
    let restored = t.misty.read_table().await;
    assert_eq!(restored, *view);
    service.shutdown().await;
}

#[tokio::test]
async fn shared_dice_are_server_generated_and_seen_by_everyone() {
    let mut t = table(Policy::default()).await;
    t.ash
        .live(LiveOp::RollDice {
            count: 4,
            request_id: "roll-1".into(),
        })
        .await;
    let roller = t.ash.drain().await;
    let gm = t.gm.drain().await;
    let other = t.misty.drain().await;
    assert!(
        matches!(&roller[..], [ServerMessage::TableLive { actor_id, op: LiveOp::DiceResult { id, dice, .. } }] if *actor_id == t.ash.id && !id.is_empty() && dice.len() == 4 && dice.iter().all(|d| (1..=6).contains(d)))
    );
    assert_eq!(format!("{roller:?}"), format!("{gm:?}"));
    assert_eq!(format!("{roller:?}"), format!("{other:?}"));
    // Retrying the same request broadcasts the same result, not a new roll.
    t.ash
        .live(LiveOp::RollDice {
            count: 4,
            request_id: "roll-1".into(),
        })
        .await;
    assert_eq!(format!("{roller:?}"), format!("{:?}", t.ash.drain().await));
    assert_eq!(format!("{gm:?}"), format!("{:?}", t.gm.drain().await));
    let _ = t.misty.drain().await;
    t.ash
        .live(LiveOp::RollDice {
            count: 5,
            request_id: "roll-1".into(),
        })
        .await;
    assert!(t.gm.drain().await.is_empty());
    t.ash
        .live(LiveOp::DiceResult {
            id: "forged".into(),
            request_id: "forged".into(),
            dice: vec![6],
        })
        .await;
    t.ash
        .live(LiveOp::RollDice {
            count: 0,
            request_id: "invalid".into(),
        })
        .await;
    assert!(t.gm.drain().await.is_empty());
    assert!(t.ash.drain().await.is_empty());
}

#[tokio::test]
async fn hidden_and_unshown_things_never_reach_players() {
    let mut t = table(Policy::default()).await;
    let (scene, foe, ash_token) = (t.scene.clone(), t.foe.clone(), t.ash_token.clone());
    let drag = |token_id: &str| LiveOp::Drag {
        scene_id: scene.clone(),
        token_id: token_id.into(),
        x: 10.0,
        y: 10.0,
    };

    t.gm.live(drag(&foe)).await;
    assert!(t.misty.drain().await.is_empty());
    let stop = LiveOp::Laser {
        scene_id: scene.clone(),
        x: 7.0,
        y: 8.0,
        active: false,
    };
    t.misty.live(stop.clone()).await;
    let relayed = t.ash.drain().await;
    assert!(
        matches!(&relayed[..], [ServerMessage::TableLive { actor_id, op }] if *actor_id == t.misty.id && *op == stop)
    );
    assert_eq!(t.gm.drain().await.len(), 1);
    t.gm.live(drag(&ash_token)).await;
    let seen = t.misty.drain().await;
    assert!(
        matches!(&seen[..], [ServerMessage::TableLive { actor_id, op }]
            if *actor_id == t.gm.id && *op == drag(&ash_token)),
        "{seen:?}"
    );
    // Ash saw the visible drag too, and not the hidden one.
    assert_eq!(t.ash.drain().await.len(), 1);

    let laser = LiveOp::Laser {
        scene_id: scene.clone(),
        x: 7.0,
        y: 8.0,
        active: true,
    };
    t.misty.live(laser.clone()).await;
    let relayed = t.ash.drain().await;
    assert!(
        matches!(&relayed[..], [ServerMessage::TableLive { actor_id, op }] if *actor_id == t.misty.id && *op == laser)
    );
    assert_eq!(t.gm.drain().await.len(), 1);
    assert!(t.misty.drain().await.is_empty());

    // Ash's drag reaches the others, not Ash.
    t.ash.live(drag(&ash_token)).await;
    assert_eq!(t.gm.drain().await.len(), 1);
    assert_eq!(t.misty.drain().await.len(), 1);
    assert!(t.ash.drain().await.is_empty());
    // Refused drags are dropped without an answer.
    t.ash.live(drag(&foe)).await;
    t.misty.live(drag(&ash_token)).await;
    assert!(t.gm.drain().await.is_empty());
    assert!(t.ash.drain().await.is_empty());

    let ping = LiveOp::Ping {
        scene_id: scene.clone(),
        x: 1.0,
        y: 1.0,
    };
    t.misty.live(ping.clone()).await;
    assert_eq!(t.gm.drain().await.len(), 1);
    assert_eq!(t.ash.drain().await.len(), 1);

    // A scene being prepared stays private, live operations included.
    let view =
        t.gm.ok(TableOp::CreateScene {
            scene: SceneSettings {
                name: "Lair".into(),
                map: None,
                grid: Grid::default(),
            },
        })
        .await;
    let lair = view.scenes[1].id.clone();
    let seen = t.ash.drain().await;
    let Some(ServerMessage::Table { view }) = seen.last() else {
        panic!("{seen:?}")
    };
    assert!(view.scenes.iter().all(|s| s.id != lair));
    t.gm.live(LiveOp::Ping {
        scene_id: lair.clone(),
        x: 0.0,
        y: 0.0,
    })
    .await;
    assert!(t.ash.drain().await.is_empty());
    t.gm.live(LiveOp::Laser {
        scene_id: lair.clone(),
        x: 7.0,
        y: 8.0,
        active: true,
    })
    .await;
    assert!(t.ash.drain().await.is_empty());
    t.ash
        .live(LiveOp::Laser {
            scene_id: lair,
            x: 7.0,
            y: 8.0,
            active: true,
        })
        .await;
    assert!(t.gm.drain().await.is_empty());

    t.gm.ok(TableOp::ActivateScene { scene_id: None }).await;
    t.misty.drain().await;
    assert!(t.misty.read_table().await.scenes.is_empty());
    t.service.shutdown().await;
}

#[tokio::test]
async fn the_table_survives_a_restart() {
    let mut t = table(Policy::default()).await;
    let op = move_to(&t, &t.ash_token, 321.0);
    let saved = t.gm.ok(op).await;
    t.service.shutdown().await;

    let service = Service::start(&t.config).await.unwrap();
    t.gm.connect(&service, &t.token).await;
    t.ash.connect(&service, &t.token).await;
    assert_eq!(t.gm.read_table().await, saved);
    let view = t.ash.read_table().await;
    assert_eq!(view.revision, saved.revision);
    assert_eq!(view.scenes[0].tokens[0].x, 321.0);
    assert_eq!(token_ids(&view).len(), 1);
    service.shutdown().await;
}

#[tokio::test]
async fn live_bursts_are_dropped_beyond_their_own_limit() {
    let mut t = table(Policy {
        live_burst: 3,
        live_per_second: 1,
        ..Policy::default()
    })
    .await;
    let ping = LiveOp::Ping {
        scene_id: t.scene.clone(),
        x: 1.0,
        y: 1.0,
    };
    for _ in 0..10 {
        t.ash.live(ping.clone()).await;
    }
    assert_eq!(t.gm.drain().await.len(), 3);
    // Saved changes have their own allowance: the move still goes through.
    let op = move_to(&t, &t.ash_token, 5.0);
    t.ash.ok(op).await;
    t.service.shutdown().await;
}

// ---- Tabletop images over HTTP (step 3). ----

use crate::assets::ImageInfo;

/// A PNG header of `width`×`height` padded to `len` bytes with `fill`: the
/// server reads only the header, so the rest need not be real pixels.
fn png(width: u32, height: u32, fill: u8, len: usize) -> Vec<u8> {
    let mut bytes = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR".to_vec();
    bytes.extend(width.to_be_bytes());
    bytes.extend(height.to_be_bytes());
    bytes.extend([8, 6, 0, 0, 0, 0, 0, 0, 0]);
    bytes.resize(len.max(bytes.len()), fill);
    bytes
}
fn url(t: &Table, path: &str) -> String {
    format!(
        "http://{}/assets/{}{path}",
        t.service.address(),
        t.campaign_id
    )
}
fn signed(request: reqwest::RequestBuilder, player: &Player) -> reqwest::RequestBuilder {
    request
        .header(
            "authorization",
            format!("Bearer {}", player.credential.as_deref().unwrap()),
        )
        .header("x-pokeverse-player", &player.id)
}
async fn upload(t: &Table, player: &Player, bytes: Vec<u8>) -> (u16, String) {
    let response = signed(reqwest::Client::new().post(url(t, "")), player)
        .body(bytes)
        .send()
        .await
        .unwrap();
    (response.status().as_u16(), response.text().await.unwrap())
}
async fn uploaded(t: &Table, bytes: Vec<u8>) -> ImageInfo {
    let (status, body) = upload(t, &t.gm, bytes).await;
    assert_eq!(status, 200, "{body}");
    serde_json::from_str(&body).unwrap()
}

#[tokio::test]
async fn presence_requires_membership_and_returns_sorted_connected_ids() {
    let _ = rustls::crypto::ring::default_provider().install_default();
    let t = table(Policy::default()).await;
    let client = reqwest::Client::new();
    let denied = client.get(url(&t, "/presence")).send().await.unwrap();
    assert!(!denied.status().is_success());
    assert_eq!(denied.headers()["cache-control"], "no-store");
    let response = signed(client.get(url(&t, "/presence")), &t.ash)
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), 200);
    assert_eq!(response.headers()["cache-control"], "no-store");
    let actual: Vec<String> = serde_json::from_slice(&response.bytes().await.unwrap()).unwrap();
    let mut expected = vec![t.gm.id.clone(), t.ash.id.clone(), t.misty.id.clone()];
    expected.sort();
    assert_eq!(actual, expected);
    t.service.shutdown().await;
}

#[tokio::test]
async fn preload_is_gm_only_and_relays_only_a_map_hash() {
    let _ = rustls::crypto::ring::default_provider().install_default();
    let mut t = table(Policy::default()).await;
    let map = uploaded(&t, png(200, 200, 1, 200)).await;
    let token_image = uploaded(&t, png(80, 80, 2, 200)).await;
    let view =
        t.gm.ok(TableOp::CreateScene {
            scene: SceneSettings {
                name: "Private".into(),
                map: Some(MapImage {
                    hash: map.hash.clone(),
                    width: 200,
                    height: 200,
                }),
                grid: Grid::default(),
            },
        })
        .await;
    let private = view.scenes[1].id.clone();
    let mut settings = view.scenes[0].tokens[0].settings.clone();
    settings.image = TokenImage::Upload {
        hash: token_image.hash.clone(),
    };
    t.gm.ok(TableOp::AddToken {
        scene_id: private.clone(),
        token: settings,
        x: 1.0,
        y: 1.0,
    })
    .await;
    t.ash.drain().await;
    t.misty.drain().await;
    let preload = LiveOp::PreloadMap {
        hash: map.hash.clone(),
    };
    t.ash.live(preload.clone()).await;
    assert!(t.gm.drain().await.is_empty());
    t.gm.live(LiveOp::PreloadMap {
        hash: token_image.hash,
    })
    .await;
    t.gm.live(LiveOp::PreloadMap {
        hash: "0".repeat(64),
    })
    .await;
    assert!(t.ash.drain().await.is_empty());
    t.gm.live(preload.clone()).await;
    let messages = t.ash.drain().await;
    assert!(
        matches!(&messages[..], [ServerMessage::TableLive { actor_id, op }] if *actor_id == t.gm.id && *op == preload)
    );
    assert_eq!(t.misty.drain().await.len(), 1);
    t.ash
        .live(LiveOp::PreloadStatus {
            hash: map.hash.clone(),
            status: "ready".into(),
        })
        .await;
    let status = t.gm.drain().await;
    assert!(
        matches!(&status[..], [ServerMessage::TableLive { actor_id, op: LiveOp::PreloadStatus { hash, status } }] if *actor_id == t.ash.id && *hash == map.hash && status == "ready")
    );
    assert!(t.misty.drain().await.is_empty());
    t.ash
        .live(LiveOp::PreloadStatus {
            hash: "stale".into(),
            status: "ready".into(),
        })
        .await;
    assert!(t.gm.drain().await.is_empty());
    let _ = t.ash.read_table().await;
    assert!(
        matches!(t.ash.next().await, Some(ServerMessage::TableLive { op: LiveOp::PreloadMap { hash }, .. }) if hash == map.hash)
    );
    // Reconnect and refresh receives the outstanding preload as well.
    t.ash.socket.take();
    tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    t.ash.connect(&t.service, &t.token).await;
    let _ = t.ash.read_table().await;
    assert!(
        matches!(t.ash.next().await, Some(ServerMessage::TableLive { op: LiveOp::PreloadMap { hash }, .. }) if hash == map.hash)
    );
    let _ = t.gm.read_table().await;
    assert!(
        matches!(t.gm.next().await, Some(ServerMessage::TableLive { op: LiveOp::PreloadMap { hash }, .. }) if hash == map.hash)
    );
    assert!(
        matches!(t.ash.next().await, Some(ServerMessage::TableLive { op: LiveOp::PreloadMap { hash }, .. }) if hash == map.hash)
    );
    let _ = t.misty.drain().await;
    t.ash
        .live(LiveOp::PreloadStatus {
            hash: map.hash.clone(),
            status: "loading".into(),
        })
        .await;
    assert!(
        matches!(t.gm.next().await, Some(ServerMessage::TableLive { op: LiveOp::PreloadStatus { status, .. }, .. }) if status == "loading")
    );
    assert!(t.misty.drain().await.is_empty());
    t.gm.ok(TableOp::UpdateScene {
        scene_id: private,
        scene: SceneSettings {
            name: "Private".into(),
            map: None,
            grid: Grid::default(),
        },
    })
    .await;
    let _ = t.ash.drain().await;
    let _ = t.ash.read_table().await;
    assert!(t.ash.next().await.is_none());
    t.service.shutdown().await;
}
async fn download(t: &Table, player: &Player, hash: &str) -> reqwest::Response {
    signed(
        reqwest::Client::new().get(url(t, &format!("/{hash}"))),
        player,
    )
    .send()
    .await
    .unwrap()
}
fn stored_files(t: &Table) -> usize {
    fn count(dir: &Path) -> usize {
        std::fs::read_dir(dir).map_or(0, |entries| {
            entries
                .flatten()
                .map(|e| {
                    if e.path().is_dir() {
                        count(&e.path())
                    } else {
                        1
                    }
                })
                .sum()
        })
    }
    count(&crate::assets::directory(&t.config.data_dir))
}

#[tokio::test]
async fn the_gm_uploads_images_that_members_download_unchanged() {
    let _ = rustls::crypto::ring::default_provider().install_default();
    let mut t = table(Policy::default()).await;
    let bytes = png(1600, 1200, 7, 5000);
    let info = uploaded(&t, bytes.clone()).await;
    assert_eq!((info.width, info.height), (1600, 1200));
    assert_eq!(info.format, "image/png");
    assert_eq!(info.size, 5000);
    assert_eq!(info.hash, crate::assets::inspect(&bytes).unwrap().hash);
    // The same image again is stored once.
    assert_eq!(uploaded(&t, bytes.clone()).await, info);
    assert_eq!(stored_files(&t), 1);
    let blob = crate::assets::directory(&t.config.data_dir)
        .join(&info.hash[..2])
        .join(&info.hash);
    std::fs::remove_file(blob).unwrap();
    assert_eq!(uploaded(&t, bytes.clone()).await, info);
    assert_eq!(stored_files(&t), 1);
    let db = rusqlite::Connection::open(t.config.data_dir.join("campaigns.db")).unwrap();
    let (count, size): (i64, i64) = db
        .query_row(
            "SELECT count(*), sum(size) FROM table_assets WHERE campaign_id=?1",
            [&t.campaign_id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    assert_eq!((count, size), (1, info.size as i64));

    let response = download(&t, &t.ash, &info.hash).await;
    assert_eq!(response.status().as_u16(), 200);
    let header = |name: &str| response.headers()[name].to_str().unwrap().to_owned();
    assert_eq!(header("content-type"), "image/png");
    assert_eq!(
        header("cache-control"),
        "private, max-age=31536000, immutable"
    );
    assert_eq!(header("x-content-type-options"), "nosniff");
    assert_eq!(response.bytes().await.unwrap().to_vec(), bytes);

    // A map takes its size from the stored image, whatever the app sent.
    let view =
        t.gm.ok(TableOp::UpdateScene {
            scene_id: t.scene.clone(),
            scene: SceneSettings {
                name: "Route 1".into(),
                map: Some(MapImage {
                    hash: info.hash.clone(),
                    width: 1,
                    height: 1,
                }),
                grid: Grid::default(),
            },
        })
        .await;
    let map = view.scenes[0].settings.map.as_ref().unwrap();
    assert_eq!((map.width, map.height), (1600, 1200));
    t.service.shutdown().await;
}

#[tokio::test]
async fn only_signed_in_members_reach_images_and_only_the_gm_uploads() {
    let t = table(Policy::default()).await;
    let info = uploaded(&t, png(64, 64, 1, 200)).await;

    let (status, body) = upload(&t, &t.ash, png(64, 64, 2, 200)).await;
    assert_eq!(status, 403, "{body}");
    let unsigned = reqwest::Client::new()
        .get(url(&t, &format!("/{}", info.hash)))
        .send()
        .await
        .unwrap();
    assert_eq!(unsigned.status().as_u16(), 401);
    let stranger = Player {
        credential: t.ash.credential.clone(),
        ..Player::new()
    };
    assert_eq!(
        download(&t, &stranger, &info.hash).await.status().as_u16(),
        401
    );
    let missing = "0".repeat(64);
    assert_eq!(download(&t, &t.ash, &missing).await.status().as_u16(), 404);
    t.service.shutdown().await;
}

#[tokio::test]
async fn oversized_unreadable_and_over_limit_uploads_are_refused() {
    let t = table(Policy {
        max_image_bytes: 4096,
        campaign_image_bytes: 5000,
        ..Policy::default()
    })
    .await;
    assert_eq!(upload(&t, &t.gm, b"not an image".to_vec()).await.0, 422);
    assert_eq!(
        upload(&t, &t.gm, png(MAX_IMAGE_SIDE + 1, 10, 0, 100))
            .await
            .0,
        422
    );
    assert_eq!(upload(&t, &t.gm, png(10, 10, 0, 4097)).await.0, 413);
    uploaded(&t, png(10, 10, 1, 3000)).await;
    // Beyond the campaign's storage limit.
    let (status, body) = upload(&t, &t.gm, png(10, 10, 2, 3000)).await;
    assert_eq!(status, 413, "{body}");
    assert_eq!(stored_files(&t), 1);
    t.service.shutdown().await;
}

#[tokio::test]
async fn the_table_uses_only_this_campaigns_images_and_known_species() {
    let mut t = table(Policy::default()).await;
    let add = |image: TokenImage| TableOp::AddToken {
        scene_id: t.scene.clone(),
        x: 0.0,
        y: 0.0,
        token: TokenSettings {
            image,
            ..settings("Token", None, false)
        },
    };
    let unknown = TokenImage::Upload {
        hash: "f".repeat(64),
    };
    assert_eq!(t.gm.refused(add(unknown)).await, "missing");
    let nobody = TokenImage::Species {
        species_id: "9999:nobody".into(),
    };
    assert_eq!(t.gm.refused(add(nobody)).await, "missing");

    let info = uploaded(&t, png(128, 128, 3, 300)).await;
    let op = add(TokenImage::Upload {
        hash: info.hash.clone(),
    });
    t.gm.ok(op).await;

    // Images outlive a restart.
    t.service.shutdown().await;
    let service = Service::start(&t.config).await.unwrap();
    t.service = service;
    assert_eq!(
        download(&t, &t.ash, &info.hash).await.status().as_u16(),
        200
    );
    t.service.shutdown().await;
}

#[tokio::test]
async fn failed_image_sign_ins_lock_the_address_out() {
    let t = table(Policy {
        max_failures: 3,
        ..Policy::default()
    })
    .await;
    let info = uploaded(&t, png(32, 32, 4, 100)).await;
    let wrong = Player {
        id: t.ash.id.clone(),
        credential: Some("wrong".into()),
        socket: None,
    };
    for _ in 0..3 {
        assert_eq!(
            download(&t, &wrong, &info.hash).await.status().as_u16(),
            401
        );
    }
    // Locked out now, even with the right credential.
    assert_eq!(
        download(&t, &t.ash, &info.hash).await.status().as_u16(),
        429
    );
    t.service.shutdown().await;
}

// ---- Through the desktop client (step 4). ----

use pokeverse_core::store::Store;
use std::sync::{Arc, Mutex};

/// A desktop client with its own store, recording what it tells the
/// interface.
struct Desktop {
    store: crate::room::SharedStore,
    seen: Arc<Mutex<Vec<(String, serde_json::Value)>>>,
    remote: Option<pokeverse_client::Remote>,
    _dir: tempfile::TempDir,
}
impl Desktop {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        Self {
            store: Arc::new(Mutex::new(Store::open(dir.path()).unwrap())),
            seen: Arc::default(),
            remote: None,
            _dir: dir,
        }
    }
    fn player_id(&self) -> String {
        self.store.lock().unwrap().player_id.clone()
    }
    async fn join(&mut self, service: &Service, token: &str) {
        if let Some(old) = self.remote.take() {
            old.task.abort();
        }
        let sink = self.seen.clone();
        let (remote, _) = pokeverse_client::join(
            self.store.clone(),
            Arc::new(Catalog::bundled().unwrap()),
            pokeverse_protocol::JoinRequest {
                address: format!("ws://{}/room", service.address()),
                token: token.into(),
            },
            Arc::new(move |event, value| {
                sink.lock().unwrap().push((event.into(), value));
            }),
        )
        .await
        .unwrap();
        self.remote = Some(remote);
    }
    fn remote(&self) -> &pokeverse_client::Remote {
        self.remote.as_ref().unwrap()
    }
    /// Waits up to three seconds for a room message of `kind` that `matches`.
    async fn message(
        &self,
        kind: &str,
        matches: impl Fn(&serde_json::Value) -> bool,
    ) -> serde_json::Value {
        for _ in 0..60 {
            let found = self.seen.lock().unwrap().iter().find_map(|(event, value)| {
                (event == "room-message" && value["type"] == kind && matches(value))
                    .then(|| value.clone())
            });
            if let Some(value) = found {
                return value;
            }
            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        }
        panic!("no {kind} message: {:?}", self.seen.lock().unwrap());
    }
    /// Sends a saved change and waits for its answer.
    async fn change(&self, op: TableOp) -> serde_json::Value {
        let request_id = self.remote().table.change(op).unwrap();
        let answer = |v: &serde_json::Value| v["request_id"] == request_id.as_str();
        for _ in 0..60 {
            let found = self.seen.lock().unwrap().iter().find_map(|(event, value)| {
                (event == "room-message"
                    && ["table_accepted", "table_failed"]
                        .contains(&value["type"].as_str().unwrap_or_default())
                    && answer(value))
                .then(|| value.clone())
            });
            if let Some(value) = found {
                return value;
            }
            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        }
        panic!("no answer to {request_id}");
    }
}

/// A served campaign with a GM and Ash connected through desktop clients.
async fn desktops() -> (tempfile::TempDir, Config, Service, String, Desktop, Desktop) {
    let data = tempfile::tempdir().unwrap();
    let config = config(data.path(), Policy::default());
    let campaign = DataDir::open(&config.data_dir, &config.catalog)
        .unwrap()
        .create_campaign("Official")
        .unwrap();
    let mut gm = Desktop::new();
    let service = Service::start(&config).await.unwrap();
    gm.join(&service, &campaign.token).await;
    gm.remote.take().unwrap().task.abort();
    service.shutdown().await;
    DataDir::open(&config.data_dir, &config.catalog)
        .unwrap()
        .assign_gm(&campaign.campaign.id, &gm.player_id())
        .unwrap();
    let service = Service::start(&config).await.unwrap();
    let mut ash = Desktop::new();
    gm.join(&service, &campaign.token).await;
    ash.join(&service, &campaign.token).await;
    (data, config, service, campaign.campaign.id, gm, ash)
}

#[tokio::test]
async fn table_messages_travel_through_the_desktop_client() {
    let (_data, _config, service, _campaign, gm, ash) = desktops().await;
    let answer = gm
        .change(TableOp::CreateScene {
            scene: SceneSettings {
                name: "Route 1".into(),
                map: None,
                grid: Grid::default(),
            },
        })
        .await;
    assert_eq!(answer["type"], "table_accepted");
    let view = gm
        .message("table", |v| {
            v["view"]["scenes"].as_array().is_some_and(|s| s.len() == 1)
        })
        .await;
    let scene = view["view"]["scenes"][0]["id"].as_str().unwrap().to_owned();
    gm.change(TableOp::ActivateScene {
        scene_id: Some(scene.clone()),
    })
    .await;
    gm.change(TableOp::AddToken {
        scene_id: scene.clone(),
        x: 10.0,
        y: 10.0,
        token: settings("Ash", Some(&ash.player_id()), false),
    })
    .await;

    // Ash asks for the table and gets their view as an ordinary room message.
    ash.seen.lock().unwrap().clear();
    ash.remote().table.refresh().unwrap();
    let view = ash
        .message("table", |v| {
            v["view"]["scenes"][0]["tokens"]
                .as_array()
                .is_some_and(|t| t.len() == 1)
        })
        .await;
    let token = view["view"]["scenes"][0]["tokens"][0]["id"]
        .as_str()
        .unwrap()
        .to_owned();

    ash.remote()
        .table
        .live(LiveOp::Drag {
            scene_id: scene.clone(),
            token_id: token.clone(),
            x: 50.0,
            y: 60.0,
        })
        .unwrap();
    let live = gm.message("table_live", |_| true).await;
    assert_eq!(live["actor_id"], ash.player_id().as_str());
    assert_eq!(live["op"]["type"], "drag");

    let refused = ash
        .change(TableOp::RemoveToken {
            scene_id: scene,
            token_id: token,
        })
        .await;
    assert_eq!(refused["type"], "table_failed");
    assert_eq!(refused["error"]["code"], "permission");
    service.shutdown().await;
}

#[tokio::test]
async fn images_travel_through_the_desktop_client() {
    let (_data, config, service, campaign, gm, ash) = desktops().await;
    let address = format!("ws://{}/room", service.address());
    let bytes = png(800, 600, 9, 1000);
    let info = pokeverse_client::upload_image(&gm.store, &address, &campaign, bytes.clone())
        .await
        .unwrap();
    assert_eq!((info.width, info.height), (800, 600));
    let downloaded = pokeverse_client::download_image(&ash.store, &address, &campaign, &info.hash)
        .await
        .unwrap();
    assert_eq!(downloaded, bytes);
    let refused =
        pokeverse_client::upload_image(&ash.store, &address, &campaign, png(8, 8, 1, 100))
            .await
            .unwrap_err();
    assert_eq!(refused.code, "permission");
    let missing =
        pokeverse_client::download_image(&ash.store, &address, &campaign, &"0".repeat(64))
            .await
            .unwrap_err();
    assert_eq!(missing.code, "missing");
    let usage = pokeverse_client::image_usage(&gm.store, &address, &campaign)
        .await
        .unwrap();
    assert_eq!(usage.used_bytes, info.size);
    assert!(usage.unused.is_empty());
    let db = rusqlite::Connection::open(config.data_dir.join("campaigns.db")).unwrap();
    db.execute(
        "UPDATE table_assets SET uploaded_at=0 WHERE campaign_id=?1",
        [&campaign],
    )
    .unwrap();
    let path = crate::assets::directory(&config.data_dir)
        .join(&info.hash[..2])
        .join(&info.hash);
    assert!(path.is_file());
    let result = pokeverse_client::cleanup_images(&gm.store, &address, &campaign, vec![info.hash])
        .await
        .unwrap();
    assert_eq!(result.reclaimed_bytes, info.size);
    assert!(!path.exists());
    assert_eq!(
        pokeverse_client::image_usage(&gm.store, &address, &campaign)
            .await
            .unwrap()
            .used_bytes,
        0
    );
    service.shutdown().await;
}

#[tokio::test]
async fn table_changes_fail_at_once_while_disconnected() {
    let (_data, mut config, service, _campaign, _gm, ash) = desktops().await;
    // Back on the same port later, where the client keeps retrying.
    config.listen = service.address();
    service.shutdown().await;
    for _ in 0..60 {
        let reconnecting = ash
            .seen
            .lock()
            .unwrap()
            .iter()
            .any(|(event, value)| event == "room-status" && value["state"] == "reconnecting");
        if reconnecting {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    let refused = ash
        .remote()
        .table
        .change(TableOp::ActivateScene { scene_id: None })
        .unwrap_err();
    assert_eq!(refused.code, "disconnected");
    assert_eq!(
        ash.remote().table.refresh().unwrap_err().code,
        "disconnected"
    );

    // Back online, the table works again.
    let service = Service::start(&config).await.unwrap();
    ash.remote().retry.now();
    for _ in 0..100 {
        ash.seen.lock().unwrap().clear();
        if ash.remote().table.refresh().is_ok() {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    ash.message("table", |_| true).await;
    service.shutdown().await;
}

// ---- Fog of war (phase 2, step F1). ----

fn rect(reveal: bool, x0: i32, y0: i32, x1: i32, y1: i32) -> FogShape {
    FogShape {
        reveal,
        points: vec![[x0, y0], [x1, y0], [x1, y1], [x0, y1]],
    }
}

#[tokio::test]
async fn fog_hides_the_gms_tokens_from_players_but_not_the_partys() {
    let mut t = table(Policy::default()).await;
    let scene = t.scene.clone();
    let view =
        t.gm.ok(TableOp::AddToken {
            scene_id: scene.clone(),
            x: 100.0,
            y: 100.0,
            token: settings("Wild", None, false),
        })
        .await;
    let wild = view.scenes[0].tokens[2].id.clone();
    t.gm.ok(TableOp::SetFog {
        scene_id: scene.clone(),
        enabled: true,
    })
    .await;
    t.misty.drain().await;
    t.ash.drain().await;
    // All covered: the wild token is gone for players, Ash's stays for all.
    let view = t.misty.read_table().await;
    assert_eq!(token_ids(&view), [t.ash_token.as_str()]);
    assert!(view.scenes[0].fog.enabled);
    assert_eq!(token_ids(&t.ash.read_table().await), [t.ash_token.as_str()]);

    // Its drags stay with the GM while it stands in fog.
    let drag = |x: f64| LiveOp::Drag {
        scene_id: scene.clone(),
        token_id: wild.clone(),
        x,
        y: x,
    };
    t.gm.live(drag(110.0)).await;
    assert!(t.misty.drain().await.is_empty());

    t.gm.ok(TableOp::AddFog {
        scene_id: scene.clone(),
        shape: rect(true, 0, 0, 300, 300),
    })
    .await;
    let seen = t.misty.drain().await;
    let Some(ServerMessage::Table { view }) = seen.last() else {
        panic!("{seen:?}")
    };
    assert_eq!(token_ids(view).len(), 2);
    // Uncovered, it shows while dragged in the open, not into the fog.
    t.gm.live(drag(120.0)).await;
    assert_eq!(t.misty.drain().await.len(), 1);
    t.gm.live(drag(900.0)).await;
    assert!(t.misty.drain().await.is_empty());

    // Fog outlives a restart.
    let saved = t.gm.read_table().await;
    t.service.shutdown().await;
    let service = Service::start(&t.config).await.unwrap();
    t.gm.connect(&service, &t.token).await;
    assert_eq!(t.gm.read_table().await.scenes[0].fog, saved.scenes[0].fog);
    service.shutdown().await;
}

#[tokio::test]
async fn players_cannot_touch_the_fog() {
    let mut t = table(Policy::default()).await;
    let op = TableOp::SetFog {
        scene_id: t.scene.clone(),
        enabled: true,
    };
    assert_eq!(t.ash.refused(op).await, "permission");
    let op = TableOp::AddFog {
        scene_id: t.scene.clone(),
        shape: rect(true, 0, 0, 10, 10),
    };
    assert_eq!(t.ash.refused(op).await, "permission");
    t.service.shutdown().await;
}

#[tokio::test]
async fn image_cleanup_rechecks_references_permissions_and_shared_files() {
    let _ = rustls::crypto::ring::default_provider().install_default();
    let mut t = table(Policy::default()).await;
    let image = uploaded(&t, png(64, 64, 19, 200)).await;
    let db = rusqlite::Connection::open(t.config.data_dir.join("campaigns.db")).unwrap();
    db.execute(
        "UPDATE table_assets SET uploaded_at=0 WHERE campaign_id=?1",
        [&t.campaign_id],
    )
    .unwrap();
    db.execute("INSERT INTO table_assets SELECT 'other',hash,format,size,width,height,uploaded_at FROM table_assets WHERE campaign_id=?1 AND hash=?2", rusqlite::params![t.campaign_id, image.hash]).unwrap();
    let client = reqwest::Client::new();
    let forbidden = signed(client.get(url(&t, "/usage")), &t.ash)
        .send()
        .await
        .unwrap();
    assert_eq!(forbidden.status().as_u16(), 403);
    let forbidden = signed(client.post(url(&t, "/cleanup")), &t.ash)
        .header("content-type", "application/json")
        .body(serde_json::json!({"hashes":[image.hash]}).to_string())
        .send()
        .await
        .unwrap();
    assert_eq!(forbidden.status().as_u16(), 403);
    let usage: pokeverse_protocol::ImageUsage = serde_json::from_str(
        &signed(client.get(url(&t, "/usage")), &t.gm)
            .send()
            .await
            .unwrap()
            .text()
            .await
            .unwrap(),
    )
    .unwrap();
    assert_eq!(usage.reclaimable_bytes, image.size);
    t.gm.ok(TableOp::UpdateScene {
        scene_id: t.scene.clone(),
        scene: SceneSettings {
            name: "Route".into(),
            map: Some(MapImage {
                hash: image.hash.clone(),
                width: 64,
                height: 64,
            }),
            grid: Grid::default(),
        },
    })
    .await;
    let result: pokeverse_protocol::ImageCleanup = serde_json::from_str(
        &signed(client.post(url(&t, "/cleanup")), &t.gm)
            .header("content-type", "application/json")
            .body(serde_json::json!({"hashes":[image.hash]}).to_string())
            .send()
            .await
            .unwrap()
            .text()
            .await
            .unwrap(),
    )
    .unwrap();
    assert!(result.removed.is_empty());
    t.gm.ok(TableOp::UpdateScene {
        scene_id: t.scene.clone(),
        scene: SceneSettings {
            name: "Route".into(),
            map: None,
            grid: Grid::default(),
        },
    })
    .await;
    let result: pokeverse_protocol::ImageCleanup = serde_json::from_str(
        &signed(client.post(url(&t, "/cleanup")), &t.gm)
            .header("content-type", "application/json")
            .body(serde_json::json!({"hashes":[image.hash]}).to_string())
            .send()
            .await
            .unwrap()
            .text()
            .await
            .unwrap(),
    )
    .unwrap();
    assert_eq!(result.removed, vec![image.hash]);
    assert_eq!(result.reclaimed_bytes, image.size);
    assert_eq!(stored_files(&t), 1);
    t.service.shutdown().await;
}
