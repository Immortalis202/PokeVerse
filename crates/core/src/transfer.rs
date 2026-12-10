//! Moving a campaign hosted from a desktop app (before the app became a
//! client) onto a PokeVerse server: the app exports it to a file, the
//! server imports it.
use crate::model::{AppError, Campaign, Result};
use serde::{Deserialize, Serialize};

const FORMAT: &str = "pokeverse-campaign";
const VERSION: u32 = 1;

/// The file: a format tag and version around the complete, unfiltered
/// campaign. It holds every player's private details.
#[derive(Debug, Serialize, Deserialize)]
pub struct CampaignExport {
    pub format: String,
    pub version: u32,
    pub campaign: Campaign,
}

pub fn export(campaign: &Campaign) -> Result<String> {
    Ok(serde_json::to_string_pretty(&CampaignExport {
        format: FORMAT.into(),
        version: VERSION,
        campaign: campaign.clone(),
    })?)
}

pub fn import(text: &str) -> Result<Campaign> {
    let invalid = || {
        AppError::new(
            "validation",
            "Not a PokeVerse campaign export; export it again from the app",
        )
    };
    let file: CampaignExport = serde_json::from_str(text).map_err(|_| invalid())?;
    if file.format != FORMAT {
        return Err(invalid());
    }
    if file.version > VERSION {
        return Err(AppError::new(
            "version",
            "This campaign export is newer than this server; update the server",
        ));
    }
    Ok(file.campaign)
}
