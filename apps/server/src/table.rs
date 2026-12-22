//! A campaign's shared tabletop on the server (docs/VIRTUAL-TABLETOP.md).
//!
//! The table lives beside the campaign, never inside it: saving a change
//! touches only the `tabletops` row and the table's own revision, so token
//! moves never change the campaign's revision, history or receipts. Live
//! operations (drags, pings) are checked and relayed, never saved.
use crate::room::{lock, Host};
use pokeverse_core::{
    model::*,
    tabletop::{self, Context, LiveOp, TableOp, Tabletop, TokenImage},
};
use rand::Rng;
use rusqlite::{params, Connection, OptionalExtension};
use std::sync::Arc;

#[derive(Default)]
pub(crate) struct LiveState {
    preload: Option<(String, String)>,
    rolls: std::collections::VecDeque<(String, String, u8, LiveOp)>,
}

/// What a host announces to its connections; each builds its own view.
#[derive(Debug, Clone)]
pub enum TableChange {
    Saved(Arc<Tabletop>),
    Live { actor_id: String, op: LiveOp },
}

/// The saved table of a campaign, empty until its first change. Hosts
/// without accounts (the test suite's) have no `tabletops` table and keep
/// their table in memory only.
pub(crate) fn load(db: &Connection, campaign_id: &str, accounts: bool) -> Result<Tabletop> {
    if !accounts {
        return Ok(Tabletop::default());
    }
    let data: Option<String> = db
        .query_row(
            "SELECT data FROM tabletops WHERE campaign_id=?1",
            [campaign_id],
            |r| r.get(0),
        )
        .optional()?;
    Ok(match data {
        Some(data) => serde_json::from_str(&data)?,
        None => Tabletop::default(),
    })
}
fn save(db: &Connection, campaign_id: &str, table: &Tabletop) -> Result<()> {
    db.execute(
        "INSERT INTO tabletops VALUES (?1,?2)
         ON CONFLICT(campaign_id) DO UPDATE SET data=excluded.data",
        params![campaign_id, serde_json::to_string(table)?],
    )?;
    Ok(())
}

// Lock order, everywhere: the store, then the table.
impl Host {
    /// Saves a change by `actor` and announces it. Returns the whole table;
    /// each connection sends its own view of it.
    pub fn apply_table(&self, actor: &str, op: &TableOp) -> Result<Arc<Tabletop>> {
        let ctx = Context::new(&self.recent()?);
        let store = lock(&self.store)?;
        let op = self.resolve(&store.campaigns, op)?;
        let mut table = lock(&self.table)?;
        let next = tabletop::apply(&table, &ctx, actor, &op, &id())?;
        if self.accounts {
            save(&store.campaigns, &self.campaign_id, &next)?;
        }
        *table = next.clone();
        {
            let mut state = lock(&self.live_state)?;
            if let Some((owner, _)) = &state.preload {
                let owner = owner.clone();
                Self::validate_preload(&table, &owner, &mut state);
            }
        }
        let next = Arc::new(next);
        // Announced while locked, so announcements arrive in revision order.
        let _ = self.table_changes.send(TableChange::Saved(next.clone()));
        tracing::debug!(campaign = %self.campaign_id, revision = next.revision, actor, "table change saved");
        Ok(next)
    }
    /// Checks what only the server knows: images a change refers to were
    /// uploaded to this campaign, and a map takes its size from its image
    /// rather than from the client; species exist in the catalog.
    fn resolve(&self, db: &Connection, op: &TableOp) -> Result<TableOp> {
        let mut op = op.clone();
        match &mut op {
            TableOp::CreateScene { scene } | TableOp::UpdateScene { scene, .. } => {
                if let Some(map) = scene.map.as_mut() {
                    if let Some(image) = self.image(db, &map.hash)? {
                        map.width = image.width;
                        map.height = image.height;
                    }
                }
            }
            TableOp::AddToken { token, .. } | TableOp::UpdateToken { token, .. } => {
                match &token.image {
                    TokenImage::Upload { hash } => {
                        self.image(db, hash)?;
                    }
                    TokenImage::Species { species_id } => {
                        if self
                            .catalog
                            .lookup("species", "AppId", species_id)?
                            .is_none()
                        {
                            return Err(AppError::new("missing", "Unknown species"));
                        }
                    }
                    TokenImage::Sheet => {}
                }
            }
            _ => {}
        }
        Ok(op)
    }
    /// An image of this campaign. Hosts without accounts (the test suite's)
    /// have no images and skip the check.
    fn image(&self, db: &Connection, hash: &str) -> Result<Option<crate::assets::ImageInfo>> {
        if !self.accounts {
            return Ok(None);
        }
        crate::assets::campaign_image(db, &self.campaign_id, hash)?
            .map(Some)
            .ok_or_else(|| AppError::new("missing", "Upload the image to this campaign first"))
    }
    /// Serialize preload authorization with GM changes in the campaign store.
    pub(crate) fn preload_live(&self, actor: &str, op: LiveOp) -> Result<()> {
        let store = lock(&self.store)?;
        let gm: String = store.campaigns.query_row(
            "SELECT json_extract(data,'$.gm_id') FROM campaigns WHERE id=?1",
            [&self.campaign_id],
            |r| r.get(0),
        )?;
        self.live(actor, &gm, op)
    }
    /// Checks a live operation by `actor` and announces it.
    pub fn live(&self, actor: &str, gm_id: &str, op: LiveOp) -> Result<()> {
        let table = lock(&self.table)?;
        tabletop::authorize_live(&table, &Context::for_gm(gm_id), actor, &op)?;
        let mut state = lock(&self.live_state)?;
        Self::validate_preload(&table, gm_id, &mut state);
        let op = match op {
            LiveOp::RollDice { count, request_id } => {
                if let Some((_, _, previous_count, result)) = state
                    .rolls
                    .iter()
                    .find(|(owner, id, _, _)| owner == actor && id == &request_id)
                {
                    if *previous_count != count {
                        return Err(AppError::new(
                            "validation",
                            "Roll request ID reused with a different count",
                        ));
                    }
                    result.clone()
                } else {
                    let result = LiveOp::DiceResult {
                        id: uuid::Uuid::new_v4().to_string(),
                        request_id: request_id.clone(),
                        dice: (0..count)
                            .map(|_| rand::rng().random_range(1..=6))
                            .collect(),
                    };
                    state
                        .rolls
                        .push_back((actor.into(), request_id, count, result.clone()));
                    if state.rolls.len() > 1024 {
                        state.rolls.pop_front();
                    }
                    result
                }
            }
            LiveOp::PreloadMap { hash } => {
                state.preload = Some((gm_id.into(), hash.clone()));
                LiveOp::PreloadMap { hash }
            }
            LiveOp::PreloadStatus { hash, status } => {
                if state.preload.as_ref().map(|(_, current)| current) != Some(&hash) {
                    return Err(AppError::new("validation", "Preload is no longer current"));
                }
                LiveOp::PreloadStatus { hash, status }
            }
            other => other,
        };
        let _ = self.table_changes.send(TableChange::Live {
            actor_id: actor.into(),
            op,
        });
        Ok(())
    }
    fn validate_preload(table: &Tabletop, gm_id: &str, state: &mut LiveState) {
        if let Some((owner, hash)) = &state.preload {
            if owner != gm_id
                || tabletop::authorize_live(
                    table,
                    &Context::for_gm(gm_id),
                    gm_id,
                    &LiveOp::PreloadMap { hash: hash.clone() },
                )
                .is_err()
            {
                state.preload = None;
            }
        }
    }
    pub(crate) fn clear_preload(&self) -> Result<()> {
        lock(&self.live_state)?.preload = None;
        Ok(())
    }
    /// Replay only a preload still authorized for the current GM and table.
    pub(crate) fn current_preload(&self) -> Result<Option<(String, String)>> {
        let store = lock(&self.store)?;
        let gm: String = store.campaigns.query_row(
            "SELECT json_extract(data,'$.gm_id') FROM campaigns WHERE id=?1",
            [&self.campaign_id],
            |r| r.get(0),
        )?;
        let table = lock(&self.table)?;
        let mut state = lock(&self.live_state)?;
        Self::validate_preload(&table, &gm, &mut state);
        Ok(state.preload.clone())
    }
    /// Whether `viewer` may receive a live operation, against the current table.
    pub fn live_visible(&self, viewer: &str, gm_id: &str, op: &LiveOp) -> bool {
        lock(&self.table)
            .map(|table| tabletop::live_visible(&table, &Context::for_gm(gm_id), viewer, op))
            .unwrap_or(false)
    }
    pub fn table_view(&self, player: &str, gm_id: &str) -> Result<Tabletop> {
        Ok(tabletop::view_for(
            &*lock(&self.table)?,
            &Context::for_gm(gm_id),
            player,
        ))
    }
}
