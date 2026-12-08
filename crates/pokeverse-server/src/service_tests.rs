//! Headless service: several campaigns on one listener, offline
//! administration, durable commands across restarts and backups.
use crate::{
    room::{self, Notify},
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
