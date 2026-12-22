//! `pokeverse-server`: headless host for any number of PokeVerse campaigns.
use pokeverse_core::model::AppError;
use pokeverse_protocol::{AdminReply, AdminRequest};
use pokeverse_server::{
    accounts::CLI_ACTOR,
    local,
    room::Policy,
    service::{Config, DataDir, Service, DEFAULT_PORT},
};
use std::{
    collections::HashMap,
    net::{IpAddr, SocketAddr},
    path::{Path, PathBuf},
    process::ExitCode,
    time::Duration,
};

const USAGE: &str = "\
Usage: pokeverse-server [COMMAND] [OPTIONS]

Commands:
  serve                           Host every campaign of this server (default)
  create-campaign <NAME>          Create a campaign and print its join token
                                  and print its join token
  list-campaigns                  List campaigns, join tokens, GMs and members
  assign-gm <CAMPAIGN> <PLAYER>   Appoint a player who has joined as the GM
  rotate-token <CAMPAIGN>         Issue a new join token; old tokens then admit
                                  existing members only
  remove-member <CAMPAIGN> <PLAYER>
                                  Revoke a player's access (rotate the token too
                                  if they still know it)
  list-accounts                   List accounts, their devices and campaigns
  revoke-device <DEVICE>          Sign out a device, for example a lost one
  recovery-code <PLAYER>          Issue a 24-hour pairing code for a player who
                                  lost every device
  grant-admin <PLAYER>            Record an account as a server administrator
  revoke-admin <PLAYER>           Remove a server administrator
  admin-log                       Show the latest 50 administration entries
  import-backup <SOURCE>          Import a server backup into a new data directory
  backup                          Back up server databases and referenced images
  restore-backup <ID>             Replace the databases with a backup (a folder
                                  name under <data-dir>/backups); only while the
                                  server is stopped, after a safety backup

Administration commands act on the running server at once, through its
admin socket (<data-dir>/admin.sock, usable only by the server's own user;
Unix only), or on the data directory when no server is running.

Options:
  --data-dir <DIR>                 [env POKEVERSE_DATA_DIR] default ./pokeverse-data
  --catalog <FILE>                 [env POKEVERSE_CATALOG] default ./catalog.db
  --listen <ADDR:PORT>             [env POKEVERSE_LISTEN] default 127.0.0.1:39231
  --trusted-proxy <IP>             [env POKEVERSE_TRUSTED_PROXIES, comma-separated]
                                   reverse proxy whose X-Forwarded-For names the
                                   client; repeatable
  --client-ip-header <NAME>        [env POKEVERSE_CLIENT_IP_HEADER] header a trusted
                                   proxy sets to the client's address, read first
                                   (Cloudflare Tunnel: CF-Connecting-IP)
  --backup-interval-minutes <N>    default 360; 0 disables periodic backups
  --keep-backups <N>               default 28
  -h, --help                       Show this help

Logging follows RUST_LOG (default: info). For internet access put a TLS
reverse proxy in front (see docs/server.md); players then join with
wss://<your-domain>/room and a campaign's join token. Once joined, a device
signs in to every campaign of its account.";

enum Task {
    Serve,
    CreateCampaign(String),
    ListCampaigns,
    AssignGm(String, String),
    RotateToken(String),
    ListAccounts,
    RevokeDevice(String),
    RecoveryCode(String),
    GrantAdmin(String),
    RevokeAdmin(String),
    AdminLog,
    RemoveMember(String, String),
    Backup,
    RestoreBackup(String),
    ImportBackup(String),
}

fn parse(args: Vec<String>) -> Result<(Task, Config), String> {
    let env = |key: &str| std::env::var(key).ok().filter(|v| !v.is_empty());
    let mut data_dir = env("POKEVERSE_DATA_DIR").unwrap_or_else(|| "pokeverse-data".into());
    let mut catalog = env("POKEVERSE_CATALOG").unwrap_or_else(|| "catalog.db".into());
    let mut listen = env("POKEVERSE_LISTEN").unwrap_or_else(|| format!("127.0.0.1:{DEFAULT_PORT}"));
    let mut proxies: Vec<String> = env("POKEVERSE_TRUSTED_PROXIES")
        .map(|list| list.split(',').map(|p| p.trim().to_owned()).collect())
        .unwrap_or_default();
    let mut client_ip_header = env("POKEVERSE_CLIENT_IP_HEADER");
    let mut interval = 360u64;
    let mut keep = 28usize;
    let mut positional = vec![];
    let mut args = args.into_iter();
    while let Some(arg) = args.next() {
        let mut value = |name: &str| args.next().ok_or(format!("{name} needs a value"));
        match arg.as_str() {
            "-h" | "--help" => return Err(String::new()),
            "--data-dir" => data_dir = value(&arg)?,
            "--catalog" => catalog = value(&arg)?,
            "--listen" => listen = value(&arg)?,
            "--trusted-proxy" => proxies.push(value(&arg)?),
            "--client-ip-header" => client_ip_header = Some(value(&arg)?),
            "--backup-interval-minutes" => {
                interval = value(&arg)?
                    .parse()
                    .map_err(|_| "--backup-interval-minutes must be a whole number")?
            }
            "--keep-backups" => {
                keep = value(&arg)?
                    .parse()
                    .ok()
                    .filter(|n| *n > 0)
                    .ok_or("--keep-backups must be a positive whole number")?
            }
            flag if flag.starts_with("--") => return Err(format!("Unknown option {flag}")),
            _ => positional.push(arg),
        }
    }
    let config = Config {
        data_dir: PathBuf::from(data_dir),
        catalog: PathBuf::from(catalog),
        listen: listen
            .parse::<SocketAddr>()
            .map_err(|_| format!("--listen must look like 0.0.0.0:{DEFAULT_PORT}, got {listen}"))?,
        backup_interval: (interval > 0).then(|| Duration::from_secs(interval * 60)),
        keep_backups: keep,
        policy: Policy {
            trusted_proxies: proxies
                .iter()
                .filter(|p| !p.is_empty())
                .map(|p| {
                    p.parse::<IpAddr>()
                        .map_err(|_| format!("--trusted-proxy must be an IP address, got {p}"))
                })
                .collect::<Result<_, _>>()?,
            client_ip_header: client_ip_header
                .map(|name| name.trim().to_ascii_lowercase())
                .filter(|name| !name.is_empty()),
            ..Policy::default()
        },
    };
    let positional: Vec<&str> = positional.iter().map(String::as_str).collect();
    let task = match positional.as_slice() {
        [] | ["serve"] => Task::Serve,
        ["create-campaign", name] => Task::CreateCampaign((*name).into()),
        ["list-campaigns"] => Task::ListCampaigns,
        ["assign-gm", campaign, player] => Task::AssignGm((*campaign).into(), (*player).into()),
        ["backup"] => Task::Backup,
        ["import-backup", source] => Task::ImportBackup((*source).into()),
        ["restore-backup", id] => Task::RestoreBackup((*id).into()),
        ["rotate-token", campaign] => Task::RotateToken((*campaign).into()),
        ["list-accounts"] => Task::ListAccounts,
        ["revoke-device", device] => Task::RevokeDevice((*device).into()),
        ["recovery-code", player] => Task::RecoveryCode((*player).into()),
        ["grant-admin", player] => Task::GrantAdmin((*player).into()),
        ["revoke-admin", player] => Task::RevokeAdmin((*player).into()),
        ["admin-log"] => Task::AdminLog,
        ["remove-member", campaign, player] => {
            Task::RemoveMember((*campaign).into(), (*player).into())
        }
        other => return Err(format!("Unexpected arguments: {}", other.join(" "))),
    };
    Ok((task, config))
}

/// The administration request a command stands for.
fn request(task: &Task, config: &Config) -> Result<AdminRequest, AppError> {
    Ok(match task {
        Task::CreateCampaign(name) => AdminRequest::CreateCampaign { name: name.clone() },
        Task::ListCampaigns | Task::ListAccounts | Task::AdminLog => AdminRequest::Overview,
        Task::AssignGm(campaign, player) => AdminRequest::AssignGm {
            campaign_id: campaign.clone(),
            player_id: player.clone(),
        },
        Task::RotateToken(campaign) => AdminRequest::RotateToken {
            campaign_id: campaign.clone(),
        },
        Task::RemoveMember(campaign, player) => AdminRequest::RemoveMember {
            campaign_id: campaign.clone(),
            player_id: player.clone(),
        },
        Task::RevokeDevice(device) => AdminRequest::RevokeDevice {
            device_id: device.clone(),
        },
        Task::RecoveryCode(player) => AdminRequest::CreateRecoveryCode {
            player_id: player.clone(),
        },
        Task::GrantAdmin(player) => AdminRequest::GrantAdmin {
            player_id: player.clone(),
        },
        Task::RevokeAdmin(player) => AdminRequest::RevokeAdmin {
            player_id: player.clone(),
        },
        Task::Backup => AdminRequest::Backup {
            keep: u32::try_from(config.keep_backups).unwrap_or(u32::MAX),
        },
        Task::Serve | Task::RestoreBackup(_) | Task::ImportBackup(_) => {
            unreachable!("not sent to a running server")
        }
    })
}

/// Runs an administration command: on the running server through its admin
/// socket, or on the data directory when no server is running.
fn admin(task: Task, config: &Config) -> Result<(), AppError> {
    let reply = local::administer(config, CLI_ACTOR, &request(&task, config)?)?;
    let unexpected = || AppError::new("format", "Unexpected reply from the server");
    let overview = |reply: AdminReply| match reply {
        AdminReply::Overview { overview } => Ok(overview),
        _ => Err(unexpected()),
    };
    match task {
        Task::CreateCampaign(_) => {
            let AdminReply::Created { campaign: c } = reply else {
                return Err(unexpected());
            };
            println!("campaign {}", c.id);
            println!("name     {}", c.name);
            println!("token    {}", c.token);
        }
        Task::ListCampaigns => {
            let overview = overview(reply)?;
            let names: HashMap<&str, &str> = overview
                .accounts
                .iter()
                .filter_map(|a| Some((a.player_id.as_str(), a.display_name.as_deref()?)))
                .collect();
            let named = |id: &str| match names.get(id) {
                Some(name) => format!("{id}  {name}"),
                None => id.to_owned(),
            };
            println!("server identity {}", overview.server_id);
            for c in &overview.campaigns {
                println!();
                println!("campaign {}", c.id);
                println!("name     {}", c.name);
                println!("token    {}", c.token);
                if c.retired_tokens > 0 {
                    println!("retired  {} older token(s), members only", c.retired_tokens);
                }
                println!("engine   {}  revision {}", c.engine, c.revision);
                if !c.hosted {
                    println!("hosted   no: this build cannot host its rules engine");
                }
                match &c.gm_id {
                    Some(gm) => println!("gm       {}", named(gm)),
                    None => println!("gm       (server: no GM appointed)"),
                }
                for member in &c.members {
                    println!("member   {}", named(member));
                }
            }
        }
        Task::AssignGm(campaign, player) => {
            let overview = overview(reply)?;
            let c = overview
                .campaigns
                .iter()
                .find(|c| c.id == campaign)
                .ok_or_else(unexpected)?;
            println!("{player} is now GM of {} (revision {})", c.name, c.revision);
        }
        Task::RotateToken(campaign) => {
            let overview = overview(reply)?;
            let c = overview
                .campaigns
                .iter()
                .find(|c| c.id == campaign)
                .ok_or_else(unexpected)?;
            println!("token    {}", c.token);
            println!("Existing members reconnect as before; share the new token with new players.");
        }
        Task::RemoveMember(campaign, player) => {
            println!("{player} can no longer connect to {campaign}.");
        }
        Task::ListAccounts => {
            for account in overview(reply)?.accounts {
                println!();
                println!("account  {}", account.player_id);
                if let Some(name) = &account.display_name {
                    println!("name     {name}");
                }
                println!("created  {}", when(account.created_at));
                if account.admin {
                    println!("role     server admin");
                }
                if let Some(at) = account.disabled_at {
                    println!("disabled {}", when(at));
                }
                for campaign in &account.campaigns {
                    println!("campaign {campaign}");
                }
                for device in &account.devices {
                    let state = match (device.revoked_at, device.last_seen_at) {
                        (Some(at), _) => format!("revoked {}", when(at)),
                        (None, Some(at)) => format!("last seen {}", when(at)),
                        (None, None) => "never seen since upgrade".into(),
                    };
                    println!("device   {}  {}  ({state})", device.id, device.name);
                }
            }
        }
        Task::RevokeDevice(device) => println!("Device {device} is signed out."),
        Task::RecoveryCode(_) => {
            let AdminReply::RecoveryCode { code, expires_at } = reply else {
                return Err(unexpected());
            };
            println!("code     {code}");
            println!("expires  {}", when(expires_at));
            println!("Redeem it on the player's new device like a pairing code.");
        }
        Task::GrantAdmin(player) => println!("{player} is now a server admin."),
        Task::RevokeAdmin(player) => println!("{player} is no longer a server admin."),
        Task::AdminLog => {
            for entry in overview(reply)?.log {
                println!(
                    "{}  {:<16} {:<16} {} {}",
                    when(entry.at),
                    entry.actor,
                    entry.action,
                    entry.target,
                    entry.detail
                );
            }
        }
        Task::Backup => {
            let AdminReply::Backup { path } = reply else {
                return Err(unexpected());
            };
            println!("{path}");
        }
        Task::Serve | Task::RestoreBackup(_) | Task::ImportBackup(_) => {
            unreachable!("not sent to a running server")
        }
    }
    Ok(())
}

/// Restores a backup on a stopped server. A running server holds the data
/// directory's lock, so the restore is refused rather than swapping the
/// databases under it.
fn restore(backup_id: &str, config: &Config) -> Result<(), AppError> {
    let data = DataDir::open(&config.data_dir, &config.catalog).map_err(|e| {
        if e.code == "locked" {
            AppError::new("locked", "Stop the server before restoring a backup")
        } else {
            e
        }
    })?;
    data.restore_backup(backup_id)?;
    println!("Restored backup {backup_id}. A safety backup of the previous state is under the backups folder.");
    Ok(())
}

fn import_backup(source: &Path, config: &Config) -> Result<(), AppError> {
    for name in [
        "library.db-wal",
        "library.db-journal",
        "campaigns.db-wal",
        "campaigns.db-journal",
    ] {
        match std::fs::metadata(source.join(name)) {
            Ok(meta) if meta.len() > 0 => {
                return Err(AppError::new(
                    "validation",
                    "Source contains active SQLite journal data; import a completed backup instead",
                ))
            }
            Ok(_) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(e.into()),
        }
    }
    let destination = &config.data_dir;
    if std::fs::symlink_metadata(destination).is_ok() {
        return Err(AppError::new(
            "validation",
            "Import destination already exists",
        ));
    }
    let parent = destination
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let stage = parent.join(format!(".pokeverse-import-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir(&stage)?;
    let result = (|| {
        pokeverse_core::store::stage_server_backup(source, &stage)?;
        let db = rusqlite::Connection::open_with_flags(
            stage.join("campaigns.db"),
            rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
        )?;
        pokeverse_server::accounts::preflight_schema(&db)?;
        drop(db);
        let data = DataDir::open(&stage, &config.catalog)?;
        let id = data.server_id().to_owned();
        drop(data);
        publish_stage(&stage, destination)?;
        println!(
            "Imported server identity {id} into {}",
            destination.display()
        );
        Ok(())
    })();
    if stage.exists() {
        std::fs::remove_dir_all(&stage)?;
    }
    result
}

#[cfg(target_os = "linux")]
fn publish_stage(stage: &Path, destination: &Path) -> Result<(), AppError> {
    use rustix::fs::{renameat_with, RenameFlags, CWD};
    renameat_with(CWD, stage, CWD, destination, RenameFlags::NOREPLACE)
        .map_err(|e| AppError::from(std::io::Error::from_raw_os_error(e.raw_os_error())))
}

#[cfg(windows)]
fn publish_stage(stage: &Path, destination: &Path) -> Result<(), AppError> {
    std::fs::rename(stage, destination)?;
    Ok(())
}

#[cfg(not(any(windows, target_os = "linux")))]
fn publish_stage(_stage: &Path, _destination: &Path) -> Result<(), AppError> {
    Err(AppError::new(
        "unsupported",
        "Atomic backup import is unsupported on this platform",
    ))
}

async fn serve(config: &Config) -> Result<(), AppError> {
    let service = Service::start(config).await?;
    shutdown_signal().await;
    tracing::info!("shutdown requested");
    service.shutdown().await;
    Ok(())
}

async fn shutdown_signal() {
    let interrupt = tokio::signal::ctrl_c();
    #[cfg(unix)]
    {
        let mut terminate =
            tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
                .expect("SIGTERM handler");
        tokio::select! {
            _ = interrupt => {},
            _ = terminate.recv() => {},
        }
    }
    #[cfg(not(unix))]
    let _ = interrupt.await;
}

fn main() -> ExitCode {
    let (task, config) = match parse(std::env::args().skip(1).collect()) {
        Ok(parsed) => parsed,
        Err(message) if message.is_empty() => {
            println!("{USAGE}");
            return ExitCode::SUCCESS;
        }
        Err(message) => {
            eprintln!("{message}\n\n{USAGE}");
            return ExitCode::from(2);
        }
    };
    let result = match task {
        Task::Serve => {
            tracing_subscriber::fmt()
                .with_ansi(std::io::IsTerminal::is_terminal(&std::io::stdout()))
                .with_env_filter(
                    tracing_subscriber::EnvFilter::try_from_default_env()
                        .unwrap_or_else(|_| "info".into()),
                )
                .init();
            match tokio::runtime::Runtime::new() {
                Ok(runtime) => runtime.block_on(serve(&config)),
                Err(e) => Err(AppError::from(e)),
            }
        }
        Task::RestoreBackup(id) => restore(&id, &config),
        Task::ImportBackup(source) => import_backup(Path::new(&source), &config),
        task => admin(task, &config),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error ({}): {}", e.code, e.message);
            ExitCode::FAILURE
        }
    }
}

/// Seconds since the Unix epoch as a UTC timestamp, without a date library.
fn when(seconds: i64) -> String {
    let days = seconds.div_euclid(86_400);
    let time = seconds.rem_euclid(86_400);
    // Civil-from-days (Howard Hinnant), proleptic Gregorian calendar.
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!(
        "{year:04}-{month:02}-{day:02} {:02}:{:02} UTC",
        time / 3_600,
        time % 3_600 / 60
    )
}

#[cfg(test)]
mod import_tests {
    use super::*;
    fn config(dir: &Path) -> Config {
        Config {
            data_dir: dir.into(),
            catalog: Path::new(env!("CARGO_MANIFEST_DIR")).join("../../resources/catalog.db"),
            listen: "127.0.0.1:0".parse().unwrap(),
            backup_interval: None,
            keep_backups: 2,
            policy: Policy::default(),
        }
    }
    #[test]
    fn imports_identity_and_campaigns_and_refuses_existing_destination() {
        let root = tempfile::tempdir().unwrap();
        let original = config(&root.path().join("original"));
        let data = DataDir::open(&original.data_dir, &original.catalog).unwrap();
        let id = data.server_id().to_owned();
        let campaign = data.create_campaign("Imported campaign").unwrap();
        use sha2::{Digest, Sha256};
        let bytes = b"synthetic image content";
        let hash = format!("{:x}", Sha256::digest(bytes));
        let image = original
            .data_dir
            .join("assets")
            .join(&hash[..2])
            .join(&hash);
        std::fs::create_dir_all(image.parent().unwrap()).unwrap();
        std::fs::write(&image, bytes).unwrap();
        data.store
            .lock()
            .unwrap()
            .campaigns
            .execute(
                "INSERT INTO table_assets VALUES (?1,?2,'image/png',?3,1,1,0)",
                rusqlite::params![campaign.campaign.id, hash, bytes.len() as i64],
            )
            .unwrap();
        let backup = data.backup(2).unwrap();
        drop(data);
        let dest = config(&root.path().join("new"));
        import_backup(&backup, &dest).unwrap();
        std::fs::remove_dir_all(&original.data_dir).unwrap();
        assert_eq!(
            std::fs::read(dest.data_dir.join("assets").join(&hash[..2]).join(&hash)).unwrap(),
            bytes
        );
        let imported = DataDir::open(&dest.data_dir, &dest.catalog).unwrap();
        assert_eq!(imported.server_id(), id);
        assert!(imported
            .campaigns()
            .unwrap()
            .iter()
            .any(|c| c.campaign.id == campaign.campaign.id));
        drop(imported);
        assert!(import_backup(root.path(), &dest).is_err());
    }
    #[test]
    fn rejects_invalid_source_without_creating_destination() {
        let root = tempfile::tempdir().unwrap();
        let dest = config(&root.path().join("new"));
        assert!(import_backup(root.path(), &dest).is_err());
        assert!(!dest.data_dir.exists());
        assert_eq!(std::fs::read_dir(root.path()).unwrap().count(), 0);
        std::fs::write(root.path().join("campaigns.db-wal"), b"pending").unwrap();
        assert!(import_backup(root.path(), &dest).is_err());
        assert!(!dest.data_dir.exists());
    }
    #[test]
    fn rejects_desktop_and_future_server_schemas() {
        let root = tempfile::tempdir().unwrap();
        let desktop = root.path().join("desktop");
        drop(pokeverse_core::store::Store::open(&desktop).unwrap());
        let dest = config(&root.path().join("new"));
        assert!(import_backup(&desktop, &dest).is_err());
        assert!(!dest.data_dir.exists());
        let original = config(&root.path().join("server"));
        drop(DataDir::open(&original.data_dir, &original.catalog).unwrap());
        let db = rusqlite::Connection::open(original.data_dir.join("campaigns.db")).unwrap();
        db.execute(
            "UPDATE server_meta SET value='999' WHERE key='schema_version'",
            [],
        )
        .unwrap();
        drop(db);
        assert!(import_backup(&original.data_dir, &dest).is_err());
        assert!(!dest.data_dir.exists());
    }
}
