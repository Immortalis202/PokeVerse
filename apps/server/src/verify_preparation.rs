//! Match fresh battle ids to the saved private roster before committing a launch.
use super::*;
use serde_json::Value;

fn changed() -> AppError {
    AppError::new(
        "stale",
        "The lineup or battlefield differs from the saved encounter. Reopen it and review again.",
    )
}
fn body(db: &rusqlite::Connection, c: &Campaign, id: &str) -> Result<Value> {
    let json:Option<String>=db.query_row("SELECT body FROM workspace_records WHERE campaign_id=?1 AND id=?2 AND archived=0 AND kind IN ('encounter','npc','enemy')",params![c.id,id],|row|row.get(0)).optional()?;
    serde_json::from_str(&json.ok_or_else(changed)?).map_err(|_| changed())
}
fn matches_copy(original: &Sheet, copy: &Sheet, trainer_id: Option<String>) -> Result<()> {
    let mut expected = original.clone();
    expected.id = copy.id.clone();
    expected.trainer_id = trainer_id;
    expected.owner_id = "campaign:opponent".into();
    expected.notes.clear();
    expected.trainer_bio = None;
    if let Some(b) = expected.workflow.as_mut() {
        b.ledger.clear();
    }
    if serde_json::to_value(expected)? != serde_json::to_value(copy)? {
        return Err(changed());
    }
    Ok(())
}
pub(super) fn check(
    db: &rusqlite::Connection,
    c: &Campaign,
    action: &Action,
) -> Result<Option<String>> {
    let Action::StartPreparedBattle {
        preparation_id,
        source_keys,
        opponents,
        environment,
        sheet_ids,
        sides,
        active_sheet_ids,
        slots_per_side,
        ..
    } = action
    else {
        return Ok(None);
    };
    let scene = body(db, c, preparation_id)?;
    let choices = scene["choices"].as_object().ok_or_else(changed)?;
    let revisions = scene["revisions"].as_object().ok_or_else(changed)?;
    let field: Option<pokeverse_core::combat::field::EncounterField> =
        serde_json::from_value(scene["field"].clone()).map_err(|_| changed())?;
    if choices.len() != sheet_ids.len()
        || source_keys.len() != sheet_ids.len()
        || choices.len() != source_keys.iter().collect::<HashSet<_>>().len()
        || scene["slots"].as_u64() != Some(u64::from(*slots_per_side))
        || serde_json::to_value(field)? != serde_json::to_value(environment)?
    {
        return Err(changed());
    }
    let mut trainers = HashMap::new();
    for (key, id) in source_keys.iter().zip(sheet_ids) {
        let choice = choices.get(key).ok_or_else(changed)?;
        if !revisions.contains_key(key)
            || choice["active"].as_bool() != Some(active_sheet_ids.contains(id))
            || choice["side"].as_str().ok_or_else(changed)? != sides.get(id).ok_or_else(changed)?
        {
            return Err(changed());
        }
        let Some((source, original_id)) = key.split_once('/') else {
            if key != id || !c.sheets.contains_key(id) {
                return Err(changed());
            }
            continue;
        };
        let external;
        let data = if source == "@wild" {
            if revisions[key].as_u64() != Some(0) {
                return Err(changed());
            }
            &scene
        } else {
            external = body(db, c, source)?;
            &external
        };
        let sheets: Vec<Sheet> =
            serde_json::from_value(data["sheets"].clone()).map_err(|_| changed())?;
        let original = sheets
            .iter()
            .find(|s| s.id == original_id && s.kind == "pokemon")
            .ok_or_else(changed)?;
        if source == "@wild" && (original.trainer_id.is_some() || !active_sheet_ids.contains(id)) {
            return Err(changed());
        }
        let copy = opponents.iter().find(|s| &s.id == id).ok_or_else(changed)?;
        if let Some(t) = &original.trainer_id {
            let original_trainer = sheets
                .iter()
                .find(|s| s.id == *t && s.kind == "trainer")
                .ok_or_else(changed)?;
            let trainer_id = copy.trainer_id.as_ref().ok_or_else(changed)?;
            if trainers
                .insert(source, trainer_id)
                .is_some_and(|prev| prev != trainer_id)
            {
                return Err(changed());
            }
            let trainer = opponents
                .iter()
                .find(|s| &s.id == trainer_id)
                .ok_or_else(changed)?;
            matches_copy(original_trainer, trainer, None)?;
        } else if copy.trainer_id.is_some() {
            return Err(changed());
        }
        matches_copy(original, copy, copy.trainer_id.clone())?;
    }
    let title = scene["publicTitle"]
        .as_str()
        .map(str::trim)
        .filter(|s| !s.is_empty());
    if title.is_some_and(|s| s.chars().count() > 150 || s.chars().any(char::is_control)) {
        return Err(AppError::new(
            "validation",
            "Use one public title of up to 150 characters",
        ));
    }
    Ok(title.map(str::to_owned))
}
