//! Server administration shared by the command-line tool (server stopped)
//! and remote administrators (server running). Each operation records who
//! did it; [`crate::room::Rooms`] adds the live effects, such as hosting a
//! new campaign or disconnecting a removed member.
use crate::{
    accounts,
    room::{self, Host, SharedStore},
};
use pokeverse_core::{catalog::Catalog, model::*};
use pokeverse_protocol::{
    AdminAccount, AdminCampaign, AdminLogEntry, AdminOverview, Command, DeviceView,
};
use rusqlite::params;
use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

/// A campaign owned by this server together with its join token. From
/// listings it carries no characters or history.
#[derive(Debug, Clone)]
pub struct HostedCampaign {
    pub campaign: Campaign,
    pub token: String,
}

/// The server's store, catalog and identity: everything administration needs.
#[derive(Clone)]
pub struct Authority {
    pub store: SharedStore,
    pub catalog: Arc<Catalog>,
    /// The identity that hosts this server's campaigns. It is never a player.
    pub server_id: String,
}

impl Authority {
    pub fn create_campaign(&self, actor: &str, name: &str) -> Result<HostedCampaign> {
        let name = name.trim();
        if name.is_empty() || name.len() > 100 {
            return Err(AppError::new(
                "validation",
                "Enter a campaign name (up to 100 characters)",
            ));
        }
        let mut store = room::lock(&self.store)?;
        let campaign = Campaign::new(
            name.into(),
            self.server_id.clone(),
            self.catalog.hash.clone(),
        );
        store.put_campaign(&campaign)?;
        let token = room::room_token(&store, &campaign.id)?;
        accounts::log(
            &store.campaigns,
            actor,
            "create_campaign",
            &campaign.id,
            name,
        )?;
        Ok(HostedCampaign { campaign, token })
    }

    /// Brings a campaign exported from a desktop app onto this server,
    /// keeping its ID, history and GM; the server becomes its host. Players
    /// who join with the install they played on keep their identity, so
    /// their characters stay theirs.
    pub fn import_campaign(&self, actor: &str, text: &str) -> Result<HostedCampaign> {
        let mut campaign = pokeverse_core::transfer::import(text)?;
        let mut store = room::lock(&self.store)?;
        if store.campaign(&campaign.id)?.is_some() {
            return Err(AppError::new(
                "validation",
                "That campaign is already on this server",
            ));
        }
        campaign.host_id = self.server_id.clone();
        room::check_hostable(&campaign, &self.server_id)?;
        store.put_campaign(&campaign)?;
        let token = room::room_token(&store, &campaign.id)?;
        accounts::log(
            &store.campaigns,
            actor,
            "import_campaign",
            &campaign.id,
            &campaign.name,
        )?;
        Ok(HostedCampaign { campaign, token })
    }

    /// Campaigns hosted by this server, oldest first, without their
    /// characters and history (`sheets` and `events` are empty); load one
    /// completely through the store when needed.
    pub fn campaigns(&self) -> Result<Vec<HostedCampaign>> {
        let store = room::lock(&self.store)?;
        let mut hosted = vec![];
        for campaign in store.campaign_headers()?.into_iter().rev() {
            if campaign.host_id() == self.server_id {
                let token = room::room_token(&store, &campaign.id)?;
                hosted.push(HostedCampaign { campaign, token });
            }
        }
        Ok(hosted)
    }

    pub fn campaign(&self, campaign_id: &str) -> Result<HostedCampaign> {
        self.campaigns()?
            .into_iter()
            .find(|c| c.campaign.id == campaign_id)
            .ok_or_else(|| AppError::new("missing", "Unknown campaign on this server"))
    }

    /// Players who have joined the campaign at least once.
    pub fn members(&self, campaign_id: &str) -> Result<Vec<String>> {
        self.campaign(campaign_id)?;
        let store = room::lock(&self.store)?;
        let mut query = store
            .campaigns
            .prepare("SELECT player_id FROM members WHERE campaign_id=?1 ORDER BY player_id")?;
        let members = query
            .query_map([campaign_id], |row| row.get::<_, String>(0))?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        Ok(members)
    }

    /// Replaces the join token and returns `(new, old)`. Existing members
    /// keep reconnecting with the old one; new players need the new one.
    pub fn rotate_token(&self, actor: &str, campaign_id: &str) -> Result<(String, String)> {
        let old = self.campaign(campaign_id)?.token;
        let mut store = room::lock(&self.store)?;
        let token = id();
        let tx = store.campaigns.transaction()?;
        tx.execute(
            "INSERT INTO retired_tokens SELECT token,campaign_id FROM room_tokens WHERE campaign_id=?1",
            [campaign_id],
        )?;
        tx.execute(
            "UPDATE room_tokens SET token=?2 WHERE campaign_id=?1",
            params![campaign_id, token],
        )?;
        accounts::log(&tx, actor, "rotate_token", campaign_id, "")?;
        tx.commit()?;
        Ok((token, old))
    }

    pub fn retired_tokens(&self, campaign_id: &str) -> Result<Vec<String>> {
        let store = room::lock(&self.store)?;
        let mut query = store
            .campaigns
            .prepare("SELECT token FROM retired_tokens WHERE campaign_id=?1 ORDER BY rowid")?;
        let tokens = query
            .query_map([campaign_id], |row| row.get::<_, String>(0))?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        Ok(tokens)
    }

    /// Revokes a player's membership. Their characters stay in the campaign.
    /// Rotate the token too if they still know it.
    pub fn remove_member(&self, actor: &str, campaign_id: &str, player_id: &str) -> Result<()> {
        let campaign = self.campaign(campaign_id)?.campaign;
        if campaign.gm_id == player_id {
            return Err(AppError::new(
                "validation",
                "Appoint another GM before removing the current one",
            ));
        }
        let mut store = room::lock(&self.store)?;
        let tx = store.campaigns.transaction()?;
        let removed = tx.execute(
            "DELETE FROM members WHERE campaign_id=?1 AND player_id=?2",
            [campaign_id, player_id],
        )?;
        if removed == 0 {
            return Err(AppError::new("missing", "That player is not a member"));
        }
        accounts::log(&tx, actor, "remove_member", campaign_id, player_id)?;
        tx.commit()?;
        Ok(())
    }

    /// Appoints a joined player as GM through `host`, recorded as an
    /// ordinary host command. A running server passes its live host, so
    /// connected players receive the change.
    pub fn assign_gm(&self, actor: &str, host: &Host, player_id: &str) -> Result<Campaign> {
        let current = host.snapshot()?;
        let campaign = host.apply(
            &self.server_id,
            &Command {
                id: id(),
                expected_revision: current.revision,
                action: Action::AssignGm {
                    player_id: player_id.into(),
                },
            },
        )?;
        accounts::log(
            &room::lock(&self.store)?.campaigns,
            actor,
            "assign_gm",
            &current.id,
            player_id,
        )?;
        Ok(campaign)
    }

    /// Campaigns (with `hosted` true when this build can host them),
    /// accounts and the latest `log_limit` log entries.
    pub fn overview(&self, log_limit: u32) -> Result<AdminOverview> {
        let mut campaigns = vec![];
        for hosted in self.campaigns()? {
            let c = hosted.campaign;
            campaigns.push(AdminCampaign {
                retired_tokens: self.retired_tokens(&c.id)?.len() as u32,
                members: self.members(&c.id)?,
                hosted: room::check_hostable(&c, &self.server_id).is_ok(),
                gm_id: (c.gm_id != self.server_id).then(|| c.gm_id.clone()),
                id: c.id,
                name: c.name,
                token: hosted.token,
                revision: c.revision,
                engine: c.engine,
            });
        }
        let store = room::lock(&self.store)?;
        let accounts = accounts::accounts(&store.campaigns)?
            .into_iter()
            .map(|a| AdminAccount {
                player_id: a.player_id,
                display_name: a.display_name,
                admin: a.admin,
                created_at: a.created_at,
                disabled_at: a.disabled_at,
                campaigns: a.campaigns,
                devices: a
                    .devices
                    .into_iter()
                    .map(|d| DeviceView {
                        id: d.id,
                        name: d.name,
                        created_at: d.created_at,
                        last_seen_at: d.last_seen_at,
                        revoked_at: d.revoked_at,
                    })
                    .collect(),
            })
            .collect();
        let log = accounts::admin_log(&store.campaigns, log_limit)?
            .into_iter()
            .map(|e| AdminLogEntry {
                at: e.at,
                actor: e.actor,
                action: e.action,
                target: e.target,
                detail: e.detail,
            })
            .collect();
        Ok(AdminOverview {
            server_id: self.server_id.clone(),
            campaigns,
            accounts,
            log,
        })
    }

    /// Writes a backup and keeps only the newest `keep` generated backups.
    pub fn backup(&self, keep: usize) -> Result<PathBuf> {
        let (path, directory) = {
            let store = room::lock(&self.store)?;
            (
                PathBuf::from(store.backup()?),
                store.directory.join("backups"),
            )
        };
        prune_backups(&directory, keep.max(1))?;
        Ok(path)
    }
}

fn prune_backups(directory: &Path, keep: usize) -> Result<()> {
    let mut generated = vec![];
    for entry in std::fs::read_dir(directory)? {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().into_owned();
        // Only directories created by Store::backup are eligible for removal.
        if entry.file_type()?.is_dir() && uuid::Uuid::parse_str(&name).is_ok() {
            generated.push((entry.metadata()?.modified()?, entry.path()));
        }
    }
    generated.sort_by(|a, b| b.0.cmp(&a.0));
    for (_, path) in generated.into_iter().skip(keep) {
        std::fs::remove_dir_all(path)?;
    }
    Ok(())
}
