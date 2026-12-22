//! Headless deployment of the room authority: data-directory ownership,
//! multi-campaign hosting on one listener, administration, backups and
//! shutdown. The desktop shell does not use this module.
use crate::{
    accounts::{self, Account, LogEntry, CLI_ACTOR},
    admin::Authority,
    room::{self, Notify, Policy, Rooms, Served, SharedStore},
};
use pokeverse_core::{catalog::Catalog, model::*, store::Store};
use rusqlite::OptionalExtension;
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

pub use crate::admin::HostedCampaign;

/// Exclusive ownership of a server data directory. Only one server or admin
/// command may hold it; the lock is released when this value is dropped.
/// Its administration methods act as the command-line tool.
pub struct DataDir {
    pub store: SharedStore,
    pub catalog: Arc<Catalog>,
    authority: Authority,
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
        // An existing server identity must never be silently replaced when one
        // database is missing or damaged.
        let library_path = data_dir.join("library.db");
        let campaigns_path = data_dir.join("campaigns.db");
        if library_path.exists() != campaigns_path.exists() {
            return Err(AppError::new("migration", "Server data directory is incomplete; preserve it and restore both databases from a matching backup"));
        }
        if library_path.exists() {
            let library = rusqlite::Connection::open_with_flags(
                &library_path,
                rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
            )?;
            let identity: Option<String> = library
                .query_row(
                    "SELECT value FROM metadata WHERE key='player_id'",
                    [],
                    |r| r.get(0),
                )
                .optional()?;
            let library_version: u32 =
                library.query_row("PRAGMA user_version", [], |r| r.get(0))?;
            let cache_columns: i64 = library.query_row(
                "SELECT count(*) FROM pragma_table_info('campaign_cache') WHERE name IN ('cached_at','server','player_id')", [], |r| r.get(0),
            )?;
            if library_version != 4 || cache_columns != 3 {
                return Err(AppError::new("migration", "Unsupported library database; preserve the data directory and use a compatible version"));
            }
            if identity.as_deref().is_none_or(str::is_empty) {
                return Err(AppError::new("migration", "Server identity is missing; preserve the data directory and restore a matching backup"));
            }
            let campaigns = rusqlite::Connection::open_with_flags(
                &campaigns_path,
                rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
            )?;
            let tables: i64 = campaigns.query_row(
                "SELECT count(*) FROM sqlite_master WHERE type='table' AND name NOT LIKE 'sqlite_%'", [], |r| r.get(0),
            )?;
            if tables == 0 {
                return Err(AppError::new("migration", "Campaign database is empty; preserve the data directory and restore a matching backup"));
            }
            let campaign_version: u32 =
                campaigns.query_row("PRAGMA user_version", [], |r| r.get(0))?;
            if campaign_version != 6 {
                return Err(AppError::new("migration", "Unsupported campaign database; preserve the data directory and use a compatible version"));
            }
            accounts::preflight_schema(&campaigns)?;
        }
        let catalog = Catalog::open(catalog_path)?;
        let mut store = Store::open(data_dir)?;
        accounts::ensure_schema(&mut store.campaigns)?;
        let authority = Authority {
            server_id: store.player_id.clone(),
            store: Arc::new(Mutex::new(store)),
            catalog: Arc::new(catalog),
        };
        Ok(Self {
            store: authority.store.clone(),
            catalog: authority.catalog.clone(),
            authority,
            _lock: lock,
        })
    }

    /// The data directory this value holds the lock of.
    pub fn store_directory(&self) -> PathBuf {
        room::lock(&self.store)
            .map(|store| store.directory.clone())
            .unwrap_or_default()
    }

    /// The identity that hosts this server's campaigns. It is never a player.
    pub fn server_id(&self) -> &str {
        &self.authority.server_id
    }

    pub fn authority(&self) -> &Authority {
        &self.authority
    }

    pub fn create_campaign(&self, name: &str) -> Result<HostedCampaign> {
        self.authority.create_campaign(CLI_ACTOR, name)
    }

    /// Campaigns hosted by this server, oldest first.
    pub fn campaigns(&self) -> Result<Vec<HostedCampaign>> {
        self.authority.campaigns()
    }

    /// Players who have joined the campaign at least once.
    pub fn members(&self, campaign_id: &str) -> Result<Vec<String>> {
        self.authority.members(campaign_id)
    }

    /// Replaces the join token. Existing members keep reconnecting with the
    /// old one; new players need the new one.
    pub fn rotate_token(&self, campaign_id: &str) -> Result<String> {
        Ok(self.authority.rotate_token(CLI_ACTOR, campaign_id)?.0)
    }

    pub fn retired_tokens(&self, campaign_id: &str) -> Result<Vec<String>> {
        self.authority.retired_tokens(campaign_id)
    }

    /// Revokes a player's membership. Their characters stay in the
    /// campaign. Rotate the token too if they still know it.
    pub fn remove_member(&self, campaign_id: &str, player_id: &str) -> Result<()> {
        self.authority
            .remove_member(CLI_ACTOR, campaign_id, player_id)
    }

    /// Appoints a joined player as GM, recorded as an ordinary host command.
    pub fn assign_gm(&self, campaign_id: &str, player_id: &str) -> Result<Campaign> {
        let current = self.authority.campaign(campaign_id)?.campaign;
        let host = room::open_host(
            self.store.clone(),
            self.catalog.clone(),
            current.id,
            Arc::new(|_, _| {}),
            true,
        )?;
        self.authority.assign_gm(CLI_ACTOR, &host, player_id)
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

    /// A 24-hour pairing code for a player who lost every device.
    pub fn recovery_code(&self, player_id: &str) -> Result<(String, i64)> {
        accounts::create_recovery_code(
            &mut room::lock(&self.store)?.campaigns,
            CLI_ACTOR,
            player_id,
        )
    }

    pub fn admin_log(&self, limit: u32) -> Result<Vec<LogEntry>> {
        accounts::admin_log(&room::lock(&self.store)?.campaigns, limit)
    }

    /// Writes a backup and keeps only the newest `keep` generated backups.
    pub fn backup(&self, keep: usize) -> Result<PathBuf> {
        self.authority.backup(keep)
    }

    /// Replaces both databases with the backup `backup_id` (a folder name
    /// under `<data-dir>/backups/`). Only on a stopped server: this data
    /// directory's lock is held. The backup must be this server's (same
    /// identity), intact and at the current schema; a safety backup of the
    /// current state is written first. Recorded in the administration log.
    pub fn restore_backup(&self, backup_id: &str) -> Result<()> {
        let mut store = room::lock(&self.store)?;
        if uuid::Uuid::parse_str(backup_id).is_err() {
            return Err(AppError::new("validation", "Select a generated backup ID"));
        }
        let root = store.directory.join("backups").canonicalize()?;
        let backup = root.join(backup_id).canonicalize()?;
        if !backup.starts_with(&root) {
            return Err(AppError::new(
                "validation",
                "Backup is outside application data",
            ));
        }
        let db = rusqlite::Connection::open_with_flags(
            backup.join("campaigns.db"),
            rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
        )?;
        accounts::preflight_schema(&db)?;
        store.restore_backup_with(backup_id, |campaigns| {
            accounts::ensure_schema(campaigns)?;
            accounts::log(campaigns, CLI_ACTOR, "restore_backup", backup_id, "")
        })
    }
}

/// A running server. Dropping it without `shutdown` aborts nothing gracefully.
pub struct Service {
    data: DataDir,
    rooms: Arc<Rooms>,
    served: Served,
    backups: Option<tokio::task::JoinHandle<()>>,
    /// The local admin socket's task (`crate::local`).
    #[cfg(unix)]
    admin: Option<tokio::task::JoinHandle<()>>,
}

impl Service {
    pub async fn start(config: &Config) -> Result<Self> {
        let data = DataDir::open(&config.data_dir, &config.catalog)?;
        let rooms = Arc::new(
            Rooms::with_policy(data.catalog.clone(), config.policy.clone())
                .with_server(data.authority().clone(), log_updates())
                .with_assets(Arc::new(crate::assets::FileStore::new(
                    crate::assets::directory(&config.data_dir),
                ))),
        );
        host_all(&data, &rooms, &log_updates());
        #[cfg(unix)]
        let admin = match crate::local::listen(&config.data_dir, rooms.clone()) {
            Ok(task) => Some(task),
            Err(e) => {
                tracing::warn!(code = %e.code, "admin socket unavailable; administration needs the server stopped: {}", e.message);
                None
            }
        };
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
            client_ip_header = ?config.policy.client_ip_header,
            campaigns = rooms.hosts().len(),
            catalog = %data.catalog.hash,
            engine = ENGINE,
            "PokeVerse server listening on ws://{}/room",
            served.address
        );
        let backups = config.backup_interval.map(|every| {
            let authority = data.authority().clone();
            let keep = config.keep_backups;
            tokio::spawn(async move {
                let mut ticks = tokio::time::interval(every);
                ticks.tick().await;
                loop {
                    ticks.tick().await;
                    let authority = authority.clone();
                    match tokio::task::spawn_blocking(move || authority.backup(keep)).await {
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
            #[cfg(unix)]
            admin,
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
        #[cfg(unix)]
        if let Some(admin) = self.admin {
            admin.abort();
            let _ = std::fs::remove_file(crate::local::socket_path(&self.data.store_directory()));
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

/// Hosts every campaign of the data directory in `rooms`, with its retired
/// tokens; a campaign this build cannot host is logged and skipped.
pub(crate) fn host_all(data: &DataDir, rooms: &Rooms, notify: &Notify) {
    let campaigns = match data.campaigns() {
        Ok(campaigns) => campaigns,
        Err(e) => {
            tracing::error!(code = %e.code, "cannot list campaigns: {}", e.message);
            return;
        }
    };
    for hosted in campaigns {
        let campaign = &hosted.campaign;
        let result = room::check_hostable(campaign, data.server_id()).and_then(|()| {
            let host = room::open_host(
                data.store.clone(),
                data.catalog.clone(),
                campaign.id.clone(),
                notify.clone(),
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
}

fn log_updates() -> Notify {
    Arc::new(|event, _| tracing::debug!(event, "room update"))
}

#[cfg(test)]
mod directory_safety_tests {
    use super::*;

    #[test]
    fn refuses_incomplete_pair_without_creating_other_database() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("library.db"), []).unwrap();
        let err = DataDir::open(dir.path(), &dir.path().join("absent-catalog"))
            .err()
            .unwrap();
        assert_eq!(err.code, "migration");
        assert!(!dir.path().join("campaigns.db").exists());
    }

    #[test]
    fn refuses_missing_identity_without_replacing_it() {
        let dir = tempfile::tempdir().unwrap();
        let lib = rusqlite::Connection::open(dir.path().join("library.db")).unwrap();
        lib.execute_batch("CREATE TABLE metadata(key TEXT PRIMARY KEY,value TEXT NOT NULL); CREATE TABLE campaign_cache(cached_at INTEGER,server TEXT,player_id TEXT); PRAGMA user_version=4;").unwrap();
        rusqlite::Connection::open(dir.path().join("campaigns.db")).unwrap();
        let err = DataDir::open(dir.path(), &dir.path().join("absent-catalog"))
            .err()
            .unwrap();
        assert_eq!(err.code, "migration");
        assert_eq!(
            lib.query_row("SELECT count(*) FROM metadata", [], |r| r.get::<_, i64>(0))
                .unwrap(),
            0
        );
    }

    #[test]
    fn refuses_newer_server_before_portrait_upgrade() {
        let dir = tempfile::tempdir().unwrap();
        let mut store = Store::open(dir.path()).unwrap();
        accounts::ensure_schema(&mut store.campaigns).unwrap();
        store.campaigns.execute_batch("DROP TABLE trainer_images; UPDATE server_meta SET value='999' WHERE key='schema_version';").unwrap();
        drop(store);
        assert!(DataDir::open(dir.path(), &dir.path().join("absent-catalog")).is_err());
        let db = rusqlite::Connection::open(dir.path().join("campaigns.db")).unwrap();
        assert!(!db
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE name='trainer_images')",
                [],
                |r| r.get::<_, bool>(0)
            )
            .unwrap());
        assert!(!std::fs::read_dir(dir.path())
            .unwrap()
            .filter_map(|e| e.ok())
            .any(|e| e.file_name().to_string_lossy().contains("pre-portraits-")));
    }

    #[test]
    fn refuses_empty_campaign_database_without_initializing_it() {
        let dir = tempfile::tempdir().unwrap();
        let lib = rusqlite::Connection::open(dir.path().join("library.db")).unwrap();
        lib.execute_batch("CREATE TABLE metadata(key TEXT PRIMARY KEY,value TEXT NOT NULL); INSERT INTO metadata VALUES ('player_id','original'); CREATE TABLE campaign_cache(cached_at INTEGER,server TEXT,player_id TEXT); PRAGMA user_version=4;").unwrap();
        rusqlite::Connection::open(dir.path().join("campaigns.db")).unwrap();
        let err = DataDir::open(dir.path(), &dir.path().join("absent-catalog"))
            .err()
            .unwrap();
        assert_eq!(err.code, "migration");
        let db = rusqlite::Connection::open(dir.path().join("campaigns.db")).unwrap();
        assert_eq!(
            db.query_row(
                "SELECT count(*) FROM sqlite_master WHERE type='table'",
                [],
                |r| r.get::<_, i64>(0)
            )
            .unwrap(),
            0
        );
    }
}
