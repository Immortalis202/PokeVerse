use crate::model::*;
use rusqlite::{params, Connection, OptionalExtension};
use std::path::{Path, PathBuf};

#[derive(serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct BackupManifest {
    version: u32,
    library_sha256: String,
    campaigns_sha256: String,
}

fn backup_file_hash(path: &Path) -> Result<String> {
    use sha2::{Digest, Sha256};
    use std::io::Read;
    let mut file = std::fs::File::open(path)?;
    let mut digest = Sha256::new();
    let mut buffer = [0u8; 65536];
    loop {
        let count = file.read(&mut buffer)?;
        if count == 0 {
            break;
        }
        digest.update(&buffer[..count]);
    }
    Ok(format!("{:x}", digest.finalize()))
}

fn make_backup_manifest(directory: &Path) -> Result<BackupManifest> {
    Ok(BackupManifest {
        version: 1,
        library_sha256: backup_file_hash(&directory.join("library.db"))?,
        campaigns_sha256: backup_file_hash(&directory.join("campaigns.db"))?,
    })
}

fn verify_backup_manifest(directory: &Path) -> Result<()> {
    let marker = directory.join("assets.complete");
    if !marker.exists() {
        return Ok(());
    } // legacy snapshot
    let manifest: BackupManifest = serde_json::from_slice(&std::fs::read(marker)?)
        .map_err(|_| AppError::new("validation", "Invalid backup integrity manifest"))?;
    let actual = make_backup_manifest(directory)?;
    if manifest.version != 1
        || manifest.library_sha256 != actual.library_sha256
        || manifest.campaigns_sha256 != actual.campaigns_sha256
    {
        return Err(AppError::new(
            "validation",
            "Backup database integrity check failed",
        ));
    }
    Ok(())
}

/// Validate and stage a complete backup for a new server directory.
/// Legacy snapshots may use verified assets from their original data directory.
pub fn stage_server_backup(source: &Path, stage: &Path) -> Result<()> {
    if stage.exists() && std::fs::read_dir(stage)?.next().is_some() {
        return Err(AppError::new("validation", "Restore stage must be empty"));
    }
    if source.join("assets.incomplete").exists() {
        return Err(AppError::new("validation", "Backup has missing assets"));
    }
    verify_backup_manifest(source)?;
    for (name, version) in [
        ("library.db", LIBRARY_VERSION),
        ("campaigns.db", CAMPAIGNS_VERSION),
    ] {
        let db = Connection::open_with_flags(
            source.join(name),
            rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
        )?;
        if db.query_row("PRAGMA integrity_check", [], |r| r.get::<_, String>(0))? != "ok"
            || db.query_row("PRAGMA user_version", [], |r| r.get::<_, u32>(0))? != version
        {
            return Err(AppError::new(
                "validation",
                "Invalid or incompatible backup",
            ));
        }
        if name == "library.db" {
            check_library(&source.join(name), &db)?;
        }
    }
    std::fs::create_dir_all(stage)?;
    for name in ["library.db", "campaigns.db"] {
        std::fs::copy(source.join(name), stage.join(name))?;
    }
    let db = Connection::open_with_flags(
        source.join("campaigns.db"),
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
    )?;
    copy_backup_assets(&db, source, stage)?;
    Ok(())
}

fn copy_backup_assets(db: &Connection, source: &Path, destination: &Path) -> Result<()> {
    use sha2::{Digest, Sha256};
    let exists: bool = db.query_row(
        "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type='table' AND name='table_assets')",
        [],
        |r| r.get(0),
    )?;
    if !exists {
        return Ok(());
    }
    let mut stmt = db.prepare("SELECT DISTINCT hash, size FROM table_assets")?;
    let rows = stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)))?;
    for row in rows {
        let (hash, size) = row?;
        if hash.len() != 64
            || !hash
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        {
            return Err(AppError::new("validation", "Invalid asset hash in backup"));
        }
        let rel = Path::new("assets").join(&hash[..2]).join(&hash);
        let mut path = source.join(&rel);
        // Pre-asset snapshots can only be restored if the original files remain.
        if !path.exists()
            && !source.join("assets.complete").exists()
            && source
                .parent()
                .and_then(Path::file_name)
                .is_some_and(|n| n == "backups")
        {
            if let Some(data) = source.parent().and_then(Path::parent) {
                path = data.join(&rel);
            }
        }
        let bytes = std::fs::read(path).map_err(|e| {
            if e.kind() == std::io::ErrorKind::NotFound {
                AppError::new("missing_asset", "Missing asset")
            } else {
                e.into()
            }
        })?;
        if size < 0 || bytes.len() as i64 != size || format!("{:x}", Sha256::digest(&bytes)) != hash
        {
            return Err(AppError::new(
                "corrupt_asset",
                "Missing or corrupt backup asset",
            ));
        }
        let target = destination.join(rel);
        std::fs::create_dir_all(target.parent().unwrap())?;
        if target.exists() {
            let existing = std::fs::read(&target)?;
            if existing == bytes {
                continue;
            }
        }
        let partial = target.with_extension(format!("{}.partial", id()));
        std::fs::write(&partial, &bytes)?;
        std::fs::rename(&partial, &target)?;
    }
    Ok(())
}

pub struct Store {
    pub library: Connection,
    pub campaigns: Connection,
    pub directory: PathBuf,
    pub player_id: String,
}
/// Which saved campaign views to delete when access to them ends.
pub enum SavedScope<'a> {
    /// Every view saved from this server (forgetting it).
    Server(&'a str),
    /// The views a player saved from this server (signed out, or replaced by
    /// pairing to another account).
    Player { server: &'a str, player: &'a str },
    /// One campaign's view from this server (removed from it).
    Campaign {
        server: &'a str,
        campaign_id: &'a str,
    },
    /// One view, whatever its server (deleted by hand).
    One(&'a str),
}
/// Seconds since the Unix epoch.
fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or_default()
}
/// Schema versions. There are no upgrade steps: a database is created at
/// its version, and one written at another version is refused.
const CAMPAIGNS_VERSION: u32 = 6;
const LIBRARY_VERSION: u32 = 4;

/// This computer's own data: its identity and server sign-ins (`metadata`),
/// per-campaign credentials of rooms without accounts, the GM's encounter
/// drafts and the saved campaign views.
const LIBRARY_SCHEMA: &str = "
    CREATE TABLE metadata(key TEXT PRIMARY KEY,value TEXT NOT NULL);
    CREATE TABLE credentials(campaign_id TEXT PRIMARY KEY,credential TEXT NOT NULL);
    CREATE TABLE encounter_drafts(id TEXT PRIMARY KEY,data TEXT NOT NULL);
    CREATE TABLE campaign_cache(
        id TEXT PRIMARY KEY,
        data TEXT NOT NULL,
        cached_at INTEGER NOT NULL DEFAULT 0,
        server TEXT,
        player_id TEXT);";

/// Opens `path`, creating it at `version` with `schema` when new. Refuses
/// a database at another version, naming the file: an earlier development
/// build's (or one predating schema versions) or a newer version's.
fn open_database(path: &Path, version: u32, schema: &str) -> Result<Connection> {
    let mut c = Connection::open(path)?;
    c.busy_timeout(std::time::Duration::from_secs(5))?;
    c.execute_batch("PRAGMA journal_mode=WAL; PRAGMA foreign_keys=ON;")?;
    let found: u32 = c.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    let tables: i64 = c.query_row(
        "SELECT count(*) FROM sqlite_master WHERE type='table'",
        [],
        |r| r.get(0),
    )?;
    if found == 0 && tables == 0 {
        let tx = c.transaction()?;
        tx.execute_batch(schema)?;
        tx.execute_batch(&format!("PRAGMA user_version={version};"))?;
        tx.commit()?;
        return Ok(c);
    }
    if found > version {
        return Err(AppError::new(
            "migration",
            format!("{} needs a newer PokeVerse version", path.display()),
        ));
    }
    if found < version {
        return Err(earlier_build(path));
    }
    if version == CAMPAIGNS_VERSION && schema.contains("CREATE TABLE campaigns(") {
        ensure_portrait_schema(&mut c, path, schema)?;
    }
    Ok(c)
}

fn ensure_portrait_schema(c: &mut Connection, path: &Path, schema: &str) -> Result<()> {
    let has_images: bool = c.query_row(
        "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type='table' AND name='trainer_images')",
        [],
        |r| r.get(0),
    )?;
    if !has_images {
        // Schema 6 predates portraits. Compare every original campaign
        // table before applying this previously unversioned change.
        let reference = Connection::open_in_memory()?;
        reference.execute_batch(schema)?;
        for table in [
            "campaigns",
            "members",
            "receipts",
            "room_tokens",
            "characters",
            "events",
            "character_ops",
            "battles",
            "battle_checkpoints",
        ] {
            let sql = |db: &Connection| -> rusqlite::Result<String> {
                db.query_row(
                    "SELECT sql FROM sqlite_master WHERE type='table' AND name=?1",
                    [table],
                    |r| r.get(0),
                )
            };
            let normalize = |v: String| {
                v.to_ascii_lowercase()
                    .split_whitespace()
                    .collect::<String>()
                    .replace("ifnotexists", "")
            };
            if normalize(sql(c)?) != normalize(sql(&reference)?) {
                return Err(earlier_build(path));
            }
        }
        let backup = path.with_extension(format!("pre-portraits-{}.db", id()));
        c.execute("VACUUM main INTO ?1", [backup.to_string_lossy().as_ref()])?;
        let tx = c.transaction()?;
        tx.execute_batch("CREATE TABLE trainer_images(campaign_id TEXT NOT NULL, trainer_id TEXT NOT NULL, version INTEGER NOT NULL, pixels BLOB NOT NULL, PRIMARY KEY(campaign_id,trainer_id));")?;
        tx.commit()?;
    }
    Ok(())
}

fn earlier_build(path: &Path) -> AppError {
    AppError::new(
        "migration",
        format!(
            "{} was written by an unsupported earlier development build of PokeVerse; preserve the data and use a compatible version",
            path.display()
        ),
    )
}

/// The saved views of a library from before batch 5 do not record their
/// origin: such a library is an earlier development build's.
fn check_library(path: &Path, library: &Connection) -> Result<()> {
    let columns: i64 = library.query_row(
        "SELECT count(*) FROM pragma_table_info('campaign_cache')
         WHERE name IN ('cached_at','server','player_id')",
        [],
        |r| r.get(0),
    )?;
    if columns != 3 {
        return Err(earlier_build(path));
    }
    Ok(())
}

/// Tables holding a campaign's characters and history outside its row.
/// `position` keeps the history in order even where old data repeats a
/// sequence number.
const CAMPAIGN_TABLES: &str = "
    CREATE TABLE IF NOT EXISTS trainer_images(
        campaign_id TEXT NOT NULL, trainer_id TEXT NOT NULL, version INTEGER NOT NULL,
        pixels BLOB NOT NULL, PRIMARY KEY(campaign_id,trainer_id));
    CREATE TABLE IF NOT EXISTS characters(
        campaign_id TEXT NOT NULL,
        id TEXT NOT NULL,
        owner_id TEXT NOT NULL,
        revision INTEGER NOT NULL,
        data TEXT NOT NULL,
        PRIMARY KEY(campaign_id,id));
    CREATE TABLE IF NOT EXISTS events(
        campaign_id TEXT NOT NULL,
        position INTEGER NOT NULL,
        sequence INTEGER NOT NULL,
        data TEXT NOT NULL,
        PRIMARY KEY(campaign_id,position));
    CREATE TABLE IF NOT EXISTS character_ops(
        campaign_id TEXT NOT NULL,
        command_id TEXT NOT NULL,
        sheet_id TEXT NOT NULL,
        revision INTEGER NOT NULL,
        actor_id TEXT NOT NULL,
        at INTEGER NOT NULL,
        data TEXT NOT NULL,
        PRIMARY KEY(campaign_id,command_id,sheet_id));
    CREATE INDEX IF NOT EXISTS character_ops_by_sheet
        ON character_ops(campaign_id,sheet_id,revision);
    CREATE TABLE IF NOT EXISTS battles(
        campaign_id TEXT PRIMARY KEY,
        id TEXT NOT NULL,
        revision INTEGER NOT NULL,
        active INTEGER NOT NULL,
        data TEXT NOT NULL);
    CREATE TABLE IF NOT EXISTS battle_checkpoints(
        campaign_id TEXT NOT NULL,
        position INTEGER NOT NULL,
        event_sequence INTEGER NOT NULL,
        data TEXT NOT NULL,
        PRIMARY KEY(campaign_id,position));";

/// The campaign's own row: everything except its characters, history,
/// battle and rollback checkpoints. (Finished battles are not kept.)
fn campaign_row(c: &Campaign) -> Result<String> {
    let mut value = serde_json::to_value(c)?;
    value["sheets"] = serde_json::json!({});
    value["events"] = serde_json::json!([]);
    value["battle"] = serde_json::Value::Null;
    value["battle_undo"] = serde_json::json!([]);
    value["finished_battles"] = serde_json::json!([]);
    value["battle_revision"] = serde_json::json!(0);
    value["rollback"] = serde_json::Value::Null;
    value["history_start"] = serde_json::json!(0);
    Ok(serde_json::to_string(&value)?)
}

/// The battle's row: the current or just-ended battle, with its own
/// revision. No battle, no row.
fn put_battle(db: &Connection, c: &Campaign) -> Result<()> {
    match &c.battle {
        Some(battle) => db.execute(
            "INSERT INTO battles VALUES (?1,?2,?3,?4,?5) ON CONFLICT(campaign_id) DO UPDATE SET
               id=excluded.id,revision=excluded.revision,active=excluded.active,data=excluded.data",
            params![
                c.id,
                battle.id,
                c.battle_revision,
                battle.active,
                serde_json::to_string(battle)?
            ],
        )?,
        None => db.execute("DELETE FROM battles WHERE campaign_id=?1", [&c.id])?,
    };
    Ok(())
}

/// Rewrites all of a campaign's rollback checkpoints, in order.
fn put_checkpoints(db: &Connection, c: &Campaign) -> Result<()> {
    db.execute(
        "DELETE FROM battle_checkpoints WHERE campaign_id=?1",
        [&c.id],
    )?;
    for (position, checkpoint) in c.battle_undo.iter().enumerate() {
        db.execute(
            "INSERT INTO battle_checkpoints VALUES (?1,?2,?3,?4)",
            params![
                c.id,
                position as i64,
                checkpoint.event_sequence,
                serde_json::to_string(checkpoint)?
            ],
        )?;
    }
    Ok(())
}

/// Writes only the checkpoints that changed from `previous` to `next`. A
/// command adds at most one, drops the oldest beyond 20, or clears them all
/// when the battle ends; it may also adjust the newest. Rows are matched by
/// step (`event_sequence`); anything else rewrites them all.
fn save_checkpoints(db: &Connection, previous: &Campaign, next: &Campaign) -> Result<()> {
    let steps = |c: &Campaign| {
        c.battle_undo
            .iter()
            .map(|k| k.event_sequence)
            .collect::<Vec<_>>()
    };
    let (before, after) = (steps(previous), steps(next));
    let unique = |list: &[u32]| list.windows(2).all(|w| w[0] < w[1]);
    let kept: Vec<_> = before
        .iter()
        .filter(|s| after.contains(s))
        .copied()
        .collect();
    // Kept steps must come first in `next`, in the same order, then new ones.
    if !unique(&before) || !unique(&after) || after[..kept.len().min(after.len())] != kept[..] {
        return put_checkpoints(db, next);
    }
    for step in before.iter().filter(|s| !after.contains(s)) {
        db.execute(
            "DELETE FROM battle_checkpoints WHERE campaign_id=?1 AND event_sequence=?2",
            params![next.id, step],
        )?;
    }
    let mut position: i64 = db.query_row(
        "SELECT coalesce(max(position),-1) FROM battle_checkpoints WHERE campaign_id=?1",
        [&next.id],
        |r| r.get(0),
    )?;
    for checkpoint in &next.battle_undo {
        let text = serde_json::to_string(checkpoint)?;
        match previous
            .battle_undo
            .iter()
            .find(|k| k.event_sequence == checkpoint.event_sequence)
        {
            Some(old) if serde_json::to_string(old)? == text => {}
            Some(_) => {
                db.execute(
                    "UPDATE battle_checkpoints SET data=?3 WHERE campaign_id=?1 AND event_sequence=?2",
                    params![next.id, checkpoint.event_sequence, text],
                )?;
            }
            None => {
                position += 1;
                db.execute(
                    "INSERT INTO battle_checkpoints VALUES (?1,?2,?3,?4)",
                    params![next.id, position, checkpoint.event_sequence, text],
                )?;
            }
        }
    }
    Ok(())
}

fn put_character(db: &Connection, campaign_id: &str, sheet: &Sheet) -> Result<()> {
    db.execute(
        "INSERT INTO characters VALUES (?1,?2,?3,?4,?5)
         ON CONFLICT(campaign_id,id) DO UPDATE SET
           owner_id=excluded.owner_id,revision=excluded.revision,data=excluded.data",
        params![
            campaign_id,
            sheet.id,
            sheet.owner_id,
            sheet.revision,
            serde_json::to_string(sheet)?
        ],
    )?;
    Ok(())
}

fn put_events(db: &Connection, campaign_id: &str, from: usize, events: &[Event]) -> Result<()> {
    for (offset, event) in events.iter().enumerate() {
        db.execute(
            "INSERT INTO events VALUES (?1,?2,?3,?4)",
            params![
                campaign_id,
                (from + offset) as i64,
                event.sequence,
                serde_json::to_string(event)?
            ],
        )?;
    }
    Ok(())
}

/// Writes a whole campaign: its row, every character and its full history.
fn write_campaign(db: &Connection, c: &Campaign) -> Result<()> {
    if c.history_start > 0 {
        return Err(AppError::new(
            "internal",
            "A campaign holding only its recent history cannot be written whole",
        ));
    }
    db.execute(
        "INSERT INTO campaigns VALUES (?1,?2) ON CONFLICT(id) DO UPDATE SET data=excluded.data",
        params![c.id, campaign_row(c)?],
    )?;
    db.execute("DELETE FROM characters WHERE campaign_id=?1", [&c.id])?;
    for sheet in c.sheets.values() {
        put_character(db, &c.id, sheet)?;
    }
    db.execute("DELETE FROM events WHERE campaign_id=?1", [&c.id])?;
    put_events(db, &c.id, 0, &c.events)?;
    put_battle(db, c)?;
    put_checkpoints(db, c)
}

/// Writes only what changed from `previous` to `next`, the same campaign:
/// its (small) row, the characters that changed, appeared or disappeared,
/// the events appended to its history, its battle if it changed and the
/// rollback checkpoints that changed. Call inside the transaction that
/// records the command.
pub fn save_campaign_change(db: &Connection, previous: &Campaign, next: &Campaign) -> Result<()> {
    if previous.id != next.id {
        return Err(AppError::new("internal", "Campaign identity changed"));
    }
    db.execute(
        "UPDATE campaigns SET data=?2 WHERE id=?1",
        params![next.id, campaign_row(next)?],
    )?;
    for (id, sheet) in &next.sheets {
        if previous.sheets.get(id) != Some(sheet) {
            put_character(db, &next.id, sheet)?;
        }
    }
    for id in previous.sheets.keys() {
        if !next.sheets.contains_key(id) {
            db.execute(
                "DELETE FROM characters WHERE campaign_id=?1 AND id=?2",
                params![next.id, id],
            )?;
        }
    }
    // History only grows: commands append one event each. Anything else
    // (never produced today) rewrites it, which needs the whole history.
    let kept = previous.events.len();
    let start = previous.history_start as usize;
    let appended = next.history_start == previous.history_start
        && next.events.len() >= kept
        && previous.events.last().is_none_or(|last| {
            let same = &next.events[kept - 1];
            same.sequence == last.sequence && same.command_id == last.command_id
        });
    if appended {
        put_events(db, &next.id, start + kept, &next.events[kept..])?;
    } else if start > 0 || next.history_start > 0 {
        return Err(AppError::new(
            "internal",
            "Older campaign history cannot be rewritten",
        ));
    } else {
        db.execute("DELETE FROM events WHERE campaign_id=?1", [&next.id])?;
        put_events(db, &next.id, 0, &next.events)?;
    }
    if previous.battle_revision != next.battle_revision
        || serde_json::to_string(&previous.battle)? != serde_json::to_string(&next.battle)?
    {
        put_battle(db, next)?;
    }
    save_checkpoints(db, previous, next)
}

/// Records every character that `next` changed compared with `previous` as
/// one entry of that character's history (`character_ops`): what changed,
/// its cost in Training Points, and the sheet before and after. Call in the
/// transaction that records the command. Returns the number of entries.
pub fn record_character_changes(
    db: &Connection,
    previous: &Campaign,
    next: &Campaign,
    command_id: &str,
    actor_id: &str,
    description: &str,
) -> Result<usize> {
    let at = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or_default();
    let points = |s: Option<&Sheet>| {
        s.and_then(|s| s.workflow.as_ref())
            .map_or(0, |b| b.training_points)
    };
    let mut recorded = 0;
    for (id, after) in &next.sheets {
        let before = previous.sheets.get(id);
        if before == Some(after) {
            continue;
        }
        let entry = Progression {
            id: command_id.into(),
            sheet_id: id.clone(),
            revision: after.revision,
            description: description.into(),
            xp_cost: before.map_or(0, |_| points(before) - points(Some(after))),
            before: before.cloned().unwrap_or_else(|| after.clone()),
            after: after.clone(),
        };
        db.execute(
            "INSERT INTO character_ops VALUES (?1,?2,?3,?4,?5,?6,?7)",
            params![
                next.id,
                command_id,
                id,
                after.revision,
                actor_id,
                at,
                serde_json::to_string(&entry)?
            ],
        )?;
        recorded += 1;
    }
    Ok(recorded)
}

/// A page of a campaign's history: at most `limit` events before position
/// `before` (from the end when `None`), oldest first, with the position of
/// the first one and the history's length.
pub fn history_page(
    db: &Connection,
    campaign_id: &str,
    before: Option<u32>,
    limit: u32,
) -> Result<(Vec<Event>, u32, u32)> {
    let total: u32 = db.query_row(
        "SELECT count(*) FROM events WHERE campaign_id=?1",
        [campaign_id],
        |r| r.get(0),
    )?;
    let before = before.unwrap_or(total).min(total);
    let mut query = db.prepare(
        "SELECT position,data FROM events WHERE campaign_id=?1 AND position<?2
         ORDER BY position DESC LIMIT ?3",
    )?;
    let mut rows = query
        .query_map(params![campaign_id, before, limit], |r| {
            Ok((r.get::<_, u32>(0)?, r.get::<_, String>(1)?))
        })?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    rows.reverse();
    let first = rows.first().map_or(before, |(position, _)| *position);
    let events = rows
        .into_iter()
        .map(|(_, text)| Ok(serde_json::from_str(&text)?))
        .collect::<Result<_>>()?;
    Ok((events, first, total))
}

/// A page of one character's history in a campaign, newest first: at most
/// `limit` entries before `before` (a cursor from an earlier page; the
/// newest when `None`), and whether older entries remain.
pub fn character_history_page(
    db: &Connection,
    campaign_id: &str,
    sheet_id: &str,
    before: Option<i64>,
    limit: u32,
) -> Result<(Vec<CharacterHistoryEntry>, bool)> {
    let mut query = db.prepare(
        "SELECT rowid,actor_id,at,data FROM character_ops
         WHERE campaign_id=?1 AND sheet_id=?2 AND rowid<?3
         ORDER BY rowid DESC LIMIT ?4",
    )?;
    let mut entries = query
        .query_map(
            params![campaign_id, sheet_id, before.unwrap_or(i64::MAX), limit + 1],
            |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, i64>(2)?,
                    r.get::<_, String>(3)?,
                ))
            },
        )?
        .map(|row| {
            let (cursor, actor_id, at, text) = row?;
            Ok(CharacterHistoryEntry {
                cursor,
                actor_id,
                at,
                entry: serde_json::from_str(&text)?,
            })
        })
        .collect::<Result<Vec<_>>>()?;
    let more = entries.len() > limit as usize;
    entries.truncate(limit as usize);
    Ok((entries, more))
}

/// A character's recorded history in a campaign, oldest first.
pub fn character_history(
    db: &Connection,
    campaign_id: &str,
    sheet_id: &str,
) -> Result<Vec<Progression>> {
    let mut query = db.prepare(
        "SELECT data FROM character_ops WHERE campaign_id=?1 AND sheet_id=?2 ORDER BY revision,rowid",
    )?;
    let entries = query
        .query_map([campaign_id, sheet_id], |r| r.get::<_, String>(0))?
        .map(|text| Ok(serde_json::from_str(&text?)?))
        .collect::<Result<_>>()?;
    Ok(entries)
}

/// Reassembles a campaign from its row, characters, history, battle and
/// rollback checkpoints.
fn read_campaign(db: &Connection, row: &str) -> Result<Campaign> {
    read_campaign_with(db, row, None)
}

/// Like `read_campaign`, but with only the `recent` most recent events of
/// its history when given (`history_start` says where they begin).
fn read_campaign_with(db: &Connection, row: &str, recent: Option<usize>) -> Result<Campaign> {
    let mut c: Campaign = serde_json::from_str(row)?;
    let mut characters = db.prepare("SELECT id,data FROM characters WHERE campaign_id=?1")?;
    c.sheets = characters
        .query_map([&c.id], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
        })?
        .map(|row| {
            let (id, text) = row?;
            Ok((id, serde_json::from_str(&text)?))
        })
        .collect::<Result<_>>()?;
    let mut events = db.prepare(
        "SELECT position,data FROM events WHERE campaign_id=?1 ORDER BY position DESC LIMIT ?2",
    )?;
    let mut rows = events
        .query_map(params![c.id, recent.map_or(-1, |n| n as i64)], |r| {
            Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?))
        })?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    rows.reverse();
    c.history_start = rows.first().map_or(0, |(position, _)| *position as u32);
    if recent.is_none() {
        c.history_start = 0;
    }
    c.events = rows
        .into_iter()
        .map(|(_, text)| Ok(serde_json::from_str(&text)?))
        .collect::<Result<_>>()?;
    // The battle and its checkpoints have their own rows.
    if let Some((revision, text)) = db
        .query_row(
            "SELECT revision,data FROM battles WHERE campaign_id=?1",
            [&c.id],
            |r| Ok((r.get::<_, u32>(0)?, r.get::<_, String>(1)?)),
        )
        .optional()?
    {
        c.battle = Some(serde_json::from_str(&text)?);
        c.battle_revision = revision;
    }
    let mut checkpoints =
        db.prepare("SELECT data FROM battle_checkpoints WHERE campaign_id=?1 ORDER BY position")?;
    let stored: Vec<BattleCheckpoint> = checkpoints
        .query_map([&c.id], |r| r.get::<_, String>(0))?
        .map(|text| Ok(serde_json::from_str(&text?)?))
        .collect::<Result<_>>()?;
    if !stored.is_empty() {
        c.battle_undo = stored;
    }
    Ok(c)
}
fn campaigns_schema() -> String {
    format!(
                "CREATE TABLE campaigns(id TEXT PRIMARY KEY,data TEXT NOT NULL);
                 CREATE TABLE members(campaign_id TEXT NOT NULL,player_id TEXT NOT NULL,credential_hash TEXT NOT NULL,PRIMARY KEY(campaign_id,player_id));
                 CREATE TABLE receipts(campaign_id TEXT NOT NULL,id TEXT NOT NULL,actor_id TEXT NOT NULL,PRIMARY KEY(campaign_id,id));
                 CREATE TABLE room_tokens(campaign_id TEXT PRIMARY KEY,token TEXT NOT NULL);
                 {CAMPAIGN_TABLES}"
            )
}

impl Store {
    /// Opens (creating when new) this computer's or server's databases in
    /// `directory`.
    pub fn open(directory: &Path) -> Result<Self> {
        std::fs::create_dir_all(directory)?;
        let library_path = directory.join("library.db");
        let library = open_database(&library_path, LIBRARY_VERSION, LIBRARY_SCHEMA)?;
        check_library(&library_path, &library)?;
        let campaigns = open_database(
            &directory.join("campaigns.db"),
            CAMPAIGNS_VERSION,
            &campaigns_schema(),
        )?;
        let player_id = library
            .query_row(
                "SELECT value FROM metadata WHERE key='player_id'",
                [],
                |r| r.get::<_, String>(0),
            )
            .optional()?
            .unwrap_or_else(id);
        library.execute(
            "INSERT OR IGNORE INTO metadata VALUES ('player_id',?1)",
            [&player_id],
        )?;
        Ok(Self {
            library,
            campaigns,
            directory: directory.into(),
            player_id,
        })
    }
    fn campaign_rows(&self) -> Result<Vec<String>> {
        let mut q = self
            .campaigns
            .prepare("SELECT data FROM campaigns ORDER BY rowid DESC")?;
        let rows = q
            .query_map([], |r| r.get::<_, String>(0))?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        Ok(rows)
    }
    /// Every stored campaign, complete with characters and history, newest
    /// first.
    pub fn campaigns(&self) -> Result<Vec<Campaign>> {
        self.campaign_rows()?
            .iter()
            .map(|row| read_campaign(&self.campaigns, row))
            .collect()
    }
    /// Every stored campaign without its characters and history (empty
    /// `sheets` and `events`), newest first: cheap enough for listings.
    pub fn campaign_headers(&self) -> Result<Vec<Campaign>> {
        self.campaign_rows()?
            .iter()
            .map(|row| Ok(serde_json::from_str(row)?))
            .collect()
    }
    /// One stored campaign, complete, without reading the others.
    pub fn campaign(&self, id: &str) -> Result<Option<Campaign>> {
        self.campaigns
            .query_row("SELECT data FROM campaigns WHERE id=?1", [id], |r| {
                r.get::<_, String>(0)
            })
            .optional()?
            .map(|row| read_campaign(&self.campaigns, &row))
            .transpose()
    }
    /// A campaign with only its `RECENT_EVENTS` most recent history events:
    /// what applying a command needs, whatever the campaign's age.
    pub fn campaign_recent(&self, id: &str) -> Result<Option<Campaign>> {
        self.campaigns
            .query_row("SELECT data FROM campaigns WHERE id=?1", [id], |r| {
                r.get::<_, String>(0)
            })
            .optional()?
            .map(|row| read_campaign_with(&self.campaigns, &row, Some(RECENT_EVENTS)))
            .transpose()
    }
    /// Saves a view without saying where it came from (legacy paths).
    /// Saves the latest view of a campaign received from `server` as
    /// `player` during a connection, unless a newer one is already saved
    /// (updates may be saved out of order).
    pub fn save_view(&self, c: &Campaign, server: &str, player: &str) -> Result<()> {
        let prior: Option<String> = self
            .library
            .query_row(
                "SELECT data FROM campaign_cache WHERE id=?1",
                [&c.id],
                |r| r.get(0),
            )
            .optional()?;
        if prior
            .as_ref()
            .map(|text| serde_json::from_str::<Campaign>(text))
            .transpose()?
            .is_some_and(|old| old.revision > c.revision)
        {
            return Ok(());
        }
        self.replace_view(c, server, player)
    }
    /// Saves the full view the server sent on connecting, whatever the
    /// saved copy's revision: the server's state wins, even when it is
    /// older (after the server restored a backup).
    pub fn replace_view(&self, c: &Campaign, server: &str, player: &str) -> Result<()> {
        self.library.execute(
            "INSERT INTO campaign_cache(id,data,cached_at,server,player_id) VALUES (?1,?2,?3,?4,?5)
             ON CONFLICT(id) DO UPDATE SET data=excluded.data,cached_at=excluded.cached_at,
               server=excluded.server,player_id=excluded.player_id",
            params![c.id, serde_json::to_string(c)?, now(), server, player],
        )?;
        Ok(())
    }
    /// Every saved view with where it came from, newest first. Callers
    /// decide which are still visible (their sign-in must still exist).
    pub fn saved_views(&self) -> Result<Vec<SavedCampaign>> {
        let mut query = self.library.prepare(
            "SELECT id,data,cached_at,server,player_id FROM campaign_cache
             WHERE server IS NOT NULL AND player_id IS NOT NULL ORDER BY cached_at DESC",
        )?;
        let rows = query
            .query_map([], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, i64>(2)?,
                    r.get::<_, String>(3)?,
                    r.get::<_, String>(4)?,
                ))
            })?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        rows.into_iter()
            .map(|(campaign_id, text, cached_at, server, player_id)| {
                let c: Campaign = serde_json::from_str(&text)?;
                Ok(SavedCampaign {
                    campaign_id,
                    name: c.name,
                    revision: c.revision,
                    cached_at,
                    server,
                    player_id,
                })
            })
            .collect()
    }
    /// Deletes the saved views in `scope` and returns their campaign IDs.
    pub fn clear_saved(&self, scope: SavedScope) -> Result<Vec<String>> {
        let (filter, args): (&str, Vec<&str>) = match scope {
            SavedScope::Server(server) => ("server=?1", vec![server]),
            SavedScope::Player { server, player } => {
                ("server=?1 AND player_id=?2", vec![server, player])
            }
            SavedScope::Campaign {
                server,
                campaign_id,
            } => ("server=?1 AND id=?2", vec![server, campaign_id]),
            SavedScope::One(campaign_id) => ("id=?1", vec![campaign_id]),
        };
        let mut query = self
            .library
            .prepare(&format!("SELECT id FROM campaign_cache WHERE {filter}"))?;
        let ids = query
            .query_map(rusqlite::params_from_iter(&args), |r| r.get::<_, String>(0))?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        self.library.execute(
            &format!("DELETE FROM campaign_cache WHERE {filter}"),
            rusqlite::params_from_iter(&args),
        )?;
        Ok(ids)
    }
    /// Every saved campaign view, whole (callers filter by
    /// [`Store::saved_views`]).
    pub fn available_campaigns(&self) -> Result<Vec<Campaign>> {
        let mut query = self.library.prepare("SELECT data FROM campaign_cache")?;
        let views = query
            .query_map([], |r| r.get::<_, String>(0))?
            .map(|text| Ok(serde_json::from_str(&text?)?))
            .collect::<Result<_>>()?;
        Ok(views)
    }
    /// Stores a whole campaign, replacing any stored version: for creating,
    /// importing and tests. Commands use [`save_campaign_change`].
    pub fn put_campaign(&mut self, c: &Campaign) -> Result<()> {
        let tx = self.campaigns.transaction()?;
        write_campaign(&tx, c)?;
        tx.commit()?;
        Ok(())
    }
    pub fn backup(&self) -> Result<String> {
        let root = self.directory.join("backups");
        std::fs::create_dir_all(&root)?;
        let backup_id = id();
        let directory = root.join(format!(".{backup_id}.partial"));
        std::fs::create_dir(&directory)?;
        let result = (|| -> Result<()> {
            for (name, c) in [
                ("library.db", &self.library),
                ("campaigns.db", &self.campaigns),
            ] {
                c.execute(
                    "VACUUM INTO ?1",
                    [directory.join(name).to_string_lossy().as_ref()],
                )?;
            }
            let snapshot = Connection::open_with_flags(
                directory.join("campaigns.db"),
                rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
            )?;
            copy_backup_assets(&snapshot, &self.directory, &directory)?;
            drop(snapshot);
            let manifest = make_backup_manifest(&directory)?;
            std::fs::write(
                directory.join("assets.complete"),
                serde_json::to_vec(&manifest)?,
            )?;
            std::fs::rename(&directory, root.join(&backup_id))?;
            Ok(())
        })();
        if result.is_err() {
            let _ = std::fs::remove_dir_all(&directory);
        }
        result?;
        Ok(root.join(backup_id).to_string_lossy().into())
    }
    pub fn restore_backup(&mut self, backup_id: &str) -> Result<()> {
        self.restore_backup_with(backup_id, |_| Ok(()))
    }

    /// Run application-specific finalization under the same rollback protection.
    pub fn restore_backup_with(
        &mut self,
        backup_id: &str,
        finalize: impl FnOnce(&mut Connection) -> Result<()>,
    ) -> Result<()> {
        if uuid::Uuid::parse_str(backup_id).is_err() {
            return Err(AppError::new("validation", "Select a generated backup ID"));
        }
        let directory = self.directory.join("backups").join(backup_id);
        let root = self.directory.join("backups").canonicalize()?;
        if !directory.canonicalize()?.starts_with(root) {
            return Err(AppError::new(
                "validation",
                "Backup is outside application data",
            ));
        }
        if directory.join("assets.incomplete").exists() {
            return Err(AppError::new("validation", "Backup has missing assets"));
        }
        verify_backup_manifest(&directory)?;
        let open = |name: &str| -> Result<Connection> {
            let connection = Connection::open_with_flags(
                directory.join(name),
                rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
            )?;
            let version = if name == "campaigns.db" {
                CAMPAIGNS_VERSION
            } else {
                LIBRARY_VERSION
            };
            // Only backups of the current schema: there are no upgrades.
            if connection.query_row("PRAGMA integrity_check", [], |r| r.get::<_, String>(0))?
                != "ok"
                || connection.query_row("PRAGMA user_version", [], |r| r.get::<_, u32>(0))?
                    != version
            {
                return Err(AppError::new(
                    "validation",
                    "Invalid or incompatible backup",
                ));
            }
            Ok(connection)
        };
        let library = open("library.db")?;
        let campaigns = open("campaigns.db")?;
        let player = library.query_row(
            "SELECT value FROM metadata WHERE key='player_id'",
            [],
            |r| r.get::<_, String>(0),
        )?;
        if player != self.player_id {
            return Err(AppError::new(
                "ownership",
                "Restore requires a backup of this player identity",
            ));
        }
        // Verify the table shapes before modifying either live connection.
        check_library(&directory.join("library.db"), &library)
            .map_err(|_| AppError::new("validation", "Invalid or incompatible backup"))?;
        campaigns.prepare("SELECT data FROM campaigns")?;
        // A pre-restore snapshot remains available after success. If live assets
        // are already missing, retain a clearly marked database-only snapshot.
        let rollback = match self.backup() {
            Ok(path) => PathBuf::from(path),
            Err(error) if error.code == "missing_asset" || error.code == "corrupt_asset" => {
                let root = self.directory.join("backups");
                std::fs::create_dir_all(&root)?;
                let path = root.join(id());
                std::fs::create_dir(&path)?;
                std::fs::write(path.join("assets.incomplete"), b"1")?;
                for (name, db) in [
                    ("library.db", &self.library),
                    ("campaigns.db", &self.campaigns),
                ] {
                    db.execute(
                        "VACUUM INTO ?1",
                        [path.join(name).to_string_lossy().as_ref()],
                    )?;
                }
                path
            }
            Err(error) => return Err(error),
        };
        copy_backup_assets(&campaigns, &directory, &self.directory)?;
        fn copy(source: &Connection, destination: &mut Connection) -> Result<()> {
            rusqlite::backup::Backup::new(source, destination)?.run_to_completion(
                100,
                std::time::Duration::from_millis(10),
                None,
            )?;
            Ok(())
        }
        let result = copy(&library, &mut self.library)
            .and_then(|_| copy(&campaigns, &mut self.campaigns))
            .and_then(|_| {
                ensure_portrait_schema(
                    &mut self.campaigns,
                    &self.directory.join("campaigns.db"),
                    &campaigns_schema(),
                )
            })
            .and_then(|_| finalize(&mut self.campaigns));
        if let Err(error) = result {
            for (name, destination) in [
                ("library.db", &mut self.library),
                ("campaigns.db", &mut self.campaigns),
            ] {
                let previous = Connection::open(rollback.join(name))?;
                copy(&previous, destination)?;
            }
            return Err(error);
        }
        Ok(())
    }
}

#[cfg(test)]
mod backup_asset_tests {
    use super::*;
    use sha2::{Digest, Sha256};

    #[test]
    fn finalizer_failure_restores_both_live_databases() {
        let dir = tempfile::tempdir().unwrap();
        let mut store = Store::open(dir.path()).unwrap();
        store
            .library
            .execute("INSERT INTO metadata VALUES ('marker','old')", [])
            .unwrap();
        store
            .campaigns
            .execute_batch("CREATE TABLE marker(value TEXT); INSERT INTO marker VALUES ('old');")
            .unwrap();
        let backup = PathBuf::from(store.backup().unwrap());
        store
            .library
            .execute("UPDATE metadata SET value='live' WHERE key='marker'", [])
            .unwrap();
        store
            .campaigns
            .execute("UPDATE marker SET value='live'", [])
            .unwrap();
        let error = store
            .restore_backup_with(backup.file_name().unwrap().to_str().unwrap(), |db| {
                db.execute("UPDATE marker SET value='partial'", [])?;
                Err(AppError::new("forced", "test finalization failure"))
            })
            .unwrap_err();
        assert_eq!(error.code, "forced");
        assert_eq!(
            store
                .library
                .query_row("SELECT value FROM metadata WHERE key='marker'", [], |r| {
                    r.get::<_, String>(0)
                })
                .unwrap(),
            "live"
        );
        assert_eq!(
            store
                .campaigns
                .query_row("SELECT value FROM marker", [], |r| r.get::<_, String>(0))
                .unwrap(),
            "live"
        );
    }

    #[test]
    fn mixed_databases_are_rejected_before_restore_or_import() {
        let temp = tempfile::tempdir().unwrap();
        let mut store = Store::open(temp.path()).unwrap();
        store
            .campaigns
            .execute_batch("CREATE TABLE marker(value TEXT); INSERT INTO marker VALUES ('first');")
            .unwrap();
        let first = PathBuf::from(store.backup().unwrap());
        store
            .campaigns
            .execute("UPDATE marker SET value='second'", [])
            .unwrap();
        let second = PathBuf::from(store.backup().unwrap());
        std::fs::copy(second.join("campaigns.db"), first.join("campaigns.db")).unwrap();
        let id = first.file_name().unwrap().to_str().unwrap();
        let count = std::fs::read_dir(temp.path().join("backups"))
            .unwrap()
            .count();
        assert!(store.restore_backup(id).is_err());
        assert_eq!(
            store
                .campaigns
                .query_row("SELECT value FROM marker", [], |r| r.get::<_, String>(0))
                .unwrap(),
            "second"
        );
        assert_eq!(
            std::fs::read_dir(temp.path().join("backups"))
                .unwrap()
                .count(),
            count
        );
        let stage = tempfile::tempdir().unwrap();
        assert!(stage_server_backup(&first, stage.path()).is_err());
        assert_eq!(std::fs::read_dir(stage.path()).unwrap().count(), 0);
    }

    #[test]
    fn assets_survive_cleanup_and_corruption_is_rejected() {
        let temp = tempfile::tempdir().unwrap();
        let mut store = Store::open(temp.path()).unwrap();
        store
            .campaigns
            .execute_batch("CREATE TABLE table_assets(hash TEXT, size INTEGER)")
            .unwrap();
        let bytes = b"test image";
        let hash = format!("{:x}", Sha256::digest(bytes));
        store
            .campaigns
            .execute(
                "INSERT INTO table_assets VALUES (?1,?2)",
                params![hash, bytes.len() as i64],
            )
            .unwrap();
        let path = temp.path().join("assets").join(&hash[..2]).join(&hash);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, bytes).unwrap();
        let backup = PathBuf::from(store.backup().unwrap());
        std::fs::remove_file(&path).unwrap();
        let id = backup.file_name().unwrap().to_str().unwrap();
        store.restore_backup(id).unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), bytes);
        assert!(
            std::fs::read_dir(temp.path().join("backups"))
                .unwrap()
                .count()
                >= 2
        );
        std::fs::write(&path, b"corrupt live").unwrap();
        store.restore_backup(id).unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), bytes);
        let legacy = PathBuf::from(store.backup().unwrap());
        std::fs::remove_file(legacy.join("assets.complete")).unwrap();
        std::fs::remove_dir_all(legacy.join("assets")).unwrap();
        let stage = tempfile::tempdir().unwrap();
        stage_server_backup(&legacy, stage.path()).unwrap();
        assert_eq!(
            std::fs::read(stage.path().join("assets").join(&hash[..2]).join(&hash)).unwrap(),
            bytes
        );

        std::fs::write(
            backup.join("assets").join(&hash[..2]).join(&hash),
            b"corrupt",
        )
        .unwrap();
        assert!(store.restore_backup(id).is_err());
        let stage = tempfile::tempdir().unwrap();
        assert!(stage_server_backup(&backup, stage.path()).is_err());
    }
}

#[cfg(test)]
mod portrait_migration_tests {
    use super::*;

    #[test]
    fn restores_pre_portrait_backup_with_portrait_schema() {
        let dir = tempfile::tempdir().unwrap();
        let mut store = Store::open(dir.path()).unwrap();
        store
            .campaigns
            .execute_batch("DROP TABLE trainer_images")
            .unwrap();
        let backup = PathBuf::from(store.backup().unwrap());
        store.campaigns.execute_batch("CREATE TABLE trainer_images(campaign_id TEXT NOT NULL, trainer_id TEXT NOT NULL, version INTEGER NOT NULL, pixels BLOB NOT NULL, PRIMARY KEY(campaign_id,trainer_id));").unwrap();
        store
            .restore_backup(backup.file_name().unwrap().to_str().unwrap())
            .unwrap();
        assert!(store
            .campaigns
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE name='trainer_images')",
                [],
                |r| r.get::<_, bool>(0)
            )
            .unwrap());
    }

    #[test]
    fn adds_images_to_legacy_six_after_snapshot() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("campaigns.db");
        let schema = format!("CREATE TABLE campaigns(id TEXT PRIMARY KEY,data TEXT NOT NULL);
            CREATE TABLE members(campaign_id TEXT NOT NULL,player_id TEXT NOT NULL,credential_hash TEXT NOT NULL,PRIMARY KEY(campaign_id,player_id));
            CREATE TABLE receipts(campaign_id TEXT NOT NULL,id TEXT NOT NULL,actor_id TEXT NOT NULL,PRIMARY KEY(campaign_id,id));
            CREATE TABLE room_tokens(campaign_id TEXT PRIMARY KEY,token TEXT NOT NULL); {CAMPAIGN_TABLES}");
        let db = open_database(&path, CAMPAIGNS_VERSION, &schema).unwrap();
        db.execute_batch("DROP TABLE trainer_images").unwrap();
        drop(db);
        let upgraded = open_database(&path, CAMPAIGNS_VERSION, &schema).unwrap();
        assert!(upgraded
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE name='trainer_images')",
                [],
                |r| r.get::<_, bool>(0)
            )
            .unwrap());
        let backup = std::fs::read_dir(dir.path())
            .unwrap()
            .filter_map(|e| e.ok())
            .find(|e| e.file_name().to_string_lossy().contains("pre-portraits-"))
            .unwrap();
        let old = Connection::open(backup.path()).unwrap();
        assert!(!old
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE name='trainer_images')",
                [],
                |r| r.get::<_, bool>(0)
            )
            .unwrap());
    }
}
