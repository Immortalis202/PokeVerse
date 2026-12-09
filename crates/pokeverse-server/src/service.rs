//! Headless deployment of the room authority: data-directory ownership,
//! multi-campaign hosting on one listener, administration, backups and
//! shutdown. The desktop shell does not use this module.
use crate::{
    accounts::{self, Account, LogEntry, CLI_ACTOR},
    room::{self, Notify, Policy, Rooms, Served, SharedStore},
};
use pokeverse_core::{catalog::Catalog, model::*, store::Store};
use pokeverse_protocol::Command;
use std::{
    fs::{File, OpenOptions},
    net::SocketAddr,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::Duration,
};

pub const DEFAULT_PORT: u16 = 39231;
const LOCK_FILE: &str = "server.lock";

#[derive(Debug, Clone)]
pub struct Config {
    pub data_dir: PathBuf,
    pub catalog: PathBuf,
    pub listen: SocketAddr,
    /// `None` disables periodic backups.
    pub backup_interval: Option<Duration>,
    /// Generated backups retained after each periodic or manual backup.
    pub keep_backups: usize,
    pub policy: Policy,
}

/// A campaign owned by this server together with its join token.
#[derive(Debug, Clone)]
pub struct HostedCampaign {
    pub campaign: Campaign,
    pub token: String,
}

/// Exclusive ownership of a server data directory. Only one server or admin
/// command may hold it; the lock is released when this value is dropped.
pub struct DataDir {
    pub store: SharedStore,
    pub catalog: Arc<Catalog>,
    server_id: String,
    _lock: File,
}

impl DataDir {
    pub fn open(data_dir: &Path, catalog_path: &Path) -> Result<Self> {
        std::fs::create_dir_all(data_dir)?;
        let lock = OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(data_dir.join(LOCK_FILE))?;
        lock.try_lock().map_err(|_| {
            AppError::new(
                "locked",
                format!(
                    "{} is in use by another PokeVerse server or admin command",
                    data_dir.display()
                ),
            )
        })?;
        let catalog = Catalog::open(catalog_path)?;
        let mut store = Store::open_with_catalog(data_dir, &catalog)?;
        accounts::migrate(&mut store.campaigns)?;
        let server_id = store.player_id.clone();
        Ok(Self {
            store: Arc::new(Mutex::new(store)),
            catalog: Arc::new(catalog),
            server_id,
            _lock: lock,
        })
    }

    /// The identity that hosts this server's campaigns. It is never a player.
    pub fn server_id(&self) -> &str {
        &self.server_id
    }

    pub fn create_campaign(&self, name: &str) -> Result<HostedCampaign> {
        let name = name.trim();
        if name.is_empty() || name.len() > 100 {
            return Err(AppError::new(
                "validation",
                "Enter a campaign name (up to 100 characters)",
            ));
        }
        let mut store = room::lock(&self.store)?;
        let campaign = Campaign::new(
            name.into(),
            self.server_id.clone(),
            self.catalog.hash.clone(),
        );
        store.put_campaign(&campaign)?;
        let token = room::room_token(&store, &campaign.id)?;
        accounts::log(
            &store.campaigns,
            CLI_ACTOR,
            "create_campaign",
            &campaign.id,
            name,
        )?;
        Ok(HostedCampaign { campaign, token })
    }

    /// Campaigns hosted by this server, oldest first.
    pub fn campaigns(&self) -> Result<Vec<HostedCampaign>> {
        let store = room::lock(&self.store)?;
        let mut hosted = vec![];
        for campaign in store.campaigns()?.into_iter().rev() {
            if campaign.host_id() == self.server_id {
                let token = room::room_token(&store, &campaign.id)?;
                hosted.push(HostedCampaign { campaign, token });
            }
        }
        Ok(hosted)
    }

    fn campaign(&self, campaign_id: &str) -> Result<HostedCampaign> {
        self.campaigns()?
            .into_iter()
            .find(|c| c.campaign.id == campaign_id)
            .ok_or_else(|| AppError::new("missing", "Unknown campaign on this server"))
    }

    /// Players who have joined the campaign at least once.
    pub fn members(&self, campaign_id: &str) -> Result<Vec<String>> {
        self.campaign(campaign_id)?;
        let store = room::lock(&self.store)?;
        let mut query = store
            .campaigns
            .prepare("SELECT player_id FROM members WHERE campaign_id=?1 ORDER BY player_id")?;
        let members = query
            .query_map([campaign_id], |row| row.get::<_, String>(0))?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        Ok(members)
    }

    /// Replaces the join token. Existing members keep reconnecting with the
    /// old one; new players need the new one.
    pub fn rotate_token(&self, campaign_id: &str) -> Result<String> {
        self.campaign(campaign_id)?;
        let mut store = room::lock(&self.store)?;
        let token = id();
        let tx = store.campaigns.transaction()?;
        tx.execute(
            "INSERT INTO retired_tokens SELECT token,campaign_id FROM room_tokens WHERE campaign_id=?1",
            [campaign_id],
        )?;
        tx.execute(
            "UPDATE room_tokens SET token=?2 WHERE campaign_id=?1",
            rusqlite::params![campaign_id, token],
        )?;
        accounts::log(&tx, CLI_ACTOR, "rotate_token", campaign_id, "")?;
        tx.commit()?;
        Ok(token)
    }

    pub fn retired_tokens(&self, campaign_id: &str) -> Result<Vec<String>> {
        let store = room::lock(&self.store)?;
        let mut query = store
            .campaigns
            .prepare("SELECT token FROM retired_tokens WHERE campaign_id=?1 ORDER BY rowid")?;
        let tokens = query
            .query_map([campaign_id], |row| row.get::<_, String>(0))?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        Ok(tokens)
    }

    /// Revokes a player's reconnect credential. Their characters stay in the
    /// campaign. Rotate the token too if they still know it.
    pub fn remove_member(&self, campaign_id: &str, player_id: &str) -> Result<()> {
        let campaign = self.campaign(campaign_id)?.campaign;
        if campaign.gm_id == player_id {
            return Err(AppError::new(
                "validation",
                "Appoint another GM before removing the current one",
            ));
        }
        let mut store = room::lock(&self.store)?;
        let tx = store.campaigns.transaction()?;
        let removed = tx.execute(
            "DELETE FROM members WHERE campaign_id=?1 AND player_id=?2",
            [campaign_id, player_id],
        )?;
        if removed == 0 {
            return Err(AppError::new("missing", "That player is not a member"));
        }
        accounts::log(&tx, CLI_ACTOR, "remove_member", campaign_id, player_id)?;
        tx.commit()?;
        Ok(())
    }

    /// Appoints a joined player as GM, recorded as an ordinary host command.
    pub fn assign_gm(&self, campaign_id: &str, player_id: &str) -> Result<Campaign> {
        let current = self.campaign(campaign_id)?.campaign;
        let host = room::open_host(
            self.store.clone(),
            self.catalog.clone(),
            current.id.clone(),
            Arc::new(|_, _| {}),
            true,
        )?;
        let campaign = host.apply(
            &self.server_id,
            &Command {
                id: id(),
                expected_revision: current.revision,
                action: Action::AssignGm {
                    player_id: player_id.into(),
                },
            },
        )?;
        accounts::log(
            &room::lock(&self.store)?.campaigns,
            CLI_ACTOR,
            "assign_gm",
            campaign_id,
            player_id,
        )?;
        Ok(campaign)
    }

    /// Accounts with their devices, campaigns and admin flag.
    pub fn accounts(&self) -> Result<Vec<Account>> {
        accounts::accounts(&room::lock(&self.store)?.campaigns)
    }

    pub fn grant_admin(&self, player_id: &str) -> Result<()> {
        accounts::grant_admin(
            &mut room::lock(&self.store)?.campaigns,
            CLI_ACTOR,
            player_id,
        )
    }

    pub fn revoke_admin(&self, player_id: &str) -> Result<()> {
        accounts::revoke_admin(
            &mut room::lock(&self.store)?.campaigns,
            CLI_ACTOR,
            player_id,
        )
    }

    /// Signs out any device, for example a lost one. The server is stopped
    /// while this runs, so there is no connection to close.
    pub fn revoke_device(&self, device_id: &str) -> Result<()> {
        accounts::revoke_device(
            &mut room::lock(&self.store)?.campaigns,
            CLI_ACTOR,
            None,
            device_id,
        )
    }

    pub fn admin_log(&self, limit: u32) -> Result<Vec<LogEntry>> {
        accounts::admin_log(&room::lock(&self.store)?.campaigns, limit)
    }

    /// Writes a backup and keeps only the newest `keep` generated backups.
    pub fn backup(&self, keep: usize) -> Result<PathBuf> {
        backup(&self.store, keep)
    }
}

fn backup(store: &SharedStore, keep: usize) -> Result<PathBuf> {
    let (path, directory) = {
        let store = room::lock(store)?;
        (
            PathBuf::from(store.backup()?),
            store.directory.join("backups"),
        )
    };
    prune_backups(&directory, keep.max(1))?;
    Ok(path)
}

fn prune_backups(directory: &Path, keep: usize) -> Result<()> {
    let mut generated = vec![];
    for entry in std::fs::read_dir(directory)? {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().into_owned();
        // Only directories created by Store::backup are eligible for removal.
        if entry.file_type()?.is_dir() && uuid::Uuid::parse_str(&name).is_ok() {
            generated.push((entry.metadata()?.modified()?, entry.path()));
        }
    }
    generated.sort_by(|a, b| b.0.cmp(&a.0));
    for (_, path) in generated.into_iter().skip(keep) {
        std::fs::remove_dir_all(path)?;
    }
    Ok(())
}

/// A running server. Dropping it without `shutdown` aborts nothing gracefully.
pub struct Service {
    data: DataDir,
    rooms: Arc<Rooms>,
    served: Served,
    backups: Option<tokio::task::JoinHandle<()>>,
}

impl Service {
    pub async fn start(config: &Config) -> Result<Self> {
        let data = DataDir::open(&config.data_dir, &config.catalog)?;
        let rooms = Arc::new(
            Rooms::with_policy(data.catalog.clone(), config.policy.clone())
                .with_accounts(data.store.clone()),
        );
        for hosted in data.campaigns()? {
            let campaign = &hosted.campaign;
            let result = room::check_hostable(campaign, data.server_id()).and_then(|()| {
                let host = room::open_host(
                    data.store.clone(),
                    data.catalog.clone(),
                    campaign.id.clone(),
                    log_updates(),
                    true,
                )?;
                rooms.insert(host.clone())?;
                for token in data.retired_tokens(&campaign.id)? {
                    rooms.insert_retired(host.clone(), token)?;
                }
                Ok(())
            });
            match result {
                Ok(()) => {
                    tracing::info!(campaign = %campaign.id, name = %campaign.name, revision = campaign.revision, "hosting campaign")
                }
                Err(e) => {
                    tracing::warn!(campaign = %campaign.id, name = %campaign.name, code = %e.code, "campaign not hosted: {}", e.message)
                }
            }
        }
        let listener = tokio::net::TcpListener::bind(config.listen).await?;
        let served = room::serve(listener, rooms.clone())?;
        if !served.address.ip().is_loopback() && config.policy.trusted_proxies.is_empty() {
            tracing::warn!(
                "listening beyond loopback without a trusted proxy: clients would connect \
                 with plain ws://. Put a TLS reverse proxy in front for internet access"
            );
        }
        tracing::info!(
            address = %served.address,
            trusted_proxies = ?config.policy.trusted_proxies,
            campaigns = rooms.hosts().len(),
            catalog = %data.catalog.hash,
            engine = ENGINE,
            "PokeVerse server listening on ws://{}/room",
            served.address
        );
        let backups = config.backup_interval.map(|every| {
            let store = data.store.clone();
            let keep = config.keep_backups;
            tokio::spawn(async move {
                let mut ticks = tokio::time::interval(every);
                ticks.tick().await;
                loop {
                    ticks.tick().await;
                    let store = store.clone();
                    match tokio::task::spawn_blocking(move || backup(&store, keep)).await {
                        Ok(Ok(path)) => tracing::info!(path = %path.display(), "backup written"),
                        Ok(Err(e)) => {
                            tracing::error!(code = %e.code, "backup failed: {}", e.message)
                        }
                        Err(e) => tracing::error!("backup task failed: {e}"),
                    }
                }
            })
        });
        Ok(Self {
            data,
            rooms,
            served,
            backups,
        })
    }

    pub fn address(&self) -> SocketAddr {
        self.served.address
    }

    pub fn rooms(&self) -> &Arc<Rooms> {
        &self.rooms
    }

    pub fn data(&self) -> &DataDir {
        &self.data
    }

    /// Disconnects every player, stops the listener and releases the data
    /// directory. Accepted commands are already durable when acknowledged.
    pub async fn shutdown(self) {
        if let Some(backups) = self.backups {
            backups.abort();
        }
        self.rooms.disconnect_all();
        let _ = self.served.stop.send(());
        if tokio::time::timeout(Duration::from_secs(10), self.served.task)
            .await
            .is_err()
        {
            tracing::warn!("listener did not stop within 10 seconds");
        }
        tracing::info!("PokeVerse server stopped");
    }
}

fn log_updates() -> Notify {
    Arc::new(|event, _| tracing::debug!(event, "room update"))
}
