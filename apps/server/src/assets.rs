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
use serde::Serialize;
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
}
/// The directory a server keeps its images in.
pub fn directory(data_dir: &FsPath) -> PathBuf {
    data_dir.join("assets")
}

/// What an upload returns, and what the table checks references against.
#[derive(Debug, Clone, PartialEq, Serialize, serde::Deserialize)]
pub struct ImageInfo {
    pub hash: String,
    /// MIME type: `image/png`, `image/jpeg` or `image/webp`.
    pub format: String,
    pub size: u64,
    pub width: u32,
    pub height: u32,
}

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
