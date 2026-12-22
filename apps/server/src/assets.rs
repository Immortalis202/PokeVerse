//! Tabletop images over HTTP (docs/VIRTUAL-TABLETOP.md, step 3).
//!
//! The room WebSocket caps messages at 512 KiB, so images travel on their
//! own routes, signed in with the same device credential:
//!
//! - `POST /assets/<campaign_id>`: the GM uploads an image (the body).
//! - `GET /assets/<campaign_id>/<hash>`: a member downloads one.
//!
//! Requests carry `Authorization: Bearer <credential>` and
//! `X-PokeVerse-Player: <player_id>`. Failed sign-ins count towards the
//! address lockout, as failed handshakes do. Images are stored once by the
//! SHA-256 of their bytes and served unchanged; `table_assets` records which
//! campaign may use which image and counts each campaign's storage. URLs
//! carry no file extension and responses are `private`, so a CDN in front
//! of the server (Cloudflare) does not cache them.
use crate::room::{client_address, lock, Host, Rooms};
use axum::{
    body::Bytes,
    extract::{ConnectInfo, Path, State},
    http::{header, HeaderMap, HeaderValue, StatusCode},
    response::{IntoResponse, Response},
};
use pokeverse_core::{model::*, tabletop::MAX_IMAGE_SIDE};
use rusqlite::{params, Connection, OptionalExtension};
use sha2::{Digest, Sha256};
use std::{
    net::SocketAddr,
    path::{Path as FsPath, PathBuf},
    sync::Arc,
};

/// Where image bytes live, by hash. Images never change once stored, so a
/// store only adds and reads; an S3-compatible store could replace the
/// files without touching the routes.
pub trait AssetStore: Send + Sync {
    fn put(&self, hash: &str, bytes: &[u8]) -> Result<()>;
    fn get(&self, hash: &str) -> Result<Option<Vec<u8>>>;
    fn exists(&self, hash: &str) -> bool;
    fn remove(&self, hash: &str) -> Result<()>;
}

/// Images as files in `<root>/<first two hash characters>/<hash>`.
pub struct FileStore {
    root: PathBuf,
}
impl FileStore {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }
    fn path(&self, hash: &str) -> PathBuf {
        self.root.join(&hash[..2]).join(hash)
    }
}
impl AssetStore for FileStore {
    fn put(&self, hash: &str, bytes: &[u8]) -> Result<()> {
        let path = self.path(hash);
        let dir = path.parent().unwrap_or(&self.root);
        std::fs::create_dir_all(dir)?;
        // Written aside, then renamed: a crash never leaves half an image.
        let partial = dir.join(format!("{hash}.{}.partial", id()));
        std::fs::write(&partial, bytes)?;
        std::fs::rename(&partial, &path).inspect_err(|_| {
            let _ = std::fs::remove_file(&partial);
        })?;
        Ok(())
    }
    fn get(&self, hash: &str) -> Result<Option<Vec<u8>>> {
        match std::fs::read(self.path(hash)) {
            Ok(bytes) => Ok(Some(bytes)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e.into()),
        }
    }
    fn exists(&self, hash: &str) -> bool {
        self.path(hash).is_file()
    }
    fn remove(&self, hash: &str) -> Result<()> {
        match std::fs::remove_file(self.path(hash)) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(e.into()),
        }
    }
}
/// The directory a server keeps its images in.
pub fn directory(data_dir: &FsPath) -> PathBuf {
    data_dir.join("assets")
}

pub use pokeverse_protocol::ImageInfo;

/// Reads an image's format and dimensions from its header, without
/// decoding it, and hashes its bytes.
pub fn inspect(bytes: &[u8]) -> Result<ImageInfo> {
    let unsupported = || AppError::new("validation", "Upload a PNG, JPEG or WebP image");
    let format = match imagesize::image_type(bytes).map_err(|_| unsupported())? {
        imagesize::ImageType::Png => "image/png",
        imagesize::ImageType::Jpeg => "image/jpeg",
        imagesize::ImageType::Webp => "image/webp",
        _ => return Err(unsupported()),
    };
    let size = imagesize::blob_size(bytes).map_err(|_| unsupported())?;
    let (width, height) = (
        u32::try_from(size.width).unwrap_or(u32::MAX),
        u32::try_from(size.height).unwrap_or(u32::MAX),
    );
    if width == 0 || height == 0 || width > MAX_IMAGE_SIDE || height > MAX_IMAGE_SIDE {
        return Err(AppError::new(
            "validation",
            format!("An image is at most {MAX_IMAGE_SIDE} pixels per side"),
        ));
    }
    Ok(ImageInfo {
        hash: format!("{:x}", Sha256::digest(bytes)),
        format: format.into(),
        size: bytes.len() as u64,
        width,
        height,
    })
}

/// The image `hash` if it was uploaded to `campaign_id`.
pub fn campaign_image(db: &Connection, campaign_id: &str, hash: &str) -> Result<Option<ImageInfo>> {
    Ok(db
        .query_row(
            "SELECT format,size,width,height FROM table_assets WHERE campaign_id=?1 AND hash=?2",
            params![campaign_id, hash],
            |r| {
                Ok(ImageInfo {
                    hash: hash.into(),
                    format: r.get(0)?,
                    size: r.get::<_, i64>(1)? as u64,
                    width: r.get(2)?,
                    height: r.get(3)?,
                })
            },
        )
        .optional()?)
}

fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or_default()
}

fn status(code: &str) -> StatusCode {
    match code {
        "authentication" => StatusCode::UNAUTHORIZED,
        "permission" => StatusCode::FORBIDDEN,
        "missing" => StatusCode::NOT_FOUND,
        "validation" => StatusCode::UNPROCESSABLE_ENTITY,
        "limit" => StatusCode::PAYLOAD_TOO_LARGE,
        "rate_limited" => StatusCode::TOO_MANY_REQUESTS,
        "unsupported" => StatusCode::NOT_FOUND,
        _ => StatusCode::INTERNAL_SERVER_ERROR,
    }
}
fn refusal(error: AppError) -> Response {
    let body = serde_json::to_string(&error).unwrap_or_default();
    (
        status(&error.code),
        [(header::CONTENT_TYPE, "application/json")],
        body,
    )
        .into_response()
}

/// Who signed a request: a member of `host`'s campaign, and whether they
/// are its GM. Failed sign-ins count towards the address lockout.
fn sign_in(
    rooms: &Rooms,
    host: &Host,
    address: std::net::IpAddr,
    headers: &HeaderMap,
) -> Result<bool> {
    if rooms.locked_out(address) {
        return Err(AppError::new(
            "rate_limited",
            "Too many failed attempts from this address; try again later",
        ));
    }
    let header = |name: &str| headers.get(name).and_then(|v| v.to_str().ok());
    let credential = header(header::AUTHORIZATION.as_str()).and_then(|v| v.strip_prefix("Bearer "));
    let player = header("x-pokeverse-player");
    let (Some(credential), Some(player)) = (credential, player) else {
        rooms.record_failure(address);
        return Err(AppError::new(
            "authentication",
            "Sign in to read tabletop images",
        ));
    };
    let store = lock(&host.store)?;
    if let Err(e) = crate::accounts::sign_in(&store.campaigns, player, credential) {
        if e.code == "authentication" {
            rooms.record_failure(address);
        }
        return Err(e);
    }
    let (member, gm): (bool, Option<String>) = store.campaigns.query_row(
        "SELECT EXISTS(SELECT 1 FROM members WHERE campaign_id=?1 AND player_id=?2),
                (SELECT json_extract(data,'$.gm_id') FROM campaigns WHERE id=?1)",
        params![host.campaign_id, player],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    if !member {
        return Err(AppError::new(
            "permission",
            "Only campaign members see its images",
        ));
    }
    Ok(gm.as_deref() == Some(player))
}

/// Uploads ask for `Rooms`' asset store and the campaign's host.
fn target(rooms: &Rooms, campaign_id: &str) -> Result<(Arc<dyn AssetStore>, Arc<Host>)> {
    let assets = rooms
        .assets()
        .ok_or_else(|| AppError::new("unsupported", "This room has no tabletop images"))?;
    let host = rooms
        .hosts()
        .into_iter()
        .find(|h| h.campaign_id == campaign_id && h.accounts)
        .ok_or_else(|| AppError::new("missing", "Campaign not found"))?;
    Ok((assets, host))
}

pub(crate) async fn upload(
    State(rooms): State<Arc<Rooms>>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    Path(campaign_id): Path<String>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let address = client_address(rooms.policy(), peer, &headers);
    let work = move || -> Result<ImageInfo> {
        let (assets, host) = target(&rooms, &campaign_id)?;
        if !sign_in(&rooms, &host, address, &headers)? {
            return Err(AppError::new(
                "permission",
                "Only the GM uploads tabletop images",
            ));
        }
        let info = inspect(&body)?;
        let store = lock(&host.store)?;
        if let Some(existing) = campaign_image(&store.campaigns, &campaign_id, &info.hash)? {
            if !assets.exists(&info.hash) {
                assets.put(&info.hash, &body)?;
            }
            store.campaigns.execute(
                "UPDATE table_assets SET uploaded_at=?1 WHERE campaign_id=?2 AND hash=?3",
                params![now(), campaign_id, info.hash],
            )?;
            return Ok(existing);
        }
        let used: i64 = store.campaigns.query_row(
            "SELECT coalesce(sum(size),0) FROM table_assets WHERE campaign_id=?1",
            [&campaign_id],
            |r| r.get(0),
        )?;
        let quota = rooms.policy().campaign_image_bytes;
        if used as u64 + info.size > quota {
            return Err(AppError::new(
                "limit",
                format!(
                    "This campaign's images would exceed {} MB",
                    quota / (1024 * 1024)
                ),
            ));
        }
        if !assets.exists(&info.hash) {
            assets.put(&info.hash, &body)?;
        }
        store.campaigns.execute(
            "INSERT INTO table_assets VALUES (?1,?2,?3,?4,?5,?6,?7)",
            params![
                campaign_id,
                info.hash,
                info.format,
                info.size as i64,
                info.width,
                info.height,
                now()
            ],
        )?;
        tracing::info!(campaign = %campaign_id, hash = %info.hash, size = info.size, "tabletop image uploaded");
        Ok(info)
    };
    match tokio::task::spawn_blocking(work).await {
        Ok(Ok(info)) => axum::Json(info).into_response(),
        Ok(Err(e)) => refusal(e),
        Err(_) => refusal(AppError::new("internal", "Upload failed")),
    }
}

pub(crate) async fn download(
    State(rooms): State<Arc<Rooms>>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    Path((campaign_id, hash)): Path<(String, String)>,
    headers: HeaderMap,
) -> Response {
    let address = client_address(rooms.policy(), peer, &headers);
    let work = move || -> Result<(ImageInfo, Vec<u8>)> {
        let (assets, host) = target(&rooms, &campaign_id)?;
        sign_in(&rooms, &host, address, &headers)?;
        let not_found = || AppError::new("missing", "Image not found");
        let info = campaign_image(&lock(&host.store)?.campaigns, &campaign_id, &hash)?
            .ok_or_else(not_found)?;
        let bytes = assets.get(&info.hash)?.ok_or_else(not_found)?;
        Ok((info, bytes))
    };
    match tokio::task::spawn_blocking(work).await {
        Ok(Ok((info, bytes))) => {
            let mut response = bytes.into_response();
            let headers = response.headers_mut();
            if let Ok(format) = HeaderValue::from_str(&info.format) {
                headers.insert(header::CONTENT_TYPE, format);
            }
            // The app may keep it forever (it never changes); shared caches may not.
            headers.insert(
                header::CACHE_CONTROL,
                HeaderValue::from_static("private, max-age=31536000, immutable"),
            );
            headers.insert(
                header::X_CONTENT_TYPE_OPTIONS,
                HeaderValue::from_static("nosniff"),
            );
            response
        }
        Ok(Err(e)) => refusal(e),
        Err(_) => refusal(AppError::new("internal", "Download failed")),
    }
}

// Keep a freshly uploaded image available while its client attaches it to the table.
const UPLOAD_GRACE_SECONDS: i64 = 60;

fn unused_images(
    db: &Connection,
    campaign_id: &str,
    table: &pokeverse_core::tabletop::Tabletop,
) -> Result<(u64, Vec<ImageInfo>)> {
    use pokeverse_core::tabletop::TokenImage;
    let mut referenced: std::collections::HashSet<String> =
        table.undo_image_hashes().into_iter().collect();
    for scene in &table.scenes {
        if let Some(map) = &scene.settings.map {
            referenced.insert(map.hash.clone());
        }
        for token in &scene.tokens {
            if let TokenImage::Upload { hash } = &token.settings.image {
                referenced.insert(hash.clone());
            }
        }
    }
    let mut query = db.prepare("SELECT hash,format,size,width,height,uploaded_at FROM table_assets WHERE campaign_id=?1 ORDER BY hash")?;
    let mut used = 0u64;
    let mut unused = Vec::new();
    for row in query.query_map([campaign_id], |r| {
        Ok((
            ImageInfo {
                hash: r.get(0)?,
                format: r.get(1)?,
                size: r.get::<_, i64>(2)? as u64,
                width: r.get(3)?,
                height: r.get(4)?,
            },
            r.get::<_, i64>(5)?,
        ))
    })? {
        let (info, uploaded_at) = row?;
        used += info.size;
        if !referenced.contains(&info.hash) && uploaded_at <= now() - UPLOAD_GRACE_SECONDS {
            unused.push(info);
        }
    }
    Ok((used, unused))
}

pub(crate) async fn presence(
    State(rooms): State<Arc<Rooms>>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    Path(campaign_id): Path<String>,
    headers: HeaderMap,
) -> Response {
    let address = client_address(rooms.policy(), peer, &headers);
    let work = move || -> Result<Vec<String>> {
        let host = rooms
            .hosts()
            .into_iter()
            .find(|h| h.campaign_id == campaign_id && h.accounts)
            .ok_or_else(|| AppError::new("missing", "Campaign not found"))?;
        sign_in(&rooms, &host, address, &headers)?;
        let mut players: Vec<_> = lock(&host.connected)?.iter().cloned().collect();
        players.sort();
        Ok(players)
    };
    let mut response = match tokio::task::spawn_blocking(work).await {
        Ok(Ok(value)) => axum::Json(value).into_response(),
        Ok(Err(e)) => refusal(e),
        Err(_) => refusal(AppError::new("internal", "Presence lookup failed")),
    };
    response
        .headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    response
}

pub(crate) async fn usage(
    State(rooms): State<Arc<Rooms>>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    Path(campaign_id): Path<String>,
    headers: HeaderMap,
) -> Response {
    let address = client_address(rooms.policy(), peer, &headers);
    let work = move || -> Result<pokeverse_protocol::ImageUsage> {
        let (_, host) = target(&rooms, &campaign_id)?;
        if !sign_in(&rooms, &host, address, &headers)? {
            return Err(AppError::new(
                "permission",
                "Only the GM manages tabletop images",
            ));
        }
        let store = lock(&host.store)?;
        let table = lock(&host.table)?;
        let (used_bytes, unused) = unused_images(&store.campaigns, &campaign_id, &table)?;
        Ok(pokeverse_protocol::ImageUsage {
            used_bytes,
            limit_bytes: rooms.policy().campaign_image_bytes,
            reclaimable_bytes: unused.iter().map(|i| i.size).sum(),
            unused,
        })
    };
    match tokio::task::spawn_blocking(work).await {
        Ok(Ok(value)) => axum::Json(value).into_response(),
        Ok(Err(e)) => refusal(e),
        Err(_) => refusal(AppError::new("internal", "Image usage failed")),
    }
}

#[derive(serde::Deserialize)]
pub(crate) struct CleanupRequest {
    hashes: Vec<String>,
}

pub(crate) async fn cleanup(
    State(rooms): State<Arc<Rooms>>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    Path(campaign_id): Path<String>,
    headers: HeaderMap,
    axum::Json(request): axum::Json<CleanupRequest>,
) -> Response {
    let address = client_address(rooms.policy(), peer, &headers);
    let work = move || -> Result<pokeverse_protocol::ImageCleanup> {
        let (assets, host) = target(&rooms, &campaign_id)?;
        if !sign_in(&rooms, &host, address, &headers)? {
            return Err(AppError::new(
                "permission",
                "Only the GM manages tabletop images",
            ));
        }
        // Every account-backed host uses the same store. Holding this lock covers
        // uploads and table mutations, including the reference check and removal.
        let store = lock(&host.store)?;
        let table = lock(&host.table)?;
        let (_, unused) = unused_images(&store.campaigns, &campaign_id, &table)?;
        let requested: std::collections::HashSet<_> = request.hashes.into_iter().collect();
        let mut removed = Vec::new();
        let mut reclaimed_bytes = 0;
        for info in unused.into_iter().filter(|i| requested.contains(&i.hash)) {
            // Delete bytes only if no other campaign has registered the hash.
            let others: bool = store.campaigns.query_row(
                "SELECT EXISTS(SELECT 1 FROM table_assets WHERE hash=?1 AND campaign_id<>?2)",
                params![info.hash, campaign_id],
                |r| r.get(0),
            )?;
            store.campaigns.execute(
                "DELETE FROM table_assets WHERE campaign_id=?1 AND hash=?2",
                params![campaign_id, info.hash],
            )?;
            if !others {
                assets.remove(&info.hash)?;
            }
            reclaimed_bytes += info.size;
            removed.push(info.hash);
        }
        Ok(pokeverse_protocol::ImageCleanup {
            removed,
            reclaimed_bytes,
        })
    };
    match tokio::task::spawn_blocking(work).await {
        Ok(Ok(value)) => axum::Json(value).into_response(),
        Ok(Err(e)) => refusal(e),
        Err(_) => refusal(AppError::new("internal", "Image cleanup failed")),
    }
}

#[cfg(test)]
mod cleanup_tests {
    use super::*;

    #[test]
    fn rechecks_all_scene_and_token_references_and_recent_uploads() {
        let db = Connection::open_in_memory().unwrap();
        db.execute_batch("CREATE TABLE table_assets(campaign_id TEXT, hash TEXT, format TEXT, size INTEGER, width INTEGER, height INTEGER, uploaded_at INTEGER)").unwrap();
        for (hash, time) in [("map", 0), ("token", 0), ("unused", 0), ("recent", now())] {
            db.execute(
                "INSERT INTO table_assets VALUES ('c',?1,'image/png',10,1,1,?2)",
                params![hash, time],
            )
            .unwrap();
        }
        let mut table: pokeverse_core::tabletop::Tabletop = serde_json::from_value(serde_json::json!({
            "revision": 0, "active_scene": null, "scenes": [{"id":"private", "settings":{"name":"Private", "map":{"hash":"map","width":1,"height":1}, "grid":{"cell":70.0,"offset_x":0.0,"offset_y":0.0,"shown":true}}, "tokens":[{"id":"t","x":0.0,"y":0.0,"settings":{"label":"hidden","size":1,"image":{"type":"upload","hash":"token"},"sheet_id":null,"owner_id":null,"hidden":true}}]}]
        })).unwrap();
        let (used, unused) = unused_images(&db, "c", &table).unwrap();
        assert_eq!(used, 40);
        assert_eq!(
            unused.iter().map(|i| i.hash.as_str()).collect::<Vec<_>>(),
            vec!["unused"]
        );
        table.scenes[0].settings.map = None;
        let (_, unused) = unused_images(&db, "c", &table).unwrap();
        assert_eq!(
            unused.iter().map(|i| i.hash.as_str()).collect::<Vec<_>>(),
            vec!["map", "unused"]
        );
    }
}
