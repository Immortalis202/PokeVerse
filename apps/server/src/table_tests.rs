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
            species_id: "pikachu".into(),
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
    t.gm.live(drag(&ash_token)).await;
    let seen = t.misty.drain().await;
    assert!(
        matches!(&seen[..], [ServerMessage::TableLive { actor_id, op }]
            if *actor_id == t.gm.id && *op == drag(&ash_token)),
        "{seen:?}"
    );
    // Ash saw the visible drag too, and not the hidden one.
    assert_eq!(t.ash.drain().await.len(), 1);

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
        scene_id: lair,
        x: 0.0,
        y: 0.0,
    })
    .await;
    assert!(t.ash.drain().await.is_empty());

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
