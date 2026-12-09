//! Server-side accounts: people, the devices that prove they are them, linked
//! sign-in identities, server administrators and the administration log.
//!
//! These tables live in the server's `campaigns.db`, so enrolling a member can
//! create the account, device and membership in one transaction, and existing
//! backups include them. Desktop LAN hosting never creates them.
//!
//! A person's `player_id` stays their identity everywhere in the engine
//! (sheet ownership, GM checks, privacy); an account only lets several devices
//! prove they own it.
use pokeverse_core::model::*;
use rusqlite::{params, Connection, OptionalExtension};

/// Current server schema. Each upgrade step runs once, recorded in `server_meta`.
pub const SCHEMA_VERSION: u32 = 1;
/// Actor recorded for administration done with the command-line tool.
pub const CLI_ACTOR: &str = "server-cli";

pub fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or_default()
}

pub fn schema_version(db: &Connection) -> Result<u32> {
    let exists: bool = db.query_row(
        "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type='table' AND name='server_meta')",
        [],
        |r| r.get(0),
    )?;
    if !exists {
        return Ok(0);
    }
    Ok(db
        .query_row(
            "SELECT value FROM server_meta WHERE key='schema_version'",
            [],
            |r| r.get::<_, String>(0),
        )
        .optional()?
        .and_then(|v| v.parse().ok())
        .unwrap_or(0))
}

/// Brings a server's `campaigns.db` to [`SCHEMA_VERSION`]. Safe to call on
/// every start; refuses databases written by a newer server.
pub fn migrate(db: &mut Connection) -> Result<()> {
    let version = schema_version(db)?;
    if version > SCHEMA_VERSION {
        return Err(AppError::new(
            "version",
            "This data directory was written by a newer PokeVerse server",
        ));
    }
    if version == SCHEMA_VERSION {
        return Ok(());
    }
    let tx = db.transaction()?;
    if version < 1 {
        tx.execute_batch(
            "CREATE TABLE IF NOT EXISTS server_meta(key TEXT PRIMARY KEY,value TEXT NOT NULL);
             CREATE TABLE IF NOT EXISTS retired_tokens(token TEXT PRIMARY KEY,campaign_id TEXT NOT NULL);
             CREATE TABLE accounts(
                 player_id TEXT PRIMARY KEY,
                 display_name TEXT,
                 created_at INTEGER NOT NULL,
                 disabled_at INTEGER);
             CREATE TABLE devices(
                 id TEXT PRIMARY KEY,
                 player_id TEXT NOT NULL REFERENCES accounts(player_id),
                 credential_hash TEXT NOT NULL UNIQUE,
                 name TEXT NOT NULL,
                 created_at INTEGER NOT NULL,
                 last_seen_at INTEGER,
                 revoked_at INTEGER);
             CREATE INDEX devices_by_account ON devices(player_id);
             CREATE TABLE identities(
                 issuer TEXT NOT NULL,
                 subject TEXT NOT NULL,
                 player_id TEXT NOT NULL REFERENCES accounts(player_id),
                 email TEXT,
                 created_at INTEGER NOT NULL,
                 PRIMARY KEY(issuer,subject));
             CREATE INDEX identities_by_account ON identities(player_id);
             CREATE TABLE server_admins(
                 player_id TEXT PRIMARY KEY REFERENCES accounts(player_id),
                 granted_at INTEGER NOT NULL);
             CREATE TABLE admin_log(
                 id INTEGER PRIMARY KEY AUTOINCREMENT,
                 at INTEGER NOT NULL,
                 actor TEXT NOT NULL,
                 action TEXT NOT NULL,
                 target TEXT NOT NULL,
                 detail TEXT NOT NULL);",
        )?;
        // Every existing member becomes an account, and every per-campaign
        // reconnect credential becomes a device credential with the same hash,
        // so no client has to re-enroll.
        let at = now();
        tx.execute(
            "INSERT OR IGNORE INTO accounts(player_id,created_at) SELECT DISTINCT player_id,?1 FROM members",
            [at],
        )?;
        let migrated: Vec<(String, String, String)> = {
            let mut rows = tx.prepare(
                "SELECT m.player_id,m.credential_hash,coalesce(json_extract(c.data,'$.name'),m.campaign_id)
                 FROM members m LEFT JOIN campaigns c ON c.id=m.campaign_id ORDER BY m.rowid",
            )?;
            let rows = rows
                .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
                .collect::<std::result::Result<_, _>>()?;
            rows
        };
        for (player, credential_hash, campaign) in migrated {
            tx.execute(
                "INSERT OR IGNORE INTO devices(id,player_id,credential_hash,name,created_at) VALUES (?1,?2,?3,?4,?5)",
                params![id(), player, credential_hash, format!("Joined {campaign}"), at],
            )?;
        }
    }
    tx.execute(
        "INSERT INTO server_meta VALUES ('schema_version',?1)
         ON CONFLICT(key) DO UPDATE SET value=excluded.value",
        [SCHEMA_VERSION.to_string()],
    )?;
    tx.commit()?;
    Ok(())
}

/// Records a newly enrolled member's account and device. Call inside the
/// transaction that inserts the membership.
pub fn record_enrollment(
    db: &Connection,
    player_id: &str,
    credential_hash: &str,
    campaign_id: &str,
) -> Result<()> {
    let at = now();
    db.execute(
        "INSERT OR IGNORE INTO accounts(player_id,created_at) VALUES (?1,?2)",
        params![player_id, at],
    )?;
    db.execute(
        "INSERT INTO devices(id,player_id,credential_hash,name,created_at,last_seen_at)
         VALUES (?1,?2,?3,
                 'Joined ' || coalesce((SELECT json_extract(data,'$.name') FROM campaigns WHERE id=?4),?4),
                 ?5,?5)",
        params![id(), player_id, credential_hash, campaign_id, at],
    )?;
    Ok(())
}

pub fn touch_device(db: &Connection, credential_hash: &str) -> Result<()> {
    db.execute(
        "UPDATE devices SET last_seen_at=?2 WHERE credential_hash=?1",
        params![credential_hash, now()],
    )?;
    Ok(())
}

pub fn log(db: &Connection, actor: &str, action: &str, target: &str, detail: &str) -> Result<()> {
    db.execute(
        "INSERT INTO admin_log(at,actor,action,target,detail) VALUES (?1,?2,?3,?4,?5)",
        params![now(), actor, action, target, detail],
    )?;
    Ok(())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Device {
    pub id: String,
    pub name: String,
    pub created_at: i64,
    pub last_seen_at: Option<i64>,
    pub revoked_at: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Account {
    pub player_id: String,
    pub display_name: Option<String>,
    pub created_at: i64,
    pub disabled_at: Option<i64>,
    pub admin: bool,
    pub devices: Vec<Device>,
    /// Campaign IDs the account is a member of.
    pub campaigns: Vec<String>,
}

pub fn accounts(db: &Connection) -> Result<Vec<Account>> {
    let mut query = db.prepare(
        "SELECT a.player_id,a.display_name,a.created_at,a.disabled_at,
                EXISTS(SELECT 1 FROM server_admins s WHERE s.player_id=a.player_id)
         FROM accounts a ORDER BY a.created_at,a.player_id",
    )?;
    let mut accounts = query
        .query_map([], |r| {
            Ok(Account {
                player_id: r.get(0)?,
                display_name: r.get(1)?,
                created_at: r.get(2)?,
                disabled_at: r.get(3)?,
                admin: r.get(4)?,
                devices: vec![],
                campaigns: vec![],
            })
        })?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    let mut devices = db.prepare(
        "SELECT id,name,created_at,last_seen_at,revoked_at FROM devices
         WHERE player_id=?1 ORDER BY created_at,rowid",
    )?;
    let mut campaigns =
        db.prepare("SELECT campaign_id FROM members WHERE player_id=?1 ORDER BY rowid")?;
    for account in &mut accounts {
        account.devices = devices
            .query_map([&account.player_id], |r| {
                Ok(Device {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    created_at: r.get(2)?,
                    last_seen_at: r.get(3)?,
                    revoked_at: r.get(4)?,
                })
            })?
            .collect::<std::result::Result<_, _>>()?;
        account.campaigns = campaigns
            .query_map([&account.player_id], |r| r.get(0))?
            .collect::<std::result::Result<_, _>>()?;
    }
    Ok(accounts)
}

fn require_account(db: &Connection, player_id: &str) -> Result<()> {
    let exists: bool = db.query_row(
        "SELECT EXISTS(SELECT 1 FROM accounts WHERE player_id=?1)",
        [player_id],
        |r| r.get(0),
    )?;
    if exists {
        Ok(())
    } else {
        Err(AppError::new(
            "missing",
            "No account with that player ID; the player must join a campaign first",
        ))
    }
}

pub fn grant_admin(db: &mut Connection, actor: &str, player_id: &str) -> Result<()> {
    let tx = db.transaction()?;
    require_account(&tx, player_id)?;
    let granted = tx.execute(
        "INSERT OR IGNORE INTO server_admins VALUES (?1,?2)",
        params![player_id, now()],
    )?;
    if granted == 0 {
        return Err(AppError::new(
            "validation",
            "That account is already a server admin",
        ));
    }
    log(&tx, actor, "grant_admin", player_id, "")?;
    tx.commit()?;
    Ok(())
}

pub fn revoke_admin(db: &mut Connection, actor: &str, player_id: &str) -> Result<()> {
    let tx = db.transaction()?;
    let revoked = tx.execute("DELETE FROM server_admins WHERE player_id=?1", [player_id])?;
    if revoked == 0 {
        return Err(AppError::new(
            "missing",
            "That account is not a server admin",
        ));
    }
    log(&tx, actor, "revoke_admin", player_id, "")?;
    tx.commit()?;
    Ok(())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogEntry {
    pub at: i64,
    pub actor: String,
    pub action: String,
    pub target: String,
    pub detail: String,
}

/// The newest `limit` administration entries, oldest first.
pub fn admin_log(db: &Connection, limit: u32) -> Result<Vec<LogEntry>> {
    let mut query = db.prepare(
        "SELECT at,actor,action,target,detail FROM
           (SELECT * FROM admin_log ORDER BY id DESC LIMIT ?1) ORDER BY id",
    )?;
    let entries = query
        .query_map([limit], |r| {
            Ok(LogEntry {
                at: r.get(0)?,
                actor: r.get(1)?,
                action: r.get(2)?,
                target: r.get(3)?,
                detail: r.get(4)?,
            })
        })?
        .collect::<std::result::Result<_, _>>()?;
    Ok(entries)
}
