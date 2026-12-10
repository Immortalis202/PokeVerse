//! The local admin channel. Tools on the server machine (the CLI, later a
//! TUI) administer the server through a Unix socket in its data directory,
//! `admin.sock`, which only the server's own user can open (permissions
//! 0600). Requests take effect on the running server at once. When no
//! server is running, the same requests run in-process on the data
//! directory, so every admin command works either way.
//!
//! One request per connection: an [`AdminEnvelope`] as one JSON line, then
//! an [`AdminResponse`] as one JSON line. Room connections never reach
//! administration.
use crate::{
    room::{Notify, Policy, Rooms},
    service::{self, Config, DataDir},
};
use pokeverse_core::model::*;
use pokeverse_protocol::{AdminEnvelope, AdminReply, AdminRequest, AdminResponse};
use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

/// The socket's file name inside the data directory.
pub const SOCKET: &str = "admin.sock";
/// Imports carry a whole campaign, so requests may be large.
const MAX_REQUEST: u64 = 64 * 1024 * 1024;

pub fn socket_path(data_dir: &Path) -> PathBuf {
    data_dir.join(SOCKET)
}

/// Actors are recorded in the administration log; only server-side tools
/// (`server-cli`, `server-tui`, ...) use this channel.
fn check_actor(actor: &str) -> Result<()> {
    let valid = actor.len() <= 32
        && actor.strip_prefix("server-").is_some_and(|rest| {
            !rest.is_empty() && rest.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
        });
    if valid {
        Ok(())
    } else {
        Err(AppError::new(
            "validation",
            "Admin actors are named server-<tool>, such as server-cli",
        ))
    }
}

/// Runs `request` against the server whose data directory is in `config`:
/// through its admin socket when it is running, otherwise in-process.
pub fn administer(config: &Config, actor: &str, request: &AdminRequest) -> Result<AdminReply> {
    check_actor(actor)?;
    #[cfg(unix)]
    if let Some(answer) = send(&config.data_dir, actor, request) {
        return answer;
    }
    offline(config, actor, request)
}

/// Runs `request` with the server stopped: takes the data directory's lock
/// (refused while a server holds it) and applies the request with the same
/// logic a running server uses.
pub fn offline(config: &Config, actor: &str, request: &AdminRequest) -> Result<AdminReply> {
    check_actor(actor)?;
    let data = DataDir::open(&config.data_dir, &config.catalog)?;
    let quiet: Notify = Arc::new(|_, _| {});
    let rooms = Rooms::with_policy(data.catalog.clone(), Policy::default())
        .with_server(data.authority().clone(), quiet.clone());
    service::host_all(&data, &rooms, &quiet);
    rooms.administer(actor, request)
}

/// Sends `request` to a running server. `None` when no server is
/// listening (no socket, or a stale one left by a stopped server).
#[cfg(unix)]
pub fn send(data_dir: &Path, actor: &str, request: &AdminRequest) -> Option<Result<AdminReply>> {
    use std::io::{BufRead, BufReader, Write};
    use std::os::unix::net::UnixStream;
    let mut stream = UnixStream::connect(socket_path(data_dir)).ok()?;
    let mut exchange = || -> Result<AdminReply> {
        let timeout = Some(std::time::Duration::from_secs(300));
        stream.set_read_timeout(timeout)?;
        stream.set_write_timeout(timeout)?;
        let mut line = serde_json::to_vec(&AdminEnvelope {
            actor: actor.into(),
            request: request.clone(),
        })?;
        line.push(b'\n');
        stream.write_all(&line)?;
        let mut answer = String::new();
        BufReader::new(&stream).read_line(&mut answer)?;
        match serde_json::from_str::<AdminResponse>(&answer)
            .map_err(|_| AppError::new("format", "The server sent an unreadable admin reply"))?
        {
            AdminResponse::Ok { reply } => Ok(reply),
            AdminResponse::Error { error } => Err(error),
        }
    };
    Some(exchange())
}

/// Serves the admin socket for `rooms` until the task is aborted.
#[cfg(unix)]
pub(crate) fn listen(data_dir: &Path, rooms: Arc<Rooms>) -> Result<tokio::task::JoinHandle<()>> {
    use std::os::unix::fs::PermissionsExt;
    let path = socket_path(data_dir);
    // Only the holder of the data-directory lock gets here, so an existing
    // socket is a leftover from a server that stopped without cleaning up.
    let _ = std::fs::remove_file(&path);
    let listener = tokio::net::UnixListener::bind(&path)?;
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600))?;
    Ok(tokio::spawn(async move {
        loop {
            match listener.accept().await {
                Ok((stream, _)) => {
                    tokio::spawn(serve(stream, rooms.clone()));
                }
                Err(e) => {
                    tracing::warn!("admin socket accept failed: {e}");
                    tokio::time::sleep(std::time::Duration::from_millis(200)).await;
                }
            }
        }
    }))
}

#[cfg(unix)]
async fn serve(stream: tokio::net::UnixStream, rooms: Arc<Rooms>) {
    use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
    let (read, mut write) = stream.into_split();
    let mut line = Vec::new();
    let received = BufReader::new(read)
        .take(MAX_REQUEST + 1)
        .read_until(b'\n', &mut line)
        .await;
    let answer = match received {
        Ok(_) if line.len() as u64 > MAX_REQUEST => {
            Err(AppError::new("validation", "Admin request too large"))
        }
        Ok(_) => match serde_json::from_slice::<AdminEnvelope>(&line) {
            Ok(envelope) => match check_actor(&envelope.actor) {
                Ok(()) => tokio::task::spawn_blocking(move || {
                    rooms.administer(&envelope.actor, &envelope.request)
                })
                .await
                .unwrap_or_else(|_| Err(AppError::new("internal", "Administration task failed"))),
                Err(e) => Err(e),
            },
            Err(_) => Err(AppError::new("format", "Malformed admin request")),
        },
        Err(e) => Err(AppError::from(e)),
    };
    let response = match answer {
        Ok(reply) => AdminResponse::Ok { reply },
        Err(error) => AdminResponse::Error { error },
    };
    if let Ok(mut text) = serde_json::to_vec(&response) {
        text.push(b'\n');
        let _ = write.write_all(&text).await;
        let _ = write.shutdown().await;
    }
}
