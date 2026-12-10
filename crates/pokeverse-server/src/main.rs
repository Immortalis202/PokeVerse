//! `pokeverse-server`: headless host for any number of PokeVerse campaigns.
use pokeverse_core::model::AppError;
use pokeverse_server::{
    room::Policy,
    service::{Config, DataDir, Service, DEFAULT_PORT},
};
use std::{
    net::{IpAddr, SocketAddr},
    path::PathBuf,
    process::ExitCode,
    time::Duration,
};

const USAGE: &str = "\
Usage: pokeverse-server [COMMAND] [OPTIONS]

Commands:
  serve                           Host every campaign of this server (default)
  create-campaign <NAME>          Create a campaign and print its join token
  import-campaign <FILE>          Host a campaign exported from a desktop app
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
  backup                          Write a backup of the server databases

Administration commands need the server to be stopped: they take the same
exclusive data-directory lock.

Options:
  --data-dir <DIR>                 [env POKEVERSE_DATA_DIR] default ./pokeverse-data
  --catalog <FILE>                 [env POKEVERSE_CATALOG] default ./catalog.db
  --listen <ADDR:PORT>             [env POKEVERSE_LISTEN] default 127.0.0.1:39231
  --trusted-proxy <IP>             [env POKEVERSE_TRUSTED_PROXIES, comma-separated]
                                   reverse proxy whose X-Forwarded-For names the
                                   client; repeatable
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
    ImportCampaign(PathBuf),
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
}

fn parse(args: Vec<String>) -> Result<(Task, Config), String> {
    let env = |key: &str| std::env::var(key).ok().filter(|v| !v.is_empty());
    let mut data_dir = env("POKEVERSE_DATA_DIR").unwrap_or_else(|| "pokeverse-data".into());
    let mut catalog = env("POKEVERSE_CATALOG").unwrap_or_else(|| "catalog.db".into());
    let mut listen = env("POKEVERSE_LISTEN").unwrap_or_else(|| format!("127.0.0.1:{DEFAULT_PORT}"));
    let mut proxies: Vec<String> = env("POKEVERSE_TRUSTED_PROXIES")
        .map(|list| list.split(',').map(|p| p.trim().to_owned()).collect())
        .unwrap_or_default();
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
            ..Policy::default()
        },
    };
    let positional: Vec<&str> = positional.iter().map(String::as_str).collect();
    let task = match positional.as_slice() {
        [] | ["serve"] => Task::Serve,
        ["create-campaign", name] => Task::CreateCampaign((*name).into()),
        ["import-campaign", file] => Task::ImportCampaign(PathBuf::from(file)),
        ["list-campaigns"] => Task::ListCampaigns,
        ["assign-gm", campaign, player] => Task::AssignGm((*campaign).into(), (*player).into()),
        ["backup"] => Task::Backup,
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

fn admin(task: Task, config: &Config) -> Result<(), AppError> {
    let data = DataDir::open(&config.data_dir, &config.catalog)?;
    match task {
        Task::CreateCampaign(name) => {
            let hosted = data.create_campaign(&name)?;
            println!("campaign {}", hosted.campaign.id);
            println!("name     {}", hosted.campaign.name);
            println!("token    {}", hosted.token);
        }
        Task::ImportCampaign(file) => {
            let text = std::fs::read_to_string(&file).map_err(|e| {
                AppError::new("missing", format!("Cannot read {}: {e}", file.display()))
            })?;
            let hosted = data.import_campaign(&text)?;
            let c = &hosted.campaign;
            println!("campaign {}", c.id);
            println!("name     {}", c.name);
            println!("token    {}", hosted.token);
            println!("revision {}", c.revision);
            println!("gm       {}", c.gm_id);
            println!(
                "Players join with this token from the same app install they played on, \
                 so their characters stay theirs. Start the server to host it."
            );
        }
        Task::ListCampaigns => {
            println!("server identity {}", data.server_id());
            let names: std::collections::HashMap<String, String> = data
                .accounts()?
                .into_iter()
                .filter_map(|a| Some((a.player_id, a.display_name?)))
                .collect();
            let named = |id: &str| match names.get(id) {
                Some(name) => format!("{id}  {name}"),
                None => id.to_owned(),
            };
            for hosted in data.campaigns()? {
                let c = &hosted.campaign;
                let gm = if c.gm_id == data.server_id() {
                    "(server: no GM appointed)".to_owned()
                } else {
                    named(&c.gm_id)
                };
                println!();
                println!("campaign {}", c.id);
                println!("name     {}", c.name);
                println!("token    {}", hosted.token);
                let retired = data.retired_tokens(&c.id)?.len();
                if retired > 0 {
                    println!("retired  {retired} older token(s), members only");
                }
                println!("engine   {}  revision {}", c.engine, c.revision);
                println!("gm       {gm}");
                for member in data.members(&c.id)? {
                    println!("member   {}", named(&member));
                }
            }
        }
        Task::AssignGm(campaign, player) => {
            let c = data.assign_gm(&campaign, &player)?;
            println!(
                "{} is now GM of {} (revision {})",
                c.gm_id, c.name, c.revision
            );
        }
        Task::RotateToken(campaign) => {
            println!("token    {}", data.rotate_token(&campaign)?);
            println!("Existing members reconnect as before; share the new token with new players.");
        }
        Task::RemoveMember(campaign, player) => {
            data.remove_member(&campaign, &player)?;
            println!("{player} can no longer connect to {campaign}.");
        }
        Task::ListAccounts => {
            for account in data.accounts()? {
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
        Task::RevokeDevice(device) => {
            data.revoke_device(&device)?;
            println!("Device {device} is signed out.");
        }
        Task::RecoveryCode(player) => {
            let (code, expires_at) = data.recovery_code(&player)?;
            println!("code     {code}");
            println!("expires  {}", when(expires_at));
            println!("Redeem it on the player's new device like a pairing code.");
        }
        Task::GrantAdmin(player) => {
            data.grant_admin(&player)?;
            println!("{player} is now a server admin.");
        }
        Task::RevokeAdmin(player) => {
            data.revoke_admin(&player)?;
            println!("{player} is no longer a server admin.");
        }
        Task::AdminLog => {
            for entry in data.admin_log(50)? {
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
        Task::Backup => println!("{}", data.backup(config.keep_backups)?.display()),
        Task::Serve => unreachable!("serve is not an administration command"),
    }
    Ok(())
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
