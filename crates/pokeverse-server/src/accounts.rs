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
use crate::room::hash;
use pokeverse_core::model::*;
use pokeverse_protocol::{AccountCampaign, AccountView, DeviceView};
use rand::Rng;
use rusqlite::{params, Connection, OptionalExtension};

/// Current server schema. Each upgrade step runs once, recorded in `server_meta`.
pub const SCHEMA_VERSION: u32 = 2;
/// Seconds a pairing code stays valid.
pub const PAIRING_TTL: i64 = 600;
/// Seconds an administrator's recovery code stays valid.
pub const RECOVERY_TTL: i64 = 86_400;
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
    if version < 2 {
        // One unused code per account at most; only its hash is stored.
        tx.execute_batch(
            "CREATE TABLE pairing_codes(
                 code_hash TEXT PRIMARY KEY,
                 player_id TEXT NOT NULL UNIQUE REFERENCES accounts(player_id),
                 created_at INTEGER NOT NULL,
                 expires_at INTEGER NOT NULL);",
        )?;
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

/// Signs in the device holding `credential` and returns its ID. The device
/// must be active and belong to `player_id`'s account.
pub fn sign_in(db: &Connection, player_id: &str, credential: &str) -> Result<String> {
    let device = db
        .query_row(
            "SELECT d.id,d.player_id,d.revoked_at,a.disabled_at
             FROM devices d JOIN accounts a ON a.player_id=d.player_id
             WHERE d.credential_hash=?1",
            [hash(credential)],
            |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, Option<i64>>(2)?,
                    r.get::<_, Option<i64>>(3)?,
                ))
            },
        )
        .optional()?;
    let Some((device_id, _, revoked_at, disabled_at)) =
        device.filter(|(_, owner, _, _)| owner == player_id)
    else {
        return Err(AppError::new(
            "authentication",
            "Invalid reconnect credential",
        ));
    };
    // Only the holder of a real (if retired) secret gets this far, so these
    // refusals are not counted as guessing.
    if revoked_at.is_some() {
        return Err(AppError::new(
            "revoked",
            "This device was signed out; pair it again from a signed-in device",
        ));
    }
    if disabled_at.is_some() {
        return Err(AppError::new("revoked", "This account is disabled"));
    }
    db.execute(
        "UPDATE devices SET last_seen_at=?2 WHERE id=?1",
        params![device_id, now()],
    )?;
    Ok(device_id)
}

/// Sets or, with an empty `name`, clears the account's display name.
pub fn set_display_name(db: &Connection, player_id: &str, name: &str) -> Result<()> {
    let name = name.trim();
    if name.chars().count() > 40 || name.chars().any(char::is_control) {
        return Err(AppError::new(
            "validation",
            "Use a display name of up to 40 characters",
        ));
    }
    db.execute(
        "UPDATE accounts SET display_name=?2 WHERE player_id=?1",
        params![player_id, (!name.is_empty()).then_some(name)],
    )?;
    Ok(())
}

pub fn has_account(db: &Connection, player_id: &str) -> Result<bool> {
    Ok(db.query_row(
        "SELECT EXISTS(SELECT 1 FROM accounts WHERE player_id=?1)",
        [player_id],
        |r| r.get(0),
    )?)
}

pub fn device_revoked(db: &Connection, device_id: &str) -> Result<bool> {
    Ok(db
        .query_row(
            "SELECT d.revoked_at IS NOT NULL OR a.disabled_at IS NOT NULL
             FROM devices d JOIN accounts a ON a.player_id=d.player_id WHERE d.id=?1",
            [device_id],
            |r| r.get(0),
        )
        .optional()?
        .unwrap_or(true))
}

/// What a signed-in device sees of its account.
pub fn view(db: &Connection, player_id: &str, device_id: &str) -> Result<AccountView> {
    let (display_name, admin) = db.query_row(
        "SELECT display_name,EXISTS(SELECT 1 FROM server_admins s WHERE s.player_id=a.player_id)
         FROM accounts a WHERE player_id=?1",
        [player_id],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    let mut campaigns = db.prepare(
        "SELECT c.id,json_extract(c.data,'$.name'),json_extract(c.data,'$.gm_id')=m.player_id
         FROM members m JOIN campaigns c ON c.id=m.campaign_id
         WHERE m.player_id=?1 ORDER BY m.rowid",
    )?;
    let campaigns = campaigns
        .query_map([player_id], |r| {
            Ok(AccountCampaign {
                id: r.get(0)?,
                name: r.get(1)?,
                gm: r.get(2)?,
            })
        })?
        .collect::<std::result::Result<_, _>>()?;
    let mut devices = db.prepare(
        "SELECT id,name,created_at,last_seen_at,revoked_at FROM devices
         WHERE player_id=?1 ORDER BY created_at,rowid",
    )?;
    let devices = devices
        .query_map([player_id], |r| {
            Ok(DeviceView {
                id: r.get(0)?,
                name: r.get(1)?,
                created_at: r.get(2)?,
                last_seen_at: r.get(3)?,
                revoked_at: r.get(4)?,
            })
        })?
        .collect::<std::result::Result<_, _>>()?;
    Ok(AccountView {
        player_id: player_id.into(),
        display_name,
        admin,
        device_id: device_id.into(),
        campaigns,
        devices,
    })
}

/// Unambiguous upper-case symbols (no I, L, O or U): 32^8 codes.
const PAIRING_ALPHABET: &[u8] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";

/// Upper-cases a typed code and drops separators, so `abcd-1234` matches.
fn normalize_code(code: &str) -> String {
    code.chars()
        .filter(|c| !matches!(c, '-' | ' '))
        .map(|c| c.to_ascii_uppercase())
        .collect()
}

/// Issues a pairing code for `player_id`, replacing any unused one. Returns
/// the code, formatted `XXXX-XXXX`, and when it expires.
pub fn create_pairing_code(db: &mut Connection, player_id: &str) -> Result<(String, i64)> {
    let tx = db.transaction()?;
    let issued = issue_code(&tx, player_id, PAIRING_TTL)?;
    tx.commit()?;
    Ok(issued)
}

/// An administrator's pairing code for a player who lost every device. It
/// lasts [`RECOVERY_TTL`] and is redeemed like any pairing code.
pub fn create_recovery_code(
    db: &mut Connection,
    actor: &str,
    player_id: &str,
) -> Result<(String, i64)> {
    let tx = db.transaction()?;
    require_account(&tx, player_id)?;
    let issued = issue_code(&tx, player_id, RECOVERY_TTL)?;
    log(&tx, actor, "recovery_code", player_id, "")?;
    tx.commit()?;
    Ok(issued)
}

fn issue_code(db: &Connection, player_id: &str, ttl: i64) -> Result<(String, i64)> {
    let mut rng = rand::rng();
    let raw: String = (0..8)
        .map(|_| PAIRING_ALPHABET[rng.random_range(0..PAIRING_ALPHABET.len())] as char)
        .collect();
    let (at, expires_at) = (now(), now() + ttl);
    db.execute(
        "DELETE FROM pairing_codes WHERE player_id=?1 OR expires_at<=?2",
        params![player_id, at],
    )?;
    db.execute(
        "INSERT INTO pairing_codes VALUES (?1,?2,?3,?4)",
        params![hash(&raw), player_id, at, expires_at],
    )?;
    Ok((format!("{}-{}", &raw[..4], &raw[4..]), expires_at))
}

/// A device added to an account by pairing.
pub struct Paired {
    pub player_id: String,
    pub device_id: String,
    pub credential: String,
}

/// Uses up `code` and adds a device named `device_name` to its account.
pub fn redeem_pairing_code(db: &mut Connection, code: &str, device_name: &str) -> Result<Paired> {
    let name = device_name.trim();
    if name.is_empty() || name.chars().count() > 60 {
        return Err(AppError::new(
            "validation",
            "Name this device (up to 60 characters)",
        ));
    }
    let tx = db.transaction()?;
    let player_id = tx
        .query_row(
            "SELECT p.player_id FROM pairing_codes p JOIN accounts a ON a.player_id=p.player_id
             WHERE p.code_hash=?1 AND p.expires_at>?2 AND a.disabled_at IS NULL",
            params![hash(&normalize_code(code)), now()],
            |r| r.get::<_, String>(0),
        )
        .optional()?
        .ok_or_else(|| {
            AppError::new(
                "authentication",
                "Unknown or expired pairing code; create a new one on a signed-in device",
            )
        })?;
    tx.execute("DELETE FROM pairing_codes WHERE player_id=?1", [&player_id])?;
    let device_id = id();
    let credential = format!("{}{}", id(), id());
    let at = now();
    tx.execute(
        "INSERT INTO devices(id,player_id,credential_hash,name,created_at,last_seen_at)
         VALUES (?1,?2,?3,?4,?5,?5)",
        params![device_id, player_id, hash(&credential), name, at],
    )?;
    log(&tx, &player_id, "pair_device", &device_id, name)?;
    tx.commit()?;
    Ok(Paired {
        player_id,
        device_id,
        credential,
    })
}

/// Signs a device out. With `owner`, only that account's devices qualify and
/// its last active device is kept, so a player cannot lock themselves out;
/// administrators (`owner` = `None`) may revoke any device.
pub fn revoke_device(
    db: &mut Connection,
    actor: &str,
    owner: Option<&str>,
    device_id: &str,
) -> Result<()> {
    let tx = db.transaction()?;
    let device = tx
        .query_row(
            "SELECT player_id,revoked_at FROM devices WHERE id=?1",
            [device_id],
            |r| Ok((r.get::<_, String>(0)?, r.get::<_, Option<i64>>(1)?)),
        )
        .optional()?
        .filter(|(player, _)| owner.is_none_or(|owner| owner == player));
    let Some((player_id, revoked_at)) = device else {
        return Err(AppError::new("missing", "No such device on this account"));
    };
    if revoked_at.is_some() {
        return Err(AppError::new(
            "validation",
            "That device is already signed out",
        ));
    }
    if owner.is_some() {
        let active: i64 = tx.query_row(
            "SELECT count(*) FROM devices WHERE player_id=?1 AND revoked_at IS NULL",
            [&player_id],
            |r| r.get(0),
        )?;
        if active <= 1 {
            return Err(AppError::new(
                "validation",
                "Keep at least one signed-in device; pair another one first",
            ));
        }
    }
    tx.execute(
        "UPDATE devices SET revoked_at=?2 WHERE id=?1",
        params![device_id, now()],
    )?;
    log(&tx, actor, "revoke_device", device_id, &player_id)?;
    tx.commit()?;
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

pub fn is_admin(db: &Connection, player_id: &str) -> Result<bool> {
    Ok(db.query_row(
        "SELECT EXISTS(SELECT 1 FROM server_admins WHERE player_id=?1)",
        [player_id],
        |r| r.get(0),
    )?)
}

pub fn admin_count(db: &Connection) -> Result<i64> {
    Ok(db.query_row("SELECT count(*) FROM server_admins", [], |r| r.get(0))?)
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
