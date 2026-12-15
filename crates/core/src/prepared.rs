//! Battle-only copies. The GM workspace and template identifiers never enter a campaign.
use crate::{catalog::Catalog, model::*};
use std::collections::BTreeSet;

pub const OWNER: &str = "campaign:opponent";

pub fn start(
    c: &Campaign,
    actor: &str,
    action: &Action,
    cat: &Catalog,
) -> Result<(Campaign, String)> {
    let Action::StartPreparedBattle {
        reviewed_revision,
        opponents,
        environment,
        sheet_ids,
        sides,
        active_sheet_ids,
        slots_per_side,
        ..
    } = action
    else {
        unreachable!()
    };
    if actor != c.gm_id {
        return Err(AppError::new(
            "permission",
            "Only the GM may launch a prepared encounter",
        ));
    }
    if *reviewed_revision != c.revision {
        return Err(AppError::new(
            "conflict",
            "Campaign changed. Review the encounter again.",
        ));
    }
    if c.engine != ENGINE
        || c.catalog_hash != cat.hash
        || c.battle.as_ref().is_some_and(|b| b.active)
    {
        return Err(AppError::new(
            "battle",
            "Finish the current battle and use current campaign rules and catalog first",
        ));
    }
    if opponents.is_empty() || opponents.len() > 64 || sheet_ids.len() > 32 {
        return Err(AppError::new(
            "validation",
            "Choose opponents and up to 32 combatants",
        ));
    }
    let mut input = c.clone();
    for source in opponents {
        if !matches!(source.kind.as_str(), "trainer" | "pokemon")
            || source.id.is_empty()
            || source
                .trainer_id
                .as_ref()
                .is_some_and(|id| !opponents.iter().any(|t| t.kind == "trainer" && &t.id == id))
            || source.archived
            || source.id.len() > 100
            || input.sheets.contains_key(&source.id)
            || source.workflow.as_ref().is_none_or(|b| {
                !matches!(b.status.as_str(), "strict" | "exception") || b.profile != c.rules_profile
            })
            || (source.kind == "pokemon" && !sheet_ids.contains(&source.id))
            || (source.kind == "trainer"
                && !opponents
                    .iter()
                    .any(|p| p.kind == "pokemon" && p.trainer_id.as_ref() == Some(&source.id)))
        {
            return Err(AppError::new(
                "validation",
                "Review opponent sheets and their trainer links",
            ));
        }
        let mut s = source.clone();
        s.owner_id = OWNER.into();
        s.notes.clear();
        s.trainer_bio = None;
        if let Some(b) = s.workflow.as_mut() {
            b.ledger.clear();
        }
        for unit in s
            .held_items
            .iter_mut()
            .chain(s.stored_items.iter_mut())
            .flatten()
        {
            unit.id = id();
            unit.origin_sheet_id = s.id.clone();
        }
        cat.validate(&s)?;
        crate::combat::items::validate_equipment(&s, cat)?;
        input.sheets.insert(s.id.clone(), s);
    }
    let launch = Action::StartTeamBattle {
        environment: environment.clone(),
        sheet_ids: sheet_ids.clone(),
        sides: sides.clone(),
        active_sheet_ids: active_sheet_ids.clone(),
        slots_per_side: *slots_per_side,
    };
    crate::battle::transition(&input, actor, &launch, vec![], cat)
}

pub fn finish(c: &mut Campaign) {
    let ids: BTreeSet<_> = c
        .sheets
        .values()
        .filter(|s| s.owner_id == OWNER)
        .map(|s| s.id.clone())
        .collect();
    if ids.is_empty() {
        return;
    }
    c.sheets.retain(|id, _| !ids.contains(id));
    c.form_memory.retain(|id, _| !ids.contains(id));
    for sheet in c.sheets.values_mut() {
        for items in [&mut sheet.held_items, &mut sheet.stored_items] {
            if let Some(units) = items {
                units.retain(|u| !ids.contains(&u.origin_sheet_id));
                if units.is_empty() {
                    *items = None;
                }
            }
        }
    }
}

pub fn hide_reserves(c: &mut Campaign) {
    let Some(b) = c.battle.as_mut() else { return };
    let mut hidden = BTreeSet::new();
    for p in &mut b.combatants {
        if p.owner_id != OWNER || p.deployed {
            continue;
        }
        hidden.insert(p.id.clone());
        c.sheets.remove(&p.sheet_id);
        p.name = "Reserve".into();
        p.selected_ability.clear();
        p.runtime = Default::default();
        p.hp = 0;
        p.max_hp = 0;
        p.conditions.clear();
        p.used_moves.clear();
        p.stat_overrides.clear();
        p.skill_overrides.clear();
    }
    c.sheets
        .retain(|_, s| s.owner_id != OWNER || s.kind != "trainer");
    if let Some(f) = b.flow.as_mut() {
        f.forms.originals.retain(|id, _| !hidden.contains(id));
        f.forms.current.retain(|id, _| !hidden.contains(id));
        f.ability_events
            .retain(|e| !hidden.contains(&e.combatant_id));
    }
}
