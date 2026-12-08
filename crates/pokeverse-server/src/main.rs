//! `pokeverse-server`: headless host for any number of PokeVerse campaigns.
use pokeverse_core::model::AppError;
use pokeverse_server::service::{Config, DataDir, Service, DEFAULT_PORT};
use std::{net::SocketAddr, path::PathBuf, process::ExitCode, time::Duration};

const USAGE: &str = "\
Usage: pokeverse-server [COMMAND] [OPTIONS]

Commands:
  serve                           Host every campaign of this server (default)
  create-campaign <NAME>          Create a campaign and print its join token
  list-campaigns                  List campaigns, join tokens, GMs and members
  assign-gm <CAMPAIGN> <PLAYER>   Appoint a player who has joined as the GM
  backup                          Write a backup of the server databases

Administration commands need the server to be stopped: they take the same
exclusive data-directory lock.

Options:
  --data-dir <DIR>                 [env POKEVERSE_DATA_DIR] default ./pokeverse-data
  --catalog <FILE>                 [env POKEVERSE_CATALOG] default ./catalog.db
  --listen <ADDR:PORT>             [env POKEVERSE_LISTEN] default 0.0.0.0:39231
  --backup-interval-minutes <N>    default 360; 0 disables periodic backups
  --keep-backups <N>               default 28
  -h, --help                       Show this help

Logging follows RUST_LOG (default: info). Players join with
ws://<server-address>:<port>/room and a campaign's join token.";

enum Task {
    Serve,
    CreateCampaign(String),
    ListCampaigns,
    AssignGm(String, String),
    Backup,
}

fn parse(args: Vec<String>) -> Result<(Task, Config), String> {
    let env = |key: &str| std::env::var(key).ok().filter(|v| !v.is_empty());
    let mut data_dir = env("POKEVERSE_DATA_DIR").unwrap_or_else(|| "pokeverse-data".into());
    let mut catalog = env("POKEVERSE_CATALOG").unwrap_or_else(|| "catalog.db".into());
    let mut listen = env("POKEVERSE_LISTEN").unwrap_or_else(|| format!("0.0.0.0:{DEFAULT_PORT}"));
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
    };
    let positional: Vec<&str> = positional.iter().map(String::as_str).collect();
    let task = match positional.as_slice() {
        [] | ["serve"] => Task::Serve,
        ["create-campaign", name] => Task::CreateCampaign((*name).into()),
        ["list-campaigns"] => Task::ListCampaigns,
        ["assign-gm", campaign, player] => Task::AssignGm((*campaign).into(), (*player).into()),
        ["backup"] => Task::Backup,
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
        Task::ListCampaigns => {
            println!("server identity {}", data.server_id());
            for hosted in data.campaigns()? {
                let c = &hosted.campaign;
                let gm = if c.gm_id == data.server_id() {
                    "(server: no GM appointed)"
                } else {
                    &c.gm_id
                };
                println!();
                println!("campaign {}", c.id);
                println!("name     {}", c.name);
                println!("token    {}", hosted.token);
                println!("engine   {}  revision {}", c.engine, c.revision);
                println!("gm       {gm}");
                for member in data.members(&c.id)? {
                    println!("member   {member}");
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
