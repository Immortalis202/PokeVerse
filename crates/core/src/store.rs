use crate::{catalog::Catalog, model::*, sync};
use rusqlite::{params, Connection, OptionalExtension};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};

pub struct Store {
    pub library: Connection,
    pub campaigns: Connection,
    pub directory: PathBuf,
    pub player_id: String,
}
/// Library tables and columns added without a schema version, created
/// when missing: when a library opens, and after restoring an older backup.
fn library_tables(library: &Connection) -> Result<()> {
    // Characters of this library that moved into a campaign for good
    // (batch 4d). The rows themselves are kept, read-only.
    library.execute_batch(
        "CREATE TABLE IF NOT EXISTS moved(sheet_id TEXT PRIMARY KEY,campaign_id TEXT NOT NULL,moved_at INTEGER NOT NULL);",
    )?;
    // When each cached campaign view was saved (batch 4g), shown offline as
    // its last update. Older rows read as 0: unknown.
    let timed: bool = library.query_row(
        "SELECT EXISTS(SELECT 1 FROM pragma_table_info('campaign_cache') WHERE name='cached_at')",
        [],
        |r| r.get(0),
    )?;
    if !timed {
        library.execute_batch(
            "ALTER TABLE campaign_cache ADD COLUMN cached_at INTEGER NOT NULL DEFAULT 0;",
        )?;
    }
    Ok(())
}
/// Seconds since the Unix epoch.
fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or_default()
}
/// Newest `campaigns.db` schema: characters, history (5) and the battle
/// with its rollback checkpoints (6) in their own tables.
const CAMPAIGNS_VERSION: u32 = 6;
const LIBRARY_VERSION: u32 = 4;

fn migrate(path: &Path, newest: u32, schema: &str) -> Result<Connection> {
    let mut c = Connection::open(path)?;
    c.busy_timeout(std::time::Duration::from_secs(5))?;
    c.execute_batch("PRAGMA journal_mode=WAL; PRAGMA foreign_keys=ON;")?;
    let version: u32 = c.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    if version > newest {
        return Err(AppError::new(
            "migration",
            "This database needs a newer PokeVerse version",
        ));
    }
    if version == 0 {
        if path.exists()
            && c.query_row(
                "SELECT count(*) FROM sqlite_master WHERE type='table'",
                [],
                |r| r.get::<_, i32>(0),
            )? > 0
        {
            let backup = path.with_extension(format!("pre-migration-{}.db", id()));
            c.execute("VACUUM INTO ?1", [backup.to_string_lossy().as_ref()])?;
        }
        let tx = c.transaction()?;
        tx.execute_batch(schema)?;
        tx.execute_batch("PRAGMA user_version=1;")?;
        tx.commit()?;
    }
    Ok(c)
}
fn migrate_encounters(
    directory: &Path,
    library: &Connection,
    campaigns: &Connection,
) -> Result<()> {
    let encounter_migrated: bool = library.query_row(
        "SELECT EXISTS(SELECT 1 FROM metadata WHERE key='encounters_v1')",
        [],
        |r| r.get(0),
    )?;
    if !encounter_migrated {
        for (name, db) in [("library", &library), ("campaigns", &campaigns)] {
            db.execute(
                "VACUUM INTO ?1",
                [directory
                    .join(format!("{name}-pre-encounters-{}.db", id()))
                    .to_string_lossy()
                    .as_ref()],
            )?;
        }
        library.execute_batch("BEGIN IMMEDIATE; CREATE TABLE encounter_drafts(id TEXT PRIMARY KEY,data TEXT NOT NULL); CREATE TABLE campaign_cache(id TEXT PRIMARY KEY,data TEXT NOT NULL); INSERT INTO metadata VALUES ('encounters_v1','1'); PRAGMA user_version=3; COMMIT;")?;
    }
    library.execute_batch(
        "CREATE TABLE IF NOT EXISTS campaign_cache(id TEXT PRIMARY KEY,data TEXT NOT NULL);",
    )?;
    let teams: bool = library.query_row(
        "SELECT EXISTS(SELECT 1 FROM metadata WHERE key='teams_v1')",
        [],
        |r| r.get(0),
    )?;
    if !teams {
        for (name, db) in [("library", library), ("campaigns", campaigns)] {
            db.execute(
                "VACUUM INTO ?1",
                [directory
                    .join(format!("{name}-pre-teams-{}.db", id()))
                    .to_string_lossy()
                    .as_ref()],
            )?;
        }
        let tx = library.unchecked_transaction()?;
        tx.execute("INSERT INTO metadata VALUES ('teams_v1','1')", [])?;
        tx.execute_batch("PRAGMA user_version=4;")?;
        tx.commit()?;
    }
    library.execute_batch("PRAGMA user_version=4;")?;
    let version: u32 = campaigns.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    if version < 4 {
        campaigns.execute_batch("PRAGMA user_version=4;")?;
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

/// Schema 5: each campaign's characters and history leave its JSON row for
/// their own tables. Schema 6: so do its battle and rollback checkpoints.
/// Runs once, after a backup of the database.
fn split_campaigns(directory: &Path, campaigns: &Connection) -> Result<()> {
    let version: u32 = campaigns.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    if version >= CAMPAIGNS_VERSION {
        return Ok(());
    }
    let stored: i64 = campaigns.query_row("SELECT count(*) FROM campaigns", [], |r| r.get(0))?;
    if stored > 0 {
        let name = if version < 5 { "split" } else { "battles" };
        campaigns.execute(
            "VACUUM INTO ?1",
            [directory
                .join(format!("campaigns-pre-{name}-{}.db", id()))
                .to_string_lossy()
                .as_ref()],
        )?;
    }
    let rows = {
        let mut q = campaigns.prepare("SELECT data FROM campaigns")?;
        let rows = q
            .query_map([], |r| r.get::<_, String>(0))?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        rows
    };
    let tx = campaigns.unchecked_transaction()?;
    tx.execute_batch(CAMPAIGN_TABLES)?;
    for text in rows {
        // Before schema 5 a row is the whole campaign; in schema 5 its
        // characters and history are already in their tables, and the row
        // still holds the battle.
        let campaign = if version < 5 {
            serde_json::from_str(&text)?
        } else {
            read_campaign(&tx, &text)?
        };
        write_campaign(&tx, &campaign)?;
    }
    tx.execute_batch(&format!("PRAGMA user_version={CAMPAIGNS_VERSION};"))?;
    tx.commit()?;
    Ok(())
}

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
    // A schema 5 row (read once while migrating) still holds its battle.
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
impl Store {
    #[cfg(any(test, feature = "test-support"))]
    pub fn open(directory: &Path) -> Result<Self> {
        Self::open_with_catalog(directory, &Catalog::bundled()?)
    }
    pub fn open_with_catalog(directory: &Path, cat: &Catalog) -> Result<Self> {
        std::fs::create_dir_all(directory)?;
        let library = migrate(&directory.join("library.db"), LIBRARY_VERSION, "
            CREATE TABLE metadata(key TEXT PRIMARY KEY,value TEXT NOT NULL);
            CREATE TABLE sheets(id TEXT PRIMARY KEY,data TEXT NOT NULL);
            CREATE TABLE history(id TEXT PRIMARY KEY,data TEXT NOT NULL);
            CREATE TABLE membership(sheet_id TEXT PRIMARY KEY,campaign_id TEXT NOT NULL,baseline TEXT NOT NULL);
            CREATE TABLE receipts(id TEXT PRIMARY KEY,data TEXT NOT NULL);
            CREATE TABLE credentials(campaign_id TEXT PRIMARY KEY,credential TEXT NOT NULL);
        ")?;
        let campaigns = migrate(&directory.join("campaigns.db"), CAMPAIGNS_VERSION, "
            CREATE TABLE campaigns(id TEXT PRIMARY KEY,data TEXT NOT NULL);
            CREATE TABLE members(campaign_id TEXT NOT NULL,player_id TEXT NOT NULL,credential_hash TEXT NOT NULL,PRIMARY KEY(campaign_id,player_id));
            CREATE TABLE receipts(campaign_id TEXT NOT NULL,id TEXT NOT NULL,actor_id TEXT NOT NULL,PRIMARY KEY(campaign_id,id));
            CREATE TABLE room_tokens(campaign_id TEXT PRIMARY KEY,token TEXT NOT NULL);
        ")?;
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
        library.execute_batch(
            "CREATE TABLE IF NOT EXISTS workflow_drafts(id TEXT PRIMARY KEY,data TEXT NOT NULL);",
        )?;
        let migrated: bool = library.query_row(
            "SELECT EXISTS(SELECT 1 FROM metadata WHERE key='workflow_v1')",
            [],
            |r| r.get(0),
        )?;
        if !migrated {
            for (name, c) in [("library", &library), ("campaigns", &campaigns)] {
                let file = directory.join(format!("{name}-pre-workflow-{}.db", id()));
                c.execute("VACUUM INTO ?1", [file.to_string_lossy().as_ref()])?;
            }
            let rows = {
                let mut q = library.prepare("SELECT id,data FROM sheets")?;
                let rows = q
                    .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?
                    .collect::<std::result::Result<Vec<_>, _>>()?;
                rows
            };
            library.execute_batch("BEGIN IMMEDIATE")?;
            for (key, text) in rows {
                let mut s: Sheet = serde_json::from_str(&text)?;
                if s.workflow.is_none() {
                    s.workflow = Some(crate::creation::build(&s, cat));
                    let history=Progression {id:id(),sheet_id:s.id.clone(),revision:s.revision,description:format!("Workflow migration: legacy XP {} converted 1:1 to Training Points; sheet requires review",s.xp),xp_cost:0,before:serde_json::from_str(&text)?,after:s.clone()};
                    library.execute(
                        "INSERT INTO history VALUES (?1,?2)",
                        params![history.id, serde_json::to_string(&history)?],
                    )?;
                }
                library.execute(
                    "UPDATE sheets SET data=?2 WHERE id=?1",
                    params![key, serde_json::to_string(&s)?],
                )?;
            }
            let old_campaigns = {
                let mut q = campaigns.prepare("SELECT id,data FROM campaigns")?;
                let rows = q
                    .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?
                    .collect::<std::result::Result<Vec<_>, _>>()?;
                rows
            };
            for (key, text) in old_campaigns {
                let mut campaign: Campaign = serde_json::from_str(&text)?;
                // Currency migration does not adopt a new rules/habitat catalog.
                // The appointed GM explicitly accepts that change in the room.
                for s in campaign.sheets.values_mut() {
                    if s.workflow.is_none() {
                        s.workflow = Some(crate::creation::build(s, cat));
                    }
                }
                campaign.proposals.clear();
                campaign.battle_undo.clear();
                campaigns.execute(
                    "UPDATE campaigns SET data=?2 WHERE id=?1",
                    params![key, serde_json::to_string(&campaign)?],
                )?;
            }
            library.execute(
                "INSERT INTO metadata VALUES ('workflow_v1','xp-to-tp-1:1')",
                [],
            )?;
            library.execute_batch("COMMIT")?;
            library.execute_batch("PRAGMA user_version=2;")?;
            campaigns.execute_batch("PRAGMA user_version=2;")?;
        }
        migrate_encounters(directory, &library, &campaigns)?;
        split_campaigns(directory, &campaigns)?;
        // Tables added within schema 5 (all IF NOT EXISTS).
        campaigns.execute_batch(CAMPAIGN_TABLES)?;
        library_tables(&library)?;
        Ok(Self {
            library,
            campaigns,
            directory: directory.into(),
            player_id,
        })
    }
    pub fn library(&self) -> Result<Library> {
        fn rows<T: serde::de::DeserializeOwned>(c: &Connection, table: &str) -> Result<Vec<T>> {
            let mut q = c.prepare(&format!("SELECT data FROM {table} ORDER BY rowid"))?;
            let values = q
                .query_map([], |r| r.get::<_, String>(0))?
                .collect::<std::result::Result<Vec<_>, _>>()?;
            values
                .into_iter()
                .map(|v| Ok(serde_json::from_str(&v)?))
                .collect()
        }
        Ok(Library {
            player_id: self.player_id.clone(),
            sheets: rows(&self.library, "sheets")?,
            history: rows(&self.library, "history")?,
        })
    }
    /// Each library character's status: its campaign membership, whether
    /// it changed since that campaign last saw it (ignoring revisions), and
    /// whether it has moved into a campaign for good.
    pub fn local_characters(&self) -> Result<Vec<LocalCharacter>> {
        let mut query = self.library.prepare(
            "SELECT s.id,s.data,m.campaign_id,m.baseline,v.campaign_id FROM sheets s
             LEFT JOIN membership m ON m.sheet_id=s.id
             LEFT JOIN moved v ON v.sheet_id=s.id ORDER BY s.rowid",
        )?;
        let rows = query
            .query_map([], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, Option<String>>(2)?,
                    r.get::<_, Option<String>>(3)?,
                    r.get::<_, Option<String>>(4)?,
                ))
            })?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        let content = |text: &str| -> Result<serde_json::Value> {
            let mut value: serde_json::Value = serde_json::from_str(text)?;
            if let Some(map) = value.as_object_mut() {
                map.remove("revision");
            }
            Ok(value)
        };
        rows.into_iter()
            .map(|(sheet_id, data, campaign_id, baseline, moved_to)| {
                let changed = match &baseline {
                    Some(baseline) => content(&data)? != content(baseline)?,
                    None => false,
                };
                Ok(LocalCharacter {
                    sheet_id,
                    campaign_id,
                    changed,
                    moved_to,
                })
            })
            .collect()
    }
    /// Records library characters as moved into `campaign_id` for good. The
    /// characters stay in the library as read-only copies.
    pub fn mark_moved(&mut self, campaign_id: &str, ids: &[String]) -> Result<()> {
        let at = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs() as i64)
            .unwrap_or_default();
        let tx = self.library.transaction()?;
        for id in ids {
            let known: bool = tx.query_row(
                "SELECT EXISTS(SELECT 1 FROM sheets WHERE id=?1)",
                [id],
                |r| r.get(0),
            )?;
            if !known {
                return Err(AppError::new("missing", "Unknown library character"));
            }
            tx.execute(
                "INSERT INTO moved VALUES (?1,?2,?3) ON CONFLICT(sheet_id) DO UPDATE SET campaign_id=excluded.campaign_id,moved_at=excluded.moved_at",
                params![id, campaign_id, at],
            )?;
        }
        tx.commit()?;
        Ok(())
    }
    pub fn sheet(&self, sheet_id: &str) -> Result<Option<Sheet>> {
        self.library
            .query_row("SELECT data FROM sheets WHERE id=?1", [sheet_id], |r| {
                r.get::<_, String>(0)
            })
            .optional()?
            .map(|s| serde_json::from_str(&s).map_err(Into::into))
            .transpose()
    }
    /// Reorders the complete active local roster atomically, with optimistic revisions.
    pub fn reorder_squad(&mut self, trainer_id: &str, ordered: &[(String, u32)]) -> Result<()> {
        let player_id = self.player_id.clone();
        let tx = self
            .library
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        let sheets: Vec<Sheet> = {
            let mut query = tx.prepare("SELECT data FROM sheets")?;
            let texts = query
                .query_map([], |r| r.get::<_, String>(0))?
                .collect::<std::result::Result<Vec<_>, _>>()?;
            texts
                .into_iter()
                .map(|text| serde_json::from_str(&text).map_err(Into::into))
                .collect::<Result<_>>()?
        };
        let trainer = sheets
            .iter()
            .find(|s| s.id == trainer_id)
            .ok_or_else(|| AppError::new("missing", "Unknown trainer"))?;
        if trainer.kind != "trainer" || trainer.archived || trainer.owner_id != player_id {
            return Err(AppError::new("ownership", "Select an active local trainer"));
        }
        let roster: BTreeMap<_, _> = sheets
            .iter()
            .filter(|s| {
                s.kind == "pokemon" && !s.archived && s.trainer_id.as_deref() == Some(trainer_id)
            })
            .map(|s| (s.id.as_str(), s))
            .collect();
        let mut seen = std::collections::BTreeSet::new();
        if ordered.len() != roster.len() {
            return Err(AppError::new(
                "stale",
                "Squad changed; reload before reordering",
            ));
        }
        for (id, revision) in ordered {
            let sheet = roster
                .get(id.as_str())
                .ok_or_else(|| AppError::new("stale", "Squad changed; reload before reordering"))?;
            if !seen.insert(id) || sheet.owner_id != player_id || sheet.revision != *revision {
                return Err(AppError::new(
                    "stale",
                    "Squad changed; reload before reordering",
                ));
            }
        }
        for (index, (id, _)) in ordered.iter().enumerate() {
            let order =
                i32::try_from(index).map_err(|_| AppError::new("limit", "Squad too large"))?;
            let sheet = roster[id.as_str()];
            if sheet.squad_order != order {
                let mut next = sheet.clone();
                next.squad_order = order;
                next.revision = next
                    .revision
                    .checked_add(1)
                    .ok_or_else(|| AppError::new("limit", "Revision exhausted"))?;
                tx.execute(
                    "UPDATE sheets SET data=?2 WHERE id=?1",
                    params![id, serde_json::to_string(&next)?],
                )?;
            }
        }
        tx.commit()?;
        Ok(())
    }
    fn append_new_pokemon(&self, sheet: &mut Sheet) -> Result<()> {
        if sheet.kind == "pokemon" {
            sheet.squad_order = self
                .library()?
                .sheets
                .iter()
                .filter(|s| s.kind == "pokemon" && !s.archived && s.trainer_id == sheet.trainer_id)
                .map(|s| s.squad_order)
                .max()
                .unwrap_or(-1)
                .checked_add(1)
                .ok_or_else(|| AppError::new("limit", "Squad order exhausted"))?;
        }
        Ok(())
    }
    pub fn preview_workflow(
        &self,
        request: &WorkflowRequest,
        catalog: &Catalog,
    ) -> Result<WorkflowPreview> {
        if request.sheet.owner_id != self.player_id {
            return Err(AppError::new(
                "ownership",
                "Draft must belong to this player",
            ));
        }
        let old = self.sheet(&request.sheet.id)?;
        let trainer = request
            .sheet
            .trainer_id
            .as_ref()
            .map(|id| self.sheet(id))
            .transpose()?
            .flatten();
        Ok(crate::creation::preview(
            old.as_ref(),
            trainer.as_ref(),
            request,
            catalog,
        ))
    }
    /// Legacy (before batch 4d): the app no longer has local drafts or
    /// local writes. This and the local writes below remain to build old
    /// libraries in tests of the final-changes path, and go with Sync at the
    /// batch 6 cutover.
    pub fn workflow_drafts(&self) -> Result<Vec<WorkflowRequest>> {
        let mut q = self
            .library
            .prepare("SELECT data FROM workflow_drafts ORDER BY rowid DESC")?;
        let texts = q
            .query_map([], |r| r.get::<_, String>(0))?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        texts
            .into_iter()
            .map(|t| serde_json::from_str(&t).map_err(Into::into))
            .collect()
    }
    pub fn save_workflow_draft(&mut self, request: &WorkflowRequest) -> Result<()> {
        if request.sheet.owner_id != self.player_id || request.operation_id.is_empty() {
            return Err(AppError::new("ownership", "Invalid draft owner or ID"));
        }
        let text = serde_json::to_string(request)?;
        if text.len() > 500_000 {
            return Err(AppError::new("limit", "Draft exceeds 500 KB"));
        }
        self.library.execute("INSERT INTO workflow_drafts VALUES (?1,?2) ON CONFLICT(id) DO UPDATE SET data=excluded.data",params![request.operation_id,text])?;
        Ok(())
    }
    pub fn commit_workflow(
        &mut self,
        request: &WorkflowRequest,
        catalog: &Catalog,
    ) -> Result<Sheet> {
        if let Some(text) = self
            .library
            .query_row(
                "SELECT data FROM receipts WHERE id=?1",
                [&request.operation_id],
                |r| r.get::<_, String>(0),
            )
            .optional()?
        {
            return Ok(serde_json::from_str(&text)?);
        }
        if request.sheet.owner_id != self.player_id {
            return Err(AppError::new(
                "ownership",
                "Personal character must belong to this player",
            ));
        }
        let old = self.sheet(&request.sheet.id)?;
        let trainer = request
            .sheet
            .trainer_id
            .as_ref()
            .map(|id| self.sheet(id))
            .transpose()?
            .flatten();
        let mut next =
            crate::creation::apply(old.as_ref(), trainer.as_ref(), request, catalog, None)?;
        if old.is_none() {
            self.append_new_pokemon(&mut next)?;
        }
        catalog.validate(&next)?;
        let history = Progression {
            id: request.operation_id.clone(),
            sheet_id: next.id.clone(),
            revision: next.revision,
            description: format!("{}: {}", request.kind, request.reason),
            xp_cost: old
                .as_ref()
                .and_then(|s| s.workflow.as_ref())
                .map_or(0, |b| b.training_points)
                - next.workflow.as_ref().map_or(0, |b| b.training_points),
            before: old.unwrap_or_else(|| next.clone()),
            after: next.clone(),
        };
        let text = serde_json::to_string(&next)?;
        let tx = self.library.transaction()?;
        tx.execute(
            "INSERT INTO sheets VALUES (?1,?2) ON CONFLICT(id) DO UPDATE SET data=excluded.data",
            params![next.id, text],
        )?;
        tx.execute(
            "INSERT INTO history VALUES (?1,?2)",
            params![history.id, serde_json::to_string(&history)?],
        )?;
        tx.execute(
            "INSERT INTO receipts VALUES (?1,?2)",
            params![request.operation_id, text],
        )?;
        tx.execute(
            "DELETE FROM workflow_drafts WHERE id=?1",
            [&request.operation_id],
        )?;
        tx.commit()?;
        Ok(next)
    }
    pub fn save(&mut self, request: SaveRequest, catalog: &Catalog) -> Result<Sheet> {
        if let Some(text) = self
            .library
            .query_row(
                "SELECT data FROM receipts WHERE id=?1",
                [&request.operation_id],
                |r| r.get::<_, String>(0),
            )
            .optional()?
        {
            return Ok(serde_json::from_str(&text)?);
        }
        if request.operation_id.is_empty()
            || request.description.trim().is_empty()
            || request.xp_cost < 0
        {
            return Err(AppError::new(
                "validation",
                "Operation ID, description, and nonnegative cost required",
            ));
        }
        let mut next = request.sheet;
        if next.owner_id != self.player_id {
            return Err(AppError::new(
                "ownership",
                "Personal sheets must belong to this player",
            ));
        }
        let before = self.sheet(&next.id)?;
        if let Some(old) = before.as_ref().filter(|s| s.workflow.is_some()) {
            if crate::creation::fingerprint(old)? != crate::creation::fingerprint(&next)?
                || old.hp != next.hp
                || old.conditions != next.conditions
                || old.workflow.as_ref().map(|b| b.will) != next.workflow.as_ref().map(|b| b.will)
            {
                return Err(AppError::new(
                    "workflow_required",
                    "Use a creation/progression operation for mechanical changes",
                ));
            }
        } else if next.workflow.is_some() {
            if let Some(b) = next.workflow.as_mut() {
                b.status = "review".into();
                b.ledger.clear();
            }
        }
        if before.as_ref().map_or(0, |s| s.revision) != request.expected_revision {
            return Err(AppError::new(
                "stale",
                "Sheet changed; reload before saving",
            ));
        }
        if let Some(old) = &before {
            if old.kind != next.kind || old.owner_id != next.owner_id {
                return Err(AppError::new(
                    "ownership",
                    "Sheet kind and owner are immutable",
                ));
            }
            if request.xp_cost > old.xp {
                return Err(AppError::new("validation", "Not enough XP"));
            }
            if request.xp_cost > 0 {
                next.xp = old.xp - request.xp_cost;
            }
        } else if request.xp_cost > 0 {
            return Err(AppError::new("validation", "New sheets cannot spend XP"));
        }
        if before.is_none() {
            self.append_new_pokemon(&mut next)?;
        }
        next.revision = request
            .expected_revision
            .checked_add(1)
            .ok_or_else(|| AppError::new("limit", "Revision exhausted"))?;
        catalog.validate(&next)?;
        if next.kind == "pokemon" {
            let trainer = self
                .sheet(next.trainer_id.as_deref().unwrap_or_default())?
                .ok_or_else(|| AppError::new("validation", "Select a trainer first"))?;
            if trainer.kind != "trainer" || trainer.archived {
                return Err(AppError::new("validation", "Trainer must be active"));
            }
        }
        let text = serde_json::to_string(&next)?;
        let tx = self.library.transaction()?;
        tx.execute(
            "INSERT INTO sheets VALUES (?1,?2) ON CONFLICT(id) DO UPDATE SET data=excluded.data",
            params![next.id, text],
        )?;
        let history = Progression {
            id: request.operation_id.clone(),
            sheet_id: next.id.clone(),
            revision: next.revision,
            description: request.description,
            xp_cost: request.xp_cost,
            before: before.unwrap_or_else(|| next.clone()),
            after: next.clone(),
        };
        tx.execute(
            "INSERT INTO history VALUES (?1,?2)",
            params![history.id, serde_json::to_string(&history)?],
        )?;
        tx.execute(
            "INSERT INTO receipts VALUES (?1,?2)",
            params![request.operation_id, text],
        )?;
        tx.commit()?;
        Ok(next)
    }
    pub fn sync_payload(
        &self,
        ids: &[String],
        campaign_id: &str,
        resolutions: BTreeMap<String, String>,
    ) -> Result<Vec<SyncSheet>> {
        let linked = self.linked_point_ids(ids, campaign_id, None)?;
        let mut out = vec![];
        for key in &linked {
            let sheet = self
                .sheet(key)?
                .ok_or_else(|| AppError::new("missing", "Unknown personal sheet"))?;
            let membership = self
                .library
                .query_row(
                    "SELECT campaign_id,baseline FROM membership WHERE sheet_id=?1",
                    [key],
                    |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)),
                )
                .optional()?;
            let baseline = if let Some((campaign, text)) = membership {
                if campaign != campaign_id {
                    return Err(AppError::new(
                        "membership",
                        "Duplicate this character to join a different campaign",
                    ));
                }
                Some(serde_json::from_str(&text)?)
            } else {
                None
            };
            out.push(SyncSheet {
                sheet,
                baseline,
                resolutions: resolutions.clone(),
            });
        }
        Ok(out)
    }
    /// Legacy (before batch 4d): the app now marks characters moved
    /// (`mark_moved`) instead of pulling campaign outcomes. Kept for tests of
    /// the final-changes path until the batch 6 cutover.
    pub fn accept_campaign(
        &mut self,
        campaign: &Campaign,
        ids: &[String],
        resolutions: &BTreeMap<String, String>,
        catalog: &Catalog,
    ) -> Result<()> {
        let linked = self.linked_point_ids(ids, &campaign.id, Some(campaign))?;
        let mut changes = vec![];
        for key in &linked {
            let Some(remote) = campaign
                .sheets
                .get(key)
                .filter(|s| s.owner_id == self.player_id)
            else {
                continue;
            };
            let existing = self.sheet(key)?;
            if existing.is_none() {
                catalog.validate(remote)?;
                changes.push((remote.clone(), remote.clone(), remote.clone()));
                continue;
            }
            let local = existing.unwrap();
            let membership = self
                .library
                .query_row(
                    "SELECT campaign_id,baseline FROM membership WHERE sheet_id=?1",
                    [key],
                    |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)),
                )
                .optional()?;
            let mut next = if let Some((cid, text)) = membership {
                if cid != campaign.id {
                    return Err(AppError::new(
                        "membership",
                        "Character belongs to another campaign",
                    ));
                }
                sync::merge(&serde_json::from_str(&text)?, &local, remote, resolutions)?
            } else {
                remote.clone()
            };
            catalog.validate(&next)?;
            next.revision = local.revision + 1;
            changes.push((next, remote.clone(), local));
        }
        let mut reconciled = campaign.sheets.clone();
        for (next, _, _) in &changes {
            reconciled.insert(next.id.clone(), next.clone());
        }
        if crate::points::has_transfers(reconciled.values()) {
            let changed_ids = changes
                .iter()
                .map(|(next, _, _)| next.id.clone())
                .collect::<Vec<_>>();
            crate::points::verify_batch(&campaign.sheets, &reconciled, &changed_ids, catalog)
                .map_err(|e| AppError {
                    code: "conflict".into(),
                    message: format!("Reconcile the complete linked progression chain: {}. Choose campaign values or request a reviewed rebuild", e.message),
                    conflicts: vec!["/progression".into()],
                })?;
        }
        let tx = self.library.transaction()?;
        for (next, remote, before) in changes {
            let history = Progression {
                id: id(),
                sheet_id: next.id.clone(),
                revision: next.revision,
                description: format!("Reconciled campaign {}", campaign.name),
                xp_cost: 0,
                before,
                after: next.clone(),
            };
            tx.execute(
                "INSERT INTO sheets VALUES (?1,?2) ON CONFLICT(id) DO UPDATE SET data=excluded.data",
                params![next.id, serde_json::to_string(&next)?],
            )?;
            tx.execute("INSERT INTO membership VALUES (?1,?2,?3) ON CONFLICT(sheet_id) DO UPDATE SET baseline=excluded.baseline",params![next.id,campaign.id,serde_json::to_string(&remote)?])?;
            tx.execute(
                "INSERT INTO history VALUES (?1,?2)",
                params![history.id, serde_json::to_string(&history)?],
            )?;
            if let Some(build) = &remote.workflow {
                for record in &build.ledger {
                    tx.execute("DELETE FROM workflow_drafts WHERE id=?1", [&record.id])?;
                }
            }
        }
        tx.execute("INSERT INTO campaign_cache(id,data,cached_at) VALUES (?1,?2,?3) ON CONFLICT(id) DO UPDATE SET data=excluded.data,cached_at=excluded.cached_at",params![campaign.id,serde_json::to_string(campaign)?,now()])?;
        tx.commit()?;
        Ok(())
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
    pub fn cache_campaign(&self, c: &Campaign) -> Result<()> {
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
        self.library.execute("INSERT INTO campaign_cache(id,data,cached_at) VALUES (?1,?2,?3) ON CONFLICT(id) DO UPDATE SET data=excluded.data,cached_at=excluded.cached_at",params![c.id,serde_json::to_string(c)?,now()])?;
        Ok(())
    }
    /// When each cached campaign view was saved, in seconds since the Unix
    /// epoch (0 when unknown): what offline views show as their last update.
    pub fn cache_times(&self) -> Result<BTreeMap<String, i64>> {
        let mut query = self
            .library
            .prepare("SELECT id,cached_at FROM campaign_cache")?;
        let times = query
            .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)))?
            .collect::<std::result::Result<_, _>>()?;
        Ok(times)
    }
    pub fn available_campaigns(&self) -> Result<Vec<Campaign>> {
        let mut all: BTreeMap<String, Campaign> = BTreeMap::new();
        let mut query = self.library.prepare("SELECT data FROM campaign_cache")?;
        for text in query.query_map([], |r| r.get::<_, String>(0))? {
            let c: Campaign = serde_json::from_str(&text?)?;
            all.insert(c.id.clone(), c);
        }
        for c in self.campaigns()? {
            all.insert(c.id.clone(), c);
        }
        Ok(all.into_values().collect())
    }
    /// A campaign this install hosted, as a file a server can import.
    /// Cached copies of joined campaigns are filtered views and cannot be
    /// exported.
    pub fn export_hosted_campaign(&self, id: &str) -> Result<String> {
        let campaign = self
            .campaign(id)?
            .filter(|c| c.host_id() == self.player_id)
            .ok_or_else(|| {
                AppError::new(
                    "missing",
                    "Only campaigns hosted on this computer can be exported",
                )
            })?;
        crate::transfer::export(&campaign)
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
        let directory = self.directory.join("backups").join(id());
        std::fs::create_dir_all(&directory)?;
        for (name, c) in [
            ("library.db", &self.library),
            ("campaigns.db", &self.campaigns),
        ] {
            c.execute(
                "VACUUM INTO ?1",
                [directory.join(name).to_string_lossy().as_ref()],
            )?;
        }
        Ok(directory.to_string_lossy().into())
    }
    pub fn restore_backup(&mut self, backup_id: &str) -> Result<()> {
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
        let open = |name: &str| -> Result<Connection> {
            let connection = Connection::open_with_flags(
                directory.join(name),
                rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
            )?;
            let newest = if name == "campaigns.db" {
                CAMPAIGNS_VERSION
            } else {
                LIBRARY_VERSION
            };
            if connection.query_row("PRAGMA integrity_check", [], |r| r.get::<_, String>(0))?
                != "ok"
                || !(2..=newest).contains(&connection.query_row(
                    "PRAGMA user_version",
                    [],
                    |r| r.get::<_, u32>(0),
                )?)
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
        library.prepare("SELECT data FROM sheets")?;
        campaigns.prepare("SELECT data FROM campaigns")?;
        let rollback = self.backup()?;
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
            .and_then(|_| migrate_encounters(&self.directory, &self.library, &self.campaigns))
            .and_then(|_| split_campaigns(&self.directory, &self.campaigns))
            .and_then(|_| {
                self.campaigns
                    .execute_batch(CAMPAIGN_TABLES)
                    .map_err(AppError::from)
            })
            .and_then(|_| library_tables(&self.library));
        if let Err(error) = result {
            for (name, destination) in [
                ("library.db", &mut self.library),
                ("campaigns.db", &mut self.campaigns),
            ] {
                let previous = Connection::open(std::path::Path::new(&rollback).join(name))?;
                copy(&previous, destination)?;
            }
            return Err(error);
        }
        Ok(())
    }
    pub fn import_library(&mut self, text: &str, catalog: &Catalog) -> Result<()> {
        #[derive(serde::Deserialize)]
        struct Export {
            version: u32,
            library: Library,
        }
        let export: Export = serde_json::from_str(text)?;
        if export.version != 1 {
            return Err(AppError::new("version", "Unsupported export version"));
        }
        let mut imported = export.library.sheets;
        let imported_history = export.library.history;
        let remap: BTreeMap<_, _> = imported.iter().map(|s| (s.id.clone(), id())).collect();
        for sheet in &mut imported {
            sheet.id = remap[&sheet.id].clone();
            sheet.owner_id = self.player_id.clone();
            sheet.revision = 1;
            if sheet.workflow.is_none() {
                sheet.workflow = Some(crate::creation::build(sheet, catalog));
            }
            if let Some(b) = sheet.workflow.as_mut() {
                b.status = "review".into();
                b.origin = "legacy".into();
                b.ledger.clear();
            }
            if let Some(t) = &sheet.trainer_id {
                sheet.trainer_id = Some(
                    remap
                        .get(t)
                        .ok_or_else(|| {
                            AppError::new("validation", "Export is missing a Pokémon's trainer")
                        })?
                        .clone(),
                );
            }
            catalog.validate(sheet)?;
        }
        for sheet in &imported {
            if sheet.kind == "pokemon"
                && !imported
                    .iter()
                    .any(|t| Some(&t.id) == sheet.trainer_id.as_ref() && t.kind == "trainer")
            {
                return Err(AppError::new("validation", "Invalid trainer relationship"));
            }
        }
        let tx = self.library.transaction()?;
        for sheet in imported {
            tx.execute(
                "INSERT INTO sheets VALUES (?1,?2)",
                params![sheet.id, serde_json::to_string(&sheet)?],
            )?;
        }
        for mut history in imported_history {
            let Some(key) = remap.get(&history.sheet_id) else {
                continue;
            };
            history.id = id();
            history.sheet_id = key.clone();
            history.description = format!("Imported history: {}", history.description);
            for sheet in [&mut history.before, &mut history.after] {
                sheet.id = key.clone();
                sheet.owner_id = self.player_id.clone();
                sheet.trainer_id = sheet
                    .trainer_id
                    .as_ref()
                    .and_then(|t| remap.get(t).cloned());
            }
            tx.execute(
                "INSERT INTO history VALUES (?1,?2)",
                params![history.id, serde_json::to_string(&history)?],
            )?;
        }
        tx.commit()?;
        Ok(())
    }
}

#[cfg(test)]
mod squad_order_tests {
    use super::*;

    fn fixture() -> (tempfile::TempDir, Store) {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(dir.path()).unwrap();
        for (id, kind, archived, order) in [
            ("t", "trainer", false, 0),
            ("a", "pokemon", false, 0),
            ("b", "pokemon", false, 1),
            ("old", "pokemon", true, 9),
        ] {
            let sheet: Sheet = serde_json::from_value(serde_json::json!({
                "id": id, "owner_id": store.player_id, "revision": 1, "kind": kind,
                "name": id, "trainer_id": "t", "species_id": null, "rank": "Starter",
                "nature": "Hardy", "ability": "", "stats": {}, "skills": {}, "moves": [],
                "hp": 1, "max_hp": 1, "xp": 0, "inventory": {}, "notes": "",
                "archived": archived, "squad_order": order, "conditions": []
            }))
            .unwrap();
            store
                .library
                .execute(
                    "INSERT INTO sheets VALUES (?1,?2)",
                    params![id, serde_json::to_string(&sheet).unwrap()],
                )
                .unwrap();
        }
        (dir, store)
    }

    #[test]
    fn reorder_changes_only_order_and_revision_and_supports_noop() {
        let (_dir, mut store) = fixture();
        let before = store.sheet("a").unwrap().unwrap();
        store
            .reorder_squad("t", &[("b".into(), 1), ("a".into(), 1)])
            .unwrap();
        let mut expected = before;
        expected.squad_order = 1;
        expected.revision = 2;
        assert_eq!(store.sheet("a").unwrap().unwrap(), expected);
        assert_eq!(store.sheet("old").unwrap().unwrap().revision, 1);
        store
            .reorder_squad("t", &[("b".into(), 2), ("a".into(), 2)])
            .unwrap();
        assert_eq!(store.sheet("a").unwrap().unwrap().revision, 2);
    }

    #[test]
    fn invalid_roster_or_revision_is_atomic() {
        let (_dir, mut store) = fixture();
        let before = serde_json::to_string(&store.library().unwrap()).unwrap();
        for order in [
            vec![("b".into(), 1), ("a".into(), 0)],
            vec![("a".into(), 1), ("a".into(), 1)],
            vec![("a".into(), 1)],
            vec![("old".into(), 1), ("a".into(), 1)],
        ] {
            assert!(store.reorder_squad("t", &order).is_err());
            assert_eq!(
                serde_json::to_string(&store.library().unwrap()).unwrap(),
                before
            );
        }
        assert!(store.reorder_squad("missing", &[]).is_err());
        assert!(store.reorder_squad("a", &[]).is_err());
    }

    #[test]
    fn later_failure_rolls_back_earlier_updates() {
        let (_dir, mut store) = fixture();
        let mut exhausted = store.sheet("a").unwrap().unwrap();
        exhausted.revision = u32::MAX;
        store
            .library
            .execute(
                "UPDATE sheets SET data=?2 WHERE id=?1",
                params![exhausted.id, serde_json::to_string(&exhausted).unwrap()],
            )
            .unwrap();
        assert!(store
            .reorder_squad("t", &[("b".into(), 1), ("a".into(), u32::MAX)])
            .is_err());
        let unchanged = store.sheet("b").unwrap().unwrap();
        assert_eq!(unchanged.revision, 1);
        assert_eq!(unchanged.squad_order, 1);
    }

    #[test]
    fn new_pokemon_appends_after_active_roster() {
        let (_dir, store) = fixture();
        let mut next = store.sheet("a").unwrap().unwrap();
        next.id = "new".into();
        store.append_new_pokemon(&mut next).unwrap();
        assert_eq!(next.squad_order, 2);
    }
}
