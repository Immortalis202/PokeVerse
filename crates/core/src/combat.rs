//! Versioned turn/reaction engine. Sources: corebook pp.28,57-59,70-87.
use crate::{catalog::Catalog, model::*, rules};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use ts_rs::TS;
pub mod abilities;
pub mod ability_changes;
pub mod allied_ops;
pub mod chance_status;
pub mod choices;
pub mod completion;
pub mod compound;
pub mod condition_ops;
pub mod copies;
pub mod copy_ops;
pub mod cure_protection;
pub mod damage_ops;
pub mod damaging_stats;
pub mod decoys;
pub mod delayed_ops;
pub mod direct_status;
pub mod entry_hazards;
pub mod events;
pub mod extra;
pub mod field;
pub mod field_ops;
pub mod forms;
pub mod house;
pub mod information;
pub mod initiative_ops;
pub mod interactions;
pub mod item_ops;
pub mod items;
pub mod judgment;
pub mod lucky_rolls;
pub mod provenance;
pub mod recurring;
pub mod reviewed;
pub mod scene_ops;
pub mod sequencing;
pub mod special;
pub mod standalone;
pub mod stat_channels;
pub mod stat_ops;
pub mod tactics;
mod targeting;
pub mod transfers;
pub mod trigger_ops;
pub mod type_ops;
pub mod will;
use targeting::*;
#[derive(Debug, Clone, Default, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../apps/desktop/src/bindings/")]
pub struct CombatState {
    #[serde(default)]
    pub ability: abilities::AbilityState,
    pub will: i32,
    pub pain_ignored: i32,
    #[serde(default)]
    pub chance_cancelled: bool,
    pub chance_round: u32,
    pub fate_round: u32,
    pub fate_pending: bool,
    pub statuses: Vec<Status>,
    pub confusion_checked: u32,
    pub confusion_resisted: u32,
    pub love_resisted_turn: u32,
    pub flinch_round: u32,
    pub shield: i32,
    pub shield_round: u32,
    pub shield_streak: u32,
    pub healed: i32,
    pub recharge_actions: u32,
    pub recharge_round: u32,
    pub love_checked_turn: u32,
    pub will_enabled: bool,
    pub adjudicated_round: u32,
    pub modifiers: BTreeMap<String, i32>,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../apps/desktop/src/bindings/")]
pub struct Status {
    pub kind: String,
    pub detail: String,
    pub rounds: Option<u32>,
    pub progress: i32,
    #[serde(default)]
    pub elapsed_rounds: u32,
}
#[derive(Debug, Clone, Default, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../apps/desktop/src/bindings/")]
pub struct TurnFlow {
    #[serde(default)]
    pub battlefield_review: bool,
    #[serde(default)]
    pub entry_hazards: bool,
    #[serde(default)]
    pub completion: Box<completion::MoveCompletionState>,
    #[serde(default)]
    pub damaging_stats: Box<damaging_stats::StatMoveState>,
    #[serde(default)]
    pub status_escalation: bool,
    #[serde(default)]
    pub spite: bool,
    #[serde(default)]
    pub will_drains: bool,
    #[serde(default)]
    pub direct_status: bool,
    #[serde(default)]
    pub chance_status: bool,
    #[serde(default)]
    pub cure_protection: bool,
    #[serde(default)]
    pub compound: compound::CompoundState,
    #[serde(default)]
    pub recurring: Box<recurring::RecurringState>,
    #[serde(default)]
    pub identity_moves: bool,
    #[serde(default)]
    pub house_rules: bool,
    #[serde(default)]
    pub interaction_rules: bool,
    #[serde(default)]
    pub standalone: standalone::StandaloneState,
    #[serde(default)]
    pub information: information::InformationState,
    #[serde(default)]
    pub forms: forms::FormState,
    #[serde(default)]
    pub items: items::ItemState,
    #[serde(default)]
    pub events: events::EventState,
    #[serde(default)]
    pub provenance_rules: bool,
    #[serde(default)]
    pub sequencing: sequencing::SequencingState,
    #[serde(default)]
    pub stat_channels: stat_channels::StatChannels,
    #[serde(default)]
    pub reviewed_rules: bool,
    #[serde(default)]
    pub transfers: transfers::TransferState,
    #[serde(default)]
    pub ability_changes: ability_changes::AbilityChanges,
    #[serde(default)]
    pub decoys: decoys::DecoyState,
    #[serde(default)]
    pub special: Box<special::SpecialState>,
    #[serde(default)]
    pub tactics: tactics::TacticsState,
    #[serde(default)]
    pub extra: extra::ExtraState,
    #[serde(default)]
    pub battlefield: field::Battlefield,
    #[serde(default)]
    pub ability_rules: bool,
    #[serde(default)]
    pub ability_events: Vec<abilities::AbilityEvent>,
    #[serde(default)]
    pub intimidate: BTreeMap<String, Vec<String>>,
    pub started: bool,
    pub order: Vec<String>,
    pub cursor: usize,
    pub turn: u32,
    pub held: BTreeSet<String>,
    pub reacted: BTreeSet<String>,
    pub queue: Vec<QueuedAction>,
    pub window: bool,
    #[serde(default)]
    pub deferred: Option<String>,
    #[serde(default)]
    pub ranges: BTreeMap<String, Vec<String>>,
    #[serde(default)]
    pub covers: BTreeMap<String, String>,
    #[serde(default)]
    pub field_effects: Vec<FieldEffect>,
}
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../apps/desktop/src/bindings/")]
pub struct QueuedAction {
    /// Incoming action answered by a conditional counter move.
    #[serde(default)]
    pub response_to: Option<u32>,
    #[serde(default)]
    pub sheer_force: bool,
    #[serde(default)]
    pub sequencing_penalty: bool,
    #[serde(default)]
    pub special_index: u32,
    #[serde(default)]
    pub damage_context: Option<abilities::DamageContext>,
    pub actor_id: String,
    pub target_id: String,
    pub move_name: String,
    pub sequence: u32,
    pub successes: i32,
    pub critical: bool,
    pub timing: String,
    pub priority: i32,
    pub cancelled: bool,
    pub damage_done: bool,
    pub damage: i32,
    #[serde(default)]
    pub raw_damage_successes: u32,
    #[serde(default)]
    pub ice: bool,
    #[serde(default)]
    pub targets: Vec<TargetImpact>,
    #[serde(default)]
    pub field_scope: Option<String>,
    #[serde(default)]
    pub shared_dice: Vec<u8>,
    #[serde(default)]
    pub damage_modifiers: Option<[i32; 3]>,
    #[serde(default)]
    pub defense_key: String,
}
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../apps/desktop/src/bindings/")]
pub struct ActionPreview {
    pub dice: u32,
    pub warnings: Vec<String>,
    pub source: String,
}
fn error(text: &str) -> AppError {
    AppError::new("battle", text)
}
fn battle(c: &Campaign) -> Result<&Battle> {
    c.battle
        .as_ref()
        .filter(|b| b.active)
        .ok_or_else(|| error("No active battle"))
}
fn fighter<'a>(c: &'a Campaign, id: &str) -> Result<&'a Combatant> {
    battle(c)?
        .combatants
        .iter()
        .find(|p| p.id == id && p.deployed)
        .ok_or_else(|| error("Unknown active combatant"))
}
fn fighter_mut<'a>(c: &'a mut Campaign, id: &str) -> Result<&'a mut Combatant> {
    c.battle
        .as_mut()
        .unwrap()
        .combatants
        .iter_mut()
        .find(|p| p.id == id)
        .ok_or_else(|| error("Missing combatant"))
}
fn flow(c: &Campaign) -> Result<&TurnFlow> {
    battle(c)?
        .flow
        .as_ref()
        .ok_or_else(|| error("This battle uses legacy sequencing"))
}
fn flow_mut(c: &mut Campaign) -> &mut TurnFlow {
    c.battle.as_mut().unwrap().flow.as_mut().unwrap()
}
fn owner(c: &Campaign, actor: &str, id: &str) -> Result<()> {
    if actor != c.gm_id && fighter(c, id)?.owner_id != actor {
        Err(AppError::new(
            "permission",
            "Only control your own combatant",
        ))
    } else {
        Ok(())
    }
}
fn gm(c: &Campaign, actor: &str) -> Result<()> {
    if c.gm_id == actor {
        Ok(())
    } else {
        Err(AppError::new(
            "permission",
            "Only the appointed GM can adjudicate",
        ))
    }
}
fn reason(text: &str) -> Result<()> {
    if text.trim().is_empty() || text.len() > 1000 {
        Err(error("Record a reason, up to 1000 characters"))
    } else {
        Ok(())
    }
}
fn old(c: &Campaign) -> Campaign {
    let mut c = c.clone();
    c.engine = PREVIOUS_ENGINE.into();
    c
}
fn status(p: &Combatant, kind: &str) -> bool {
    p.runtime.statuses.iter().any(|s| s.kind == kind)
}
fn confusion(c: &Campaign, p: &Combatant) -> i32 {
    if status(p, "Confusion") && p.runtime.confusion_resisted != battle(c).unwrap().round {
        match crate::creation::rank(&c.sheets[&p.sheet_id].rank).unwrap_or(0) {
            0..=2 => 1,
            3..=5 => 2,
            _ => 3,
        }
    } else {
        0
    }
}
fn ready(c: &Campaign, id: &str) -> Result<()> {
    if special::carried(c, id) {
        return Err(error(
            "This participant is carried out of range by Sky Drop",
        ));
    }
    if field::pending(c) {
        return Err(error("Resolve pending battlefield checks first"));
    }
    if abilities::pending(c) {
        return Err(error(
            "Resolve pending ability triggers before another action",
        ));
    }
    let b = battle(c)?;
    let p = fighter(c, id)?;
    crate::teams::ready(p, b.round)?;
    if !b.automatic_validation {
        return Ok(());
    }
    if p.hp == 0 || p.actions >= 5 {
        return Err(error("Fainted or all five actions spent"));
    }
    if (status(p, "Sleep") && !(extra::enabled(c) && p.has_ability("Comatose")))
        || status(p, "Frozen Solid")
        || status(p, "Flinch")
        || (p.runtime.recharge_actions > 0 && p.runtime.recharge_round <= b.round)
    {
        return Err(error(
            "Resolve sleep, ice, flinch or recharge before acting",
        ));
    }
    if status(p, "Confusion") && p.runtime.confusion_checked != b.round {
        return Err(error("Check Confusion at the beginning of the round"));
    }
    Ok(())
}
fn turn(c: &Campaign, id: &str) -> Result<()> {
    if !battle(c)?.automatic_validation {
        return Ok(());
    }
    let f = flow(c)?;
    if !f.started || f.order.get(f.cursor).is_none_or(|v| v != id) || !f.queue.is_empty() {
        return Err(error("Wait for your turn and resolve the pending chain"));
    }
    Ok(())
}
fn advance(c: &mut Campaign) {
    if special::preparing(c) {
        return;
    }
    let Some(f) = c.battle.as_ref().and_then(|b| b.flow.as_ref()) else {
        return;
    };
    let n = f.order.len();
    if n == 0 {
        return;
    }
    let start = f.cursor;
    let mut choice = f
        .deferred
        .as_ref()
        .and_then(|id| f.order.iter().position(|v| v == id))
        .filter(|index| {
            c.battle.as_ref().unwrap().combatants.iter().any(|p| {
                p.id == f.order[*index]
                    && p.hp > 0
                    && p.deployed
                    && p.actions < 5
                    && !f.held.contains(&p.id)
            })
        });
    for offset in 1..=if choice.is_none() { n } else { 0 } {
        let index = (start + offset) % n;
        let id = &f.order[index];
        if c.battle.as_ref().unwrap().combatants.iter().any(|p| {
            &p.id == id
                && p.deployed
                && p.hp > 0
                && p.actions < 5
                && p.available_round <= c.battle.as_ref().unwrap().round
        }) && !f.held.contains(id)
        {
            choice = Some(index);
            break;
        }
    }
    let f = flow_mut(c);
    f.turn += 1;
    f.deferred = None;
    f.reacted.clear();
    if let Some(index) = choice {
        f.cursor = index;
    } else {
        f.order.clear();
        f.cursor = 0;
    }
}
fn finish(c: &mut Campaign) {
    if finish_target(c) {
        return;
    }
    let completed = flow_mut(c).queue.remove(0);
    flow_mut(c)
        .damaging_stats
        .completed
        .retain(|s| *s != completed.sequence);
    sequencing::completed(c, &completed);
    if sequencing::waiting(c) {
        return;
    }
    while flow(c).unwrap().queue.first().is_some_and(|q| {
        q.cancelled
            || (q.damage_context.is_none() && fighter(c, &q.actor_id).is_ok_and(|p| p.hp == 0))
    }) {
        flow_mut(c).queue.remove(0);
    }
    if flow(c).unwrap().queue.is_empty() {
        if !special::continue_series(c) {
            advance(c)
        }
    } else {
        prepare_targets(c);
    }
}
fn close(c: &mut Campaign) {
    let f = flow_mut(c);
    f.window = false;
    f.queue.sort_by_key(|q| match q.timing.as_str() {
        "before" => (0, -q.priority),
        "main" => (1, 0),
        _ => (2, q.priority),
    });
    prepare_targets(c);
    while flow(c).unwrap().queue.first().is_some_and(|q| q.cancelled) {
        finish(c);
        if flow(c).unwrap().queue.is_empty() {
            break;
        }
    }
}
fn incoming(c: &Campaign) -> Result<&QueuedAction> {
    let f = flow(c)?;
    (if tactics::enabled(c) {
        f.queue.first()
    } else {
        f.queue.last()
    })
    .ok_or_else(|| error("No incoming action"))
}
fn current(c: &Campaign) -> Result<&QueuedAction> {
    if abilities::pending(c) {
        return Err(error(
            "Resolve pending ability triggers before continuing the move",
        ));
    }
    let f = flow(c)?;
    if f.window {
        return Err(error("The target must react or pass before resolution"));
    }
    f.queue.first().ok_or_else(|| error("No pending action"))
}
fn move_entry(catalog: &Catalog, name: &str) -> Result<serde_json::Value> {
    catalog
        .find("moves", "Name", name)
        .ok_or_else(|| error("Unknown move"))
}
pub fn apply_stats(c: &Campaign, p: &Combatant, s: &mut Sheet) {
    if extra::enabled(c) {
        extra::apply_stats(c, p, s);
        return;
    }
    let mut modifiers = p.runtime.modifiers.clone();
    if items::stat_reduction(c, p, "Dexterity") != 0 {
        modifiers.entry("Dexterity".into()).or_insert(0);
    }
    for (key, amount) in &modifiers {
        let item = items::stat_reduction(c, p, key);
        let amount = if item != 0 {
            amount.max(&0) + amount.min(&item)
        } else {
            *amount
        };
        if let Some(v) = s.stats.get_mut(key) {
            *v = (*v + amount).clamp(1, 10);
        }
    }
    if status(p, "Paralysis") {
        if let Some(v) = s.stats.get_mut("Dexterity") {
            *v = (*v - 2).max(0);
        }
    }
    abilities::stats(c, p, s);
}
fn check_count(dice: &[u8], count: u32) -> Result<()> {
    if dice.len() != count as usize || dice.iter().any(|d| !(1..=6).contains(d)) {
        Err(error("Invalid server dice results"))
    } else {
        Ok(())
    }
}
fn action_success(c: &mut Campaign, id: &str, dice: &[u8], base: u32) -> i32 {
    let p = fighter(c, id).unwrap();
    let chance = field_ops::reroll(c, p);
    let raw = rules::successes(&dice[..base as usize])
        + i32::from(
            chance
                && dice[..base as usize].iter().any(|d| *d < 4)
                && dice.get(base as usize).is_some_and(|d| *d >= 4),
        );
    let penalty = confusion(c, p) + (rules::pain(p.hp, p.max_hp) - p.runtime.pain_ignored).max(0);
    fighter_mut(c, id).unwrap().runtime.fate_pending = false;
    (raw - penalty).max(0)
}
fn shield_attempt(c: &mut Campaign, id: &str, m: &serde_json::Value) -> Result<i32> {
    if m["Attributes"]["ShieldMove"] != true {
        return Ok(0);
    }
    let round = battle(c)?.round;
    let rt = &mut fighter_mut(c, id)?.runtime;
    if rt.shield_round == round {
        return Err(error("Only one shield attempt per round"));
    }
    let penalty = if rt.shield_round > 0 && rt.shield_round + 1 == round {
        2_i32.saturating_pow(rt.shield_streak.min(7))
    } else {
        0
    };
    rt.shield_streak = if rt.shield_round + 1 == round {
        rt.shield_streak + 1
    } else {
        1
    };
    rt.shield_round = round;
    Ok(penalty)
}
pub fn type_ability(c: &Campaign, p: &Combatant, move_type: &str) -> bool {
    (standalone::enabled(c) && p.has_ability("Torrent") && move_type == "Water")
        || c.battle.as_ref().is_some_and(|b| b.flow.is_some())
            && p.ability_names().iter().any(|name| {
                matches!(
                    (name.as_str(), move_type),
                    ("Blaze", "Fire") | ("Overgrow", "Grass") | ("Swarm", "Bug")
                )
            })
}
fn pain_exempt(c: &Campaign, p: &Combatant, m: &serde_json::Value) -> Result<bool> {
    let s = rules::effective_sheet(c, p)?;
    let key = m["Accuracy1"].as_str().unwrap_or("");
    Ok(
        (standalone::enabled(c) && p.has_ability("Torrent") && m["Type"] == "Water")
            || type_ability(c, p, m["Type"].as_str().unwrap_or(""))
            || key.split('/').any(|a| {
                ["Vitality", "Will"].contains(&a.trim())
                    && rules::score(&s, a.trim()).ok() == rules::score(&s, key).ok()
            }),
    )
}
fn sync_labels(c: &mut Campaign) {
    if let Some(b) = c.battle.as_mut() {
        for p in &mut b.combatants {
            if p.hp == 0 {
                p.runtime
                    .statuses
                    .retain(|s| !s.kind.starts_with("Burn") && !s.kind.contains("Poison"));
            }
            p.conditions.retain(|v| !known_status(v));
            p.conditions
                .extend(p.runtime.statuses.iter().map(|s| s.kind.clone()));
        }
    }
}
fn refresh_initiative(before: &Campaign, after: &mut Campaign) -> Result<()> {
    let Some(old) = before.battle.as_ref().filter(|b| b.active) else {
        return Ok(());
    };
    let Some(new) = after.battle.as_ref() else {
        return Ok(());
    };
    let mut updates = Vec::new();
    for p in new.combatants.iter().filter(|p| p.initiative_rolled) {
        if let Some(previous) = old
            .combatants
            .iter()
            .find(|v| v.id == p.id && v.initiative_rolled)
        {
            let old_stats =
                crate::creation::profile_stats(&rules::effective_sheet(before, previous)?);
            let new_stats = crate::creation::profile_stats(&rules::effective_sheet(after, p)?);
            let delta = new_stats["Initiative"] - old_stats["Initiative"]
                + items::initiative_bonus(after, &p.id)
                - items::initiative_bonus(before, &previous.id);
            updates.push((p.id.clone(), delta));
        }
    }
    for (id, delta) in updates {
        let p = fighter_mut(after, &id)?;
        p.initiative = p
            .initiative
            .checked_add(delta)
            .ok_or_else(|| error("Initiative overflow"))?;
    }
    Ok(())
}
fn known_status(k: &str) -> bool {
    [
        "Burn",
        "Burn 2",
        "Burn 3",
        "Poison",
        "Badly Poisoned",
        "Paralysis",
        "Sleep",
        "Confusion",
        "Flinch",
        "Disable",
        "Frozen Solid",
        "In Love",
    ]
    .contains(&k)
}
fn reaction_pool(c: &Campaign, id: &str, kind: &str, name: &str, cat: &Catalog) -> Result<u32> {
    special::reaction_guard(c, id, kind, name, cat)?;
    sequencing::move_guard(c, id, if kind == "evade" { None } else { Some(name) })?;
    let p = fighter(c, id)?;
    field::reaction(c, p, kind, cat)?;
    extra::reaction(c, p, kind, None)?;
    ready(c, id)?;
    let f = flow(c)?;
    // Table rules: Evasion shares the turn's reaction slot with reaction moves.
    // Clash can answer each eligible incoming attack independently of that slot.
    if kind != "clash" && f.reacted.contains(id) && !initiative_ops::extra_evasion(c, id, kind) {
        return Err(error(if kind == "evade" {
            "Evasion is limited to once per turn and shares the reaction slot with reaction moves"
        } else {
            "One reaction per turn; your reaction slot has already been spent"
        }));
    }
    if !f.window {
        return Err(error("Reaction window must be open"));
    }
    let incoming = incoming(c)?;
    if incoming.actor_id == id
        || (incoming.target_id != id && !(tactics::enabled(c) && kind == "move"))
    {
        return Err(error("Maneuvers answer attacks targeting you; reaction moves can intervene during another participant's action"));
    }
    let m = field::move_data(
        c,
        fighter(c, &incoming.actor_id)?,
        &move_entry(cat, &incoming.move_name)?,
    );
    initiative_ops::reaction_guard(c, id, kind, name, incoming, &m)?;
    if kind == "move" {
        trigger_ops::reaction_guard(c, id, name, incoming, &m)?;
    }
    if kind == "evade" || kind == "clash" {
        if kind == "clash" && judgment::active(c, &m) {
            return Err(error("Judgment cannot be Clashed"));
        }
        if kind == "clash" && type_ops::unstoppable(c, &m) {
            return Err(error("This move cannot be Clashed"));
        }
        if incoming.timing == "after" || incoming.priority >= 6 {
            return Err(error(
                "Reaction 6 cannot answer a late or higher/equal reaction",
            ));
        }
        if !["Foe", "All Foes", "Random Foe", "Area"].contains(&m["Target"].as_str().unwrap_or(""))
            || incoming.field_scope.is_some()
        {
            return Err(AppError::new(
                "manual_rule",
                "This target pattern requires adjudication",
            ));
        }
        if kind == "evade" && completion::cannot_evade(c, &incoming.actor_id, id) {
            return Err(error(
                "A reviewed detection effect prevents Evading this user's move",
            ));
        }
        if kind == "evade"
            && (m["Attributes"]["NeverMiss"].as_bool() == Some(true)
                || reviewed::syrup(c, fighter(c, &incoming.actor_id)?, p))
        {
            return Err(error("Never Miss cannot be evaded"));
        }
        if crate::creation::SOCIALS.contains(&m["Accuracy1"].as_str().unwrap_or_default()) {
            return Err(error("Social-attribute moves cannot be evaded or clashed"));
        }
        let s = rules::effective_sheet(c, p)?;
        let source = if kind == "evade" {
            "Dexterity"
        } else {
            let cm = move_entry(cat, name)?;
            if judgment::active(c, &cm) {
                return Err(error("Judgment cannot participate in a Clash"));
            }
            if m["Target"] == "Area" && cm["Target"] != "Area" {
                return Err(error("Area attacks can only be Clashed with an Area move"));
            }
            if m["Category"] == "Support"
                || m["Attributes"]["IgnoreDefenses"] == true
                || !s.moves.iter().any(|v| v == name)
                || (p.used_moves.iter().any(|v| v == name)
                    && !special::repeat(c, id, name)
                    && !sequencing::repeat(c, id, name)
                    && !(special::enabled(c)
                        && flow(c)?
                            .special
                            .charges
                            .get(id)
                            .is_some_and(|q| q.action.move_name == name)))
            {
                return Err(error(
                    "Clash requires an unused learned damaging move against ordinary damage",
                ));
            }
            match cm["Category"].as_str() {
                Some("Physical") => "Strength",
                Some("Special") => "Special",
                _ => return Err(error("Use a Physical or Special move to Clash")),
            }
        };
        let base_attribute = rules::score(&s, source)?;
        let rivalry = if kind == "clash" && source == "Strength" {
            let m = serde_json::json!({"Accuracy1":"Strength"});
            standalone::accuracy_delta(c, p, fighter(c, &incoming.actor_id)?, &m)?
        } else {
            0
        };
        let n = base_attribute
            + rivalry
            + rules::score(&s, if kind == "evade" { "Evasion" } else { "Clash" })?
            + if crate::creation::rank(&s.rank).is_some_and(|r| r >= 6) {
                2
            } else {
                0
            };
        return u32::try_from(n)
            .ok()
            .filter(|v| *v > 0 && *v <= 100)
            .ok_or_else(|| error("Reaction pool requires manual adjudication"));
    }
    if kind != "move" {
        return Err(error("Choose evade, clash or a reaction move"));
    }
    let m = field::move_data(c, p, &move_entry(cat, name)?);
    extra::reaction(c, p, kind, Some(&m))?;
    let number = |key| {
        m["Attributes"][key]
            .as_str()
            .and_then(|s| s.parse::<i32>().ok())
            .or_else(|| m["Attributes"][key].as_i64().map(|n| n as i32))
    };
    tactics::priority_guard(c, p, &m)?;
    let (timing, n) = if let Some(n) = number("Reaction") {
        ("before", n)
    } else if let Some(n) = number("LateReaction") {
        ("after", n)
    } else {
        return Err(error("This move is not a reaction"));
    };
    if (incoming.timing == "after" && timing == "before")
        || (incoming.timing == timing && n <= incoming.priority)
    {
        return Err(error(
            "Reaction priority must increase; early reactions cannot answer late reactions",
        ));
    }
    if !tactics::enabled(c)
        && m["Target"] != "Self"
        && m["Target"] != "Foe"
        && !(special::enabled(c) && special::ally_shield(&m))
    {
        return Err(AppError::new(
            "manual_rule",
            "Reaction target pattern requires GM adjudication",
        ));
    }
    if p.runtime
        .statuses
        .iter()
        .any(|s| s.kind == "Disable" && s.detail == name)
    {
        return Err(error("This reaction move is disabled"));
    }
    if m["Attributes"]["ShieldMove"] == true && p.runtime.shield_round == battle(c)?.round {
        return Err(error("Only one shield attempt per round"));
    }
    let (n, m) = rules::accuracy(&old(c), id, name, 0, cat)?;
    let bonus = standalone::accuracy_delta(c, p, fighter(c, &incoming.actor_id)?, &m)?;
    let n = n as i32 + bonus;
    if !(1..=100).contains(&n) {
        return Err(error("Rivalry reaction pool outside 1-100"));
    }
    Ok(n as u32)
}
fn ice_attack(c: &Campaign, id: &str, target: &str, name: &str, cat: &Catalog) -> Result<u32> {
    let p = fighter(c, id)?;
    let t = fighter(c, target)?;
    let b = battle(c)?;
    if !flow(c)?.started
        || !flow(c)?.order.is_empty()
        || !flow(c)?.queue.is_empty()
        || !status(t, "Frozen Solid")
    {
        return Err(error(
            "Ice attempts take place after all turns, before advancing the round",
        ));
    }
    if p.hp == 0
        || p.actions >= 5
        || (id != target && p.side != t.side)
        || status(p, "Sleep")
        || status(p, "Flinch")
        || (p.runtime.recharge_actions > 0 && p.runtime.recharge_round <= b.round)
    {
        return Err(error(
            "Only the frozen subject or an ally with an available action can attack ice",
        ));
    }
    if status(p, "Confusion") && p.runtime.confusion_checked != b.round {
        return Err(error("Check Confusion before attacking ice"));
    }
    let m = move_entry(cat, name)?;
    if !["Physical", "Special"].contains(&m["Category"].as_str().unwrap_or(""))
        || m["Power"].as_i64().is_none_or(|n| n <= 0)
        || m["Damage1"]
            .as_str()
            .is_none_or(|k| k == "Varies" || k == "SetDamage")
    {
        return Err(AppError::new("manual_rule","Ice attack requires a reviewed ordinary damage formula; GM can record ice removal for other effects"));
    }
    if p.runtime
        .statuses
        .iter()
        .any(|s| s.kind == "Disable" && s.detail == name)
    {
        return Err(error("Move disabled"));
    }
    Ok(rules::accuracy(&old(c), id, name, 0, cat)?.0)
}
fn ice_damage_pool(c: &Campaign, q: &QueuedAction, modifier: i32, cat: &Catalog) -> Result<u32> {
    let p = fighter(c, &q.actor_id)?;
    let s = rules::effective_sheet(c, p)?;
    let m = move_entry(cat, &q.move_name)?;
    let stab = i32::from(field::types(c, p, cat)?.iter().any(|t| m["Type"] == *t));
    let conditional = type_ability(c, p, m["Type"].as_str().unwrap_or(""));
    let power = if field::exhausted_power(c, p, &field::move_data(c, p, &m)) {
        0
    } else {
        m["Power"].as_i64().unwrap_or(0) as i32
    };
    let n = (rules::score(&s, m["Damage1"].as_str().unwrap_or(""))? + power
        - if field::weather(c, Some(fighter(c, &q.target_id)?)) == Some(field::Weather::Snow)
            && (!flow(c)?.battlefield_review || m["Category"] == "Physical")
        {
            3
        } else {
            2
        })
    .max(1)
        + stab
        + if q.critical { 2 } else { 0 }
        + if conditional
            && !(standalone::enabled(c) && p.has_ability("Torrent") && m["Type"] == "Water")
            && p.hp <= p.max_hp / 2
        {
            2
        } else {
            0
        }
        + modifier
        + standalone::torrent(c, p, &m, p.hp, None)?
        + provenance::sheer_force_bonus(c, &q.actor_id, q.sequence)
        + items::damage_dice_bonus(c, p, q.sequence, &field::move_data(c, p, &m), cat)?;
    if !(1..=100).contains(&n) {
        return Err(error("Ice damage pool outside 1-100 dice"));
    }
    Ok(n as u32)
}
pub fn dice_count(c: &Campaign, a: &Action, cat: &Catalog) -> Result<u32> {
    let base = legacy_dice_count(c, a, cat)?;
    lucky_rolls::count(c, a, cat, base)
}
fn legacy_dice_count(c: &Campaign, a: &Action, cat: &Catalog) -> Result<u32> {
    copies::phase(c, a)?;
    if let Action::Standalone { command, reason } = a {
        standalone::transition(c, &c.gm_id, command, reason, &[], cat)?;
        return Ok(0);
    }
    if let Action::Form { command, reason } = a {
        let count = if matches!(command, forms::FormCommand::Missile { .. }) {
            2
        } else {
            0
        };
        forms::transition(c, &c.gm_id, command, reason, &vec![1; count], cat)?;
        return Ok(count as u32);
    }
    sequencing::dice(c, a, cat)
}
fn base_dice_count(c: &Campaign, a: &Action, cat: &Catalog) -> Result<u32> {
    if let Action::CompoundMove {
        command: command @ compound::CompoundCommand::Crash { .. },
        ..
    } = a
    {
        return compound::dice(c, command);
    }
    if let Action::HeldItem {
        command:
            items::ItemCommand::Retrieve {
                combatant_id,
                unit_id,
            },
        ..
    } = a
    {
        recurring::phase(c, a)?;
        compound::phase(c, a)?;
        tactics::phase(c, a)?;
        abilities::phase(c, a)?;
        field::phase(c, a)?;
        items::retrieve_guard(c, combatant_id, unit_id, cat)?;
        return Ok(0);
    }
    if let Action::AbilityTransfer { command, .. } = a {
        return transfers::dice(c, command);
    }
    recurring::phase(c, a)?;
    compound::phase(c, a)?;
    tactics::phase(c, a)?;
    abilities::phase(c, a)?;
    field::phase(c, a)?;
    let base = match a {
        Action::Tactics { command, .. } => return tactics::dice(c, command, cat),
        Action::RecurringMove { command, .. } => return recurring::dice(c, command, cat),
        Action::CompoundMove { command, .. } => return compound::dice(c, command),
        Action::SpecialMove { command, .. } => return special::dice(c, command, cat),
        Action::Battlefield { command, .. } => return field::dice(c, command),
        Action::ResolveAbility {
            event_id, choice, ..
        } => return abilities::dice(c, event_id, choice),
        Action::CoverAlly {
            combatant_id,
            ally_id,
            ..
        } => cover_pool(c, combatant_id, ally_id, cat)?,
        Action::BreakIce {
            combatant_id,
            target_id,
            move_name,
            ..
        } => ice_attack(c, combatant_id, target_id, move_name, cat)?,
        Action::React {
            combatant_id,
            kind,
            move_name,
            ..
        } => reaction_pool(c, combatant_id, kind, move_name, cat)?,
        Action::StatusCheck {
            combatant_id, kind, ..
        } => {
            let p = fighter(c, combatant_id)?;
            if extra::enabled(c) && p.has_ability("Comatose") && kind == "sleep" {
                return Err(error(
                    "Comatose sleep is permanent and does not prevent acting",
                ));
            }
            let s = rules::effective_sheet(c, p)?;
            let n = match kind.as_str() {
                "burn" => {
                    rules::score(&s, "Dexterity")?
                        + rules::score(&s, "Athletic")?
                        + if crate::creation::rank(&s.rank).is_some_and(|r| r >= 6) {
                            2
                        } else {
                            0
                        }
                }
                "sleep" | "confusion" => rules::score(&s, "Insight")?,
                "love" => {
                    rules::score(&s, "Insight")?.max(s.workflow.as_ref().map_or(0, |b| b.loyalty))
                }
                _ => return Err(error("Unknown status check")),
            };
            n.max(0) as u32
        }
        Action::ResolveEffect { .. } => {
            let q = current(c)?;
            let count = effect_dice(c, q, cat)?;
            count + u32::from(lucky_effect_pool(c, q, count, cat)?.is_some())
        }
        Action::Accuracy { combatant_id, .. } | Action::AccuracyTargets { combatant_id, .. } => {
            let name = match a {
                Action::Accuracy { move_name, .. } | Action::AccuracyTargets { move_name, .. } => {
                    move_name
                }
                _ => unreachable!(),
            };
            special::ready_move(c, combatant_id, name)?;
            if !initiative_ops::pre_start(c, combatant_id, name) {
                turn(c, combatant_id)?;
            }
            initiative_ops::action_guard(c, combatant_id, name)?;
            if matches!(a, Action::AccuracyTargets { .. }) {
                plan(
                    c,
                    combatant_id,
                    &selected(a),
                    &field::move_data(c, fighter(c, combatant_id)?, &move_entry(cat, name)?),
                )?;
            }
            let original = rules::dice_count(&old(c), &accuracy_command(a), cat)?;
            if standalone::enabled(c) {
                let base = rules::accuracy(
                    &old(c),
                    combatant_id,
                    name,
                    match a {
                        Action::Accuracy { pool_modifier, .. }
                        | Action::AccuracyTargets { pool_modifier, .. } => *pool_modifier,
                        _ => 0,
                    },
                    cat,
                )?
                .0;
                let adjusted = standalone::accuracy_plan(c, a, cat)?.0;
                (original as i32 + adjusted as i32 - base as i32) as u32
            } else {
                original
            }
        }
        Action::Damage {
            combatant_id,
            sequence,
            ..
        } => {
            let q = current(c)?;
            if q.actor_id != *combatant_id || q.sequence != *sequence || q.damage_done {
                return Err(error("Resolve the first pending action"));
            }
            if q.field_scope.is_some() {
                return Err(error(
                    "Battlefield actions require a recorded field ruling, not Pokemon damage",
                ));
            }
            if q.ice {
                if let Action::Damage { pool_modifier, .. } = a {
                    return ice_damage_pool(c, q, *pool_modifier, cat);
                }
            }
            if q.move_name == "Sonic Boom" {
                return Ok(0);
            }
            if special::enabled(c) && special::formula_name(&q.move_name) {
                let Action::Damage { pool_modifier, .. } = a else {
                    unreachable!()
                };
                let mut temp = old(c);
                install_pending(&mut temp, q);
                return Ok(rules::damage_pool(
                    &temp,
                    &q.actor_id,
                    q.sequence,
                    *pool_modifier,
                    cat,
                )?
                .dice);
            }
            if !q.targets.is_empty() {
                if let Action::Damage {
                    pool_modifier,
                    success_modifier,
                    damage_modifier,
                    ..
                } = a
                {
                    let modifiers = [*pool_modifier, *success_modifier, *damage_modifier];
                    if q.damage_modifiers.is_some_and(|v| v != modifiers) {
                        return Err(error(
                            "Shared attack modifiers are fixed after the first damage roll",
                        ));
                    }
                    let total = damage_dice(c, q, *pool_modifier, cat)?;
                    return Ok(total.saturating_sub(q.shared_dice.len() as u32));
                }
            }
            let mut temp = old(c);
            install_pending(&mut temp, q);
            rules::dice_count(&temp, a, cat)?
        }
        _ => rules::dice_count(&old(c), a, cat)?,
    };
    let id = match a {
        Action::Accuracy { combatant_id, .. }
        | Action::AccuracyTargets { combatant_id, .. }
        | Action::CoverAlly { combatant_id, .. }
        | Action::React { combatant_id, .. }
        | Action::BreakIce { combatant_id, .. } => Some(combatant_id),
        Action::StatusCheck {
            combatant_id, kind, ..
        } if ["sleep", "burn"].contains(&kind.as_str())
            || fighter(c, combatant_id).is_ok_and(|p| field_ops::lucky(c, p)) =>
        {
            Some(combatant_id)
        }
        _ => None,
    };
    Ok(
        base + u32::from(
            (base > 0 || !lucky_rolls::enabled(c))
                && id.is_some_and(|id| fighter(c, id).is_ok_and(|p| field_ops::reroll(c, p))),
        ),
    )
}
fn holding_back(c: &Campaign, q: &QueuedAction) -> bool {
    let Ok(p) = fighter(c, &q.actor_id) else {
        return false;
    };
    let resisted = q
        .damage_context
        .as_ref()
        .map_or(p.runtime.love_resisted_turn, |ctx| ctx.love_resisted_turn);
    if resisted == flow(c).map_or(0, |f| f.turn) {
        return false;
    }
    q.damage_context
        .as_ref()
        .map_or(&p.runtime.statuses, |ctx| &ctx.statuses)
        .iter()
        .filter(|s| s.kind == "In Love")
        .any(|s| {
            fighter(c, &s.detail).is_ok_and(|beloved| {
                beloved.hp > 0 && fighter(c, &q.target_id).is_ok_and(|t| t.side == beloved.side)
            })
        })
}
fn install_pending(c: &mut Campaign, q: &QueuedAction) {
    fighter_mut(c, &q.actor_id).unwrap().pending_damage = Some(PendingDamage {
        sequence: q.sequence,
        target_id: q.target_id.clone(),
        move_name: q.move_name.clone(),
        critical: q.critical && !holding_back(c, q),
    });
}
pub fn transition(
    c: &Campaign,
    actor: &str,
    a: &Action,
    dice: Vec<u8>,
    cat: &Catalog,
) -> Result<(Campaign, String)> {
    if lucky_rolls::should_plan(c, a) {
        if let Some(result) = lucky_rolls::transition(c, actor, a, &dice, cat)? {
            return Ok(result);
        }
    }
    transition_legacy(c, actor, a, dice, cat)
}
fn transition_legacy(
    c: &Campaign,
    actor: &str,
    a: &Action,
    dice: Vec<u8>,
    cat: &Catalog,
) -> Result<(Campaign, String)> {
    information::authorize(c, actor, a)?;
    copies::phase(c, a)?;
    if let Action::SpecialMove { command, reason } = a {
        if matches!(command, special::SpecialCommand::CastMetronome { .. }) {
            will::phase(c, a)?;
            recurring::phase(c, a)?;
            compound::phase(c, a)?;
            tactics::phase(c, a)?;
            abilities::phase(c, a)?;
            field::phase(c, a)?;
            return copies::transition(c, actor, command, reason, &dice, cat);
        }
        if matches!(command, special::SpecialCommand::CastCopy { .. }) {
            return copy_ops::transition(c, actor, command, reason, &dice, cat);
        }
    }
    if let Action::SpecialMove {
        command:
            special::SpecialCommand::RuleHoldHands {
                sequence,
                end_battle: true,
            },
        reason,
    } = a
    {
        return choices::end(c, actor, *sequence, reason, &dice, cat);
    }
    if let Action::Standalone { command, reason } = a {
        return standalone::transition(c, actor, command, reason, &dice, cat);
    }
    if let Action::Form { command, reason } = a {
        return forms::transition(c, actor, command, reason, &dice, cat);
    }
    if let Action::HeldItem {
        command,
        reason: why,
    } = a
    {
        if !matches!(command, items::ItemCommand::Retrieve { .. }) {
            return items::transition(c, actor, command, why, &dice, cat);
        }
    }
    if let Action::ChooseSheerForce {
        combatant_id,
        ignore_added_effects,
        reason: why,
    } = a
    {
        return provenance::choose_sheer_force(
            c,
            actor,
            combatant_id,
            *ignore_added_effects,
            why,
            &dice,
        );
    }
    if let Some(setup) = field::start_setup(a) {
        if ![
            ENGINE,
            SCENE_OPS_ENGINE,
            ITEM_OPS_ENGINE,
            FIELD_OPS_ENGINE,
            TRIGGER_OPS_ENGINE,
            DELAYED_OPS_ENGINE,
            ALLIED_OPS_ENGINE,
            INITIATIVE_OPS_ENGINE,
            CONDITION_OPS_ENGINE,
            DAMAGE_OPS_ENGINE,
            TYPE_OPS_ENGINE,
            STAT_OPS_ENGINE,
            JUDGMENT_ENGINE,
            METRONOME_ENGINE,
            HOLD_HANDS_ENGINE,
            ORDER_UP_ENGINE,
            CRASH_MOVES_ENGINE,
            ELECTRIFY_ENGINE,
            NORMAL_ELECTRIC_ENGINE,
            MAGNET_RISE_ENGINE,
            MAGIC_POWDER_ENGINE,
            EXPLOSION_MOVES_ENGINE,
            FALSE_SWIPE_ENGINE,
            FICKLE_BEAM_ENGINE,
            TELEKINESIS_MOVES_ENGINE,
            DETECTION_MOVES_ENGINE,
            STAT_RESET_MOVES_ENGINE,
            SHELTER_ENGINE,
            DRAGON_CHEER_ENGINE,
            LASER_FOCUS_ENGINE,
            CHARGE_MOVE_ENGINE,
            SELF_AUXILIARY_MOVES_ENGINE,
            TAR_SHOT_ENGINE,
            SPORT_FIELDS_ENGINE,
            AURA_WHEEL_ENGINE,
            FIRST_IMPRESSION_ENGINE,
            TERRAIN_REACTION_ENGINE,
            SPIDER_WEB_ENGINE,
            BATTLEFIELD_SUPPORT_ENGINE,
            PARTNER_MOVES_ENGINE,
            EXISTING_MOVE_COMPLETION_ENGINE,
            RANGE_IMMUNITY_MOVES_ENGINE,
            BYPASS_ATTACKS_ENGINE,
            MOVE_HISTORY_ENGINE,
            MOVE_RESTRICTIONS_ENGINE,
            COST_STAT_MOVES_ENGINE,
            CONTEXT_DAMAGE_MOVES_ENGINE,
            FIELD_CLEANSE_MOVES_ENGINE,
            STACK_STAT_MOVES_ENGINE,
            ACCURACY_LOSS_MOVES_ENGINE,
            DAMAGE_RULE_ATTACKS_ENGINE,
            SUPPORT_STAT_MOVES_ENGINE,
            REMAINING_STAT_ATTACKS_ENGINE,
            ORDINARY_ATTACKS_ENGINE,
            ONGOING_EXCEPTIONS_ENGINE,
            ONGOING_MOVES_ENGINE,
            BASIC_BLOCK_ENGINE,
            ENTRY_HAZARDS_ENGINE,
            DAMAGING_STATS_ENGINE,
            BATTLEFIELD_REVIEW_ENGINE,
            CURE_PROTECTION_ENGINE,
            RECURRING_STATUS_ENGINE,
            COMPOUND_STATUS_ENGINE,
            CHANCE_STATUS_ENGINE,
            DIRECT_STATUS_ENGINE,
            WILL_ENGINE,
            SPITE_ENGINE,
            STATUS_ENGINE,
            IDENTITY_ENGINE,
            ENVIRONMENT_ENGINE,
        ]
        .contains(&c.engine.as_str())
        {
            return Err(error(
                "Upgrade between battles to configure the starting battlefield",
            ));
        }
        gm(c, actor)?;
        field::validate_setup(setup)?;
        field::validate_night_setup(
            setup,
            [
                ENGINE,
                SCENE_OPS_ENGINE,
                ITEM_OPS_ENGINE,
                FIELD_OPS_ENGINE,
                TRIGGER_OPS_ENGINE,
                DELAYED_OPS_ENGINE,
                ALLIED_OPS_ENGINE,
                INITIATIVE_OPS_ENGINE,
                CONDITION_OPS_ENGINE,
                DAMAGE_OPS_ENGINE,
                TYPE_OPS_ENGINE,
                STAT_OPS_ENGINE,
                JUDGMENT_ENGINE,
                METRONOME_ENGINE,
                HOLD_HANDS_ENGINE,
                ORDER_UP_ENGINE,
                CRASH_MOVES_ENGINE,
                ELECTRIFY_ENGINE,
                NORMAL_ELECTRIC_ENGINE,
                MAGNET_RISE_ENGINE,
                MAGIC_POWDER_ENGINE,
                EXPLOSION_MOVES_ENGINE,
                FALSE_SWIPE_ENGINE,
                FICKLE_BEAM_ENGINE,
                TELEKINESIS_MOVES_ENGINE,
                DETECTION_MOVES_ENGINE,
                STAT_RESET_MOVES_ENGINE,
                SHELTER_ENGINE,
                DRAGON_CHEER_ENGINE,
                LASER_FOCUS_ENGINE,
                CHARGE_MOVE_ENGINE,
                SELF_AUXILIARY_MOVES_ENGINE,
                TAR_SHOT_ENGINE,
                SPORT_FIELDS_ENGINE,
                AURA_WHEEL_ENGINE,
                FIRST_IMPRESSION_ENGINE,
                TERRAIN_REACTION_ENGINE,
                SPIDER_WEB_ENGINE,
                BATTLEFIELD_SUPPORT_ENGINE,
                PARTNER_MOVES_ENGINE,
                EXISTING_MOVE_COMPLETION_ENGINE,
                RANGE_IMMUNITY_MOVES_ENGINE,
                BYPASS_ATTACKS_ENGINE,
                MOVE_HISTORY_ENGINE,
                MOVE_RESTRICTIONS_ENGINE,
                COST_STAT_MOVES_ENGINE,
                CONTEXT_DAMAGE_MOVES_ENGINE,
                FIELD_CLEANSE_MOVES_ENGINE,
                STACK_STAT_MOVES_ENGINE,
                ACCURACY_LOSS_MOVES_ENGINE,
                DAMAGE_RULE_ATTACKS_ENGINE,
                SUPPORT_STAT_MOVES_ENGINE,
                REMAINING_STAT_ATTACKS_ENGINE,
                ORDINARY_ATTACKS_ENGINE,
                ONGOING_EXCEPTIONS_ENGINE,
                ONGOING_MOVES_ENGINE,
                BASIC_BLOCK_ENGINE,
                ENTRY_HAZARDS_ENGINE,
                DAMAGING_STATS_ENGINE,
                BATTLEFIELD_REVIEW_ENGINE,
            ]
            .contains(&c.engine.as_str()),
        )?;
    }
    let mut input = std::borrow::Cow::Borrowed(c);
    if matches!(a, Action::EndBattle) && recurring::enabled(c) {
        recurring::before_end(input.to_mut())?;
    }
    if matches!(a, Action::EndBattle) && forms::enabled(c) {
        forms::before_end(input.to_mut())?;
    }
    let money = if matches!(a, Action::EndBattle) {
        scene_ops::end_log(c)
    } else {
        None
    };
    let (mut next, log) = sequencing::transition(&input, actor, a, dice, cat)?;
    if matches!(a, Action::Accuracy { move_name, .. } | Action::AccuracyTargets { move_name, .. } if move_name == "Run Away")
        && battle(c)?.slots_per_side > 0
        && flow(&next)?
            .queue
            .iter()
            .any(|q| q.move_name == "Run Away" && !q.cancelled && q.sequence == c.revision + 1)
    {
        let f = flow_mut(&mut next);
        f.queue.clear();
        f.order.clear();
        f.window = false;
        let (mut ended, end_log) = transition(&next, &c.gm_id, &Action::EndBattle, vec![], cat)?;
        let log = format!("{log} Run Away ended the fight. {end_log}");
        ended.battle_undo = c.battle_undo.clone();
        checkpoint(c, &mut ended, &log);
        return Ok((ended, log));
    }
    let log = match money {
        Some(money) => format!("{log} {money}"),
        None => log,
    };
    if !matches!(a, Action::RollbackBattle { .. }) {
        provenance::tag_actions(c, &mut next, cat)?;
    }
    provenance::lifecycle(c, &mut next, a);
    if !matches!(a, Action::RollbackBattle { .. }) {
        events::lifecycle(&mut next)?;
        if next.battle.as_ref().is_some_and(|b| b.active) {
            items::initialize(&mut next, cat)?;
            items::prune_offers(&mut next);
            items::frisk_lifecycle(&mut next)?;
        } else {
            items::finalize(&mut next, cat)?;
        }
    }
    if (forms::enabled(c) || recurring::enabled(c)) && matches!(a, Action::EndBattle) {
        if let (Some(checkpoint), Some(battle)) = (next.battle_undo.last_mut(), c.battle.as_ref()) {
            checkpoint.battle = battle.clone();
            checkpoint.form_memory = c.form_memory.clone();
        }
    }
    if !matches!(a, Action::RollbackBattle { .. }) && completion::self_faint(c, &mut next)? {
        ability_changes::lifecycle(c, &mut next, cat)?;
        tactics::lifecycle(c, &mut next, cat)?;
        field::lifecycle(c, &mut next, cat)?;
        abilities::lifecycle(c, &mut next)?;
        special::lifecycle(c, &mut next, cat)?;
    }
    forms::lifecycle(c, &mut next, a, cat)?;
    if !matches!(a, Action::RollbackBattle { .. }) {
        information::lifecycle(&mut next, cat)?;
        standalone::lifecycle(&mut next)?;
        items::completion::lifecycle(c, &mut next, cat)?;
        house::lifecycle(c, &mut next);
        compound::lifecycle(c, &mut next, a, cat)?;
        cure_protection::cure_sleep(&mut next, cat)?;
        recurring::lifecycle(&mut next)?;
    }
    if !matches!(a, Action::RollbackBattle { .. }) {
        completion::observe(c, &mut next, cat)?;
        copies::lifecycle(&mut next);
    }
    Ok((next, log))
}
pub fn preview(c: &Campaign, a: &Action, cat: &Catalog) -> Result<ActionPreview> {
    let dice = rules::dice_count(c, a, cat)?;
    if matches!(a, Action::AbilityTransfer { .. }) {
        return Ok(ActionPreview{dice,warnings:vec!["Campaign game-time clock; 24 hours = 1440 minutes. Selection never changes permanent sheets. During combat the GM confirms selection timing; advance time between battles.".into()],source:"MASTER 534,560,563".into()});
    }
    let hidden_items = c
        .battle
        .as_ref()
        .and_then(|b| b.flow.as_ref())
        .is_some_and(|f| f.items.redacted);
    let mut warnings=vec!["Preview rolls no dice and spends no resources. The server validates the current revision on commit.".into()];
    if hidden_items {
        warnings.push("Other trainers' item details are hidden. The server validates the final pools and item interactions.".into());
    }
    if items::enabled(c) {
        // Constant wording avoids leaking another participant's private equipment.
        warnings.push("Only reviewed held-item effects enter automatic pools. Resolve unreviewed effects with the GM, applying Klutz/Magic Room and printed form/type-changing exceptions.".into());
    }
    if interactions::enabled(c) {
        warnings.push("Reviewed stat, trait and chance effects resolve automatically with protection and condition rules. Unsupported added effects require an explicit GM resolution.".into());
    }
    warnings.extend(special::preview_notes(c, a, cat)?);
    warnings.extend(reviewed::notes(c, a));
    warnings.extend(sequencing::notes(c, a));
    if provenance::enabled(c) {
        if let Action::Damage { .. } = a {
            if current(c).is_ok_and(|q| q.sheer_force) {
                warnings.push("Sheer Force: two extra damage dice; this attack's added effects are suppressed.".into());
            }
            if current(c).is_ok_and(|q| provenance::stakeout_bonus(c, q, false) > 0) {
                warnings.push("Stakeout: one extra damage on this first successful attack if the foe is not immune; this consumes its replacement marker.".into());
            }
        }
    }
    if decoys::enabled(c) {
        warnings.push("Decoys: 2 HP; frozen defenses; move effects blocked, environment and existing status still apply. Dynamax, Max Moves and Z-Moves are out of scope.".into());
    }
    if ability_changes::enabled(c) {
        warnings.push("Temporary abilities: scene assignments persist through switching; Trace ends on exit; Gas negates foes in rank-limited range. See ability history for originals and current effects.".into());
    }
    if flow(c).is_ok_and(|f| f.identity_moves) {
        if let Action::Accuracy { move_name, .. } | Action::AccuracyTargets { move_name, .. } = a {
            match move_name.as_str() {
                "Entrainment" => warnings.push("Entrainment replaces the target's ability for the whole scene, even after switching. Unique or unavailable abilities produce no change.".into()),
                "Doodle" => warnings.push("Doodle copies onto the user only; whole scene duration. Unique or unavailable abilities produce no change.".into()),
                "Core Enforcer" => warnings.push("Core Enforcer deals ordinary damage; ability removal requires positive damage from this target to the user this round. Unique abilities remain protected.".into()),
                _ => {}
            }
        }
    }
    if flow(c).is_ok_and(|f| f.spite)
        && matches!(a, Action::Accuracy { move_name, .. } | Action::AccuracyTargets { move_name, .. } if move_name == "Spite")
    {
        warnings.push("Spite reduces target Will to at most 1 and clears pain relief, Chance and pending Fate benefits. Prior spending and completed rolls are not refunded or undone.".into());
    }
    warnings.extend(tactics::preview_notes(c, a, cat)?);
    if will::enabled(c) {
        match a {
            Action::Accuracy { move_name, .. } | Action::AccuracyTargets { move_name, .. } if move_name == "Grudge" =>
                warnings.push("Grudge faints the user, drains target Will to zero and clears core Will benefits. Target rolls recorded Loyalty at each round end: 1 success, then 2, 3 and so on; failure faints it. Switching does not clear the curse.".into()),
            Action::Accuracy { move_name, .. } | Action::AccuracyTargets { move_name, .. } if move_name == "Eerie Spell" =>
                warnings.push("Eerie Spell deals ordinary Psychic sound damage and removes up to 3 current Will per successful unblocked hit. No spending benefit or lasting drain effect is created.".into()),
            Action::SpecialMove { command: special::SpecialCommand::GrudgeCheck { target_id }, .. } => {
                if let Some(g) = flow(c)?.special.grudges.get(target_id) {
                    warnings.push(format!("Grudge: roll target Loyalty; {} successes required. Failure faints the target; success increases next round's requirement by one.", g.difficulty));
                }
            }
            _ => {}
        }
    }
    if let Action::AccuracyTargets {
        combatant_id,
        move_name,
        ..
    } = a
    {
        let m = field::move_data(c, fighter(c, combatant_id)?, &move_entry(cat, move_name)?);
        let (ids, scope) = plan(c, combatant_id, &selected(a), &m)?;
        if let Some(scope) = scope {
            warnings.push(format!(
                "Field scope: {scope}. Reviewed battlefield effects can resolve automatically; unsupported effects require GM adjudication."
            ));
        } else {
            let names = redirect(
                c,
                combatant_id,
                ids,
                (house::enabled(c) && move_name == "Bide")
                    || (special::enabled(c) && special::automatic_allies(&m))
                    || judgment::active(c, &m)
                    || type_ops::snipe(c, &m)
                    || interactions::cover_bypass(c, combatant_id, &m)
                    || m["Attributes"]["SoundMove"] == true
                    || ["Phantom Force", "Shadow Force"].contains(&move_name.as_str()),
            )
            .iter()
            .map(|id| fighter(c, id).map(|p| p.name.clone()))
            .collect::<Result<Vec<_>>>()?;
            warnings.push(format!("Affected Pokemon: {}. One accuracy/action for the move; per-target responses, shared damage dice.", names.join(", ")));
        }
    }
    if field::enabled(c) {
        warnings.push(format!(
            "Effective weather: {:?}; arena effects: {}",
            field::weather(c, None),
            flow(c)?
                .battlefield
                .rules
                .iter()
                .map(|r| format!("{} ({})", r.kind, r.scope))
                .collect::<Vec<_>>()
                .join(", ")
        ));
        if let Action::Damage {
            combatant_id,
            sequence,
            pool_modifier,
            ..
        } = a
        {
            let q = current(c)?;
            let mut temp = old(c);
            install_pending(&mut temp, q);
            let pool = rules::damage_pool(&temp, combatant_id, *sequence, *pool_modifier, cat)?;
            let source = fighter(c, combatant_id)?;
            let target = fighter(c, &q.target_id)?;
            let m = field::move_data(c, source, &move_entry(cat, &q.move_name)?);
            warnings.push(format!("Damage pool {}: attribute {}, power {}, defense {}, STAB {}, critical {}; field dice {:+}, final field reduction {}",pool.dice,pool.attribute,pool.power,pool.defense,pool.stab,pool.critical,field::bonus(c,source,&m)+field::target_bonus(c,target,&m),field::reduction(c,source,target,&m)));
        }
    }
    if let Some(b) = c.battle.as_ref() {
        for p in b.combatants.iter().filter(|p| p.deployed) {
            if ability_changes::enabled(c) && flow(c)?.ability_changes.suppressed.contains(&p.id) {
                warnings.push(format!(
                    "{}: battle ability negated; original {}",
                    p.name,
                    flow(c)?
                        .ability_changes
                        .originals
                        .get(&p.id)
                        .map_or("unresolved", String::as_str)
                ));
                continue;
            }
            if abilities::enabled(c) {
                warnings.push(format!(
                    "{} / {}: {}",
                    p.name,
                    p.selected_ability,
                    abilities::coverage(c, &p.selected_ability)
                        .unwrap_or("Ability mechanics require explicit GM adjudication")
                ));
                continue;
            }
            if let Some(v) = cat.find("abilities", "Name", &p.selected_ability) {
                if let Some(note) = v["Review"]["notes"].as_str() {
                    warnings.push(format!("{} / {}: {note}", p.name, p.selected_ability));
                }
            }
            if !p.has_any_ability(&[
                "Blaze",
                "Overgrow",
                "Swarm",
                "Own Tempo",
                "Oblivious",
                "Thick Fat",
                "Huge Power",
                "Pure Power",
            ]) {
                warnings.push(format!(
                    "{}: {} ability effects require GM adjudication",
                    p.name, p.selected_ability
                ));
            }
        }
    }
    warnings.push("Unreviewed added effects require recorded GM adjudication. Trainer-target damage, lethal wounds and automatic Will recovery are excluded.".into());
    Ok(ActionPreview {
        dice,
        warnings,
        source: "Pokerole 3.0 reviewed definitions; see rules/coverage.json".into(),
    })
}
fn checkpoint(current: &Campaign, next: &mut Campaign, description: &str) {
    if let Some(b) = current.battle.as_ref().filter(|b| b.active) {
        next.battle_undo.push(BattleCheckpoint {
            event_sequence: current.revision + 1,
            description: description.into(),
            battle: b.clone(),
            form_memory: current.form_memory.clone(),
            ability_inheritance: Some(current.ability_inheritance.clone()),
            resources: items::resource_sheets(current, next)
                .into_iter()
                .filter_map(|sheet_id| {
                    current.sheets.get(&sheet_id).map(|s| {
                        (
                            s.id.clone(),
                            BattleResources {
                                equipment: items::enabled(current)
                                    .then(|| items::EquipmentResources::snapshot(s)),
                                hp: s.hp,
                                conditions: s.conditions.clone(),
                                will: s.workflow.as_ref().map(|b| b.will),
                            },
                        )
                    })
                })
                .collect(),
            finished_count: current.finished_battles.len() as u32,
        });
        if next.battle_undo.len() > 20 {
            next.battle_undo.remove(0);
        }
    }
}
fn transition_inner(
    c: &Campaign,
    actor: &str,
    a: &Action,
    dice: Vec<u8>,
    cat: &Catalog,
) -> Result<(Campaign, String)> {
    if let Action::CompoundMove {
        command: command @ compound::CompoundCommand::Crash { .. },
        reason,
    } = a
    {
        return compound::transition(c, actor, command, reason, &dice, cat);
    }
    will::phase(c, a)?;
    if let Action::HeldItem { command, reason } = a {
        recurring::phase(c, a)?;
        compound::phase(c, a)?;
        tactics::phase(c, a)?;
        abilities::phase(c, a)?;
        field::phase(c, a)?;
        return items::transition(c, actor, command, reason, &dice, cat);
    }
    if let Action::AbilityTransfer { command, reason } = a {
        check_count(&dice, 0)?;
        let mut next = c.clone();
        let log = transfers::command(&mut next, actor, command, reason, cat)?;
        if next.battle.as_ref().is_some_and(|b| b.active) {
            ability_changes::lifecycle(c, &mut next, cat)?;
            field::lifecycle(c, &mut next, cat)?;
            abilities::lifecycle(c, &mut next)?;
            extra::lifecycle(c, &mut next, cat)?;
            refresh_initiative(c, &mut next)?;
        }
        if !next.battle.as_ref().is_some_and(|b| b.active) {
            next.battle_undo.clear();
        }
        checkpoint(c, &mut next, &log);
        return Ok((next, log));
    }
    recurring::phase(c, a)?;
    compound::phase(c, a)?;
    tactics::phase(c, a)?;
    abilities::phase(c, a)?;
    field::phase(c, a)?;
    if let Action::CompoundMove { command, reason } = a {
        return compound::transition(c, actor, command, reason, &dice, cat);
    }
    if let Action::RecurringMove { command, reason } = a {
        return recurring::transition(c, actor, command, reason, &dice, cat);
    }
    let mut next = c.clone();
    if let Action::SwitchPokemon {
        outgoing_id,
        gm_override,
        ..
    } = a
    {
        if let Ok(p) = fighter(c, outgoing_id) {
            if !*gm_override
                && (completion::blocked(c, outgoing_id)
                    || if extra::enabled(c) {
                        extra::blocked(c, p, cat) || special::blocked(c, &p.id)
                    } else {
                        field::has(c, "mud", p) && field::grounded(c, p, cat)
                    })
            {
                return Err(error(
                    "This participant is blocked from switching; the GM may record an explicit exception",
                ));
            }
        }
    }
    if let Some(description) = targeting_action(c, &mut next, actor, a, &dice, cat)? {
        if ability_changes::enabled(&next) {
            ability_changes::lifecycle(c, &mut next, cat)?;
            field::lifecycle(c, &mut next, cat)?;
            abilities::lifecycle(c, &mut next)?;
            extra::lifecycle(c, &mut next, cat)?;
            refresh_initiative(c, &mut next)?;
            sync_labels(&mut next);
        }
        checkpoint(c, &mut next, &description);
        return Ok((next, description));
    }
    let description = match a {
        Action::Tactics { command, reason } => {
            tactics::command(&mut next, actor, command, &dice, reason, cat)?
        }
        Action::React {
            combatant_id,
            kind,
            move_name,
            reason,
        } if tactics::enabled(c) && kind == "move" => tactics::react(
            &mut next,
            actor,
            combatant_id,
            move_name,
            None,
            &dice,
            reason,
            cat,
        )?,
        Action::SpecialMove { command, reason } => {
            special::command(&mut next, actor, command, &dice, reason, cat)?
        }
        Action::BattleStat {
            source_id,
            combatant_id,
            stat,
            change,
            reason: r,
        } => {
            gm(c, actor)?;
            reason(r)?;
            if !extra::enabled(c) {
                return Err(error("Upgrade ability rules between battles"));
            }
            if !flow(c)?.queue.is_empty() && !judgment::awaiting(c) {
                return Err(error("Resolve the pending attack before a stat ruling"));
            }
            extra::change_stat(&mut next, source_id, combatant_id, stat, *change)?;
            format!("Sourced stat change {source_id} -> {combatant_id}, {stat} {change:+}: {r}")
        }
        Action::Battlefield { command, reason } => {
            field::command(&mut next, actor, command, &dice, reason, cat)?
        }
        Action::ResolveAbility { .. } => abilities::resolve(c, &mut next, actor, a, &dice, cat)?,
        Action::InflictStatus {
            combatant_id,
            source_id,
            kind,
            detail,
            rounds,
            reason: r,
        } => {
            gm(c, actor)?;
            reason(r)?;
            if !abilities::enabled(c) {
                return Err(error("Upgrade the engine to track ability status sources"));
            }
            abilities::inflict(
                &mut next,
                source_id,
                combatant_id,
                kind,
                detail,
                *rounds,
                cat,
            )?;
            format!("GM recorded {kind} from {source_id} to {combatant_id}: {r}")
        }
        Action::SetBattleRange { .. }
        | Action::CoverAlly { .. }
        | Action::AdjudicateField { .. }
        | Action::RemoveFieldEffect { .. } => unreachable!(),
        Action::BreakIce {
            combatant_id,
            target_id,
            move_name,
            reason: r,
        } => {
            owner(c, actor, combatant_id)?;
            reason(r)?;
            let base = ice_attack(c, combatant_id, target_id, move_name, cat)?;
            check_count(&dice, dice_count(c, a, cat)?)?;
            let p = fighter(c, combatant_id)?;
            let m = move_entry(cat, move_name)?;
            let low = items::reduce_low_accuracy(
                c,
                combatant_id,
                m["Attributes"]["AccuracyReduction"]
                    .as_i64()
                    .unwrap_or(0)
                    .min(0) as i32,
            );
            let net = (action_success(&mut next, combatant_id, &dice, base) + low).max(0)
                + i32::from(p.runtime.fate_pending);
            let required = p.actions + 1;
            let pp = fighter_mut(&mut next, combatant_id)?;
            pp.actions += 1;
            pp.used_moves.push(move_name.clone());
            if net >= required as i32 {
                if rules::type_effect(m["Type"].as_str().unwrap_or(""), "Ice")? > 0 {
                    fighter_mut(&mut next, target_id)?
                        .runtime
                        .statuses
                        .retain(|s| s.kind != "Frozen Solid");
                } else {
                    flow_mut(&mut next).queue.push(QueuedAction {
                        response_to: None,
                        actor_id: combatant_id.clone(),
                        target_id: target_id.clone(),
                        sequencing_penalty: false,
                        sheer_force: false,
                        special_index: 0,
                        move_name: move_name.clone(),
                        sequence: c.revision + 1,
                        successes: net,
                        critical: net >= required as i32 + extra::critical_margin(c, p, &m),
                        timing: "main".into(),
                        priority: 0,
                        cancelled: false,
                        damage_done: false,
                        damage: 0,
                        raw_damage_successes: 0,
                        ice: true,
                        targets: vec![],
                        field_scope: None,
                        shared_dice: vec![],
                        damage_modifiers: None,
                        damage_context: None,
                        defense_key: String::new(),
                    });
                    flow_mut(&mut next).window = false;
                }
            } else if confusion(c, p) > 0 {
                fighter_mut(&mut next, combatant_id)?.hp = (p.hp - 1).max(0);
            }
            format!("Ice attack {move_name}: {dice:?}; {net} successes, requires {required}. {r}")
        }
        Action::AdjustWill {
            combatant_id,
            will,
            reason: r,
        } => {
            gm(c, actor)?;
            reason(r)?;
            let p = fighter(c, combatant_id)?;
            let max = rules::score(&rules::effective_sheet(c, p)?, "Will")?;
            if !(0..=max).contains(will) {
                return Err(error(
                    "Will correction must stay within the derived maximum",
                ));
            }
            fighter_mut(&mut next, combatant_id)?.runtime.will = *will;
            format!("GM corrected encounter Will to {will}: {r}")
        }
        Action::AuthorizeWill {
            combatant_id,
            enabled,
            reason: r,
        } => {
            gm(c, actor)?;
            reason(r)?;
            fighter(c, combatant_id)?;
            fighter_mut(&mut next, combatant_id)?.runtime.will_enabled = *enabled;
            format!("GM authorized Will={enabled}: {r}")
        }
        Action::AdjudicateStatus {
            combatant_id,
            damage,
            reason: r,
        } => {
            gm(c, actor)?;
            reason(r)?;
            if flow(c)?.status_escalation {
                return Err(error("Severe status damage is automatic; use an explicit HP correction for a GM exception"));
            }
            if !(0..=999).contains(damage) {
                return Err(error("Status damage must be 0-999"));
            }
            let round = battle(c)?.round;
            if battle(c)?.automatic_validation
                && (!flow(c)?.order.is_empty() || !flow(c)?.queue.is_empty())
            {
                return Err(error(
                    "Record severe status outcomes at round end, after all turns and chains",
                ));
            }
            let ring = house::ring(c, fighter(c, combatant_id)?);
            let p = fighter_mut(&mut next, combatant_id)?;
            if p.runtime.adjudicated_round == round {
                return Err(error("Status outcome already recorded this round"));
            }
            if !p
                .runtime
                .statuses
                .iter()
                .any(|s| ["Burn 3", "Badly Poisoned"].contains(&s.kind.as_str()))
            {
                return Err(error("No ambiguous severe status to adjudicate"));
            }
            if abilities::enabled(c)
                && !ring
                && *damage > 0
                && (p.has_ability("Magic Guard")
                    || (p.has_ability("Immunity")
                        && !p.runtime.statuses.iter().any(|s| s.kind == "Burn 3")))
            {
                return Err(error("Immunity prevents poison damage; use an explicit resource override for another damage source"));
            }
            p.runtime.adjudicated_round = round;
            p.hp = (p.hp - damage).max(0);
            format!("GM resolved ambiguous severe status for round {round}: {damage} damage. {r}")
        }
        Action::TakeHeldTurn {
            combatant_id,
            reason: r,
        } => {
            owner(c, actor, combatant_id)?;
            ready(c, combatant_id)?;
            reason(r)?;
            let f = flow(c)?;
            if !f.started
                || !f.queue.is_empty()
                || f.deferred.is_some()
                || !f.held.contains(combatant_id)
                || f.order.is_empty()
            {
                return Err(error("A held turn can resume between completed action chains while the round is active"));
            }
            let index = f
                .order
                .iter()
                .position(|id| id == combatant_id)
                .ok_or_else(|| error("Held participant is no longer active"))?;
            let deferred = f.order.get(f.cursor).cloned();
            let f = flow_mut(&mut next);
            f.deferred = deferred;
            f.held.remove(combatant_id);
            f.cursor = index;
            f.turn += 1;
            f.reacted.clear();
            format!("Held turn resumed: {r}")
        }
        Action::StartTurns => {
            gm(c, actor)?;
            let b = battle(c)?;
            if flow(c)?.started || !flow(c)?.queue.is_empty() || abilities::pending(c) {
                return Err(error("Turns already started"));
            }
            let mut order = b
                .combatants
                .iter()
                .filter(|p| p.deployed && p.hp > 0 && p.available_round <= b.round)
                .collect::<Vec<_>>();
            if order.iter().any(|p| !p.initiative_rolled) {
                return Err(error("Roll initiative for every active combatant"));
            }
            let base = |p: &Combatant| -> Result<i32> {
                let s = rules::effective_sheet(c, p)?;
                Ok(rules::score(&s, "Dexterity")?
                    + rules::score(&s, "Alert")?
                    + if crate::creation::rank(&s.rank).is_some_and(|r| r >= 6) {
                        3
                    } else {
                        0
                    })
            };
            for p in &order {
                base(p)?;
            }
            order.sort_by_key(|p| (-p.initiative, -base(p).unwrap()));
            if order.windows(2).any(|v| {
                extra::order_group(c, v[0]) == extra::order_group(c, v[1])
                    && v[0].initiative == v[1].initiative
                    && base(v[0]).unwrap() == base(v[1]).unwrap()
            }) {
                return Err(error(
                    "Unresolved initiative tie; GM rerolls the tied combatants",
                ));
            }
            if field::enabled(c)
                && order
                    .first()
                    .is_some_and(|p| field::has(c, "Trick Room", p))
            {
                order.reverse();
            }
            extra::order(c, &mut order);
            initiative_ops::order(c, &mut order);
            let f = flow_mut(&mut next);
            f.order = order.iter().map(|p| p.id.clone()).collect();
            f.started = true;
            f.turn += 1;
            f.cursor = 0;
            initiative_ops::start_turns(&mut next)?;
            delayed_ops::start_turns(&mut next)?;
            field::start(&mut next, cat)?;
            extra::round_start(&mut next)?;
            "Initiative order confirmed; turns started".into()
        }
        Action::PassTurn {
            combatant_id,
            reason: r,
        } => {
            owner(c, actor, combatant_id)?;
            turn(c, combatant_id)?;
            reason(r)?;
            let round = battle(c)?.round;
            let p = fighter_mut(&mut next, combatant_id)?;
            if p.hp == 0 || p.actions >= 5 {
                return Err(error("No active turn available"));
            }
            if status(p, "Flinch") {
                p.actions += 1;
                p.runtime.statuses.retain(|s| s.kind != "Flinch");
            } else if p.runtime.recharge_actions > 0 && p.runtime.recharge_round <= round {
                p.actions += 1;
                p.runtime.recharge_actions -= 1;
            } else {
                if status(p, "Sleep")
                    && battle(c)?.automatic_validation
                    && !(extra::enabled(c) && p.has_ability("Comatose"))
                {
                    return Err(error(
                        "Check Sleep at the start of this turn; waking consumes an action",
                    ));
                }
                flow_mut(&mut next).held.insert(combatant_id.clone());
            }
            advance(&mut next);
            format!("Held action: {r}")
        }
        Action::Accuracy {
            combatant_id,
            move_name,
            pool_modifier,
            success_modifier,
            reason: r,
            ..
        }
        | Action::AccuracyTargets {
            combatant_id,
            move_name,
            pool_modifier,
            success_modifier,
            reason: r,
            ..
        } => {
            owner(c, actor, combatant_id)?;
            if !initiative_ops::pre_start(c, combatant_id, move_name) {
                turn(c, combatant_id)?;
            }
            initiative_ops::action_guard(c, combatant_id, move_name)?;
            special::ready_move(c, combatant_id, move_name)?;
            reason(r)?;
            if actor != c.gm_id && (*pool_modifier != 0 || *success_modifier != 0) {
                return Err(AppError::new("permission", "Modifiers require GM"));
            }
            if !(-20..=20).contains(success_modifier) {
                return Err(error("Success modifier outside bounds"));
            }
            let p = fighter(c, combatant_id)?;
            let m = field::move_data(c, p, &move_entry(cat, move_name)?);
            if matches!(a, Action::AccuracyTargets { .. }) {
                require_targeting(c)?;
            }
            let (targets, field_scope) = plan(c, combatant_id, &selected(a), &m)?;
            if m["Target"] == "Random Foe" && actor != c.gm_id {
                return Err(error("GM must record the randomly selected foe"));
            }
            completion::order_up_attempt(&mut next, combatant_id, &m, cat)?;
            break_cover(&mut next, combatant_id);
            let targets = redirect(
                &next,
                combatant_id,
                targets,
                (house::enabled(c) && move_name == "Bide")
                    || (special::enabled(c) && special::automatic_allies(&m))
                    || interactions::cover_bypass(c, combatant_id, &m)
                    || judgment::active(c, &m)
                    || type_ops::snipe(c, &m)
                    || m["Attributes"]["SoundMove"] == true
                    || ["Phantom Force", "Shadow Force"].contains(&move_name.as_str()),
            );
            let targets = tactics::redirect_move(c, combatant_id, targets, &m, cat)?;
            initiative_ops::encore_guard(c, combatant_id, move_name, &targets)?;
            initiative_ops::log_move(&mut next, combatant_id, move_name, &targets);
            trigger_ops::declared(&mut next, combatant_id, &m);
            if reviewed::enabled(c)
                && completion::definition(c, "Shelter").is_none()
                && !events::enabled(c)
                && !items::enabled(c)
                && targets.len() > 1
            {
                let mut penalties = targets
                    .iter()
                    .map(|id| fighter(c, id).map(|t| reviewed::accuracy_penalty(c, p, t, 0)))
                    .collect::<Result<Vec<_>>>()?;
                penalties.sort();
                penalties.dedup();
                if penalties.len() > 1 {
                    return Err(AppError::new("manual_rule","Mixed target accuracy from Tangled Feet requires GM adjudication of the shared accuracy roll"));
                }
            }
            let target = targets
                .first()
                .cloned()
                .unwrap_or_else(|| combatant_id.clone());
            if p.runtime
                .statuses
                .iter()
                .any(|s| s.kind == "Disable" && s.detail == *move_name)
            {
                return Err(error("This move is disabled"));
            }
            let (base, target_pools) = standalone::accuracy_plan(c, a, cat)?;
            check_count(&dice, dice_count(c, a, cat)?)?;
            if m["Category"] != "Support" {
                house::attacked(&mut next, combatant_id, &targets);
            }
            let low = m["Attributes"]["AccuracyReduction"]
                .as_i64()
                .unwrap_or(0)
                .min(0) as i32
                - abilities::low_accuracy(c, p, &m)
                - field::low_accuracy(c, p, &m);
            let common_low = low - special::low_accuracy(c, combatant_id);
            let low =
                reviewed::accuracy_penalty(c, p, special::registered(c, &target)?, common_low);
            let shield_penalty = shield_attempt(&mut next, combatant_id, &m)?;
            let shield_penalty = if reviewed::enabled(c) && p.has_ability("Keen Eye") {
                0
            } else {
                shield_penalty
            };
            let pain_exempt = pain_exempt(c, p, &m)?;
            let saved_pain = fighter_mut(&mut next, combatant_id)?.runtime.pain_ignored;
            if pain_exempt {
                fighter_mut(&mut next, combatant_id)?.runtime.pain_ignored = 3;
            }
            let raw = action_success(&mut next, combatant_id, &dice, base) + success_modifier
                - shield_penalty;
            let low = type_ops::accuracy_floor(c, p, &m, low);
            let net = (raw + low).max(0)
                + i32::from(p.runtime.fate_pending)
                + type_ops::accuracy_gain(c, combatant_id, Some(&target), true);
            type_ops::consume_gain(&mut next, combatant_id, &targets, true);
            allied_ops::consume_accuracy(&mut next, combatant_id);
            fighter_mut(&mut next, combatant_id)?.runtime.pain_ignored = saved_pain;
            let required = p.actions + 1;
            let net = if move_name == "Sky Uppercut" && special::vulnerable(c, &target, move_name) {
                net.max(required as i32)
            } else {
                net
            };
            let mut target_outcomes = BTreeMap::new();
            if completion::definition(c, "Shelter").is_some()
                || standalone::enabled(c)
                || ((events::enabled(c) || items::enabled(c)) && targets.len() > 1)
            {
                for id in &targets {
                    let low =
                        reviewed::accuracy_penalty(c, p, special::registered(c, id)?, common_low);
                    let target_raw = if let Some(n) = target_pools.get(id) {
                        standalone::accuracy_success(c, p, &dice, *n, base, pain_exempt)
                            + success_modifier
                            - shield_penalty
                    } else {
                        raw
                    };
                    let low = type_ops::accuracy_floor(c, p, &m, low);
                    let n = (target_raw + low).max(0)
                        + i32::from(p.runtime.fate_pending)
                        + type_ops::accuracy_gain(c, combatant_id, Some(id), true);
                    let critical = m["Category"] != "Support"
                        && n >= required as i32 + extra::critical_margin(c, p, &m);
                    target_outcomes.insert(id.clone(), (n, critical));
                }
            }
            let net = target_outcomes
                .values()
                .map(|(n, _)| *n)
                .max()
                .unwrap_or(net);
            extra::accuracy_attempt(&mut next, combatant_id, &m, cat, required)?;
            fighter_mut(&mut next, combatant_id)?.actions += 1;
            fighter_mut(&mut next, combatant_id)?
                .used_moves
                .push(move_name.clone());
            if net >= required as i32 {
                let critical = m["Category"] != "Support"
                    && net >= required as i32 + extra::critical_margin(c, p, &m);
                flow_mut(&mut next).queue.push(QueuedAction {
                    response_to: None,
                    actor_id: combatant_id.clone(),
                    target_id: target.clone(),
                    sequencing_penalty: false,
                    sheer_force: false,
                    special_index: 0,
                    move_name: move_name.clone(),
                    sequence: c.revision + 1,
                    successes: net,
                    critical,
                    timing: "main".into(),
                    priority: 0,
                    cancelled: false,
                    damage_done: false,
                    damage: 0,
                    raw_damage_successes: 0,
                    ice: false,
                    targets: vec![],
                    field_scope: None,
                    shared_dice: vec![],
                    damage_modifiers: None,
                    damage_context: None,
                    defense_key: String::new(),
                });
                let q = flow_mut(&mut next).queue.last_mut().unwrap();
                q.field_scope = field_scope;
                q.defense_key = if tactics::enabled(c) && m["Category"] == "Support" {
                    "Support"
                } else if m["Category"] == "Physical" || completion::physical_defense(c, &m) {
                    "Defense"
                } else {
                    "SpecialDefense"
                }
                .into();
                if targets.len() > 1 || (tactics::enabled(c) && !targets.is_empty()) {
                    q.targets = targets
                        .into_iter()
                        .map(|target_id| {
                            let outcome = target_outcomes.get(&target_id);
                            let missed = outcome.is_some_and(|(n, _)| *n < required as i32);
                            TargetImpact {
                                target_id,
                                successes: outcome.map(|(n, _)| *n),
                                critical: outcome.map(|(_, critical)| *critical),
                                responded: missed,
                                avoided: missed,
                                resolved: false,
                            }
                        })
                        .collect();
                }
                flow_mut(&mut next).window =
                    target != *combatant_id && special::registered(c, &target)?.hp > 0;
                if flow(&next)?.queue[0].field_scope.is_some() {
                    flow_mut(&mut next).window = false;
                }
                prepare_targets(&mut next);
            } else {
                extra::consume_charge(&mut next, combatant_id, &m);
                if confusion(c, p) > 0 {
                    fighter_mut(&mut next, combatant_id)?.hp = (p.hp - 1).max(0);
                }
                let missed_targets = target_outcomes
                    .into_iter()
                    .map(|(target_id, (n, critical))| TargetImpact {
                        target_id,
                        successes: Some(n),
                        critical: Some(critical),
                        responded: true,
                        avoided: true,
                        resolved: true,
                    })
                    .collect();
                sequencing::missed_with_targets(
                    &mut next,
                    combatant_id,
                    move_name,
                    net,
                    missed_targets,
                );
                if !sequencing::waiting(&next) {
                    advance(&mut next);
                }
            }
            provenance::tag_actions(c, &mut next, cat)?;
            special::after_accuracy(&mut next, combatant_id, &m, net >= required as i32, cat)?;
            condition_ops::accuracy(&mut next, combatant_id, move_name, net >= required as i32)?;
            scene_ops::accuracy(&mut next, combatant_id, move_name, net >= required as i32)?;
            items::commit_item_move(c, &mut next, combatant_id, move_name, c.revision + 1, cat)?;
            format!("{move_name}: server dice {dice:?}, {net} successes, requires {required}. {r}")
        }
        Action::React {
            combatant_id,
            kind,
            move_name,
            reason: r,
        } => {
            owner(c, actor, combatant_id)?;
            reason(r)?;
            let base = reaction_pool(c, combatant_id, kind, move_name, cat)?;
            check_count(&dice, dice_count(c, a, cat)?)?;
            let incoming = incoming(c)?.clone();
            let p = fighter(c, combatant_id)?;
            let low = if kind == "move" {
                let resolved_move = field::move_data(c, p, &move_entry(cat, move_name)?);
                resolved_move["Attributes"]["AccuracyReduction"]
                    .as_i64()
                    .unwrap_or(0)
                    .min(0) as i32
                    - abilities::low_accuracy(c, p, &resolved_move)
                    - field::low_accuracy(c, p, &resolved_move)
                    - if completion::definition(c, "Shelter").is_some() {
                        special::low_accuracy(c, combatant_id)
                    } else {
                        completion::accuracy_loss(c, combatant_id)
                    }
            } else {
                0
            };
            let low = if kind == "move" {
                let penalty =
                    reviewed::accuracy_penalty(c, p, fighter(c, &incoming.actor_id)?, low);
                type_ops::accuracy_floor(
                    c,
                    p,
                    &field::move_data(c, p, &move_entry(cat, move_name)?),
                    penalty,
                )
            } else {
                low
            };
            let shield_penalty = if kind == "move" {
                shield_attempt(&mut next, combatant_id, &move_entry(cat, move_name)?)?
            } else {
                0
            };
            let shield_penalty = if reviewed::enabled(c) && p.has_ability("Keen Eye") {
                0
            } else {
                shield_penalty
            };
            let saved_pain = fighter_mut(&mut next, combatant_id)?.runtime.pain_ignored;
            if (kind == "move"
                || (kind == "clash"
                    && standalone::enabled(c)
                    && p.has_ability("Torrent")
                    && field::move_data(c, p, &move_entry(cat, move_name)?)["Type"] == "Water"))
                && pain_exempt(c, p, &field::move_data(c, p, &move_entry(cat, move_name)?))?
            {
                fighter_mut(&mut next, combatant_id)?.runtime.pain_ignored = 3;
            }
            let net = (action_success(&mut next, combatant_id, &dice, base) + low - shield_penalty)
                .max(0)
                + i32::from(p.runtime.fate_pending)
                + type_ops::accuracy_gain(
                    c,
                    combatant_id,
                    Some(&incoming.actor_id),
                    kind == "move",
                );
            type_ops::consume_gain(
                &mut next,
                combatant_id,
                std::slice::from_ref(&incoming.actor_id),
                kind == "move",
            );
            fighter_mut(&mut next, combatant_id)?.runtime.pain_ignored = saved_pain;
            fighter_mut(&mut next, combatant_id)?.actions += 1;
            fighter_mut(&mut next, combatant_id)?.reactions += 1;
            initiative_ops::evaded(&mut next, combatant_id, kind);
            if kind != "clash" {
                flow_mut(&mut next).reacted.insert(combatant_id.clone());
            }
            responded(&mut next);
            if kind != "evade" {
                let declared = field::move_data(c, p, &move_entry(cat, move_name)?);
                completion::order_up_attempt(&mut next, combatant_id, &declared, cat)?;
            }
            break_cover(&mut next, combatant_id);
            if kind == "clash" {
                let resolved = field::move_data(c, p, &move_entry(cat, move_name)?);
                completion::charge_attempt(&mut next, combatant_id, &resolved, cat)?;
                completion::laser_attempt(&mut next, combatant_id, &resolved, p.actions + 1)?;
                completion::electrify_attempt(&mut next, combatant_id, &resolved)?;
                items::commit_item_move(
                    c,
                    &mut next,
                    combatant_id,
                    move_name,
                    incoming.sequence,
                    cat,
                )?;
            }
            if kind == "evade" || kind == "clash" {
                if kind == "clash" {
                    fighter_mut(&mut next, combatant_id)?
                        .used_moves
                        .push(move_name.clone());
                }
                if net >= incoming.successes {
                    avoid(
                        &mut next,
                        kind == "clash"
                            && move_entry(cat, &incoming.move_name)?["Target"] == "Area",
                    );
                    if kind == "clash" {
                        let attack = field::move_data(
                            c,
                            fighter(c, &incoming.actor_id)?,
                            &move_entry(cat, &incoming.move_name)?,
                        );
                        let defend = field::move_data(c, p, &move_entry(cat, move_name)?);
                        let mut to_def = clash_damage(
                            c,
                            &incoming.actor_id,
                            &incoming.target_id,
                            &attack,
                            incoming.sequence,
                            cat,
                        )?;
                        let mut to_att = clash_damage(
                            c,
                            &incoming.target_id,
                            &incoming.actor_id,
                            &defend,
                            incoming.sequence,
                            cat,
                        )?;
                        if abilities::enabled(c) {
                            to_def = abilities::clash_amount(
                                &mut next,
                                &incoming.target_id,
                                &attack,
                                to_def,
                                &incoming.actor_id,
                                cat,
                            )?;
                            if tactics::enabled(c) && incoming.targets.len() > 1 {
                                tactics::queue_clash(&mut next, &incoming, move_name, to_att, cat)?;
                                to_att = 0;
                            } else {
                                to_att = abilities::clash_amount(
                                    &mut next,
                                    &incoming.actor_id,
                                    &defend,
                                    to_att,
                                    &incoming.target_id,
                                    cat,
                                )?;
                            }
                        }
                        let attacker_hp = fighter(c, &incoming.actor_id)?.hp;
                        let counter = QueuedAction {
                            response_to: None,
                            actor_id: incoming.target_id.clone(),
                            target_id: incoming.actor_id.clone(),
                            move_name: move_name.clone(),
                            ..incoming.clone()
                        };
                        let deferred_counter = tactics::enabled(c) && incoming.targets.len() > 1;
                        let def_decoy = decoys::damage(&mut next, &incoming, &attack, to_def);
                        let att_decoy = !deferred_counter
                            && decoys::damage(&mut next, &counter, &defend, to_att);
                        // Apply simultaneous damage before either hit callback; never overwrite retaliation HP.
                        if !def_decoy {
                            to_def = completion::non_fainting_damage(
                                &next,
                                &incoming.move_name,
                                p.hp,
                                to_def,
                            );
                            fighter_mut(&mut next, &incoming.target_id)?.hp =
                                (p.hp - to_def).max(0);
                        }
                        if !deferred_counter && !att_decoy {
                            to_att = completion::non_fainting_damage(
                                &next,
                                &counter.move_name,
                                attacker_hp,
                                to_att,
                            );
                            fighter_mut(&mut next, &incoming.actor_id)?.hp =
                                (attacker_hp - to_att).max(0);
                        }
                        if !def_decoy {
                            abilities::hit(&mut next, &incoming, p.hp, &attack, cat)?;
                        }
                        if !deferred_counter && !att_decoy {
                            abilities::hit(&mut next, &counter, attacker_hp, &defend, cat)?;
                        }
                    }
                }
                close(&mut next);
            } else {
                let m = field::move_data(c, p, &move_entry(cat, move_name)?);
                let (timing, priority) = if let Some(n) = m["Attributes"]["Reaction"]
                    .as_str()
                    .and_then(|n| n.parse::<i32>().ok())
                {
                    ("before", n)
                } else {
                    (
                        "after",
                        m["Attributes"]["LateReaction"]
                            .as_str()
                            .and_then(|n| n.parse::<i32>().ok())
                            .ok_or_else(|| error("Reaction priority unresolved"))?,
                    )
                };
                let required = p.actions + 1;
                fighter_mut(&mut next, combatant_id)?
                    .used_moves
                    .push(move_name.clone());
                extra::accuracy_attempt(&mut next, combatant_id, &m, cat, required)?;
                if net >= required as i32 {
                    flow_mut(&mut next).queue.push(QueuedAction {
                        response_to: if (house::enabled(c) && move_name == "Mirror Coat")
                            || (compound::enabled(c)
                                && move_name == "Upper Hand"
                                && incoming.timing != "main")
                        {
                            Some(incoming.sequence)
                        } else {
                            None
                        },
                        actor_id: combatant_id.clone(),
                        target_id: if m["Target"] == "Self"
                            || (special::enabled(c) && special::ally_shield(&m))
                        {
                            combatant_id.clone()
                        } else {
                            incoming.actor_id.clone()
                        },
                        sequencing_penalty: false,
                        sheer_force: false,
                        special_index: 0,
                        move_name: move_name.clone(),
                        sequence: c.revision + 1,
                        successes: net,
                        critical: m["Category"] != "Support"
                            && net >= required as i32 + extra::critical_margin(c, p, &m),
                        timing: timing.into(),
                        priority,
                        cancelled: false,
                        damage_done: false,
                        damage: 0,
                        raw_damage_successes: 0,
                        ice: false,
                        targets: vec![],
                        field_scope: None,
                        shared_dice: vec![],
                        damage_modifiers: None,
                        damage_context: None,
                        defense_key: String::new(),
                    });
                    if special::enabled(c) && special::ally_shield(&m) {
                        let targets = special::allies(c, combatant_id)?;
                        flow_mut(&mut next).queue.last_mut().unwrap().targets = targets
                            .into_iter()
                            .map(|target_id| TargetImpact {
                                successes: None,
                                critical: None,
                                target_id,
                                responded: true,
                                avoided: false,
                                resolved: false,
                            })
                            .collect();
                    }
                    let can_clash = m["Target"] != "Self"
                        && rules::base_sheet(&next, fighter(&next, &incoming.actor_id)?)?
                            .moves
                            .iter()
                            .any(|name| {
                                reaction_pool(&next, &incoming.actor_id, "clash", name, cat).is_ok()
                            });
                    if m["Target"] == "Self"
                        || (special::enabled(c) && special::ally_shield(&m))
                        || (flow(&next)?.reacted.contains(&incoming.actor_id) && !can_clash)
                    {
                        close(&mut next);
                    }
                } else {
                    if confusion(c, p) > 0 {
                        fighter_mut(&mut next, combatant_id)?.hp = (p.hp - 1).max(0);
                    }
                    close(&mut next);
                }
            }
            provenance::tag_actions(c, &mut next, cat)?;
            special::after_reaction(&mut next, combatant_id, kind, cat)?;
            if kind == "clash" || kind == "move" {
                compound::missed(
                    &mut next,
                    combatant_id,
                    move_name,
                    net >= if kind == "clash" {
                        incoming.successes
                    } else {
                        p.actions as i32 + 1
                    },
                );
            }
            if kind != "evade" {
                items::commit_item_move(
                    c,
                    &mut next,
                    combatant_id,
                    move_name,
                    if kind == "clash" {
                        incoming.sequence
                    } else {
                        c.revision + 1
                    },
                    cat,
                )?;
            }
            format!(
                "{kind} {move_name}: {dice:?}, {net} successes against {}. {r}",
                incoming.successes
            )
        }
        Action::PassReaction {
            combatant_id,
            reason: r,
        } => {
            owner(c, actor, combatant_id)?;
            reason(r)?;
            let f = flow(c)?;
            if !f.window || incoming(c).map_or(true, |q| q.target_id != *combatant_id) {
                return Err(error("Only the current targeted combatant can pass"));
            }
            responded(&mut next);
            close(&mut next);
            format!("Reaction passed: {r}")
        }
        Action::Damage {
            combatant_id,
            sequence,
            ..
        } => {
            owner(c, actor, combatant_id)?;
            let mut damage_campaign = c.clone();
            items::capture_damage(&mut damage_campaign, current(c)?, cat)?;
            items::capture_damage(&mut next, current(c)?, cat)?;
            let tar_fire = completion::definition(c, "Tar Shot").is_some()
                && completion::typed_effectiveness(
                    c,
                    &field::move_data(
                        c,
                        fighter(c, combatant_id)?,
                        &move_entry(cat, &current(c)?.move_name)?,
                    ),
                    fighter(c, &current(c)?.target_id)?,
                    0,
                ) == 1;
            if (abilities::enabled(c) || items::enabled(c))
                && (!current(c)?.targets.is_empty()
                    || tar_fire
                    || (completion::definition(c, "Foresight").is_some()
                        && field::detected(c, combatant_id, &current(c)?.target_id))
                    || completion::plasma(c, fighter(c, combatant_id)?))
                && current(c)?.damage_context.is_none()
            {
                let p = fighter(c, combatant_id)?;
                let context = abilities::DamageContext {
                    rivalry: standalone::rivalry_snapshot(c, p)?,
                    torrent_bonus: if standalone::enabled(c) {
                        Some(standalone::torrent(
                            c,
                            p,
                            &field::move_data(c, p, &move_entry(cat, &current(c)?.move_name)?),
                            p.hp,
                            None,
                        )?)
                    } else {
                        None
                    },
                    expert_belt: items::expert_belt(c, &p.id),
                    item_damage_bonus: items::damage_dice_bonus(
                        c,
                        p,
                        *sequence,
                        &field::move_data(c, p, &move_entry(cat, &current(c)?.move_name)?),
                        cat,
                    )?,
                    base_stats: rules::base_sheet(c, p)?.stats,
                    special_bonus: if special::enabled(c) {
                        battle(c)?
                            .combatants
                            .iter()
                            .filter(|t| {
                                t.deployed
                                    && t.hp > 0
                                    && (completion::definition(c, "Tar Shot").is_none()
                                        || current(c).is_ok_and(|q| {
                                            q.target_id == t.id
                                                || q.targets.iter().any(|v| v.target_id == t.id)
                                        }))
                            })
                            .map(|t| {
                                Ok((
                                    t.id.clone(),
                                    special::bonus(
                                        c,
                                        p,
                                        t,
                                        &field::move_data(
                                            c,
                                            p,
                                            &move_entry(cat, &current(c)?.move_name)?,
                                        ),
                                        cat,
                                    )?,
                                ))
                            })
                            .collect::<Result<BTreeMap<_, _>>>()?
                    } else {
                        BTreeMap::new()
                    },
                    ability_sources: if extra::enabled(c) {
                        battle(c)?.combatants.clone()
                    } else {
                        vec![]
                    },
                    field_snapshot: if field::enabled(c) {
                        Some(field::snapshot(c, cat)?)
                    } else {
                        None
                    },
                    stats: rules::effective_sheet(c, p)?.stats,
                    hp: p.hp,
                    pain_ignored: p.runtime.pain_ignored,
                    counters: p.runtime.ability.counters.clone(),
                    statuses: p.runtime.statuses.clone(),
                    love_resisted_turn: p.runtime.love_resisted_turn,
                    types: field::types(c, p, cat)?,
                    field_bonus: field::bonus(
                        c,
                        p,
                        &if completion::definition(c, "Tar Shot").is_some() {
                            field::move_data(c, p, &move_entry(cat, &current(c)?.move_name)?)
                        } else {
                            move_entry(cat, &current(c)?.move_name)?
                        },
                    ),
                };
                flow_mut(&mut damage_campaign).queue[0].damage_context = Some(context);
            }
            let c = &damage_campaign;
            let q = current(c)?.clone();
            if q.actor_id != *combatant_id || q.sequence != *sequence || q.damage_done {
                return Err(error("Resolve the first pending action"));
            }
            if q.ice {
                if let Action::Damage {
                    pool_modifier,
                    success_modifier,
                    damage_modifier,
                    reason: r,
                    ..
                } = a
                {
                    reason(r)?;
                    if !(-20..=20).contains(pool_modifier)
                        || !(-20..=20).contains(success_modifier)
                        || !(-20..=20).contains(damage_modifier)
                    {
                        return Err(error("Modifiers outside -20 to 20"));
                    }
                    if actor != c.gm_id
                        && (*pool_modifier != 0 || *success_modifier != 0 || *damage_modifier != 0)
                    {
                        return Err(AppError::new("permission", "Modifiers require GM"));
                    }
                    let n = ice_damage_pool(c, &q, *pool_modifier, cat)?;
                    check_count(&dice, n)?;
                    let raw = rules::successes(&dice);
                    let m = move_entry(cat, &q.move_name)?;
                    let p = fighter(c, &q.actor_id)?;
                    let pain = if m["Damage1"] == "Vitality"
                        || type_ability(c, p, m["Type"].as_str().unwrap_or(""))
                    {
                        0
                    } else {
                        (rules::pain(p.hp, p.max_hp) - p.runtime.pain_ignored).max(0)
                    };
                    let amount = ((raw - pain + success_modifier).max(1) + damage_modifier).max(0);
                    let t = fighter_mut(&mut next, &q.target_id)?;
                    let ice = t
                        .runtime
                        .statuses
                        .iter_mut()
                        .find(|s| s.kind == "Frozen Solid")
                        .ok_or_else(|| error("Ice no longer present"))?;
                    ice.progress += amount;
                    if ice.progress
                        >= if field::weather(c, Some(fighter(c, &q.target_id)?))
                            == Some(field::Weather::Snow)
                        {
                            7
                        } else {
                            5
                        }
                    {
                        t.runtime.statuses.retain(|s| s.kind != "Frozen Solid");
                    }
                    let pending = flow_mut(&mut next).queue.first_mut().unwrap();
                    pending.damage_done = true;
                    pending.damage = amount;
                    pending.raw_damage_successes = raw as u32;
                    if !["Submission", "Hyper Beam"].contains(&q.move_name.as_str())
                        && items::recoil_dice(&next, flow(&next)?.queue.first().unwrap(), cat)? == 0
                    {
                        finish(&mut next)
                    }
                    sync_labels(&mut next);
                    checkpoint(c, &mut next, "Ice block damage");
                    return Ok((
                        next,
                        format!("Ice block took {amount} damage; Pokemon HP unchanged. {r}"),
                    ));
                }
            }
            if special::enabled(c) && special::formula_name(&q.move_name) {
                let before_hp = fighter(c, &q.target_id)?.hp;
                let log = special::resolve_formula(&mut next, actor, &q, a, &dice, cat)?;
                let dealt = before_hp - fighter(&next, &q.target_id).map_or(before_hp, |p| p.hp);
                condition_ops::after_damage(&mut next, &q, dealt);
                ability_changes::lifecycle(c, &mut next, cat)?;
                tactics::lifecycle(c, &mut next, cat)?;
                field::lifecycle(c, &mut next, cat)?;
                abilities::lifecycle(c, &mut next)?;
                extra::lifecycle(c, &mut next, cat)?;
                special::lifecycle(c, &mut next, cat)?;
                decoys::lifecycle(&mut next);
                sync_labels(&mut next);
                checkpoint(c, &mut next, &log);
                return Ok((next, log));
            }
            if q.move_name == "Sonic Boom" {
                if let Action::Damage {
                    pool_modifier,
                    success_modifier,
                    damage_modifier,
                    reason: r,
                    ..
                } = a
                {
                    reason(r)?;
                    check_count(&dice, 0)?;
                    if actor != c.gm_id
                        && (*pool_modifier != 0 || *success_modifier != 0 || *damage_modifier != 0)
                    {
                        return Err(AppError::new("permission", "Damage modifiers require GM"));
                    }
                    if *pool_modifier != 0
                        || *success_modifier != 0
                        || !(-20..=20).contains(damage_modifier)
                    {
                        return Err(error("Set damage has no dice/success modifiers; final adjustment must be -20 to 20"));
                    }
                    let amount = (1 + damage_modifier).max(0);
                    let m = move_entry(cat, &q.move_name)?;
                    let decoy_hit = decoys::damage(&mut next, &q, &m, amount);
                    if !decoy_hit {
                        let before_hp = fighter(&next, &q.target_id)?.hp;
                        let amount = items::completion::survive(&mut next, &q, before_hp, amount);
                        fighter_mut(&mut next, &q.target_id)?.hp = (before_hp - amount).max(0);
                        flow_mut(&mut next).queue[0].damage = amount;
                        abilities::hit(&mut next, &q, before_hp, &m, cat)?;
                    }
                    finish(&mut next);
                    ability_changes::lifecycle(c, &mut next, cat)?;
                    tactics::lifecycle(c, &mut next, cat)?;
                    field::lifecycle(c, &mut next, cat)?;
                    abilities::lifecycle(c, &mut next)?;
                    extra::lifecycle(c, &mut next, cat)?;
                    special::lifecycle(c, &mut next, cat)?;
                    decoys::lifecycle(&mut next);
                    sync_labels(&mut next);
                    refresh_initiative(c, &mut next)?;
                    checkpoint(c, &mut next, "Sonic Boom set damage");
                    return Ok((next,format!("Sonic Boom: {amount} typeless set damage; defenses/shields bypassed. {r}")));
                }
            }
            let dice = if q.targets.is_empty() {
                dice
            } else {
                let Action::Damage {
                    pool_modifier,
                    success_modifier,
                    damage_modifier,
                    ..
                } = a
                else {
                    unreachable!()
                };
                check_count(&dice, base_dice_count(c, a, cat)?)?;
                let total = damage_dice(c, &q, *pool_modifier, cat)? as usize;
                let mut shared = q.shared_dice.clone();
                shared.extend_from_slice(&dice);
                let pending = flow_mut(&mut next).queue.first_mut().unwrap();
                pending.shared_dice = shared.clone();
                pending.damage_modifiers =
                    Some([*pool_modifier, *success_modifier, *damage_modifier]);
                shared[..total].to_vec()
            };
            let rolled_damage_dice = dice.len() as u32;
            let raw_damage_successes = rules::successes(&dice) as u32;
            let mut temp = old(c);
            if !q.targets.is_empty() {
                let updated = flow(&next)?.queue.first().unwrap();
                let pending = flow_mut(&mut temp).queue.first_mut().unwrap();
                pending.shared_dice = updated.shared_dice.clone();
                pending.damage_modifiers = updated.damage_modifiers;
            }
            install_pending(&mut temp, &q);
            let (mut done, log) = crate::battle::transition(&temp, actor, a, dice, cat)?;
            done.engine = c.engine.clone();
            done.battle_undo = c.battle_undo.clone();
            let before = fighter(c, &q.target_id)?.hp;
            let after = fighter(&done, &q.target_id)?.hp;
            let resolved_move =
                field::move_data(c, fighter(c, &q.actor_id)?, &move_entry(cat, &q.move_name)?);
            let shield = if special::enabled(c) {
                special::shield_reduction(c, &q, &resolved_move)
            } else if extra::enabled(c)
                && fighter(c, &q.actor_id)?.has_ability("Infiltrator")
                && fighter(c, &q.actor_id)?.side != fighter(c, &q.target_id)?.side
            {
                0
            } else {
                fighter(c, &q.target_id)?.runtime.shield
            };
            let target_snapshot = ability_changes::frozen_subject(
                c,
                &q.actor_id,
                q.sequence,
                fighter(c, &q.target_id)?,
            );
            let target = &target_snapshot;
            let source_snapshot = ability_changes::frozen_subject(
                c,
                &q.actor_id,
                q.sequence,
                fighter(c, &q.actor_id)?,
            );
            let move_data = field::move_data(c, &source_snapshot, &move_entry(cat, &q.move_name)?);
            let defensive_target = judgment::retained_target(c, &q.actor_id, target, &move_data);
            let mut thick_fat = i32::from(
                defensive_target.has_ability("Thick Fat")
                    && ["Fire", "Ice"].contains(
                        &move_entry(cat, &q.move_name)?["Type"]
                            .as_str()
                            .unwrap_or(""),
                    ),
            );
            if abilities::enabled(c) {
                let mut pool_campaign = old(c);
                install_pending(&mut pool_campaign, &q);
                let Action::Damage { pool_modifier, .. } = a else {
                    unreachable!()
                };
                let pool = rules::damage_pool(
                    &pool_campaign,
                    &q.actor_id,
                    q.sequence,
                    *pool_modifier,
                    cat,
                )?;
                thick_fat = abilities::reduction(
                    c,
                    &decoys::damage_subject(c, &q.actor_id, &defensive_target, &move_data),
                    &move_data,
                    pool.effectiveness,
                    &q.actor_id,
                );
            }
            let field_reduction = field::reduction(c, fighter(c, &q.actor_id)?, target, &move_data);
            let mut raw_amount = if field::enabled(c) {
                let Action::Damage {
                    pool_modifier,
                    success_modifier,
                    damage_modifier,
                    ..
                } = a
                else {
                    unreachable!()
                };
                let pool = rules::damage_pool(&temp, &q.actor_id, q.sequence, *pool_modifier, cat)?;
                let net = (raw_damage_successes as i32 - pool.pain + success_modifier
                    - trigger_ops::curse_loss(c, &q.actor_id))
                .max(0);
                if pool.immune {
                    0
                } else {
                    (net.max(1)
                        + if pool.effectiveness > 0 && net == 0 {
                            0
                        } else {
                            pool.effectiveness
                        }
                        + damage_modifier)
                        .max(0)
                }
            } else {
                before - after
            };
            let item_pool = rules::damage_pool(
                &temp,
                &q.actor_id,
                q.sequence,
                if let Action::Damage { pool_modifier, .. } = a {
                    *pool_modifier
                } else {
                    0
                },
                cat,
            )?;
            let immune = item_pool.immune;
            if judgment::active(c, &move_data)
                && !immune
                && !forms::tera_shell(c, &defensive_target, &move_data)
                && matches!(a, Action::Damage { damage_modifier, .. } if *damage_modifier >= 0)
            {
                raw_amount = raw_amount.max(1);
            }
            let item_damage = items::extra_damage(
                c,
                &q.actor_id,
                &q.target_id,
                q.sequence,
                (item_pool.effectiveness, immune),
                cat,
            )?;
            let stakeout = provenance::stakeout_bonus(c, &q, immune);
            let mut damage =
                (raw_amount + stakeout + item_damage - shield - thick_fat - field_reduction).max(0);
            provenance::consume_stakeout(&mut done, &q, immune);
            if field::enabled(c) {
                let Action::Damage { pool_modifier, .. } = a else {
                    unreachable!()
                };
                if rules::damage_pool(&temp, &q.actor_id, q.sequence, *pool_modifier, cat)?.immune {
                    damage = 0;
                }
            }
            if holding_back(c, &q) {
                let before_holding = damage;
                damage /= 2;
                if judgment::active(c, &move_data) && before_holding > 0 {
                    damage = damage.max(1);
                }
            }
            damage = special::before_damage(&mut done, &q, &move_data, damage, cat)?;
            let decoy_hit = decoys::damage(&mut done, &q, &move_data, damage);
            if !decoy_hit
                && !abilities::damage_immune_from(c, fighter(c, combatant_id)?, target, &move_data)
            {
                damage = completion::non_fainting_damage(&done, &q.move_name, before, damage);
                damage = if judgment::active(c, &move_data) {
                    judgment::survival(&mut done, &q, &move_data, target, damage)?
                } else {
                    abilities::sturdy(&mut done, &q.target_id, damage, before)?
                };
            }
            if !decoy_hit && !judgment::active(c, &move_data) {
                damage = items::completion::survive(&mut done, &q, before, damage);
            }
            if !decoy_hit && delayed_ops::defer(&mut done, &q, damage)? {
                damage = 0;
            }
            fighter_mut(&mut done, &q.target_id)?.hp = if decoy_hit {
                before
            } else {
                (before - damage).max(0)
            };
            fighter_mut(&mut done, &q.target_id)?.runtime.shield = 0;
            let qa = flow_mut(&mut done).queue.first_mut().unwrap();
            qa.damage_done = true;
            qa.damage = if decoy_hit { 0 } else { damage };
            qa.raw_damage_successes = raw_damage_successes;
            if !decoy_hit {
                abilities::hit(&mut done, &q, before, &move_data, cat)?;
            }
            let actual_damage = (before - fighter(&done, &q.target_id)?.hp).max(0);
            damage_ops::after_damage(&mut done, &q.target_id, &move_data, actual_damage)?;
            condition_ops::after_damage(&mut done, &q, actual_damage);
            allied_ops::after_damage(&mut done, &q);
            delayed_ops::after_damage(&mut done, &q, &move_data, actual_damage)?;
            special::hit(
                &mut done,
                &q,
                &move_data,
                rolled_damage_dice,
                actual_damage,
                cat,
            )?;
            extra::consume_charge(
                &mut done,
                &q.actor_id,
                &field::move_data(c, fighter(c, &q.actor_id)?, &move_data),
            );
            next = done;
            if items::recoil_dice(&next, flow(&next)?.queue.first().unwrap(), cat)? == 0
                && items::chance_dice(&next, flow(&next)?.queue.first().unwrap(), cat)? == 0
                && ((provenance::enabled(c)
                    && q.sheer_force
                    && !provenance::retained_attributes(&q, cat)?)
                    || no_effect(c, &q.move_name, cat)?
                    || ((!special::enabled(c) && (shield > 0 || holding_back(c, &q)))
                        && !(["Submission", "Hyper Beam"].contains(&q.move_name.as_str()))))
            {
                finish(&mut next);
            }
            format!(
                "{log} Stakeout extra damage {stakeout}; shield reduction {shield}; final damage {damage}. {}",
                if q.sheer_force && provenance::enabled(c) {
                    "Sheer Force traded added effects for two damage dice."
                } else if decoy_hit {
                    "Decoy intercepted this hit; Pokemon HP unchanged and target added effects blocked."
                } else {
                    "Additional effects require their reviewed resolution."
                }
            )
        }
        Action::ResolveEffect {
            sequence,
            reason: r,
        }
        | Action::AdjudicateEffect {
            sequence,
            reason: r,
        } => {
            reason(r)?;
            let q = current(c)?.clone();
            if q.sequence != *sequence {
                return Err(error("Pending action changed"));
            }
            if q.field_scope.is_some() && matches!(a, Action::AdjudicateEffect { .. }) {
                return Err(error(
                    "Use the field-effect ruling to preserve its scope and duration",
                ));
            }
            if q.move_name == "Judgment" && completion::definition(c, "Judgment").is_some() {
                return Err(error(
                    "Use Judgment's saved GM ruling controls to finish its effects",
                ));
            }
            if matches!(a, Action::AdjudicateEffect { .. }) {
                gm(c, actor)?;
            } else {
                owner(c, actor, &q.actor_id)?;
                let m =
                    field::move_data(c, fighter(c, &q.actor_id)?, &move_entry(cat, &q.move_name)?);
                if m["Category"] != "Support" && !q.damage_done {
                    return Err(error("Resolve damage first"));
                }
                let count = effect_dice(c, &q, cat)?;
                let pool = lucky_effect_pool(c, &q, count, cat)?;
                check_count(&dice, count + u32::from(pool.is_some()))?;
                let mut dice = dice;
                if let Some((pool, threshold)) = pool {
                    field_ops::replace_failed(&mut dice, pool, threshold);
                }
                effects(&mut next, &q, &dice, cat)?;
            }
            finish(&mut next);
            format!("Effects for {} resolved: {r}", q.move_name)
        }
        Action::SetStatus {
            combatant_id,
            kind,
            detail,
            rounds,
            remove,
            reason: r,
        } => {
            gm(c, actor)?;
            reason(r)?;
            fighter(c, combatant_id)?;
            if *remove {
                completion::clear_restriction(&mut next, combatant_id, kind);
                fighter_mut(&mut next, combatant_id)?
                    .runtime
                    .statuses
                    .retain(|s| s.kind != *kind);
            } else {
                set_status(&mut next, combatant_id, kind, detail, *rounds, cat)?;
            }
            format!("GM status {kind}, remove={remove}: {r}")
        }
        Action::SpendWill {
            combatant_id,
            mode,
            reason: r,
        } => {
            owner(c, actor, combatant_id)?;
            reason(r)?;
            let b = battle(c)?;
            let p = fighter(c, combatant_id)?;
            if p.hp == 0 || p.runtime.will <= 0 {
                return Err(error("No Will available or fainted"));
            }
            if !p.runtime.will_enabled && actor != c.gm_id {
                return Err(AppError::new(
                    "approval_required",
                    "GM must authorize the narrative Will prerequisite for this encounter",
                ));
            }
            let rt = &mut fighter_mut(&mut next, combatant_id)?.runtime;
            if actor == c.gm_id {
                rt.will_enabled = true;
            }
            match mode.as_str() {
                "pain" if rt.pain_ignored < 3 && rules::pain(p.hp, p.max_hp) > rt.pain_ignored => {
                    rt.pain_ignored += 1
                }
                "chance" if rt.fate_round != b.round && rt.chance_round != b.round => {
                    rt.chance_cancelled = false;
                    rt.chance_round = b.round
                }
                "fate" if rt.chance_round != b.round && !rt.fate_pending => {
                    rt.fate_round = b.round;
                    rt.fate_pending = true
                }
                _ => {
                    return Err(error(
                        "Will mode unavailable, repeated, or conflicts with the other round effect",
                    ))
                }
            }
            rt.will -= 1;
            format!("Spent one Will: {mode}. {r}")
        }
        Action::StatusCheck {
            combatant_id,
            kind,
            reason: r,
        } => {
            owner(c, actor, combatant_id)?;
            reason(r)?;
            let p = fighter(c, combatant_id)?;
            let b = battle(c)?;
            check_count(&dice, dice_count(c, a, cat)?)?;
            if kind != "confusion" {
                turn(c, combatant_id)?;
                if status(p, "Flinch")
                    || (p.runtime.recharge_actions > 0 && p.runtime.recharge_round <= b.round)
                    || (status(p, "Frozen Solid") && kind != "sleep")
                    || (status(p, "Sleep") && kind != "sleep")
                {
                    return Err(error("Resolve blocking condition before this check"));
                }
                if p.actions >= 5 || p.hp == 0 {
                    return Err(error("No actions available"));
                }
            }
            if p.hp == 0 {
                return Err(error("A fainted Pokemon cannot check conditions"));
            }
            let net = if ["burn", "sleep"].contains(&kind.as_str()) {
                let count = dice_count(c, a, cat)?;
                let base = count
                    - u32::from(
                        field_ops::reroll(c, p) && (count > 0 || !lucky_rolls::enabled(c)),
                    );
                action_success(&mut next, combatant_id, &dice, base)
                    + i32::from(p.runtime.fate_pending)
            } else {
                let mut dice = dice.clone();
                let reroll = field_ops::lucky(c, p) && (!dice.is_empty() || !lucky_rolls::enabled(c));
                let base = dice.len() as u32 - u32::from(reroll);
                field_ops::try_reroll_failed(&mut dice, base, reroll)?;
                (rules::successes(&dice) - confusion(c, p)).max(0)
            };
            match kind.as_str() {
                "confusion" if status(p, "Confusion") && p.runtime.confusion_checked != b.round => {
                    let rt = &mut fighter_mut(&mut next, combatant_id)?.runtime;
                    rt.confusion_checked = b.round;
                    if net >= 2 {
                        rt.confusion_resisted = b.round;
                    }
                }
                "sleep" if status(p, "Sleep") => {
                    let early = reviewed::enabled(c) && p.has_ability("Early Bird");
                    let p = fighter_mut(&mut next, combatant_id)?;
                    let s = p
                        .runtime
                        .statuses
                        .iter_mut()
                        .find(|s| s.kind == "Sleep")
                        .unwrap();
                    s.progress += net;
                    if s.progress >= if early && s.detail != "Rest" { 2 } else { 5 } {
                        p.runtime.statuses.retain(|s| s.kind != "Sleep");
                    }
                    p.actions += 1;
                    recurring::sleep_attempt(&mut next, combatant_id)?;
                    advance(&mut next);
                }
                "burn"
                    if p.runtime
                        .statuses
                        .iter()
                        .any(|s| s.kind.starts_with("Burn")) =>
                {
                    let p = fighter_mut(&mut next, combatant_id)?;
                    for s in &mut p.runtime.statuses {
                        if s.kind.starts_with("Burn") {
                            s.progress += net;
                        }
                    }
                    p.runtime.statuses.retain(|s| {
                        !s.kind.starts_with("Burn")
                            || s.progress
                                < match s.kind.as_str() {
                                    "Burn" => 4,
                                    "Burn 2" => 6,
                                    _ => 8,
                                }
                    });
                    p.actions += 1;
                    advance(&mut next);
                }
                "love" if status(p, "In Love") && p.runtime.love_checked_turn != flow(c)?.turn => {
                    fighter_mut(&mut next, combatant_id)?
                        .runtime
                        .love_checked_turn = flow(c)?.turn;
                    if net >= 3 {
                        fighter_mut(&mut next, combatant_id)?
                            .runtime
                            .love_resisted_turn = flow(c)?.turn;
                    }
                }
                _ => return Err(error("Status check unavailable or already performed")),
            }
            format!("{kind} check: {dice:?}, {net} successes. {r}")
        }
        Action::NextRound => {
            gm(c, actor)?;
            if abilities::pending(c)
                || !flow(c)?.queue.is_empty()
                || (battle(c)?.automatic_validation && !flow(c)?.order.is_empty())
            {
                return Err(error(
                    "Resolve all pending actions and turns before advancing the round",
                ));
            }
            let mut temp = old(c);
            let already_ended =
                field::enabled(c) && flow(c)?.battlefield.end_round == battle(c)?.round;
            if !already_ended {
                end_round(&mut temp, cat)?;
                abilities::end_round(&mut temp)?;
                extra::end_round(&mut temp)?;
                field::end(&mut temp, cat)?;
                special::end_round(&mut temp)?;
                items::end_round(&mut temp, cat)?;
                standalone::end_round(&mut temp)?;
                recurring::end_round(&mut temp)?;
            }
            if field::pending(&temp)
                || abilities::pending(&temp)
                || special::ticks_pending(&temp)
                || will::pending(&temp)
                || recurring::pending(&temp)
            {
                temp.engine = c.engine.clone();
                ability_changes::lifecycle(c, &mut temp, cat)?;
                tactics::lifecycle(c, &mut temp, cat)?;
                field::lifecycle(c, &mut temp, cat)?;
                abilities::lifecycle(c, &mut temp)?;
                extra::lifecycle(c, &mut temp, cat)?;
                special::lifecycle(c, &mut temp, cat)?;
                sync_labels(&mut temp);
                checkpoint(c, &mut temp, "Round-end battlefield checks pending");
                return Ok((
                    temp,
                    "Resolve round-end battlefield checks before expiry and round advancement"
                        .into(),
                ));
            }
            field::expire(&mut temp)?;
            special::expire(&mut temp)?;
            let (mut done, log) = crate::battle::transition(&temp, actor, a, dice, cat)?;
            done.engine = c.engine.clone();
            done.battle_undo = c.battle_undo.clone();
            recurring::round_start(&mut done, cat)?;
            let ids = done
                .battle
                .as_ref()
                .unwrap()
                .combatants
                .iter()
                .filter(|p| p.deployed && p.hp > 0)
                .map(|p| p.id.clone())
                .collect::<Vec<_>>();
            let f = flow_mut(&mut done);
            f.started = false;
            f.deferred = None;
            f.order.clear();
            f.held.clear();
            f.reacted.clear();
            for effect in &mut f.field_effects {
                if let Some(rounds) = effect.rounds.as_mut() {
                    *rounds = rounds.saturating_sub(1);
                }
            }
            f.field_effects.retain(|effect| effect.rounds != Some(0));
            for p in &mut done.battle.as_mut().unwrap().combatants {
                p.runtime.healed = 0;
                p.runtime.fate_pending = false;
                p.runtime.shield = 0;
            }
            next = done;
            format!("{log}; status/end-of-round effects applied; confirm initiative order for {} active combatants",ids.len())
        }
        _ => {
            if battle(c).is_ok_and(|b| b.automatic_validation)
                && matches!(a, Action::Roll { .. } | Action::Resolve { .. })
            {
                return Err(error("Use structured actions while automatic validation is enabled; GM may disable it with a reason"));
            }
            if matches!(
                a,
                Action::EndBattle | Action::SwitchPokemon { .. } | Action::Initiative { .. }
            ) && c
                .battle
                .as_ref()
                .and_then(|b| b.flow.as_ref())
                .is_some_and(|f| !f.queue.is_empty() || !f.ability_events.is_empty())
            {
                return Err(error("Resolve the complete pending chain first"));
            }
            if matches!(a, Action::Initiative { .. })
                && c.battle
                    .as_ref()
                    .and_then(|b| b.flow.as_ref())
                    .is_some_and(|f| f.started)
            {
                return Err(error(
                    "Initiative changes require next round or rollback of the confirmed order",
                ));
            }
            let mut legacy = a.clone();
            match &mut legacy {
                Action::StartBattle { environment, .. }
                | Action::StartTeamBattle { environment, .. } => *environment = None,
                _ => {}
            }
            let (mut done, mut log) =
                crate::battle::transition(&old(c), actor, &legacy, dice, cat)?;
            if !matches!(a, Action::UpgradeRules) {
                done.engine = c.engine.clone();
            }
            if matches!(
                a,
                Action::StartBattle { .. } | Action::StartTeamBattle { .. }
            ) {
                let b = done.battle.as_mut().unwrap();
                b.flow = Some(TurnFlow {
                    identity_moves: [
                        ENGINE,
                        SCENE_OPS_ENGINE,
                        ITEM_OPS_ENGINE,
                        FIELD_OPS_ENGINE,
                        TRIGGER_OPS_ENGINE,
                        DELAYED_OPS_ENGINE,
                        ALLIED_OPS_ENGINE,
                        INITIATIVE_OPS_ENGINE,
                        CONDITION_OPS_ENGINE,
                        DAMAGE_OPS_ENGINE,
                        TYPE_OPS_ENGINE,
                        STAT_OPS_ENGINE,
                        JUDGMENT_ENGINE,
                        METRONOME_ENGINE,
                        HOLD_HANDS_ENGINE,
                        ORDER_UP_ENGINE,
                        CRASH_MOVES_ENGINE,
                        ELECTRIFY_ENGINE,
                        NORMAL_ELECTRIC_ENGINE,
                        MAGNET_RISE_ENGINE,
                        MAGIC_POWDER_ENGINE,
                        EXPLOSION_MOVES_ENGINE,
                        FALSE_SWIPE_ENGINE,
                        FICKLE_BEAM_ENGINE,
                        TELEKINESIS_MOVES_ENGINE,
                        DETECTION_MOVES_ENGINE,
                        STAT_RESET_MOVES_ENGINE,
                        SHELTER_ENGINE,
                        DRAGON_CHEER_ENGINE,
                        LASER_FOCUS_ENGINE,
                        CHARGE_MOVE_ENGINE,
                        SELF_AUXILIARY_MOVES_ENGINE,
                        TAR_SHOT_ENGINE,
                        SPORT_FIELDS_ENGINE,
                        AURA_WHEEL_ENGINE,
                        FIRST_IMPRESSION_ENGINE,
                        TERRAIN_REACTION_ENGINE,
                        SPIDER_WEB_ENGINE,
                        BATTLEFIELD_SUPPORT_ENGINE,
                        PARTNER_MOVES_ENGINE,
                        EXISTING_MOVE_COMPLETION_ENGINE,
                        RANGE_IMMUNITY_MOVES_ENGINE,
                        BYPASS_ATTACKS_ENGINE,
                        MOVE_HISTORY_ENGINE,
                        MOVE_RESTRICTIONS_ENGINE,
                        COST_STAT_MOVES_ENGINE,
                        CONTEXT_DAMAGE_MOVES_ENGINE,
                        FIELD_CLEANSE_MOVES_ENGINE,
                        STACK_STAT_MOVES_ENGINE,
                        ACCURACY_LOSS_MOVES_ENGINE,
                        DAMAGE_RULE_ATTACKS_ENGINE,
                        SUPPORT_STAT_MOVES_ENGINE,
                        REMAINING_STAT_ATTACKS_ENGINE,
                        ORDINARY_ATTACKS_ENGINE,
                        ONGOING_EXCEPTIONS_ENGINE,
                        ONGOING_MOVES_ENGINE,
                        BASIC_BLOCK_ENGINE,
                        ENTRY_HAZARDS_ENGINE,
                        DAMAGING_STATS_ENGINE,
                        BATTLEFIELD_REVIEW_ENGINE,
                        CURE_PROTECTION_ENGINE,
                        RECURRING_STATUS_ENGINE,
                        COMPOUND_STATUS_ENGINE,
                        CHANCE_STATUS_ENGINE,
                        DIRECT_STATUS_ENGINE,
                        WILL_ENGINE,
                        SPITE_ENGINE,
                        STATUS_ENGINE,
                        IDENTITY_ENGINE,
                    ]
                    .contains(&c.engine.as_str()),
                    status_escalation: [
                        ENGINE,
                        SCENE_OPS_ENGINE,
                        ITEM_OPS_ENGINE,
                        FIELD_OPS_ENGINE,
                        TRIGGER_OPS_ENGINE,
                        DELAYED_OPS_ENGINE,
                        ALLIED_OPS_ENGINE,
                        INITIATIVE_OPS_ENGINE,
                        CONDITION_OPS_ENGINE,
                        DAMAGE_OPS_ENGINE,
                        TYPE_OPS_ENGINE,
                        STAT_OPS_ENGINE,
                        JUDGMENT_ENGINE,
                        METRONOME_ENGINE,
                        HOLD_HANDS_ENGINE,
                        ORDER_UP_ENGINE,
                        CRASH_MOVES_ENGINE,
                        ELECTRIFY_ENGINE,
                        NORMAL_ELECTRIC_ENGINE,
                        MAGNET_RISE_ENGINE,
                        MAGIC_POWDER_ENGINE,
                        EXPLOSION_MOVES_ENGINE,
                        FALSE_SWIPE_ENGINE,
                        FICKLE_BEAM_ENGINE,
                        TELEKINESIS_MOVES_ENGINE,
                        DETECTION_MOVES_ENGINE,
                        STAT_RESET_MOVES_ENGINE,
                        SHELTER_ENGINE,
                        DRAGON_CHEER_ENGINE,
                        LASER_FOCUS_ENGINE,
                        CHARGE_MOVE_ENGINE,
                        SELF_AUXILIARY_MOVES_ENGINE,
                        TAR_SHOT_ENGINE,
                        SPORT_FIELDS_ENGINE,
                        AURA_WHEEL_ENGINE,
                        FIRST_IMPRESSION_ENGINE,
                        TERRAIN_REACTION_ENGINE,
                        SPIDER_WEB_ENGINE,
                        BATTLEFIELD_SUPPORT_ENGINE,
                        PARTNER_MOVES_ENGINE,
                        EXISTING_MOVE_COMPLETION_ENGINE,
                        RANGE_IMMUNITY_MOVES_ENGINE,
                        BYPASS_ATTACKS_ENGINE,
                        MOVE_HISTORY_ENGINE,
                        MOVE_RESTRICTIONS_ENGINE,
                        COST_STAT_MOVES_ENGINE,
                        CONTEXT_DAMAGE_MOVES_ENGINE,
                        FIELD_CLEANSE_MOVES_ENGINE,
                        STACK_STAT_MOVES_ENGINE,
                        ACCURACY_LOSS_MOVES_ENGINE,
                        DAMAGE_RULE_ATTACKS_ENGINE,
                        SUPPORT_STAT_MOVES_ENGINE,
                        REMAINING_STAT_ATTACKS_ENGINE,
                        ORDINARY_ATTACKS_ENGINE,
                        ONGOING_EXCEPTIONS_ENGINE,
                        ONGOING_MOVES_ENGINE,
                        BASIC_BLOCK_ENGINE,
                        ENTRY_HAZARDS_ENGINE,
                        DAMAGING_STATS_ENGINE,
                        BATTLEFIELD_REVIEW_ENGINE,
                        CURE_PROTECTION_ENGINE,
                        RECURRING_STATUS_ENGINE,
                        COMPOUND_STATUS_ENGINE,
                        CHANCE_STATUS_ENGINE,
                        DIRECT_STATUS_ENGINE,
                        WILL_ENGINE,
                        SPITE_ENGINE,
                        STATUS_ENGINE,
                    ]
                    .contains(&c.engine.as_str()),
                    spite: [
                        ENGINE,
                        SCENE_OPS_ENGINE,
                        ITEM_OPS_ENGINE,
                        FIELD_OPS_ENGINE,
                        TRIGGER_OPS_ENGINE,
                        DELAYED_OPS_ENGINE,
                        ALLIED_OPS_ENGINE,
                        INITIATIVE_OPS_ENGINE,
                        CONDITION_OPS_ENGINE,
                        DAMAGE_OPS_ENGINE,
                        TYPE_OPS_ENGINE,
                        STAT_OPS_ENGINE,
                        JUDGMENT_ENGINE,
                        METRONOME_ENGINE,
                        HOLD_HANDS_ENGINE,
                        ORDER_UP_ENGINE,
                        CRASH_MOVES_ENGINE,
                        ELECTRIFY_ENGINE,
                        NORMAL_ELECTRIC_ENGINE,
                        MAGNET_RISE_ENGINE,
                        MAGIC_POWDER_ENGINE,
                        EXPLOSION_MOVES_ENGINE,
                        FALSE_SWIPE_ENGINE,
                        FICKLE_BEAM_ENGINE,
                        TELEKINESIS_MOVES_ENGINE,
                        DETECTION_MOVES_ENGINE,
                        STAT_RESET_MOVES_ENGINE,
                        SHELTER_ENGINE,
                        DRAGON_CHEER_ENGINE,
                        LASER_FOCUS_ENGINE,
                        CHARGE_MOVE_ENGINE,
                        SELF_AUXILIARY_MOVES_ENGINE,
                        TAR_SHOT_ENGINE,
                        SPORT_FIELDS_ENGINE,
                        AURA_WHEEL_ENGINE,
                        FIRST_IMPRESSION_ENGINE,
                        TERRAIN_REACTION_ENGINE,
                        SPIDER_WEB_ENGINE,
                        BATTLEFIELD_SUPPORT_ENGINE,
                        PARTNER_MOVES_ENGINE,
                        EXISTING_MOVE_COMPLETION_ENGINE,
                        RANGE_IMMUNITY_MOVES_ENGINE,
                        BYPASS_ATTACKS_ENGINE,
                        MOVE_HISTORY_ENGINE,
                        MOVE_RESTRICTIONS_ENGINE,
                        COST_STAT_MOVES_ENGINE,
                        CONTEXT_DAMAGE_MOVES_ENGINE,
                        FIELD_CLEANSE_MOVES_ENGINE,
                        STACK_STAT_MOVES_ENGINE,
                        ACCURACY_LOSS_MOVES_ENGINE,
                        DAMAGE_RULE_ATTACKS_ENGINE,
                        SUPPORT_STAT_MOVES_ENGINE,
                        REMAINING_STAT_ATTACKS_ENGINE,
                        ORDINARY_ATTACKS_ENGINE,
                        ONGOING_EXCEPTIONS_ENGINE,
                        ONGOING_MOVES_ENGINE,
                        BASIC_BLOCK_ENGINE,
                        ENTRY_HAZARDS_ENGINE,
                        DAMAGING_STATS_ENGINE,
                        BATTLEFIELD_REVIEW_ENGINE,
                        CURE_PROTECTION_ENGINE,
                        RECURRING_STATUS_ENGINE,
                        COMPOUND_STATUS_ENGINE,
                        CHANCE_STATUS_ENGINE,
                        DIRECT_STATUS_ENGINE,
                        WILL_ENGINE,
                        SPITE_ENGINE,
                    ]
                    .contains(&c.engine.as_str()),
                    will_drains: [
                        ENGINE,
                        SCENE_OPS_ENGINE,
                        ITEM_OPS_ENGINE,
                        FIELD_OPS_ENGINE,
                        TRIGGER_OPS_ENGINE,
                        DELAYED_OPS_ENGINE,
                        ALLIED_OPS_ENGINE,
                        INITIATIVE_OPS_ENGINE,
                        CONDITION_OPS_ENGINE,
                        DAMAGE_OPS_ENGINE,
                        TYPE_OPS_ENGINE,
                        STAT_OPS_ENGINE,
                        JUDGMENT_ENGINE,
                        METRONOME_ENGINE,
                        HOLD_HANDS_ENGINE,
                        ORDER_UP_ENGINE,
                        CRASH_MOVES_ENGINE,
                        ELECTRIFY_ENGINE,
                        NORMAL_ELECTRIC_ENGINE,
                        MAGNET_RISE_ENGINE,
                        MAGIC_POWDER_ENGINE,
                        EXPLOSION_MOVES_ENGINE,
                        FALSE_SWIPE_ENGINE,
                        FICKLE_BEAM_ENGINE,
                        TELEKINESIS_MOVES_ENGINE,
                        DETECTION_MOVES_ENGINE,
                        STAT_RESET_MOVES_ENGINE,
                        SHELTER_ENGINE,
                        DRAGON_CHEER_ENGINE,
                        LASER_FOCUS_ENGINE,
                        CHARGE_MOVE_ENGINE,
                        SELF_AUXILIARY_MOVES_ENGINE,
                        TAR_SHOT_ENGINE,
                        SPORT_FIELDS_ENGINE,
                        AURA_WHEEL_ENGINE,
                        FIRST_IMPRESSION_ENGINE,
                        TERRAIN_REACTION_ENGINE,
                        SPIDER_WEB_ENGINE,
                        BATTLEFIELD_SUPPORT_ENGINE,
                        PARTNER_MOVES_ENGINE,
                        EXISTING_MOVE_COMPLETION_ENGINE,
                        RANGE_IMMUNITY_MOVES_ENGINE,
                        BYPASS_ATTACKS_ENGINE,
                        MOVE_HISTORY_ENGINE,
                        MOVE_RESTRICTIONS_ENGINE,
                        COST_STAT_MOVES_ENGINE,
                        CONTEXT_DAMAGE_MOVES_ENGINE,
                        FIELD_CLEANSE_MOVES_ENGINE,
                        STACK_STAT_MOVES_ENGINE,
                        ACCURACY_LOSS_MOVES_ENGINE,
                        DAMAGE_RULE_ATTACKS_ENGINE,
                        SUPPORT_STAT_MOVES_ENGINE,
                        REMAINING_STAT_ATTACKS_ENGINE,
                        ORDINARY_ATTACKS_ENGINE,
                        ONGOING_EXCEPTIONS_ENGINE,
                        ONGOING_MOVES_ENGINE,
                        BASIC_BLOCK_ENGINE,
                        ENTRY_HAZARDS_ENGINE,
                        DAMAGING_STATS_ENGINE,
                        BATTLEFIELD_REVIEW_ENGINE,
                        CURE_PROTECTION_ENGINE,
                        RECURRING_STATUS_ENGINE,
                        COMPOUND_STATUS_ENGINE,
                        CHANCE_STATUS_ENGINE,
                        DIRECT_STATUS_ENGINE,
                        WILL_ENGINE,
                    ]
                    .contains(&c.engine.as_str()),
                    direct_status: [
                        ENGINE,
                        SCENE_OPS_ENGINE,
                        ITEM_OPS_ENGINE,
                        FIELD_OPS_ENGINE,
                        TRIGGER_OPS_ENGINE,
                        DELAYED_OPS_ENGINE,
                        ALLIED_OPS_ENGINE,
                        INITIATIVE_OPS_ENGINE,
                        CONDITION_OPS_ENGINE,
                        DAMAGE_OPS_ENGINE,
                        TYPE_OPS_ENGINE,
                        STAT_OPS_ENGINE,
                        JUDGMENT_ENGINE,
                        METRONOME_ENGINE,
                        HOLD_HANDS_ENGINE,
                        ORDER_UP_ENGINE,
                        CRASH_MOVES_ENGINE,
                        ELECTRIFY_ENGINE,
                        NORMAL_ELECTRIC_ENGINE,
                        MAGNET_RISE_ENGINE,
                        MAGIC_POWDER_ENGINE,
                        EXPLOSION_MOVES_ENGINE,
                        FALSE_SWIPE_ENGINE,
                        FICKLE_BEAM_ENGINE,
                        TELEKINESIS_MOVES_ENGINE,
                        DETECTION_MOVES_ENGINE,
                        STAT_RESET_MOVES_ENGINE,
                        SHELTER_ENGINE,
                        DRAGON_CHEER_ENGINE,
                        LASER_FOCUS_ENGINE,
                        CHARGE_MOVE_ENGINE,
                        SELF_AUXILIARY_MOVES_ENGINE,
                        TAR_SHOT_ENGINE,
                        SPORT_FIELDS_ENGINE,
                        AURA_WHEEL_ENGINE,
                        FIRST_IMPRESSION_ENGINE,
                        TERRAIN_REACTION_ENGINE,
                        SPIDER_WEB_ENGINE,
                        BATTLEFIELD_SUPPORT_ENGINE,
                        PARTNER_MOVES_ENGINE,
                        EXISTING_MOVE_COMPLETION_ENGINE,
                        RANGE_IMMUNITY_MOVES_ENGINE,
                        BYPASS_ATTACKS_ENGINE,
                        MOVE_HISTORY_ENGINE,
                        MOVE_RESTRICTIONS_ENGINE,
                        COST_STAT_MOVES_ENGINE,
                        CONTEXT_DAMAGE_MOVES_ENGINE,
                        FIELD_CLEANSE_MOVES_ENGINE,
                        STACK_STAT_MOVES_ENGINE,
                        ACCURACY_LOSS_MOVES_ENGINE,
                        DAMAGE_RULE_ATTACKS_ENGINE,
                        SUPPORT_STAT_MOVES_ENGINE,
                        REMAINING_STAT_ATTACKS_ENGINE,
                        ORDINARY_ATTACKS_ENGINE,
                        ONGOING_EXCEPTIONS_ENGINE,
                        ONGOING_MOVES_ENGINE,
                        BASIC_BLOCK_ENGINE,
                        ENTRY_HAZARDS_ENGINE,
                        DAMAGING_STATS_ENGINE,
                        BATTLEFIELD_REVIEW_ENGINE,
                        CURE_PROTECTION_ENGINE,
                        RECURRING_STATUS_ENGINE,
                        COMPOUND_STATUS_ENGINE,
                        CHANCE_STATUS_ENGINE,
                        DIRECT_STATUS_ENGINE,
                    ]
                    .contains(&c.engine.as_str()),
                    chance_status: [
                        ENGINE,
                        SCENE_OPS_ENGINE,
                        ITEM_OPS_ENGINE,
                        FIELD_OPS_ENGINE,
                        TRIGGER_OPS_ENGINE,
                        DELAYED_OPS_ENGINE,
                        ALLIED_OPS_ENGINE,
                        INITIATIVE_OPS_ENGINE,
                        CONDITION_OPS_ENGINE,
                        DAMAGE_OPS_ENGINE,
                        TYPE_OPS_ENGINE,
                        STAT_OPS_ENGINE,
                        JUDGMENT_ENGINE,
                        METRONOME_ENGINE,
                        HOLD_HANDS_ENGINE,
                        ORDER_UP_ENGINE,
                        CRASH_MOVES_ENGINE,
                        ELECTRIFY_ENGINE,
                        NORMAL_ELECTRIC_ENGINE,
                        MAGNET_RISE_ENGINE,
                        MAGIC_POWDER_ENGINE,
                        EXPLOSION_MOVES_ENGINE,
                        FALSE_SWIPE_ENGINE,
                        FICKLE_BEAM_ENGINE,
                        TELEKINESIS_MOVES_ENGINE,
                        DETECTION_MOVES_ENGINE,
                        STAT_RESET_MOVES_ENGINE,
                        SHELTER_ENGINE,
                        DRAGON_CHEER_ENGINE,
                        LASER_FOCUS_ENGINE,
                        CHARGE_MOVE_ENGINE,
                        SELF_AUXILIARY_MOVES_ENGINE,
                        TAR_SHOT_ENGINE,
                        SPORT_FIELDS_ENGINE,
                        AURA_WHEEL_ENGINE,
                        FIRST_IMPRESSION_ENGINE,
                        TERRAIN_REACTION_ENGINE,
                        SPIDER_WEB_ENGINE,
                        BATTLEFIELD_SUPPORT_ENGINE,
                        PARTNER_MOVES_ENGINE,
                        EXISTING_MOVE_COMPLETION_ENGINE,
                        RANGE_IMMUNITY_MOVES_ENGINE,
                        BYPASS_ATTACKS_ENGINE,
                        MOVE_HISTORY_ENGINE,
                        MOVE_RESTRICTIONS_ENGINE,
                        COST_STAT_MOVES_ENGINE,
                        CONTEXT_DAMAGE_MOVES_ENGINE,
                        FIELD_CLEANSE_MOVES_ENGINE,
                        STACK_STAT_MOVES_ENGINE,
                        ACCURACY_LOSS_MOVES_ENGINE,
                        DAMAGE_RULE_ATTACKS_ENGINE,
                        SUPPORT_STAT_MOVES_ENGINE,
                        REMAINING_STAT_ATTACKS_ENGINE,
                        ORDINARY_ATTACKS_ENGINE,
                        ONGOING_EXCEPTIONS_ENGINE,
                        ONGOING_MOVES_ENGINE,
                        BASIC_BLOCK_ENGINE,
                        ENTRY_HAZARDS_ENGINE,
                        DAMAGING_STATS_ENGINE,
                        BATTLEFIELD_REVIEW_ENGINE,
                        CURE_PROTECTION_ENGINE,
                        RECURRING_STATUS_ENGINE,
                        COMPOUND_STATUS_ENGINE,
                        CHANCE_STATUS_ENGINE,
                    ]
                    .contains(&c.engine.as_str()),
                    battlefield_review: [
                        ENGINE,
                        SCENE_OPS_ENGINE,
                        ITEM_OPS_ENGINE,
                        FIELD_OPS_ENGINE,
                        TRIGGER_OPS_ENGINE,
                        DELAYED_OPS_ENGINE,
                        ALLIED_OPS_ENGINE,
                        INITIATIVE_OPS_ENGINE,
                        CONDITION_OPS_ENGINE,
                        DAMAGE_OPS_ENGINE,
                        TYPE_OPS_ENGINE,
                        STAT_OPS_ENGINE,
                        JUDGMENT_ENGINE,
                        METRONOME_ENGINE,
                        HOLD_HANDS_ENGINE,
                        ORDER_UP_ENGINE,
                        CRASH_MOVES_ENGINE,
                        ELECTRIFY_ENGINE,
                        NORMAL_ELECTRIC_ENGINE,
                        MAGNET_RISE_ENGINE,
                        MAGIC_POWDER_ENGINE,
                        EXPLOSION_MOVES_ENGINE,
                        FALSE_SWIPE_ENGINE,
                        FICKLE_BEAM_ENGINE,
                        TELEKINESIS_MOVES_ENGINE,
                        DETECTION_MOVES_ENGINE,
                        STAT_RESET_MOVES_ENGINE,
                        SHELTER_ENGINE,
                        DRAGON_CHEER_ENGINE,
                        LASER_FOCUS_ENGINE,
                        CHARGE_MOVE_ENGINE,
                        SELF_AUXILIARY_MOVES_ENGINE,
                        TAR_SHOT_ENGINE,
                        SPORT_FIELDS_ENGINE,
                        AURA_WHEEL_ENGINE,
                        FIRST_IMPRESSION_ENGINE,
                        TERRAIN_REACTION_ENGINE,
                        SPIDER_WEB_ENGINE,
                        BATTLEFIELD_SUPPORT_ENGINE,
                        PARTNER_MOVES_ENGINE,
                        EXISTING_MOVE_COMPLETION_ENGINE,
                        RANGE_IMMUNITY_MOVES_ENGINE,
                        BYPASS_ATTACKS_ENGINE,
                        MOVE_HISTORY_ENGINE,
                        MOVE_RESTRICTIONS_ENGINE,
                        COST_STAT_MOVES_ENGINE,
                        CONTEXT_DAMAGE_MOVES_ENGINE,
                        FIELD_CLEANSE_MOVES_ENGINE,
                        STACK_STAT_MOVES_ENGINE,
                        ACCURACY_LOSS_MOVES_ENGINE,
                        DAMAGE_RULE_ATTACKS_ENGINE,
                        SUPPORT_STAT_MOVES_ENGINE,
                        REMAINING_STAT_ATTACKS_ENGINE,
                        ORDINARY_ATTACKS_ENGINE,
                        ONGOING_EXCEPTIONS_ENGINE,
                        ONGOING_MOVES_ENGINE,
                        BASIC_BLOCK_ENGINE,
                        ENTRY_HAZARDS_ENGINE,
                        DAMAGING_STATS_ENGINE,
                        BATTLEFIELD_REVIEW_ENGINE,
                    ]
                    .contains(&c.engine.as_str()),
                    entry_hazards: [
                        ENGINE,
                        SCENE_OPS_ENGINE,
                        ITEM_OPS_ENGINE,
                        FIELD_OPS_ENGINE,
                        TRIGGER_OPS_ENGINE,
                        DELAYED_OPS_ENGINE,
                        ALLIED_OPS_ENGINE,
                        INITIATIVE_OPS_ENGINE,
                        CONDITION_OPS_ENGINE,
                        DAMAGE_OPS_ENGINE,
                        TYPE_OPS_ENGINE,
                        STAT_OPS_ENGINE,
                        JUDGMENT_ENGINE,
                        METRONOME_ENGINE,
                        HOLD_HANDS_ENGINE,
                        ORDER_UP_ENGINE,
                        CRASH_MOVES_ENGINE,
                        ELECTRIFY_ENGINE,
                        NORMAL_ELECTRIC_ENGINE,
                        MAGNET_RISE_ENGINE,
                        MAGIC_POWDER_ENGINE,
                        EXPLOSION_MOVES_ENGINE,
                        FALSE_SWIPE_ENGINE,
                        FICKLE_BEAM_ENGINE,
                        TELEKINESIS_MOVES_ENGINE,
                        DETECTION_MOVES_ENGINE,
                        STAT_RESET_MOVES_ENGINE,
                        SHELTER_ENGINE,
                        DRAGON_CHEER_ENGINE,
                        LASER_FOCUS_ENGINE,
                        CHARGE_MOVE_ENGINE,
                        SELF_AUXILIARY_MOVES_ENGINE,
                        TAR_SHOT_ENGINE,
                        SPORT_FIELDS_ENGINE,
                        AURA_WHEEL_ENGINE,
                        FIRST_IMPRESSION_ENGINE,
                        TERRAIN_REACTION_ENGINE,
                        SPIDER_WEB_ENGINE,
                        BATTLEFIELD_SUPPORT_ENGINE,
                        PARTNER_MOVES_ENGINE,
                        EXISTING_MOVE_COMPLETION_ENGINE,
                        RANGE_IMMUNITY_MOVES_ENGINE,
                        BYPASS_ATTACKS_ENGINE,
                        MOVE_HISTORY_ENGINE,
                        MOVE_RESTRICTIONS_ENGINE,
                        COST_STAT_MOVES_ENGINE,
                        CONTEXT_DAMAGE_MOVES_ENGINE,
                        FIELD_CLEANSE_MOVES_ENGINE,
                        STACK_STAT_MOVES_ENGINE,
                        ACCURACY_LOSS_MOVES_ENGINE,
                        DAMAGE_RULE_ATTACKS_ENGINE,
                        SUPPORT_STAT_MOVES_ENGINE,
                        REMAINING_STAT_ATTACKS_ENGINE,
                        ORDINARY_ATTACKS_ENGINE,
                        ONGOING_EXCEPTIONS_ENGINE,
                        ONGOING_MOVES_ENGINE,
                        BASIC_BLOCK_ENGINE,
                        ENTRY_HAZARDS_ENGINE,
                    ]
                    .contains(&c.engine.as_str()),
                    completion: Box::new(completion::initial(&c.engine)),
                    damaging_stats: Box::new(damaging_stats::StatMoveState {
                        enabled: [
                            ENGINE,
                            SCENE_OPS_ENGINE,
                            ITEM_OPS_ENGINE,
                            FIELD_OPS_ENGINE,
                            TRIGGER_OPS_ENGINE,
                            DELAYED_OPS_ENGINE,
                            ALLIED_OPS_ENGINE,
                            INITIATIVE_OPS_ENGINE,
                            CONDITION_OPS_ENGINE,
                            DAMAGE_OPS_ENGINE,
                            TYPE_OPS_ENGINE,
                            STAT_OPS_ENGINE,
                            JUDGMENT_ENGINE,
                            METRONOME_ENGINE,
                            HOLD_HANDS_ENGINE,
                            ORDER_UP_ENGINE,
                            CRASH_MOVES_ENGINE,
                            ELECTRIFY_ENGINE,
                            NORMAL_ELECTRIC_ENGINE,
                            MAGNET_RISE_ENGINE,
                            MAGIC_POWDER_ENGINE,
                            EXPLOSION_MOVES_ENGINE,
                            FALSE_SWIPE_ENGINE,
                            FICKLE_BEAM_ENGINE,
                            TELEKINESIS_MOVES_ENGINE,
                            DETECTION_MOVES_ENGINE,
                            STAT_RESET_MOVES_ENGINE,
                            SHELTER_ENGINE,
                            DRAGON_CHEER_ENGINE,
                            LASER_FOCUS_ENGINE,
                            CHARGE_MOVE_ENGINE,
                            SELF_AUXILIARY_MOVES_ENGINE,
                            TAR_SHOT_ENGINE,
                            SPORT_FIELDS_ENGINE,
                            AURA_WHEEL_ENGINE,
                            FIRST_IMPRESSION_ENGINE,
                            TERRAIN_REACTION_ENGINE,
                            SPIDER_WEB_ENGINE,
                            BATTLEFIELD_SUPPORT_ENGINE,
                            PARTNER_MOVES_ENGINE,
                            EXISTING_MOVE_COMPLETION_ENGINE,
                            RANGE_IMMUNITY_MOVES_ENGINE,
                            BYPASS_ATTACKS_ENGINE,
                            MOVE_HISTORY_ENGINE,
                            MOVE_RESTRICTIONS_ENGINE,
                            COST_STAT_MOVES_ENGINE,
                            CONTEXT_DAMAGE_MOVES_ENGINE,
                            FIELD_CLEANSE_MOVES_ENGINE,
                            STACK_STAT_MOVES_ENGINE,
                            ACCURACY_LOSS_MOVES_ENGINE,
                            DAMAGE_RULE_ATTACKS_ENGINE,
                            SUPPORT_STAT_MOVES_ENGINE,
                            REMAINING_STAT_ATTACKS_ENGINE,
                            ORDINARY_ATTACKS_ENGINE,
                            ONGOING_EXCEPTIONS_ENGINE,
                            ONGOING_MOVES_ENGINE,
                            BASIC_BLOCK_ENGINE,
                            ENTRY_HAZARDS_ENGINE,
                            DAMAGING_STATS_ENGINE,
                        ]
                        .contains(&c.engine.as_str()),
                        ..Default::default()
                    }),
                    cure_protection: [
                        ENGINE,
                        SCENE_OPS_ENGINE,
                        ITEM_OPS_ENGINE,
                        FIELD_OPS_ENGINE,
                        TRIGGER_OPS_ENGINE,
                        DELAYED_OPS_ENGINE,
                        ALLIED_OPS_ENGINE,
                        INITIATIVE_OPS_ENGINE,
                        CONDITION_OPS_ENGINE,
                        DAMAGE_OPS_ENGINE,
                        TYPE_OPS_ENGINE,
                        STAT_OPS_ENGINE,
                        JUDGMENT_ENGINE,
                        METRONOME_ENGINE,
                        HOLD_HANDS_ENGINE,
                        ORDER_UP_ENGINE,
                        CRASH_MOVES_ENGINE,
                        ELECTRIFY_ENGINE,
                        NORMAL_ELECTRIC_ENGINE,
                        MAGNET_RISE_ENGINE,
                        MAGIC_POWDER_ENGINE,
                        EXPLOSION_MOVES_ENGINE,
                        FALSE_SWIPE_ENGINE,
                        FICKLE_BEAM_ENGINE,
                        TELEKINESIS_MOVES_ENGINE,
                        DETECTION_MOVES_ENGINE,
                        STAT_RESET_MOVES_ENGINE,
                        SHELTER_ENGINE,
                        DRAGON_CHEER_ENGINE,
                        LASER_FOCUS_ENGINE,
                        CHARGE_MOVE_ENGINE,
                        SELF_AUXILIARY_MOVES_ENGINE,
                        TAR_SHOT_ENGINE,
                        SPORT_FIELDS_ENGINE,
                        AURA_WHEEL_ENGINE,
                        FIRST_IMPRESSION_ENGINE,
                        TERRAIN_REACTION_ENGINE,
                        SPIDER_WEB_ENGINE,
                        BATTLEFIELD_SUPPORT_ENGINE,
                        PARTNER_MOVES_ENGINE,
                        EXISTING_MOVE_COMPLETION_ENGINE,
                        RANGE_IMMUNITY_MOVES_ENGINE,
                        BYPASS_ATTACKS_ENGINE,
                        MOVE_HISTORY_ENGINE,
                        MOVE_RESTRICTIONS_ENGINE,
                        COST_STAT_MOVES_ENGINE,
                        CONTEXT_DAMAGE_MOVES_ENGINE,
                        FIELD_CLEANSE_MOVES_ENGINE,
                        STACK_STAT_MOVES_ENGINE,
                        ACCURACY_LOSS_MOVES_ENGINE,
                        DAMAGE_RULE_ATTACKS_ENGINE,
                        SUPPORT_STAT_MOVES_ENGINE,
                        REMAINING_STAT_ATTACKS_ENGINE,
                        ORDINARY_ATTACKS_ENGINE,
                        ONGOING_EXCEPTIONS_ENGINE,
                        ONGOING_MOVES_ENGINE,
                        BASIC_BLOCK_ENGINE,
                        ENTRY_HAZARDS_ENGINE,
                        DAMAGING_STATS_ENGINE,
                        BATTLEFIELD_REVIEW_ENGINE,
                        CURE_PROTECTION_ENGINE,
                    ]
                    .contains(&c.engine.as_str()),
                    recurring: Box::new(recurring::RecurringState {
                        enabled: [
                            ENGINE,
                            SCENE_OPS_ENGINE,
                            ITEM_OPS_ENGINE,
                            FIELD_OPS_ENGINE,
                            TRIGGER_OPS_ENGINE,
                            DELAYED_OPS_ENGINE,
                            ALLIED_OPS_ENGINE,
                            INITIATIVE_OPS_ENGINE,
                            CONDITION_OPS_ENGINE,
                            DAMAGE_OPS_ENGINE,
                            TYPE_OPS_ENGINE,
                            STAT_OPS_ENGINE,
                            JUDGMENT_ENGINE,
                            METRONOME_ENGINE,
                            HOLD_HANDS_ENGINE,
                            ORDER_UP_ENGINE,
                            CRASH_MOVES_ENGINE,
                            ELECTRIFY_ENGINE,
                            NORMAL_ELECTRIC_ENGINE,
                            MAGNET_RISE_ENGINE,
                            MAGIC_POWDER_ENGINE,
                            EXPLOSION_MOVES_ENGINE,
                            FALSE_SWIPE_ENGINE,
                            FICKLE_BEAM_ENGINE,
                            TELEKINESIS_MOVES_ENGINE,
                            DETECTION_MOVES_ENGINE,
                            STAT_RESET_MOVES_ENGINE,
                            SHELTER_ENGINE,
                            DRAGON_CHEER_ENGINE,
                            LASER_FOCUS_ENGINE,
                            CHARGE_MOVE_ENGINE,
                            SELF_AUXILIARY_MOVES_ENGINE,
                            TAR_SHOT_ENGINE,
                            SPORT_FIELDS_ENGINE,
                            AURA_WHEEL_ENGINE,
                            FIRST_IMPRESSION_ENGINE,
                            TERRAIN_REACTION_ENGINE,
                            SPIDER_WEB_ENGINE,
                            BATTLEFIELD_SUPPORT_ENGINE,
                            PARTNER_MOVES_ENGINE,
                            EXISTING_MOVE_COMPLETION_ENGINE,
                            RANGE_IMMUNITY_MOVES_ENGINE,
                            BYPASS_ATTACKS_ENGINE,
                            MOVE_HISTORY_ENGINE,
                            MOVE_RESTRICTIONS_ENGINE,
                            COST_STAT_MOVES_ENGINE,
                            CONTEXT_DAMAGE_MOVES_ENGINE,
                            FIELD_CLEANSE_MOVES_ENGINE,
                            STACK_STAT_MOVES_ENGINE,
                            ACCURACY_LOSS_MOVES_ENGINE,
                            DAMAGE_RULE_ATTACKS_ENGINE,
                            SUPPORT_STAT_MOVES_ENGINE,
                            REMAINING_STAT_ATTACKS_ENGINE,
                            ORDINARY_ATTACKS_ENGINE,
                            ONGOING_EXCEPTIONS_ENGINE,
                            ONGOING_MOVES_ENGINE,
                            BASIC_BLOCK_ENGINE,
                            ENTRY_HAZARDS_ENGINE,
                            DAMAGING_STATS_ENGINE,
                            BATTLEFIELD_REVIEW_ENGINE,
                            CURE_PROTECTION_ENGINE,
                            RECURRING_STATUS_ENGINE,
                        ]
                        .contains(&c.engine.as_str()),
                        ..Default::default()
                    }),
                    compound: compound::CompoundState {
                        enabled: [
                            ENGINE,
                            SCENE_OPS_ENGINE,
                            ITEM_OPS_ENGINE,
                            FIELD_OPS_ENGINE,
                            TRIGGER_OPS_ENGINE,
                            DELAYED_OPS_ENGINE,
                            ALLIED_OPS_ENGINE,
                            INITIATIVE_OPS_ENGINE,
                            CONDITION_OPS_ENGINE,
                            DAMAGE_OPS_ENGINE,
                            TYPE_OPS_ENGINE,
                            STAT_OPS_ENGINE,
                            JUDGMENT_ENGINE,
                            METRONOME_ENGINE,
                            HOLD_HANDS_ENGINE,
                            ORDER_UP_ENGINE,
                            CRASH_MOVES_ENGINE,
                            ELECTRIFY_ENGINE,
                            NORMAL_ELECTRIC_ENGINE,
                            MAGNET_RISE_ENGINE,
                            MAGIC_POWDER_ENGINE,
                            EXPLOSION_MOVES_ENGINE,
                            FALSE_SWIPE_ENGINE,
                            FICKLE_BEAM_ENGINE,
                            TELEKINESIS_MOVES_ENGINE,
                            DETECTION_MOVES_ENGINE,
                            STAT_RESET_MOVES_ENGINE,
                            SHELTER_ENGINE,
                            DRAGON_CHEER_ENGINE,
                            LASER_FOCUS_ENGINE,
                            CHARGE_MOVE_ENGINE,
                            SELF_AUXILIARY_MOVES_ENGINE,
                            TAR_SHOT_ENGINE,
                            SPORT_FIELDS_ENGINE,
                            AURA_WHEEL_ENGINE,
                            FIRST_IMPRESSION_ENGINE,
                            TERRAIN_REACTION_ENGINE,
                            SPIDER_WEB_ENGINE,
                            BATTLEFIELD_SUPPORT_ENGINE,
                            PARTNER_MOVES_ENGINE,
                            EXISTING_MOVE_COMPLETION_ENGINE,
                            RANGE_IMMUNITY_MOVES_ENGINE,
                            BYPASS_ATTACKS_ENGINE,
                            MOVE_HISTORY_ENGINE,
                            MOVE_RESTRICTIONS_ENGINE,
                            COST_STAT_MOVES_ENGINE,
                            CONTEXT_DAMAGE_MOVES_ENGINE,
                            FIELD_CLEANSE_MOVES_ENGINE,
                            STACK_STAT_MOVES_ENGINE,
                            ACCURACY_LOSS_MOVES_ENGINE,
                            DAMAGE_RULE_ATTACKS_ENGINE,
                            SUPPORT_STAT_MOVES_ENGINE,
                            REMAINING_STAT_ATTACKS_ENGINE,
                            ORDINARY_ATTACKS_ENGINE,
                            ONGOING_EXCEPTIONS_ENGINE,
                            ONGOING_MOVES_ENGINE,
                            BASIC_BLOCK_ENGINE,
                            ENTRY_HAZARDS_ENGINE,
                            DAMAGING_STATS_ENGINE,
                            BATTLEFIELD_REVIEW_ENGINE,
                            CURE_PROTECTION_ENGINE,
                            RECURRING_STATUS_ENGINE,
                            COMPOUND_STATUS_ENGINE,
                        ]
                        .contains(&c.engine.as_str()),
                        ..Default::default()
                    },
                    house_rules: [
                        ENGINE,
                        SCENE_OPS_ENGINE,
                        ITEM_OPS_ENGINE,
                        FIELD_OPS_ENGINE,
                        TRIGGER_OPS_ENGINE,
                        DELAYED_OPS_ENGINE,
                        ALLIED_OPS_ENGINE,
                        INITIATIVE_OPS_ENGINE,
                        CONDITION_OPS_ENGINE,
                        DAMAGE_OPS_ENGINE,
                        TYPE_OPS_ENGINE,
                        STAT_OPS_ENGINE,
                        JUDGMENT_ENGINE,
                        METRONOME_ENGINE,
                        HOLD_HANDS_ENGINE,
                        ORDER_UP_ENGINE,
                        CRASH_MOVES_ENGINE,
                        ELECTRIFY_ENGINE,
                        NORMAL_ELECTRIC_ENGINE,
                        MAGNET_RISE_ENGINE,
                        MAGIC_POWDER_ENGINE,
                        EXPLOSION_MOVES_ENGINE,
                        FALSE_SWIPE_ENGINE,
                        FICKLE_BEAM_ENGINE,
                        TELEKINESIS_MOVES_ENGINE,
                        DETECTION_MOVES_ENGINE,
                        STAT_RESET_MOVES_ENGINE,
                        SHELTER_ENGINE,
                        DRAGON_CHEER_ENGINE,
                        LASER_FOCUS_ENGINE,
                        CHARGE_MOVE_ENGINE,
                        SELF_AUXILIARY_MOVES_ENGINE,
                        TAR_SHOT_ENGINE,
                        SPORT_FIELDS_ENGINE,
                        AURA_WHEEL_ENGINE,
                        FIRST_IMPRESSION_ENGINE,
                        TERRAIN_REACTION_ENGINE,
                        SPIDER_WEB_ENGINE,
                        BATTLEFIELD_SUPPORT_ENGINE,
                        PARTNER_MOVES_ENGINE,
                        EXISTING_MOVE_COMPLETION_ENGINE,
                        RANGE_IMMUNITY_MOVES_ENGINE,
                        BYPASS_ATTACKS_ENGINE,
                        MOVE_HISTORY_ENGINE,
                        MOVE_RESTRICTIONS_ENGINE,
                        COST_STAT_MOVES_ENGINE,
                        CONTEXT_DAMAGE_MOVES_ENGINE,
                        FIELD_CLEANSE_MOVES_ENGINE,
                        STACK_STAT_MOVES_ENGINE,
                        ACCURACY_LOSS_MOVES_ENGINE,
                        DAMAGE_RULE_ATTACKS_ENGINE,
                        SUPPORT_STAT_MOVES_ENGINE,
                        REMAINING_STAT_ATTACKS_ENGINE,
                        ORDINARY_ATTACKS_ENGINE,
                        ONGOING_EXCEPTIONS_ENGINE,
                        ONGOING_MOVES_ENGINE,
                        BASIC_BLOCK_ENGINE,
                        ENTRY_HAZARDS_ENGINE,
                        DAMAGING_STATS_ENGINE,
                        BATTLEFIELD_REVIEW_ENGINE,
                        CURE_PROTECTION_ENGINE,
                        RECURRING_STATUS_ENGINE,
                        COMPOUND_STATUS_ENGINE,
                        CHANCE_STATUS_ENGINE,
                        DIRECT_STATUS_ENGINE,
                        WILL_ENGINE,
                        SPITE_ENGINE,
                        STATUS_ENGINE,
                        IDENTITY_ENGINE,
                        ENVIRONMENT_ENGINE,
                        GROUP_RULES_ENGINE,
                    ]
                    .contains(&c.engine.as_str()),
                    interaction_rules: [
                        ENGINE,
                        SCENE_OPS_ENGINE,
                        ITEM_OPS_ENGINE,
                        FIELD_OPS_ENGINE,
                        TRIGGER_OPS_ENGINE,
                        DELAYED_OPS_ENGINE,
                        ALLIED_OPS_ENGINE,
                        INITIATIVE_OPS_ENGINE,
                        CONDITION_OPS_ENGINE,
                        DAMAGE_OPS_ENGINE,
                        TYPE_OPS_ENGINE,
                        STAT_OPS_ENGINE,
                        JUDGMENT_ENGINE,
                        METRONOME_ENGINE,
                        HOLD_HANDS_ENGINE,
                        ORDER_UP_ENGINE,
                        CRASH_MOVES_ENGINE,
                        ELECTRIFY_ENGINE,
                        NORMAL_ELECTRIC_ENGINE,
                        MAGNET_RISE_ENGINE,
                        MAGIC_POWDER_ENGINE,
                        EXPLOSION_MOVES_ENGINE,
                        FALSE_SWIPE_ENGINE,
                        FICKLE_BEAM_ENGINE,
                        TELEKINESIS_MOVES_ENGINE,
                        DETECTION_MOVES_ENGINE,
                        STAT_RESET_MOVES_ENGINE,
                        SHELTER_ENGINE,
                        DRAGON_CHEER_ENGINE,
                        LASER_FOCUS_ENGINE,
                        CHARGE_MOVE_ENGINE,
                        SELF_AUXILIARY_MOVES_ENGINE,
                        TAR_SHOT_ENGINE,
                        SPORT_FIELDS_ENGINE,
                        AURA_WHEEL_ENGINE,
                        FIRST_IMPRESSION_ENGINE,
                        TERRAIN_REACTION_ENGINE,
                        SPIDER_WEB_ENGINE,
                        BATTLEFIELD_SUPPORT_ENGINE,
                        PARTNER_MOVES_ENGINE,
                        EXISTING_MOVE_COMPLETION_ENGINE,
                        RANGE_IMMUNITY_MOVES_ENGINE,
                        BYPASS_ATTACKS_ENGINE,
                        MOVE_HISTORY_ENGINE,
                        MOVE_RESTRICTIONS_ENGINE,
                        COST_STAT_MOVES_ENGINE,
                        CONTEXT_DAMAGE_MOVES_ENGINE,
                        FIELD_CLEANSE_MOVES_ENGINE,
                        STACK_STAT_MOVES_ENGINE,
                        ACCURACY_LOSS_MOVES_ENGINE,
                        DAMAGE_RULE_ATTACKS_ENGINE,
                        SUPPORT_STAT_MOVES_ENGINE,
                        REMAINING_STAT_ATTACKS_ENGINE,
                        ORDINARY_ATTACKS_ENGINE,
                        ONGOING_EXCEPTIONS_ENGINE,
                        ONGOING_MOVES_ENGINE,
                        BASIC_BLOCK_ENGINE,
                        ENTRY_HAZARDS_ENGINE,
                        DAMAGING_STATS_ENGINE,
                        BATTLEFIELD_REVIEW_ENGINE,
                        CURE_PROTECTION_ENGINE,
                        RECURRING_STATUS_ENGINE,
                        COMPOUND_STATUS_ENGINE,
                        CHANCE_STATUS_ENGINE,
                        DIRECT_STATUS_ENGINE,
                        WILL_ENGINE,
                        SPITE_ENGINE,
                        STATUS_ENGINE,
                        IDENTITY_ENGINE,
                        ENVIRONMENT_ENGINE,
                        GROUP_RULES_ENGINE,
                        ITEM_COMPLETION_ENGINE,
                        INTERACTION_ENGINE,
                    ]
                    .contains(&c.engine.as_str()),
                    standalone: standalone::StandaloneState {
                        enabled: [
                            ENGINE,
                            SCENE_OPS_ENGINE,
                            ITEM_OPS_ENGINE,
                            FIELD_OPS_ENGINE,
                            TRIGGER_OPS_ENGINE,
                            DELAYED_OPS_ENGINE,
                            ALLIED_OPS_ENGINE,
                            INITIATIVE_OPS_ENGINE,
                            CONDITION_OPS_ENGINE,
                            DAMAGE_OPS_ENGINE,
                            TYPE_OPS_ENGINE,
                            STAT_OPS_ENGINE,
                            JUDGMENT_ENGINE,
                            METRONOME_ENGINE,
                            HOLD_HANDS_ENGINE,
                            ORDER_UP_ENGINE,
                            CRASH_MOVES_ENGINE,
                            ELECTRIFY_ENGINE,
                            NORMAL_ELECTRIC_ENGINE,
                            MAGNET_RISE_ENGINE,
                            MAGIC_POWDER_ENGINE,
                            EXPLOSION_MOVES_ENGINE,
                            FALSE_SWIPE_ENGINE,
                            FICKLE_BEAM_ENGINE,
                            TELEKINESIS_MOVES_ENGINE,
                            DETECTION_MOVES_ENGINE,
                            STAT_RESET_MOVES_ENGINE,
                            SHELTER_ENGINE,
                            DRAGON_CHEER_ENGINE,
                            LASER_FOCUS_ENGINE,
                            CHARGE_MOVE_ENGINE,
                            SELF_AUXILIARY_MOVES_ENGINE,
                            TAR_SHOT_ENGINE,
                            SPORT_FIELDS_ENGINE,
                            AURA_WHEEL_ENGINE,
                            FIRST_IMPRESSION_ENGINE,
                            TERRAIN_REACTION_ENGINE,
                            SPIDER_WEB_ENGINE,
                            BATTLEFIELD_SUPPORT_ENGINE,
                            PARTNER_MOVES_ENGINE,
                            EXISTING_MOVE_COMPLETION_ENGINE,
                            RANGE_IMMUNITY_MOVES_ENGINE,
                            BYPASS_ATTACKS_ENGINE,
                            MOVE_HISTORY_ENGINE,
                            MOVE_RESTRICTIONS_ENGINE,
                            COST_STAT_MOVES_ENGINE,
                            CONTEXT_DAMAGE_MOVES_ENGINE,
                            FIELD_CLEANSE_MOVES_ENGINE,
                            STACK_STAT_MOVES_ENGINE,
                            ACCURACY_LOSS_MOVES_ENGINE,
                            DAMAGE_RULE_ATTACKS_ENGINE,
                            SUPPORT_STAT_MOVES_ENGINE,
                            REMAINING_STAT_ATTACKS_ENGINE,
                            ORDINARY_ATTACKS_ENGINE,
                            ONGOING_EXCEPTIONS_ENGINE,
                            ONGOING_MOVES_ENGINE,
                            BASIC_BLOCK_ENGINE,
                            ENTRY_HAZARDS_ENGINE,
                            DAMAGING_STATS_ENGINE,
                            BATTLEFIELD_REVIEW_ENGINE,
                            CURE_PROTECTION_ENGINE,
                            RECURRING_STATUS_ENGINE,
                            COMPOUND_STATUS_ENGINE,
                            CHANCE_STATUS_ENGINE,
                            DIRECT_STATUS_ENGINE,
                            WILL_ENGINE,
                            SPITE_ENGINE,
                            STATUS_ENGINE,
                            IDENTITY_ENGINE,
                            ENVIRONMENT_ENGINE,
                            GROUP_RULES_ENGINE,
                            ITEM_COMPLETION_ENGINE,
                            INTERACTION_ENGINE,
                            STANDALONE_ENGINE,
                        ]
                        .contains(&c.engine.as_str()),
                        ..Default::default()
                    },
                    information: information::InformationState {
                        enabled: [
                            ENGINE,
                            SCENE_OPS_ENGINE,
                            ITEM_OPS_ENGINE,
                            FIELD_OPS_ENGINE,
                            TRIGGER_OPS_ENGINE,
                            DELAYED_OPS_ENGINE,
                            ALLIED_OPS_ENGINE,
                            INITIATIVE_OPS_ENGINE,
                            CONDITION_OPS_ENGINE,
                            DAMAGE_OPS_ENGINE,
                            TYPE_OPS_ENGINE,
                            STAT_OPS_ENGINE,
                            JUDGMENT_ENGINE,
                            METRONOME_ENGINE,
                            HOLD_HANDS_ENGINE,
                            ORDER_UP_ENGINE,
                            CRASH_MOVES_ENGINE,
                            ELECTRIFY_ENGINE,
                            NORMAL_ELECTRIC_ENGINE,
                            MAGNET_RISE_ENGINE,
                            MAGIC_POWDER_ENGINE,
                            EXPLOSION_MOVES_ENGINE,
                            FALSE_SWIPE_ENGINE,
                            FICKLE_BEAM_ENGINE,
                            TELEKINESIS_MOVES_ENGINE,
                            DETECTION_MOVES_ENGINE,
                            STAT_RESET_MOVES_ENGINE,
                            SHELTER_ENGINE,
                            DRAGON_CHEER_ENGINE,
                            LASER_FOCUS_ENGINE,
                            CHARGE_MOVE_ENGINE,
                            SELF_AUXILIARY_MOVES_ENGINE,
                            TAR_SHOT_ENGINE,
                            SPORT_FIELDS_ENGINE,
                            AURA_WHEEL_ENGINE,
                            FIRST_IMPRESSION_ENGINE,
                            TERRAIN_REACTION_ENGINE,
                            SPIDER_WEB_ENGINE,
                            BATTLEFIELD_SUPPORT_ENGINE,
                            PARTNER_MOVES_ENGINE,
                            EXISTING_MOVE_COMPLETION_ENGINE,
                            RANGE_IMMUNITY_MOVES_ENGINE,
                            BYPASS_ATTACKS_ENGINE,
                            MOVE_HISTORY_ENGINE,
                            MOVE_RESTRICTIONS_ENGINE,
                            COST_STAT_MOVES_ENGINE,
                            CONTEXT_DAMAGE_MOVES_ENGINE,
                            FIELD_CLEANSE_MOVES_ENGINE,
                            STACK_STAT_MOVES_ENGINE,
                            ACCURACY_LOSS_MOVES_ENGINE,
                            DAMAGE_RULE_ATTACKS_ENGINE,
                            SUPPORT_STAT_MOVES_ENGINE,
                            REMAINING_STAT_ATTACKS_ENGINE,
                            ORDINARY_ATTACKS_ENGINE,
                            ONGOING_EXCEPTIONS_ENGINE,
                            ONGOING_MOVES_ENGINE,
                            BASIC_BLOCK_ENGINE,
                            ENTRY_HAZARDS_ENGINE,
                            DAMAGING_STATS_ENGINE,
                            BATTLEFIELD_REVIEW_ENGINE,
                            CURE_PROTECTION_ENGINE,
                            RECURRING_STATUS_ENGINE,
                            COMPOUND_STATUS_ENGINE,
                            CHANCE_STATUS_ENGINE,
                            DIRECT_STATUS_ENGINE,
                            WILL_ENGINE,
                            SPITE_ENGINE,
                            STATUS_ENGINE,
                            IDENTITY_ENGINE,
                            ENVIRONMENT_ENGINE,
                            GROUP_RULES_ENGINE,
                            ITEM_COMPLETION_ENGINE,
                            INTERACTION_ENGINE,
                            STANDALONE_ENGINE,
                            INFORMATION_ENGINE,
                        ]
                        .contains(&c.engine.as_str()),
                        ..Default::default()
                    },
                    forms: forms::FormState {
                        enabled: [
                            ENGINE,
                            SCENE_OPS_ENGINE,
                            ITEM_OPS_ENGINE,
                            FIELD_OPS_ENGINE,
                            TRIGGER_OPS_ENGINE,
                            DELAYED_OPS_ENGINE,
                            ALLIED_OPS_ENGINE,
                            INITIATIVE_OPS_ENGINE,
                            CONDITION_OPS_ENGINE,
                            DAMAGE_OPS_ENGINE,
                            TYPE_OPS_ENGINE,
                            STAT_OPS_ENGINE,
                            JUDGMENT_ENGINE,
                            METRONOME_ENGINE,
                            HOLD_HANDS_ENGINE,
                            ORDER_UP_ENGINE,
                            CRASH_MOVES_ENGINE,
                            ELECTRIFY_ENGINE,
                            NORMAL_ELECTRIC_ENGINE,
                            MAGNET_RISE_ENGINE,
                            MAGIC_POWDER_ENGINE,
                            EXPLOSION_MOVES_ENGINE,
                            FALSE_SWIPE_ENGINE,
                            FICKLE_BEAM_ENGINE,
                            TELEKINESIS_MOVES_ENGINE,
                            DETECTION_MOVES_ENGINE,
                            STAT_RESET_MOVES_ENGINE,
                            SHELTER_ENGINE,
                            DRAGON_CHEER_ENGINE,
                            LASER_FOCUS_ENGINE,
                            CHARGE_MOVE_ENGINE,
                            SELF_AUXILIARY_MOVES_ENGINE,
                            TAR_SHOT_ENGINE,
                            SPORT_FIELDS_ENGINE,
                            AURA_WHEEL_ENGINE,
                            FIRST_IMPRESSION_ENGINE,
                            TERRAIN_REACTION_ENGINE,
                            SPIDER_WEB_ENGINE,
                            BATTLEFIELD_SUPPORT_ENGINE,
                            PARTNER_MOVES_ENGINE,
                            EXISTING_MOVE_COMPLETION_ENGINE,
                            RANGE_IMMUNITY_MOVES_ENGINE,
                            BYPASS_ATTACKS_ENGINE,
                            MOVE_HISTORY_ENGINE,
                            MOVE_RESTRICTIONS_ENGINE,
                            COST_STAT_MOVES_ENGINE,
                            CONTEXT_DAMAGE_MOVES_ENGINE,
                            FIELD_CLEANSE_MOVES_ENGINE,
                            STACK_STAT_MOVES_ENGINE,
                            ACCURACY_LOSS_MOVES_ENGINE,
                            DAMAGE_RULE_ATTACKS_ENGINE,
                            SUPPORT_STAT_MOVES_ENGINE,
                            REMAINING_STAT_ATTACKS_ENGINE,
                            ORDINARY_ATTACKS_ENGINE,
                            ONGOING_EXCEPTIONS_ENGINE,
                            ONGOING_MOVES_ENGINE,
                            BASIC_BLOCK_ENGINE,
                            ENTRY_HAZARDS_ENGINE,
                            DAMAGING_STATS_ENGINE,
                            BATTLEFIELD_REVIEW_ENGINE,
                            CURE_PROTECTION_ENGINE,
                            RECURRING_STATUS_ENGINE,
                            COMPOUND_STATUS_ENGINE,
                            CHANCE_STATUS_ENGINE,
                            DIRECT_STATUS_ENGINE,
                            WILL_ENGINE,
                            SPITE_ENGINE,
                            STATUS_ENGINE,
                            IDENTITY_ENGINE,
                            ENVIRONMENT_ENGINE,
                            GROUP_RULES_ENGINE,
                            ITEM_COMPLETION_ENGINE,
                            INTERACTION_ENGINE,
                            STANDALONE_ENGINE,
                            INFORMATION_ENGINE,
                            FORM_ENGINE,
                        ]
                        .contains(&c.engine.as_str()),
                        ..Default::default()
                    },
                    items: items::ItemState {
                        completion: items::completion::CompletionState {
                            enabled: [
                                ENGINE,
                                SCENE_OPS_ENGINE,
                                ITEM_OPS_ENGINE,
                                FIELD_OPS_ENGINE,
                                TRIGGER_OPS_ENGINE,
                                DELAYED_OPS_ENGINE,
                                ALLIED_OPS_ENGINE,
                                INITIATIVE_OPS_ENGINE,
                                CONDITION_OPS_ENGINE,
                                DAMAGE_OPS_ENGINE,
                                TYPE_OPS_ENGINE,
                                STAT_OPS_ENGINE,
                                JUDGMENT_ENGINE,
                                METRONOME_ENGINE,
                                HOLD_HANDS_ENGINE,
                                ORDER_UP_ENGINE,
                                CRASH_MOVES_ENGINE,
                                ELECTRIFY_ENGINE,
                                NORMAL_ELECTRIC_ENGINE,
                                MAGNET_RISE_ENGINE,
                                MAGIC_POWDER_ENGINE,
                                EXPLOSION_MOVES_ENGINE,
                                FALSE_SWIPE_ENGINE,
                                FICKLE_BEAM_ENGINE,
                                TELEKINESIS_MOVES_ENGINE,
                                DETECTION_MOVES_ENGINE,
                                STAT_RESET_MOVES_ENGINE,
                                SHELTER_ENGINE,
                                DRAGON_CHEER_ENGINE,
                                LASER_FOCUS_ENGINE,
                                CHARGE_MOVE_ENGINE,
                                SELF_AUXILIARY_MOVES_ENGINE,
                                TAR_SHOT_ENGINE,
                                SPORT_FIELDS_ENGINE,
                                AURA_WHEEL_ENGINE,
                                FIRST_IMPRESSION_ENGINE,
                                TERRAIN_REACTION_ENGINE,
                                SPIDER_WEB_ENGINE,
                                BATTLEFIELD_SUPPORT_ENGINE,
                                PARTNER_MOVES_ENGINE,
                                EXISTING_MOVE_COMPLETION_ENGINE,
                                RANGE_IMMUNITY_MOVES_ENGINE,
                                BYPASS_ATTACKS_ENGINE,
                                MOVE_HISTORY_ENGINE,
                                MOVE_RESTRICTIONS_ENGINE,
                                COST_STAT_MOVES_ENGINE,
                                CONTEXT_DAMAGE_MOVES_ENGINE,
                                FIELD_CLEANSE_MOVES_ENGINE,
                                STACK_STAT_MOVES_ENGINE,
                                ACCURACY_LOSS_MOVES_ENGINE,
                                DAMAGE_RULE_ATTACKS_ENGINE,
                                SUPPORT_STAT_MOVES_ENGINE,
                                REMAINING_STAT_ATTACKS_ENGINE,
                                ORDINARY_ATTACKS_ENGINE,
                                ONGOING_EXCEPTIONS_ENGINE,
                                ONGOING_MOVES_ENGINE,
                                BASIC_BLOCK_ENGINE,
                                ENTRY_HAZARDS_ENGINE,
                                DAMAGING_STATS_ENGINE,
                                BATTLEFIELD_REVIEW_ENGINE,
                                CURE_PROTECTION_ENGINE,
                                RECURRING_STATUS_ENGINE,
                                COMPOUND_STATUS_ENGINE,
                                CHANCE_STATUS_ENGINE,
                                DIRECT_STATUS_ENGINE,
                                WILL_ENGINE,
                                SPITE_ENGINE,
                                STATUS_ENGINE,
                                IDENTITY_ENGINE,
                                ENVIRONMENT_ENGINE,
                                GROUP_RULES_ENGINE,
                                ITEM_COMPLETION_ENGINE,
                            ]
                            .contains(&c.engine.as_str()),
                            ..Default::default()
                        },
                        enabled: [
                            ENGINE,
                            SCENE_OPS_ENGINE,
                            ITEM_OPS_ENGINE,
                            FIELD_OPS_ENGINE,
                            TRIGGER_OPS_ENGINE,
                            DELAYED_OPS_ENGINE,
                            ALLIED_OPS_ENGINE,
                            INITIATIVE_OPS_ENGINE,
                            CONDITION_OPS_ENGINE,
                            DAMAGE_OPS_ENGINE,
                            TYPE_OPS_ENGINE,
                            STAT_OPS_ENGINE,
                            JUDGMENT_ENGINE,
                            METRONOME_ENGINE,
                            HOLD_HANDS_ENGINE,
                            ORDER_UP_ENGINE,
                            CRASH_MOVES_ENGINE,
                            ELECTRIFY_ENGINE,
                            NORMAL_ELECTRIC_ENGINE,
                            MAGNET_RISE_ENGINE,
                            MAGIC_POWDER_ENGINE,
                            EXPLOSION_MOVES_ENGINE,
                            FALSE_SWIPE_ENGINE,
                            FICKLE_BEAM_ENGINE,
                            TELEKINESIS_MOVES_ENGINE,
                            DETECTION_MOVES_ENGINE,
                            STAT_RESET_MOVES_ENGINE,
                            SHELTER_ENGINE,
                            DRAGON_CHEER_ENGINE,
                            LASER_FOCUS_ENGINE,
                            CHARGE_MOVE_ENGINE,
                            SELF_AUXILIARY_MOVES_ENGINE,
                            TAR_SHOT_ENGINE,
                            SPORT_FIELDS_ENGINE,
                            AURA_WHEEL_ENGINE,
                            FIRST_IMPRESSION_ENGINE,
                            TERRAIN_REACTION_ENGINE,
                            SPIDER_WEB_ENGINE,
                            BATTLEFIELD_SUPPORT_ENGINE,
                            PARTNER_MOVES_ENGINE,
                            EXISTING_MOVE_COMPLETION_ENGINE,
                            RANGE_IMMUNITY_MOVES_ENGINE,
                            BYPASS_ATTACKS_ENGINE,
                            MOVE_HISTORY_ENGINE,
                            MOVE_RESTRICTIONS_ENGINE,
                            COST_STAT_MOVES_ENGINE,
                            CONTEXT_DAMAGE_MOVES_ENGINE,
                            FIELD_CLEANSE_MOVES_ENGINE,
                            STACK_STAT_MOVES_ENGINE,
                            ACCURACY_LOSS_MOVES_ENGINE,
                            DAMAGE_RULE_ATTACKS_ENGINE,
                            SUPPORT_STAT_MOVES_ENGINE,
                            REMAINING_STAT_ATTACKS_ENGINE,
                            ORDINARY_ATTACKS_ENGINE,
                            ONGOING_EXCEPTIONS_ENGINE,
                            ONGOING_MOVES_ENGINE,
                            BASIC_BLOCK_ENGINE,
                            ENTRY_HAZARDS_ENGINE,
                            DAMAGING_STATS_ENGINE,
                            BATTLEFIELD_REVIEW_ENGINE,
                            CURE_PROTECTION_ENGINE,
                            RECURRING_STATUS_ENGINE,
                            COMPOUND_STATUS_ENGINE,
                            CHANCE_STATUS_ENGINE,
                            DIRECT_STATUS_ENGINE,
                            WILL_ENGINE,
                            SPITE_ENGINE,
                            STATUS_ENGINE,
                            IDENTITY_ENGINE,
                            ENVIRONMENT_ENGINE,
                            GROUP_RULES_ENGINE,
                            ITEM_COMPLETION_ENGINE,
                            INTERACTION_ENGINE,
                            STANDALONE_ENGINE,
                            INFORMATION_ENGINE,
                            FORM_ENGINE,
                            ITEM_ENGINE,
                        ]
                        .contains(&c.engine.as_str()),
                        ..Default::default()
                    },
                    events: events::EventState {
                        enabled: [
                            ENGINE,
                            SCENE_OPS_ENGINE,
                            ITEM_OPS_ENGINE,
                            FIELD_OPS_ENGINE,
                            TRIGGER_OPS_ENGINE,
                            DELAYED_OPS_ENGINE,
                            ALLIED_OPS_ENGINE,
                            INITIATIVE_OPS_ENGINE,
                            CONDITION_OPS_ENGINE,
                            DAMAGE_OPS_ENGINE,
                            TYPE_OPS_ENGINE,
                            STAT_OPS_ENGINE,
                            JUDGMENT_ENGINE,
                            METRONOME_ENGINE,
                            HOLD_HANDS_ENGINE,
                            ORDER_UP_ENGINE,
                            CRASH_MOVES_ENGINE,
                            ELECTRIFY_ENGINE,
                            NORMAL_ELECTRIC_ENGINE,
                            MAGNET_RISE_ENGINE,
                            MAGIC_POWDER_ENGINE,
                            EXPLOSION_MOVES_ENGINE,
                            FALSE_SWIPE_ENGINE,
                            FICKLE_BEAM_ENGINE,
                            TELEKINESIS_MOVES_ENGINE,
                            DETECTION_MOVES_ENGINE,
                            STAT_RESET_MOVES_ENGINE,
                            SHELTER_ENGINE,
                            DRAGON_CHEER_ENGINE,
                            LASER_FOCUS_ENGINE,
                            CHARGE_MOVE_ENGINE,
                            SELF_AUXILIARY_MOVES_ENGINE,
                            TAR_SHOT_ENGINE,
                            SPORT_FIELDS_ENGINE,
                            AURA_WHEEL_ENGINE,
                            FIRST_IMPRESSION_ENGINE,
                            TERRAIN_REACTION_ENGINE,
                            SPIDER_WEB_ENGINE,
                            BATTLEFIELD_SUPPORT_ENGINE,
                            PARTNER_MOVES_ENGINE,
                            EXISTING_MOVE_COMPLETION_ENGINE,
                            RANGE_IMMUNITY_MOVES_ENGINE,
                            BYPASS_ATTACKS_ENGINE,
                            MOVE_HISTORY_ENGINE,
                            MOVE_RESTRICTIONS_ENGINE,
                            COST_STAT_MOVES_ENGINE,
                            CONTEXT_DAMAGE_MOVES_ENGINE,
                            FIELD_CLEANSE_MOVES_ENGINE,
                            STACK_STAT_MOVES_ENGINE,
                            ACCURACY_LOSS_MOVES_ENGINE,
                            DAMAGE_RULE_ATTACKS_ENGINE,
                            SUPPORT_STAT_MOVES_ENGINE,
                            REMAINING_STAT_ATTACKS_ENGINE,
                            ORDINARY_ATTACKS_ENGINE,
                            ONGOING_EXCEPTIONS_ENGINE,
                            ONGOING_MOVES_ENGINE,
                            BASIC_BLOCK_ENGINE,
                            ENTRY_HAZARDS_ENGINE,
                            DAMAGING_STATS_ENGINE,
                            BATTLEFIELD_REVIEW_ENGINE,
                            CURE_PROTECTION_ENGINE,
                            RECURRING_STATUS_ENGINE,
                            COMPOUND_STATUS_ENGINE,
                            CHANCE_STATUS_ENGINE,
                            DIRECT_STATUS_ENGINE,
                            WILL_ENGINE,
                            SPITE_ENGINE,
                            STATUS_ENGINE,
                            IDENTITY_ENGINE,
                            ENVIRONMENT_ENGINE,
                            GROUP_RULES_ENGINE,
                            ITEM_COMPLETION_ENGINE,
                            INTERACTION_ENGINE,
                            STANDALONE_ENGINE,
                            INFORMATION_ENGINE,
                            FORM_ENGINE,
                            ITEM_ENGINE,
                            EVENT_ENGINE,
                        ]
                        .contains(&c.engine.as_str()),
                        ..Default::default()
                    },
                    provenance_rules: [
                        ENGINE,
                        SCENE_OPS_ENGINE,
                        ITEM_OPS_ENGINE,
                        FIELD_OPS_ENGINE,
                        TRIGGER_OPS_ENGINE,
                        DELAYED_OPS_ENGINE,
                        ALLIED_OPS_ENGINE,
                        INITIATIVE_OPS_ENGINE,
                        CONDITION_OPS_ENGINE,
                        DAMAGE_OPS_ENGINE,
                        TYPE_OPS_ENGINE,
                        STAT_OPS_ENGINE,
                        JUDGMENT_ENGINE,
                        METRONOME_ENGINE,
                        HOLD_HANDS_ENGINE,
                        ORDER_UP_ENGINE,
                        CRASH_MOVES_ENGINE,
                        ELECTRIFY_ENGINE,
                        NORMAL_ELECTRIC_ENGINE,
                        MAGNET_RISE_ENGINE,
                        MAGIC_POWDER_ENGINE,
                        EXPLOSION_MOVES_ENGINE,
                        FALSE_SWIPE_ENGINE,
                        FICKLE_BEAM_ENGINE,
                        TELEKINESIS_MOVES_ENGINE,
                        DETECTION_MOVES_ENGINE,
                        STAT_RESET_MOVES_ENGINE,
                        SHELTER_ENGINE,
                        DRAGON_CHEER_ENGINE,
                        LASER_FOCUS_ENGINE,
                        CHARGE_MOVE_ENGINE,
                        SELF_AUXILIARY_MOVES_ENGINE,
                        TAR_SHOT_ENGINE,
                        SPORT_FIELDS_ENGINE,
                        AURA_WHEEL_ENGINE,
                        FIRST_IMPRESSION_ENGINE,
                        TERRAIN_REACTION_ENGINE,
                        SPIDER_WEB_ENGINE,
                        BATTLEFIELD_SUPPORT_ENGINE,
                        PARTNER_MOVES_ENGINE,
                        EXISTING_MOVE_COMPLETION_ENGINE,
                        RANGE_IMMUNITY_MOVES_ENGINE,
                        BYPASS_ATTACKS_ENGINE,
                        MOVE_HISTORY_ENGINE,
                        MOVE_RESTRICTIONS_ENGINE,
                        COST_STAT_MOVES_ENGINE,
                        CONTEXT_DAMAGE_MOVES_ENGINE,
                        FIELD_CLEANSE_MOVES_ENGINE,
                        STACK_STAT_MOVES_ENGINE,
                        ACCURACY_LOSS_MOVES_ENGINE,
                        DAMAGE_RULE_ATTACKS_ENGINE,
                        SUPPORT_STAT_MOVES_ENGINE,
                        REMAINING_STAT_ATTACKS_ENGINE,
                        ORDINARY_ATTACKS_ENGINE,
                        ONGOING_EXCEPTIONS_ENGINE,
                        ONGOING_MOVES_ENGINE,
                        BASIC_BLOCK_ENGINE,
                        ENTRY_HAZARDS_ENGINE,
                        DAMAGING_STATS_ENGINE,
                        BATTLEFIELD_REVIEW_ENGINE,
                        CURE_PROTECTION_ENGINE,
                        RECURRING_STATUS_ENGINE,
                        COMPOUND_STATUS_ENGINE,
                        CHANCE_STATUS_ENGINE,
                        DIRECT_STATUS_ENGINE,
                        WILL_ENGINE,
                        SPITE_ENGINE,
                        STATUS_ENGINE,
                        IDENTITY_ENGINE,
                        ENVIRONMENT_ENGINE,
                        GROUP_RULES_ENGINE,
                        ITEM_COMPLETION_ENGINE,
                        INTERACTION_ENGINE,
                        STANDALONE_ENGINE,
                        INFORMATION_ENGINE,
                        FORM_ENGINE,
                        ITEM_ENGINE,
                        EVENT_ENGINE,
                        PROVENANCE_ENGINE,
                    ]
                    .contains(&c.engine.as_str()),
                    sequencing: sequencing::SequencingState {
                        enabled: [
                            ENGINE,
                            SCENE_OPS_ENGINE,
                            ITEM_OPS_ENGINE,
                            FIELD_OPS_ENGINE,
                            TRIGGER_OPS_ENGINE,
                            DELAYED_OPS_ENGINE,
                            ALLIED_OPS_ENGINE,
                            INITIATIVE_OPS_ENGINE,
                            CONDITION_OPS_ENGINE,
                            DAMAGE_OPS_ENGINE,
                            TYPE_OPS_ENGINE,
                            STAT_OPS_ENGINE,
                            JUDGMENT_ENGINE,
                            METRONOME_ENGINE,
                            HOLD_HANDS_ENGINE,
                            ORDER_UP_ENGINE,
                            CRASH_MOVES_ENGINE,
                            ELECTRIFY_ENGINE,
                            NORMAL_ELECTRIC_ENGINE,
                            MAGNET_RISE_ENGINE,
                            MAGIC_POWDER_ENGINE,
                            EXPLOSION_MOVES_ENGINE,
                            FALSE_SWIPE_ENGINE,
                            FICKLE_BEAM_ENGINE,
                            TELEKINESIS_MOVES_ENGINE,
                            DETECTION_MOVES_ENGINE,
                            STAT_RESET_MOVES_ENGINE,
                            SHELTER_ENGINE,
                            DRAGON_CHEER_ENGINE,
                            LASER_FOCUS_ENGINE,
                            CHARGE_MOVE_ENGINE,
                            SELF_AUXILIARY_MOVES_ENGINE,
                            TAR_SHOT_ENGINE,
                            SPORT_FIELDS_ENGINE,
                            AURA_WHEEL_ENGINE,
                            FIRST_IMPRESSION_ENGINE,
                            TERRAIN_REACTION_ENGINE,
                            SPIDER_WEB_ENGINE,
                            BATTLEFIELD_SUPPORT_ENGINE,
                            PARTNER_MOVES_ENGINE,
                            EXISTING_MOVE_COMPLETION_ENGINE,
                            RANGE_IMMUNITY_MOVES_ENGINE,
                            BYPASS_ATTACKS_ENGINE,
                            MOVE_HISTORY_ENGINE,
                            MOVE_RESTRICTIONS_ENGINE,
                            COST_STAT_MOVES_ENGINE,
                            CONTEXT_DAMAGE_MOVES_ENGINE,
                            FIELD_CLEANSE_MOVES_ENGINE,
                            STACK_STAT_MOVES_ENGINE,
                            ACCURACY_LOSS_MOVES_ENGINE,
                            DAMAGE_RULE_ATTACKS_ENGINE,
                            SUPPORT_STAT_MOVES_ENGINE,
                            REMAINING_STAT_ATTACKS_ENGINE,
                            ORDINARY_ATTACKS_ENGINE,
                            ONGOING_EXCEPTIONS_ENGINE,
                            ONGOING_MOVES_ENGINE,
                            BASIC_BLOCK_ENGINE,
                            ENTRY_HAZARDS_ENGINE,
                            DAMAGING_STATS_ENGINE,
                            BATTLEFIELD_REVIEW_ENGINE,
                            CURE_PROTECTION_ENGINE,
                            RECURRING_STATUS_ENGINE,
                            COMPOUND_STATUS_ENGINE,
                            CHANCE_STATUS_ENGINE,
                            DIRECT_STATUS_ENGINE,
                            WILL_ENGINE,
                            SPITE_ENGINE,
                            STATUS_ENGINE,
                            IDENTITY_ENGINE,
                            ENVIRONMENT_ENGINE,
                            GROUP_RULES_ENGINE,
                            ITEM_COMPLETION_ENGINE,
                            INTERACTION_ENGINE,
                            STANDALONE_ENGINE,
                            INFORMATION_ENGINE,
                            FORM_ENGINE,
                            ITEM_ENGINE,
                            EVENT_ENGINE,
                            PROVENANCE_ENGINE,
                            SEQUENCING_ENGINE,
                        ]
                        .contains(&c.engine.as_str()),
                        ..Default::default()
                    },
                    stat_channels: stat_channels::StatChannels {
                        enabled: [
                            ENGINE,
                            SCENE_OPS_ENGINE,
                            ITEM_OPS_ENGINE,
                            FIELD_OPS_ENGINE,
                            TRIGGER_OPS_ENGINE,
                            DELAYED_OPS_ENGINE,
                            ALLIED_OPS_ENGINE,
                            INITIATIVE_OPS_ENGINE,
                            CONDITION_OPS_ENGINE,
                            DAMAGE_OPS_ENGINE,
                            TYPE_OPS_ENGINE,
                            STAT_OPS_ENGINE,
                            JUDGMENT_ENGINE,
                            METRONOME_ENGINE,
                            HOLD_HANDS_ENGINE,
                            ORDER_UP_ENGINE,
                            CRASH_MOVES_ENGINE,
                            ELECTRIFY_ENGINE,
                            NORMAL_ELECTRIC_ENGINE,
                            MAGNET_RISE_ENGINE,
                            MAGIC_POWDER_ENGINE,
                            EXPLOSION_MOVES_ENGINE,
                            FALSE_SWIPE_ENGINE,
                            FICKLE_BEAM_ENGINE,
                            TELEKINESIS_MOVES_ENGINE,
                            DETECTION_MOVES_ENGINE,
                            STAT_RESET_MOVES_ENGINE,
                            SHELTER_ENGINE,
                            DRAGON_CHEER_ENGINE,
                            LASER_FOCUS_ENGINE,
                            CHARGE_MOVE_ENGINE,
                            SELF_AUXILIARY_MOVES_ENGINE,
                            TAR_SHOT_ENGINE,
                            SPORT_FIELDS_ENGINE,
                            AURA_WHEEL_ENGINE,
                            FIRST_IMPRESSION_ENGINE,
                            TERRAIN_REACTION_ENGINE,
                            SPIDER_WEB_ENGINE,
                            BATTLEFIELD_SUPPORT_ENGINE,
                            PARTNER_MOVES_ENGINE,
                            EXISTING_MOVE_COMPLETION_ENGINE,
                            RANGE_IMMUNITY_MOVES_ENGINE,
                            BYPASS_ATTACKS_ENGINE,
                            MOVE_HISTORY_ENGINE,
                            MOVE_RESTRICTIONS_ENGINE,
                            COST_STAT_MOVES_ENGINE,
                            CONTEXT_DAMAGE_MOVES_ENGINE,
                            FIELD_CLEANSE_MOVES_ENGINE,
                            STACK_STAT_MOVES_ENGINE,
                            ACCURACY_LOSS_MOVES_ENGINE,
                            DAMAGE_RULE_ATTACKS_ENGINE,
                            SUPPORT_STAT_MOVES_ENGINE,
                            REMAINING_STAT_ATTACKS_ENGINE,
                            ORDINARY_ATTACKS_ENGINE,
                            ONGOING_EXCEPTIONS_ENGINE,
                            ONGOING_MOVES_ENGINE,
                            BASIC_BLOCK_ENGINE,
                            ENTRY_HAZARDS_ENGINE,
                            DAMAGING_STATS_ENGINE,
                            BATTLEFIELD_REVIEW_ENGINE,
                            CURE_PROTECTION_ENGINE,
                            RECURRING_STATUS_ENGINE,
                            COMPOUND_STATUS_ENGINE,
                            CHANCE_STATUS_ENGINE,
                            DIRECT_STATUS_ENGINE,
                            WILL_ENGINE,
                            SPITE_ENGINE,
                            STATUS_ENGINE,
                            IDENTITY_ENGINE,
                            ENVIRONMENT_ENGINE,
                            GROUP_RULES_ENGINE,
                            ITEM_COMPLETION_ENGINE,
                            INTERACTION_ENGINE,
                            STANDALONE_ENGINE,
                            INFORMATION_ENGINE,
                            FORM_ENGINE,
                            ITEM_ENGINE,
                            EVENT_ENGINE,
                            PROVENANCE_ENGINE,
                            SEQUENCING_ENGINE,
                            STAT_ENGINE,
                        ]
                        .contains(&c.engine.as_str()),
                        ..Default::default()
                    },
                    reviewed_rules: [
                        ENGINE,
                        SCENE_OPS_ENGINE,
                        ITEM_OPS_ENGINE,
                        FIELD_OPS_ENGINE,
                        TRIGGER_OPS_ENGINE,
                        DELAYED_OPS_ENGINE,
                        ALLIED_OPS_ENGINE,
                        INITIATIVE_OPS_ENGINE,
                        CONDITION_OPS_ENGINE,
                        DAMAGE_OPS_ENGINE,
                        TYPE_OPS_ENGINE,
                        STAT_OPS_ENGINE,
                        JUDGMENT_ENGINE,
                        METRONOME_ENGINE,
                        HOLD_HANDS_ENGINE,
                        ORDER_UP_ENGINE,
                        CRASH_MOVES_ENGINE,
                        ELECTRIFY_ENGINE,
                        NORMAL_ELECTRIC_ENGINE,
                        MAGNET_RISE_ENGINE,
                        MAGIC_POWDER_ENGINE,
                        EXPLOSION_MOVES_ENGINE,
                        FALSE_SWIPE_ENGINE,
                        FICKLE_BEAM_ENGINE,
                        TELEKINESIS_MOVES_ENGINE,
                        DETECTION_MOVES_ENGINE,
                        STAT_RESET_MOVES_ENGINE,
                        SHELTER_ENGINE,
                        DRAGON_CHEER_ENGINE,
                        LASER_FOCUS_ENGINE,
                        CHARGE_MOVE_ENGINE,
                        SELF_AUXILIARY_MOVES_ENGINE,
                        TAR_SHOT_ENGINE,
                        SPORT_FIELDS_ENGINE,
                        AURA_WHEEL_ENGINE,
                        FIRST_IMPRESSION_ENGINE,
                        TERRAIN_REACTION_ENGINE,
                        SPIDER_WEB_ENGINE,
                        BATTLEFIELD_SUPPORT_ENGINE,
                        PARTNER_MOVES_ENGINE,
                        EXISTING_MOVE_COMPLETION_ENGINE,
                        RANGE_IMMUNITY_MOVES_ENGINE,
                        BYPASS_ATTACKS_ENGINE,
                        MOVE_HISTORY_ENGINE,
                        MOVE_RESTRICTIONS_ENGINE,
                        COST_STAT_MOVES_ENGINE,
                        CONTEXT_DAMAGE_MOVES_ENGINE,
                        FIELD_CLEANSE_MOVES_ENGINE,
                        STACK_STAT_MOVES_ENGINE,
                        ACCURACY_LOSS_MOVES_ENGINE,
                        DAMAGE_RULE_ATTACKS_ENGINE,
                        SUPPORT_STAT_MOVES_ENGINE,
                        REMAINING_STAT_ATTACKS_ENGINE,
                        ORDINARY_ATTACKS_ENGINE,
                        ONGOING_EXCEPTIONS_ENGINE,
                        ONGOING_MOVES_ENGINE,
                        BASIC_BLOCK_ENGINE,
                        ENTRY_HAZARDS_ENGINE,
                        DAMAGING_STATS_ENGINE,
                        BATTLEFIELD_REVIEW_ENGINE,
                        CURE_PROTECTION_ENGINE,
                        RECURRING_STATUS_ENGINE,
                        COMPOUND_STATUS_ENGINE,
                        CHANCE_STATUS_ENGINE,
                        DIRECT_STATUS_ENGINE,
                        WILL_ENGINE,
                        SPITE_ENGINE,
                        STATUS_ENGINE,
                        IDENTITY_ENGINE,
                        ENVIRONMENT_ENGINE,
                        GROUP_RULES_ENGINE,
                        ITEM_COMPLETION_ENGINE,
                        INTERACTION_ENGINE,
                        STANDALONE_ENGINE,
                        INFORMATION_ENGINE,
                        FORM_ENGINE,
                        ITEM_ENGINE,
                        EVENT_ENGINE,
                        PROVENANCE_ENGINE,
                        SEQUENCING_ENGINE,
                        STAT_ENGINE,
                        REVIEWED_ENGINE,
                    ]
                    .contains(&c.engine.as_str()),
                    transfers: transfers::TransferState {
                        enabled: [
                            ENGINE,
                            SCENE_OPS_ENGINE,
                            ITEM_OPS_ENGINE,
                            FIELD_OPS_ENGINE,
                            TRIGGER_OPS_ENGINE,
                            DELAYED_OPS_ENGINE,
                            ALLIED_OPS_ENGINE,
                            INITIATIVE_OPS_ENGINE,
                            CONDITION_OPS_ENGINE,
                            DAMAGE_OPS_ENGINE,
                            TYPE_OPS_ENGINE,
                            STAT_OPS_ENGINE,
                            JUDGMENT_ENGINE,
                            METRONOME_ENGINE,
                            HOLD_HANDS_ENGINE,
                            ORDER_UP_ENGINE,
                            CRASH_MOVES_ENGINE,
                            ELECTRIFY_ENGINE,
                            NORMAL_ELECTRIC_ENGINE,
                            MAGNET_RISE_ENGINE,
                            MAGIC_POWDER_ENGINE,
                            EXPLOSION_MOVES_ENGINE,
                            FALSE_SWIPE_ENGINE,
                            FICKLE_BEAM_ENGINE,
                            TELEKINESIS_MOVES_ENGINE,
                            DETECTION_MOVES_ENGINE,
                            STAT_RESET_MOVES_ENGINE,
                            SHELTER_ENGINE,
                            DRAGON_CHEER_ENGINE,
                            LASER_FOCUS_ENGINE,
                            CHARGE_MOVE_ENGINE,
                            SELF_AUXILIARY_MOVES_ENGINE,
                            TAR_SHOT_ENGINE,
                            SPORT_FIELDS_ENGINE,
                            AURA_WHEEL_ENGINE,
                            FIRST_IMPRESSION_ENGINE,
                            TERRAIN_REACTION_ENGINE,
                            SPIDER_WEB_ENGINE,
                            BATTLEFIELD_SUPPORT_ENGINE,
                            PARTNER_MOVES_ENGINE,
                            EXISTING_MOVE_COMPLETION_ENGINE,
                            RANGE_IMMUNITY_MOVES_ENGINE,
                            BYPASS_ATTACKS_ENGINE,
                            MOVE_HISTORY_ENGINE,
                            MOVE_RESTRICTIONS_ENGINE,
                            COST_STAT_MOVES_ENGINE,
                            CONTEXT_DAMAGE_MOVES_ENGINE,
                            FIELD_CLEANSE_MOVES_ENGINE,
                            STACK_STAT_MOVES_ENGINE,
                            ACCURACY_LOSS_MOVES_ENGINE,
                            DAMAGE_RULE_ATTACKS_ENGINE,
                            SUPPORT_STAT_MOVES_ENGINE,
                            REMAINING_STAT_ATTACKS_ENGINE,
                            ORDINARY_ATTACKS_ENGINE,
                            ONGOING_EXCEPTIONS_ENGINE,
                            ONGOING_MOVES_ENGINE,
                            BASIC_BLOCK_ENGINE,
                            ENTRY_HAZARDS_ENGINE,
                            DAMAGING_STATS_ENGINE,
                            BATTLEFIELD_REVIEW_ENGINE,
                            CURE_PROTECTION_ENGINE,
                            RECURRING_STATUS_ENGINE,
                            COMPOUND_STATUS_ENGINE,
                            CHANCE_STATUS_ENGINE,
                            DIRECT_STATUS_ENGINE,
                            WILL_ENGINE,
                            SPITE_ENGINE,
                            STATUS_ENGINE,
                            IDENTITY_ENGINE,
                            ENVIRONMENT_ENGINE,
                            GROUP_RULES_ENGINE,
                            ITEM_COMPLETION_ENGINE,
                            INTERACTION_ENGINE,
                            STANDALONE_ENGINE,
                            INFORMATION_ENGINE,
                            FORM_ENGINE,
                            ITEM_ENGINE,
                            EVENT_ENGINE,
                            PROVENANCE_ENGINE,
                            SEQUENCING_ENGINE,
                            STAT_ENGINE,
                            REVIEWED_ENGINE,
                            TRANSFER_ENGINE,
                        ]
                        .contains(&c.engine.as_str()),
                        ..Default::default()
                    },
                    ability_changes: ability_changes::AbilityChanges {
                        enabled: [
                            ENGINE,
                            SCENE_OPS_ENGINE,
                            ITEM_OPS_ENGINE,
                            FIELD_OPS_ENGINE,
                            TRIGGER_OPS_ENGINE,
                            DELAYED_OPS_ENGINE,
                            ALLIED_OPS_ENGINE,
                            INITIATIVE_OPS_ENGINE,
                            CONDITION_OPS_ENGINE,
                            DAMAGE_OPS_ENGINE,
                            TYPE_OPS_ENGINE,
                            STAT_OPS_ENGINE,
                            JUDGMENT_ENGINE,
                            METRONOME_ENGINE,
                            HOLD_HANDS_ENGINE,
                            ORDER_UP_ENGINE,
                            CRASH_MOVES_ENGINE,
                            ELECTRIFY_ENGINE,
                            NORMAL_ELECTRIC_ENGINE,
                            MAGNET_RISE_ENGINE,
                            MAGIC_POWDER_ENGINE,
                            EXPLOSION_MOVES_ENGINE,
                            FALSE_SWIPE_ENGINE,
                            FICKLE_BEAM_ENGINE,
                            TELEKINESIS_MOVES_ENGINE,
                            DETECTION_MOVES_ENGINE,
                            STAT_RESET_MOVES_ENGINE,
                            SHELTER_ENGINE,
                            DRAGON_CHEER_ENGINE,
                            LASER_FOCUS_ENGINE,
                            CHARGE_MOVE_ENGINE,
                            SELF_AUXILIARY_MOVES_ENGINE,
                            TAR_SHOT_ENGINE,
                            SPORT_FIELDS_ENGINE,
                            AURA_WHEEL_ENGINE,
                            FIRST_IMPRESSION_ENGINE,
                            TERRAIN_REACTION_ENGINE,
                            SPIDER_WEB_ENGINE,
                            BATTLEFIELD_SUPPORT_ENGINE,
                            PARTNER_MOVES_ENGINE,
                            EXISTING_MOVE_COMPLETION_ENGINE,
                            RANGE_IMMUNITY_MOVES_ENGINE,
                            BYPASS_ATTACKS_ENGINE,
                            MOVE_HISTORY_ENGINE,
                            MOVE_RESTRICTIONS_ENGINE,
                            COST_STAT_MOVES_ENGINE,
                            CONTEXT_DAMAGE_MOVES_ENGINE,
                            FIELD_CLEANSE_MOVES_ENGINE,
                            STACK_STAT_MOVES_ENGINE,
                            ACCURACY_LOSS_MOVES_ENGINE,
                            DAMAGE_RULE_ATTACKS_ENGINE,
                            SUPPORT_STAT_MOVES_ENGINE,
                            REMAINING_STAT_ATTACKS_ENGINE,
                            ORDINARY_ATTACKS_ENGINE,
                            ONGOING_EXCEPTIONS_ENGINE,
                            ONGOING_MOVES_ENGINE,
                            BASIC_BLOCK_ENGINE,
                            ENTRY_HAZARDS_ENGINE,
                            DAMAGING_STATS_ENGINE,
                            BATTLEFIELD_REVIEW_ENGINE,
                            CURE_PROTECTION_ENGINE,
                            RECURRING_STATUS_ENGINE,
                            COMPOUND_STATUS_ENGINE,
                            CHANCE_STATUS_ENGINE,
                            DIRECT_STATUS_ENGINE,
                            WILL_ENGINE,
                            SPITE_ENGINE,
                            STATUS_ENGINE,
                            IDENTITY_ENGINE,
                            ENVIRONMENT_ENGINE,
                            GROUP_RULES_ENGINE,
                            ITEM_COMPLETION_ENGINE,
                            INTERACTION_ENGINE,
                            STANDALONE_ENGINE,
                            INFORMATION_ENGINE,
                            FORM_ENGINE,
                            ITEM_ENGINE,
                            EVENT_ENGINE,
                            PROVENANCE_ENGINE,
                            SEQUENCING_ENGINE,
                            STAT_ENGINE,
                            REVIEWED_ENGINE,
                            TRANSFER_ENGINE,
                            ASSIGNMENT_ENGINE,
                        ]
                        .contains(&c.engine.as_str()),
                        ..Default::default()
                    },
                    decoys: decoys::DecoyState {
                        enabled: [
                            ENGINE,
                            SCENE_OPS_ENGINE,
                            ITEM_OPS_ENGINE,
                            FIELD_OPS_ENGINE,
                            TRIGGER_OPS_ENGINE,
                            DELAYED_OPS_ENGINE,
                            ALLIED_OPS_ENGINE,
                            INITIATIVE_OPS_ENGINE,
                            CONDITION_OPS_ENGINE,
                            DAMAGE_OPS_ENGINE,
                            TYPE_OPS_ENGINE,
                            STAT_OPS_ENGINE,
                            JUDGMENT_ENGINE,
                            METRONOME_ENGINE,
                            HOLD_HANDS_ENGINE,
                            ORDER_UP_ENGINE,
                            CRASH_MOVES_ENGINE,
                            ELECTRIFY_ENGINE,
                            NORMAL_ELECTRIC_ENGINE,
                            MAGNET_RISE_ENGINE,
                            MAGIC_POWDER_ENGINE,
                            EXPLOSION_MOVES_ENGINE,
                            FALSE_SWIPE_ENGINE,
                            FICKLE_BEAM_ENGINE,
                            TELEKINESIS_MOVES_ENGINE,
                            DETECTION_MOVES_ENGINE,
                            STAT_RESET_MOVES_ENGINE,
                            SHELTER_ENGINE,
                            DRAGON_CHEER_ENGINE,
                            LASER_FOCUS_ENGINE,
                            CHARGE_MOVE_ENGINE,
                            SELF_AUXILIARY_MOVES_ENGINE,
                            TAR_SHOT_ENGINE,
                            SPORT_FIELDS_ENGINE,
                            AURA_WHEEL_ENGINE,
                            FIRST_IMPRESSION_ENGINE,
                            TERRAIN_REACTION_ENGINE,
                            SPIDER_WEB_ENGINE,
                            BATTLEFIELD_SUPPORT_ENGINE,
                            PARTNER_MOVES_ENGINE,
                            EXISTING_MOVE_COMPLETION_ENGINE,
                            RANGE_IMMUNITY_MOVES_ENGINE,
                            BYPASS_ATTACKS_ENGINE,
                            MOVE_HISTORY_ENGINE,
                            MOVE_RESTRICTIONS_ENGINE,
                            COST_STAT_MOVES_ENGINE,
                            CONTEXT_DAMAGE_MOVES_ENGINE,
                            FIELD_CLEANSE_MOVES_ENGINE,
                            STACK_STAT_MOVES_ENGINE,
                            ACCURACY_LOSS_MOVES_ENGINE,
                            DAMAGE_RULE_ATTACKS_ENGINE,
                            SUPPORT_STAT_MOVES_ENGINE,
                            REMAINING_STAT_ATTACKS_ENGINE,
                            ORDINARY_ATTACKS_ENGINE,
                            ONGOING_EXCEPTIONS_ENGINE,
                            ONGOING_MOVES_ENGINE,
                            BASIC_BLOCK_ENGINE,
                            ENTRY_HAZARDS_ENGINE,
                            DAMAGING_STATS_ENGINE,
                            BATTLEFIELD_REVIEW_ENGINE,
                            CURE_PROTECTION_ENGINE,
                            RECURRING_STATUS_ENGINE,
                            COMPOUND_STATUS_ENGINE,
                            CHANCE_STATUS_ENGINE,
                            DIRECT_STATUS_ENGINE,
                            WILL_ENGINE,
                            SPITE_ENGINE,
                            STATUS_ENGINE,
                            IDENTITY_ENGINE,
                            ENVIRONMENT_ENGINE,
                            GROUP_RULES_ENGINE,
                            ITEM_COMPLETION_ENGINE,
                            INTERACTION_ENGINE,
                            STANDALONE_ENGINE,
                            INFORMATION_ENGINE,
                            FORM_ENGINE,
                            ITEM_ENGINE,
                            EVENT_ENGINE,
                            PROVENANCE_ENGINE,
                            SEQUENCING_ENGINE,
                            STAT_ENGINE,
                            REVIEWED_ENGINE,
                            TRANSFER_ENGINE,
                            ASSIGNMENT_ENGINE,
                            DECOY_ENGINE,
                        ]
                        .contains(&c.engine.as_str()),
                        ..Default::default()
                    },
                    tactics: tactics::TacticsState {
                        enabled: [
                            ENGINE,
                            SCENE_OPS_ENGINE,
                            ITEM_OPS_ENGINE,
                            FIELD_OPS_ENGINE,
                            TRIGGER_OPS_ENGINE,
                            DELAYED_OPS_ENGINE,
                            ALLIED_OPS_ENGINE,
                            INITIATIVE_OPS_ENGINE,
                            CONDITION_OPS_ENGINE,
                            DAMAGE_OPS_ENGINE,
                            TYPE_OPS_ENGINE,
                            STAT_OPS_ENGINE,
                            JUDGMENT_ENGINE,
                            METRONOME_ENGINE,
                            HOLD_HANDS_ENGINE,
                            ORDER_UP_ENGINE,
                            CRASH_MOVES_ENGINE,
                            ELECTRIFY_ENGINE,
                            NORMAL_ELECTRIC_ENGINE,
                            MAGNET_RISE_ENGINE,
                            MAGIC_POWDER_ENGINE,
                            EXPLOSION_MOVES_ENGINE,
                            FALSE_SWIPE_ENGINE,
                            FICKLE_BEAM_ENGINE,
                            TELEKINESIS_MOVES_ENGINE,
                            DETECTION_MOVES_ENGINE,
                            STAT_RESET_MOVES_ENGINE,
                            SHELTER_ENGINE,
                            DRAGON_CHEER_ENGINE,
                            LASER_FOCUS_ENGINE,
                            CHARGE_MOVE_ENGINE,
                            SELF_AUXILIARY_MOVES_ENGINE,
                            TAR_SHOT_ENGINE,
                            SPORT_FIELDS_ENGINE,
                            AURA_WHEEL_ENGINE,
                            FIRST_IMPRESSION_ENGINE,
                            TERRAIN_REACTION_ENGINE,
                            SPIDER_WEB_ENGINE,
                            BATTLEFIELD_SUPPORT_ENGINE,
                            PARTNER_MOVES_ENGINE,
                            EXISTING_MOVE_COMPLETION_ENGINE,
                            RANGE_IMMUNITY_MOVES_ENGINE,
                            BYPASS_ATTACKS_ENGINE,
                            MOVE_HISTORY_ENGINE,
                            MOVE_RESTRICTIONS_ENGINE,
                            COST_STAT_MOVES_ENGINE,
                            CONTEXT_DAMAGE_MOVES_ENGINE,
                            FIELD_CLEANSE_MOVES_ENGINE,
                            STACK_STAT_MOVES_ENGINE,
                            ACCURACY_LOSS_MOVES_ENGINE,
                            DAMAGE_RULE_ATTACKS_ENGINE,
                            SUPPORT_STAT_MOVES_ENGINE,
                            REMAINING_STAT_ATTACKS_ENGINE,
                            ORDINARY_ATTACKS_ENGINE,
                            ONGOING_EXCEPTIONS_ENGINE,
                            ONGOING_MOVES_ENGINE,
                            BASIC_BLOCK_ENGINE,
                            ENTRY_HAZARDS_ENGINE,
                            DAMAGING_STATS_ENGINE,
                            BATTLEFIELD_REVIEW_ENGINE,
                            CURE_PROTECTION_ENGINE,
                            RECURRING_STATUS_ENGINE,
                            COMPOUND_STATUS_ENGINE,
                            CHANCE_STATUS_ENGINE,
                            DIRECT_STATUS_ENGINE,
                            WILL_ENGINE,
                            SPITE_ENGINE,
                            STATUS_ENGINE,
                            IDENTITY_ENGINE,
                            ENVIRONMENT_ENGINE,
                            GROUP_RULES_ENGINE,
                            ITEM_COMPLETION_ENGINE,
                            INTERACTION_ENGINE,
                            STANDALONE_ENGINE,
                            INFORMATION_ENGINE,
                            FORM_ENGINE,
                            ITEM_ENGINE,
                            EVENT_ENGINE,
                            PROVENANCE_ENGINE,
                            SEQUENCING_ENGINE,
                            STAT_ENGINE,
                            REVIEWED_ENGINE,
                            TRANSFER_ENGINE,
                            ASSIGNMENT_ENGINE,
                            DECOY_ENGINE,
                            TACTICS_ENGINE,
                        ]
                        .contains(&c.engine.as_str()),
                        ..Default::default()
                    },
                    special: Box::new(special::SpecialState {
                        enabled: [
                            ENGINE,
                            SCENE_OPS_ENGINE,
                            ITEM_OPS_ENGINE,
                            FIELD_OPS_ENGINE,
                            TRIGGER_OPS_ENGINE,
                            DELAYED_OPS_ENGINE,
                            ALLIED_OPS_ENGINE,
                            INITIATIVE_OPS_ENGINE,
                            CONDITION_OPS_ENGINE,
                            DAMAGE_OPS_ENGINE,
                            TYPE_OPS_ENGINE,
                            STAT_OPS_ENGINE,
                            JUDGMENT_ENGINE,
                            METRONOME_ENGINE,
                            HOLD_HANDS_ENGINE,
                            ORDER_UP_ENGINE,
                            CRASH_MOVES_ENGINE,
                            ELECTRIFY_ENGINE,
                            NORMAL_ELECTRIC_ENGINE,
                            MAGNET_RISE_ENGINE,
                            MAGIC_POWDER_ENGINE,
                            EXPLOSION_MOVES_ENGINE,
                            FALSE_SWIPE_ENGINE,
                            FICKLE_BEAM_ENGINE,
                            TELEKINESIS_MOVES_ENGINE,
                            DETECTION_MOVES_ENGINE,
                            STAT_RESET_MOVES_ENGINE,
                            SHELTER_ENGINE,
                            DRAGON_CHEER_ENGINE,
                            LASER_FOCUS_ENGINE,
                            CHARGE_MOVE_ENGINE,
                            SELF_AUXILIARY_MOVES_ENGINE,
                            TAR_SHOT_ENGINE,
                            SPORT_FIELDS_ENGINE,
                            AURA_WHEEL_ENGINE,
                            FIRST_IMPRESSION_ENGINE,
                            TERRAIN_REACTION_ENGINE,
                            SPIDER_WEB_ENGINE,
                            BATTLEFIELD_SUPPORT_ENGINE,
                            PARTNER_MOVES_ENGINE,
                            EXISTING_MOVE_COMPLETION_ENGINE,
                            RANGE_IMMUNITY_MOVES_ENGINE,
                            BYPASS_ATTACKS_ENGINE,
                            MOVE_HISTORY_ENGINE,
                            MOVE_RESTRICTIONS_ENGINE,
                            COST_STAT_MOVES_ENGINE,
                            CONTEXT_DAMAGE_MOVES_ENGINE,
                            FIELD_CLEANSE_MOVES_ENGINE,
                            STACK_STAT_MOVES_ENGINE,
                            ACCURACY_LOSS_MOVES_ENGINE,
                            DAMAGE_RULE_ATTACKS_ENGINE,
                            SUPPORT_STAT_MOVES_ENGINE,
                            REMAINING_STAT_ATTACKS_ENGINE,
                            ORDINARY_ATTACKS_ENGINE,
                            ONGOING_EXCEPTIONS_ENGINE,
                            ONGOING_MOVES_ENGINE,
                            BASIC_BLOCK_ENGINE,
                            ENTRY_HAZARDS_ENGINE,
                            DAMAGING_STATS_ENGINE,
                            BATTLEFIELD_REVIEW_ENGINE,
                            CURE_PROTECTION_ENGINE,
                            RECURRING_STATUS_ENGINE,
                            COMPOUND_STATUS_ENGINE,
                            CHANCE_STATUS_ENGINE,
                            DIRECT_STATUS_ENGINE,
                            WILL_ENGINE,
                            SPITE_ENGINE,
                            STATUS_ENGINE,
                            IDENTITY_ENGINE,
                            ENVIRONMENT_ENGINE,
                            GROUP_RULES_ENGINE,
                            ITEM_COMPLETION_ENGINE,
                            INTERACTION_ENGINE,
                            STANDALONE_ENGINE,
                            INFORMATION_ENGINE,
                            FORM_ENGINE,
                            ITEM_ENGINE,
                            EVENT_ENGINE,
                            PROVENANCE_ENGINE,
                            SEQUENCING_ENGINE,
                            STAT_ENGINE,
                            REVIEWED_ENGINE,
                            TRANSFER_ENGINE,
                            ASSIGNMENT_ENGINE,
                            DECOY_ENGINE,
                            TACTICS_ENGINE,
                            SPECIAL_ENGINE,
                        ]
                        .contains(&c.engine.as_str()),
                        ..Default::default()
                    }),
                    ability_rules: [
                        ENGINE,
                        SCENE_OPS_ENGINE,
                        ITEM_OPS_ENGINE,
                        FIELD_OPS_ENGINE,
                        TRIGGER_OPS_ENGINE,
                        DELAYED_OPS_ENGINE,
                        ALLIED_OPS_ENGINE,
                        INITIATIVE_OPS_ENGINE,
                        CONDITION_OPS_ENGINE,
                        DAMAGE_OPS_ENGINE,
                        TYPE_OPS_ENGINE,
                        STAT_OPS_ENGINE,
                        JUDGMENT_ENGINE,
                        METRONOME_ENGINE,
                        HOLD_HANDS_ENGINE,
                        ORDER_UP_ENGINE,
                        CRASH_MOVES_ENGINE,
                        ELECTRIFY_ENGINE,
                        NORMAL_ELECTRIC_ENGINE,
                        MAGNET_RISE_ENGINE,
                        MAGIC_POWDER_ENGINE,
                        EXPLOSION_MOVES_ENGINE,
                        FALSE_SWIPE_ENGINE,
                        FICKLE_BEAM_ENGINE,
                        TELEKINESIS_MOVES_ENGINE,
                        DETECTION_MOVES_ENGINE,
                        STAT_RESET_MOVES_ENGINE,
                        SHELTER_ENGINE,
                        DRAGON_CHEER_ENGINE,
                        LASER_FOCUS_ENGINE,
                        CHARGE_MOVE_ENGINE,
                        SELF_AUXILIARY_MOVES_ENGINE,
                        TAR_SHOT_ENGINE,
                        SPORT_FIELDS_ENGINE,
                        AURA_WHEEL_ENGINE,
                        FIRST_IMPRESSION_ENGINE,
                        TERRAIN_REACTION_ENGINE,
                        SPIDER_WEB_ENGINE,
                        BATTLEFIELD_SUPPORT_ENGINE,
                        PARTNER_MOVES_ENGINE,
                        EXISTING_MOVE_COMPLETION_ENGINE,
                        RANGE_IMMUNITY_MOVES_ENGINE,
                        BYPASS_ATTACKS_ENGINE,
                        MOVE_HISTORY_ENGINE,
                        MOVE_RESTRICTIONS_ENGINE,
                        COST_STAT_MOVES_ENGINE,
                        CONTEXT_DAMAGE_MOVES_ENGINE,
                        FIELD_CLEANSE_MOVES_ENGINE,
                        STACK_STAT_MOVES_ENGINE,
                        ACCURACY_LOSS_MOVES_ENGINE,
                        DAMAGE_RULE_ATTACKS_ENGINE,
                        SUPPORT_STAT_MOVES_ENGINE,
                        REMAINING_STAT_ATTACKS_ENGINE,
                        ORDINARY_ATTACKS_ENGINE,
                        ONGOING_EXCEPTIONS_ENGINE,
                        ONGOING_MOVES_ENGINE,
                        BASIC_BLOCK_ENGINE,
                        ENTRY_HAZARDS_ENGINE,
                        DAMAGING_STATS_ENGINE,
                        BATTLEFIELD_REVIEW_ENGINE,
                        CURE_PROTECTION_ENGINE,
                        RECURRING_STATUS_ENGINE,
                        COMPOUND_STATUS_ENGINE,
                        CHANCE_STATUS_ENGINE,
                        DIRECT_STATUS_ENGINE,
                        WILL_ENGINE,
                        SPITE_ENGINE,
                        STATUS_ENGINE,
                        IDENTITY_ENGINE,
                        ENVIRONMENT_ENGINE,
                        GROUP_RULES_ENGINE,
                        ITEM_COMPLETION_ENGINE,
                        INTERACTION_ENGINE,
                        STANDALONE_ENGINE,
                        INFORMATION_ENGINE,
                        FORM_ENGINE,
                        ITEM_ENGINE,
                        EVENT_ENGINE,
                        PROVENANCE_ENGINE,
                        SEQUENCING_ENGINE,
                        STAT_ENGINE,
                        REVIEWED_ENGINE,
                        TRANSFER_ENGINE,
                        ASSIGNMENT_ENGINE,
                        DECOY_ENGINE,
                        TACTICS_ENGINE,
                        SPECIAL_ENGINE,
                        EXTRA_ENGINE,
                        FIELD_ENGINE,
                        ABILITY_ENGINE,
                    ]
                    .contains(&c.engine.as_str()),
                    extra: extra::ExtraState {
                        enabled: [
                            ENGINE,
                            SCENE_OPS_ENGINE,
                            ITEM_OPS_ENGINE,
                            FIELD_OPS_ENGINE,
                            TRIGGER_OPS_ENGINE,
                            DELAYED_OPS_ENGINE,
                            ALLIED_OPS_ENGINE,
                            INITIATIVE_OPS_ENGINE,
                            CONDITION_OPS_ENGINE,
                            DAMAGE_OPS_ENGINE,
                            TYPE_OPS_ENGINE,
                            STAT_OPS_ENGINE,
                            JUDGMENT_ENGINE,
                            METRONOME_ENGINE,
                            HOLD_HANDS_ENGINE,
                            ORDER_UP_ENGINE,
                            CRASH_MOVES_ENGINE,
                            ELECTRIFY_ENGINE,
                            NORMAL_ELECTRIC_ENGINE,
                            MAGNET_RISE_ENGINE,
                            MAGIC_POWDER_ENGINE,
                            EXPLOSION_MOVES_ENGINE,
                            FALSE_SWIPE_ENGINE,
                            FICKLE_BEAM_ENGINE,
                            TELEKINESIS_MOVES_ENGINE,
                            DETECTION_MOVES_ENGINE,
                            STAT_RESET_MOVES_ENGINE,
                            SHELTER_ENGINE,
                            DRAGON_CHEER_ENGINE,
                            LASER_FOCUS_ENGINE,
                            CHARGE_MOVE_ENGINE,
                            SELF_AUXILIARY_MOVES_ENGINE,
                            TAR_SHOT_ENGINE,
                            SPORT_FIELDS_ENGINE,
                            AURA_WHEEL_ENGINE,
                            FIRST_IMPRESSION_ENGINE,
                            TERRAIN_REACTION_ENGINE,
                            SPIDER_WEB_ENGINE,
                            BATTLEFIELD_SUPPORT_ENGINE,
                            PARTNER_MOVES_ENGINE,
                            EXISTING_MOVE_COMPLETION_ENGINE,
                            RANGE_IMMUNITY_MOVES_ENGINE,
                            BYPASS_ATTACKS_ENGINE,
                            MOVE_HISTORY_ENGINE,
                            MOVE_RESTRICTIONS_ENGINE,
                            COST_STAT_MOVES_ENGINE,
                            CONTEXT_DAMAGE_MOVES_ENGINE,
                            FIELD_CLEANSE_MOVES_ENGINE,
                            STACK_STAT_MOVES_ENGINE,
                            ACCURACY_LOSS_MOVES_ENGINE,
                            DAMAGE_RULE_ATTACKS_ENGINE,
                            SUPPORT_STAT_MOVES_ENGINE,
                            REMAINING_STAT_ATTACKS_ENGINE,
                            ORDINARY_ATTACKS_ENGINE,
                            ONGOING_EXCEPTIONS_ENGINE,
                            ONGOING_MOVES_ENGINE,
                            BASIC_BLOCK_ENGINE,
                            ENTRY_HAZARDS_ENGINE,
                            DAMAGING_STATS_ENGINE,
                            BATTLEFIELD_REVIEW_ENGINE,
                            CURE_PROTECTION_ENGINE,
                            RECURRING_STATUS_ENGINE,
                            COMPOUND_STATUS_ENGINE,
                            CHANCE_STATUS_ENGINE,
                            DIRECT_STATUS_ENGINE,
                            WILL_ENGINE,
                            SPITE_ENGINE,
                            STATUS_ENGINE,
                            IDENTITY_ENGINE,
                            ENVIRONMENT_ENGINE,
                            GROUP_RULES_ENGINE,
                            ITEM_COMPLETION_ENGINE,
                            INTERACTION_ENGINE,
                            STANDALONE_ENGINE,
                            INFORMATION_ENGINE,
                            FORM_ENGINE,
                            ITEM_ENGINE,
                            EVENT_ENGINE,
                            PROVENANCE_ENGINE,
                            SEQUENCING_ENGINE,
                            STAT_ENGINE,
                            REVIEWED_ENGINE,
                            TRANSFER_ENGINE,
                            ASSIGNMENT_ENGINE,
                            DECOY_ENGINE,
                            TACTICS_ENGINE,
                            SPECIAL_ENGINE,
                            EXTRA_ENGINE,
                        ]
                        .contains(&c.engine.as_str()),
                        ..Default::default()
                    },
                    battlefield: field::Battlefield {
                        enabled: [
                            ENGINE,
                            SCENE_OPS_ENGINE,
                            ITEM_OPS_ENGINE,
                            FIELD_OPS_ENGINE,
                            TRIGGER_OPS_ENGINE,
                            DELAYED_OPS_ENGINE,
                            ALLIED_OPS_ENGINE,
                            INITIATIVE_OPS_ENGINE,
                            CONDITION_OPS_ENGINE,
                            DAMAGE_OPS_ENGINE,
                            TYPE_OPS_ENGINE,
                            STAT_OPS_ENGINE,
                            JUDGMENT_ENGINE,
                            METRONOME_ENGINE,
                            HOLD_HANDS_ENGINE,
                            ORDER_UP_ENGINE,
                            CRASH_MOVES_ENGINE,
                            ELECTRIFY_ENGINE,
                            NORMAL_ELECTRIC_ENGINE,
                            MAGNET_RISE_ENGINE,
                            MAGIC_POWDER_ENGINE,
                            EXPLOSION_MOVES_ENGINE,
                            FALSE_SWIPE_ENGINE,
                            FICKLE_BEAM_ENGINE,
                            TELEKINESIS_MOVES_ENGINE,
                            DETECTION_MOVES_ENGINE,
                            STAT_RESET_MOVES_ENGINE,
                            SHELTER_ENGINE,
                            DRAGON_CHEER_ENGINE,
                            LASER_FOCUS_ENGINE,
                            CHARGE_MOVE_ENGINE,
                            SELF_AUXILIARY_MOVES_ENGINE,
                            TAR_SHOT_ENGINE,
                            SPORT_FIELDS_ENGINE,
                            AURA_WHEEL_ENGINE,
                            FIRST_IMPRESSION_ENGINE,
                            TERRAIN_REACTION_ENGINE,
                            SPIDER_WEB_ENGINE,
                            BATTLEFIELD_SUPPORT_ENGINE,
                            PARTNER_MOVES_ENGINE,
                            EXISTING_MOVE_COMPLETION_ENGINE,
                            RANGE_IMMUNITY_MOVES_ENGINE,
                            BYPASS_ATTACKS_ENGINE,
                            MOVE_HISTORY_ENGINE,
                            MOVE_RESTRICTIONS_ENGINE,
                            COST_STAT_MOVES_ENGINE,
                            CONTEXT_DAMAGE_MOVES_ENGINE,
                            FIELD_CLEANSE_MOVES_ENGINE,
                            STACK_STAT_MOVES_ENGINE,
                            ACCURACY_LOSS_MOVES_ENGINE,
                            DAMAGE_RULE_ATTACKS_ENGINE,
                            SUPPORT_STAT_MOVES_ENGINE,
                            REMAINING_STAT_ATTACKS_ENGINE,
                            ORDINARY_ATTACKS_ENGINE,
                            ONGOING_EXCEPTIONS_ENGINE,
                            ONGOING_MOVES_ENGINE,
                            BASIC_BLOCK_ENGINE,
                            ENTRY_HAZARDS_ENGINE,
                            DAMAGING_STATS_ENGINE,
                            BATTLEFIELD_REVIEW_ENGINE,
                            CURE_PROTECTION_ENGINE,
                            RECURRING_STATUS_ENGINE,
                            COMPOUND_STATUS_ENGINE,
                            CHANCE_STATUS_ENGINE,
                            DIRECT_STATUS_ENGINE,
                            WILL_ENGINE,
                            SPITE_ENGINE,
                            STATUS_ENGINE,
                            IDENTITY_ENGINE,
                            ENVIRONMENT_ENGINE,
                            GROUP_RULES_ENGINE,
                            ITEM_COMPLETION_ENGINE,
                            INTERACTION_ENGINE,
                            STANDALONE_ENGINE,
                            INFORMATION_ENGINE,
                            FORM_ENGINE,
                            ITEM_ENGINE,
                            EVENT_ENGINE,
                            PROVENANCE_ENGINE,
                            SEQUENCING_ENGINE,
                            STAT_ENGINE,
                            REVIEWED_ENGINE,
                            TRANSFER_ENGINE,
                            ASSIGNMENT_ENGINE,
                            DECOY_ENGINE,
                            TACTICS_ENGINE,
                            SPECIAL_ENGINE,
                            EXTRA_ENGINE,
                            FIELD_ENGINE,
                        ]
                        .contains(&c.engine.as_str()),
                        sunlight: true,
                        ..Default::default()
                    },
                    ..TurnFlow::default()
                });
                for p in &mut b.combatants {
                    p.runtime.will = done.sheets[&p.sheet_id]
                        .workflow
                        .as_ref()
                        .map_or(0, |w| w.will);
                    let names = p.conditions.clone();
                    for name in names {
                        if [
                            "Burn",
                            "Burn 2",
                            "Burn 3",
                            "Badly Poisoned",
                            "Poison",
                            "Paralysis",
                            "Sleep",
                            "Confusion",
                            "Flinch",
                            "Frozen Solid",
                        ]
                        .contains(&name.as_str())
                        {
                            p.runtime.statuses.push(Status {
                                kind: name,
                                detail: String::new(),
                                rounds: None,
                                progress: 0,
                                elapsed_rounds: 0,
                            });
                        }
                    }
                }
            }
            if let Some(setup) = field::start_setup(a) {
                field::prepare(&mut done, setup)?;
                log.push_str(&format!("; GM starting battlefield: {setup:?}"));
            }
            if matches!(a, Action::EndBattle) {
                if let Some(b) = done.battle.as_ref() {
                    for p in &b.combatants {
                        if let Some(s) = done.sheets.get_mut(&p.sheet_id) {
                            if let Some(w) = s.workflow.as_mut() {
                                w.will = p.runtime.will;
                            }
                            s.conditions = p
                                .runtime
                                .statuses
                                .iter()
                                .filter(|s| {
                                    !["Confusion", "Flinch", "Disable", "In Love"]
                                        .contains(&s.kind.as_str())
                                })
                                .map(|s| s.kind.clone())
                                .chain(
                                    p.conditions
                                        .iter()
                                        .filter(|name| {
                                            ![
                                                "Burn",
                                                "Burn 2",
                                                "Burn 3",
                                                "Badly Poisoned",
                                                "Poison",
                                                "Paralysis",
                                                "Sleep",
                                                "Confusion",
                                                "Flinch",
                                                "Frozen Solid",
                                            ]
                                            .contains(&name.as_str())
                                        })
                                        .cloned(),
                                )
                                .collect();
                            if p.runtime.will == 0 {
                                s.hp = 0;
                            }
                        }
                    }
                }
            }
            if matches!(a, Action::SwitchPokemon { .. }) {
                let b = done.battle.as_mut().unwrap();
                for p in b.combatants.iter_mut().filter(|p| !p.deployed) {
                    p.runtime.statuses.retain(|s| {
                        !["Confusion", "Flinch", "Disable", "In Love"].contains(&s.kind.as_str())
                    });
                    p.runtime.modifiers.clear();
                    p.runtime.pain_ignored = 0;
                }
                let current_id = b.flow.as_ref().and_then(|f| f.order.get(f.cursor)).cloned();
                b.flow
                    .as_mut()
                    .unwrap()
                    .order
                    .retain(|id| b.combatants.iter().any(|p| &p.id == id && p.deployed));
                let f = b.flow.as_mut().unwrap();
                f.cursor = current_id
                    .and_then(|id| f.order.iter().position(|v| v == &id))
                    .unwrap_or_else(|| f.cursor.min(f.order.len().saturating_sub(1)));
            }
            if let Action::Override {
                combatant_id,
                conditions,
                ..
            } = a
            {
                let p = fighter_mut(&mut done, combatant_id)?;
                p.runtime.statuses.retain(|s| conditions.contains(&s.kind));
                for kind in conditions.iter().filter(|k| known_status(k)) {
                    if !p.runtime.statuses.iter().any(|s| &s.kind == kind) {
                        if ["Disable", "In Love"].contains(&kind.as_str()) {
                            return Err(error("Use structured status controls to specify disabled move or beloved"));
                        }
                        p.runtime.statuses.push(Status {
                            kind: kind.clone(),
                            detail: String::new(),
                            rounds: None,
                            progress: 0,
                            elapsed_rounds: 0,
                        });
                    }
                }
            }
            if !matches!(a, Action::RollbackBattle { .. } | Action::Override { .. }) {
                refresh_initiative(c, &mut done)?;
            }
            if !matches!(a, Action::RollbackBattle { .. }) {
                ability_changes::lifecycle(c, &mut done, cat)?;
                tactics::lifecycle(c, &mut done, cat)?;
                field::lifecycle(c, &mut done, cat)?;
            }
            abilities::lifecycle(c, &mut done)?;
            if !matches!(a, Action::RollbackBattle { .. }) {
                extra::lifecycle(c, &mut done, cat)?;
                special::lifecycle(c, &mut done, cat)?;
                decoys::lifecycle(&mut done);
            }
            cleanup_covers(c, &mut done, a);
            sync_labels(&mut done);
            return Ok((done, log));
        }
    };
    ability_changes::lifecycle(c, &mut next, cat)?;
    tactics::lifecycle(c, &mut next, cat)?;
    field::lifecycle(c, &mut next, cat)?;
    abilities::lifecycle(c, &mut next)?;
    extra::lifecycle(c, &mut next, cat)?;
    special::lifecycle(c, &mut next, cat)?;
    decoys::lifecycle(&mut next);
    cleanup_covers(c, &mut next, a);
    refresh_initiative(c, &mut next)?;
    reviewed::history(c, &mut next);
    sync_labels(&mut next);
    checkpoint(c, &mut next, &description);
    Ok((next, description))
}
fn clash_damage(
    c: &Campaign,
    source: &str,
    id: &str,
    m: &serde_json::Value,
    sequence: u32,
    cat: &Catalog,
) -> Result<i32> {
    let p = fighter(c, id)?;
    let mut damage = 1;
    let move_type = m["Type"].as_str().unwrap_or("");
    let modern = completion::definition(c, "Charge").is_some();
    let move_type = if move_type == "Fighting" {
        "Fight"
    } else {
        move_type
    };
    if reviewed::enabled(c) || items::enabled(c) {
        let a = fighter(c, source)?;
        let (mut effect, mut immune) = if modern {
            rules::move_matchup(c, a, p, m, cat)?
        } else {
            rules::type_matchup(c, a, p, move_type, cat)?
        };
        if forms::tera_shell(c, p, &serde_json::json!({"Category":"Physical"})) {
            effect = -1;
            immune = false;
        }
        reviewed::unique_damage_guard(c, a, p, effect)?;
        let typed_bypass = completion::definition(c, "Telekinesis").is_some()
            && (completion::ignores_type_immunity(c, m)
                || completion::target_immunity_removed(c, p, m));
        if !typed_bypass && (immune || (modern && extra::source_immune(c, a, p, effect))) {
            return Ok(0);
        }
        damage += effect;
    } else {
        for t in field::types(c, p, cat)? {
            let n = rules::type_effect(move_type, &t)?;
            if n == -100 {
                if move_type == "Ground" && t == "Flying" && field::has(c, "Gravity", p) {
                    continue;
                }
                return Ok(0);
            }
            damage += n;
        }
    }
    if field::weather(c, Some(p)) == Some(field::Weather::StrongWinds)
        && field::types(c, p, cat)?.iter().any(|t| t == "Flying")
    {
        damage = damage.min(1);
    }
    damage += items::extra_damage(c, source, id, sequence, (damage - 1, false), cat)?;
    Ok(damage.max(0))
}

fn set_status(
    c: &mut Campaign,
    id: &str,
    kind: &str,
    detail: &str,
    rounds: Option<u32>,
    cat: &Catalog,
) -> Result<()> {
    set_status_from(c, id, kind, detail, rounds, cat, None)
}
fn set_status_from(
    c: &mut Campaign,
    id: &str,
    kind: &str,
    detail: &str,
    rounds: Option<u32>,
    cat: &Catalog,
    source: Option<&str>,
) -> Result<()> {
    if ![
        "Burn",
        "Burn 2",
        "Burn 3",
        "Poison",
        "Badly Poisoned",
        "Paralysis",
        "Sleep",
        "Confusion",
        "Flinch",
        "Disable",
        "Frozen Solid",
        "In Love",
    ]
    .contains(&kind)
        || detail.len() > 200
        || rounds.is_some_and(|r| r == 0 || r > 100)
    {
        return Err(error("Invalid structured condition"));
    }
    if kind == "Disable" && detail.is_empty() {
        return Err(error("Specify the disabled move"));
    }
    if kind == "In Love" && fighter(c, detail).is_err() {
        return Err(error("Specify the beloved combatant ID"));
    }
    let p = fighter(c, id)?;
    let species = cat.find(
        "species",
        "AppId",
        c.sheets[&p.sheet_id].species_id.as_deref().unwrap_or(""),
    );
    let immune = species.is_some_and(|s| {
        ["Type1", "Type2"]
            .iter()
            .filter_map(|k| s[*k].as_str())
            .any(|t| {
                (kind.starts_with("Burn") && t == "Fire")
                    || (kind == "Paralysis" && t == "Electric")
                    || (kind.contains("Poison") && ["Poison", "Steel"].contains(&t))
                    || (kind == "Frozen Solid" && t == "Ice")
            })
    });
    let corrosion = extra::enabled(c)
        && kind.contains("Poison")
        && source.is_some_and(|id| fighter(c, id).is_ok_and(|p| p.has_ability("Corrosion")));
    let ring = items::completion::ring(c, p, true);
    let bypass = ring
        || source.is_some_and(|id| {
            fighter(c, id).is_ok_and(|a| reviewed::extreme(c, a) && a.side != p.side)
        });
    if bypass
        && !house::ring(c, p)
        && ability_changes::unique(cat, &p.selected_ability)?
        && (abilities::status_immune(c, p, kind) || extra::status_immune(c, p, kind, source))
    {
        return Err(AppError::new(
            "manual_rule",
            "Unique ability stalemate while applying this condition requires a GM ruling",
        ));
    }
    if !corrosion
        && !bypass
        && ((kind == "Confusion" && p.has_ability("Own Tempo"))
            || (kind == "In Love" && p.has_ability("Oblivious"))
            || abilities::status_immune(c, p, kind)
            || extra::status_immune(c, p, kind, source))
    {
        return Err(error("Selected ability is immune to this condition"));
    }
    let immune = if field::enabled(c) {
        field::types(c, p, cat)?.iter().any(|t| {
            (kind.starts_with("Burn") && t == "Fire")
                || (kind == "Paralysis" && t == "Electric")
                || (kind.contains("Poison") && ["Poison", "Steel"].contains(&t.as_str()))
                || (kind == "Frozen Solid" && t == "Ice")
        })
    } else {
        immune
    };
    if (!ring || house::enabled(c))
        && ((field::prevents_status(c, p, kind)
            || cure_protection::prevents_status(c, p, source, cat))
            || (kind == "Burn"
                && p.runtime
                    .statuses
                    .iter()
                    .any(|s| s.kind.starts_with("Burn"))
                && field::weather(c, Some(p)) == Some(field::Weather::Rain)))
    {
        return Err(error("Battlefield prevents this condition"));
    }
    if immune && !corrosion && !bypass && !items::completion::ring(c, p, false) {
        return Err(error("Species type is immune to this condition"));
    }
    let round = battle(c)?.round;
    if kind == "Flinch" && p.runtime.flinch_round == round {
        return Err(error("Only one Flinch per subject per round"));
    }
    let rounds = if reviewed::enabled(c)
        && p.has_ability("Early Bird")
        && kind == "Sleep"
        && detail != "Rest"
    {
        rounds.map(|n| n.div_ceil(2))
    } else {
        rounds
    };
    let knot = kind == "In Love" && items::completion::live(c, id, "Destiny Knot");
    let p = fighter_mut(c, id)?;
    if kind == "Flinch" {
        p.runtime.flinch_round = round;
    }
    let automatic = flow(c)?.status_escalation;
    let p = fighter_mut(c, id)?;
    let previous = p
        .runtime
        .statuses
        .iter()
        .find(|s| {
            (kind.starts_with("Burn") && s.kind.starts_with("Burn"))
                || (kind.contains("Poison") && s.kind.contains("Poison"))
        })
        .cloned();
    let mut kind = kind.to_string();
    if kind.starts_with("Burn") {
        if let Some(previous) = p
            .runtime
            .statuses
            .iter()
            .find(|s| s.kind.starts_with("Burn"))
        {
            kind = if automatic && kind == "Burn 3" {
                "Burn 3"
            } else {
                match previous.kind.as_str() {
                    "Burn" => "Burn 2",
                    _ => "Burn 3",
                }
            }
            .into();
        }
        p.runtime.statuses.retain(|s| !s.kind.starts_with("Burn"));
    } else if kind.contains("Poison") {
        if p.runtime.statuses.iter().any(|s| s.kind.contains("Poison")) {
            kind = "Badly Poisoned".into();
        }
        p.runtime.statuses.retain(|s| !s.kind.contains("Poison"));
    } else if kind != "Disable" && p.runtime.statuses.iter().any(|s| s.kind == kind) {
        return Ok(());
    }
    p.runtime
        .statuses
        .retain(|s| s.kind != kind || (kind == "Disable" && s.detail != detail));
    let applied = kind.clone();
    let progress = if automatic {
        previous.as_ref().map_or(0, |s| s.progress)
    } else {
        0
    };
    let elapsed_rounds = if automatic {
        previous
            .as_ref()
            .filter(|s| s.kind == kind)
            .map_or(0, |s| s.elapsed_rounds)
    } else {
        0
    };
    p.runtime.statuses.push(Status {
        kind,
        detail: detail.into(),
        rounds,
        progress,
        elapsed_rounds,
    });
    cure_protection::cure_sleep(c, cat)?;
    recurring::on_status(c, id, &applied, source)?;
    extra::after_status(c, id, &applied)?;
    if applied.contains("Poison") {
        compound::poisoned(c, id)?;
    }
    if knot
        && id != detail
        && fighter(c, detail)
            .is_ok_and(|p| !status(p, "In Love") && fighter(c, id).is_ok_and(|t| t.side != p.side))
    {
        let _ = set_status_from(c, detail, "In Love", id, rounds, cat, Some(id));
    }
    Ok(())
}
pub fn severe_status_damage(s: &Status) -> i32 {
    let base: i32 = if s.kind == "Burn 3" { 3 } else { 2 };
    base.saturating_add(s.elapsed_rounds.saturating_mul(2).min(i32::MAX as u32) as i32)
}
fn end_round(c: &mut Campaign, _cat: &Catalog) -> Result<()> {
    let rings: BTreeSet<_> = c
        .battle
        .as_ref()
        .into_iter()
        .flat_map(|b| &b.combatants)
        .filter(|p| house::ring(c, p))
        .map(|p| p.id.clone())
        .collect();
    let automatic = flow(c)?.status_escalation;
    let abilities_on = abilities::enabled(c);
    let extended = extra::enabled(c);
    let immune = |p: &Combatant, kind: &str| {
        !rings.contains(&p.id)
            && (abilities::status_damage_immune(abilities_on, p, kind)
                || (extended && extra::status_damage_immune(p, kind)))
    };
    let b = c.battle.as_mut().unwrap();
    for p in &mut b.combatants {
        if p.hp == 0 {
            p.runtime
                .statuses
                .retain(|s| !s.kind.starts_with("Burn") && !s.kind.contains("Poison"));
            continue;
        }
        if !automatic
            && p.runtime.statuses.iter().any(|s| {
                ["Burn 3", "Badly Poisoned"].contains(&s.kind.as_str())
                    && !immune(p, &s.kind)
                    && p.runtime.adjudicated_round != b.round
            })
        {
            return Err(AppError::new("manual_rule","Severe status escalation conflicts between pp.84-86; record the GM severe-status outcome before advancing"));
        }
        for s in &p.runtime.statuses {
            let damage = if immune(p, &s.kind) {
                0
            } else {
                match s.kind.as_str() {
                    "Burn" => 1,
                    "Burn 2" | "Poison" => 2,
                    "Burn 3" | "Badly Poisoned" if automatic => severe_status_damage(s),
                    _ => 0,
                }
            };
            p.hp = (p.hp - damage).max(0);
        }
        for s in &mut p.runtime.statuses {
            if automatic && ["Burn 3", "Badly Poisoned"].contains(&s.kind.as_str()) {
                s.elapsed_rounds = s.elapsed_rounds.saturating_add(1);
            }
            if let Some(r) = s.rounds.as_mut() {
                *r = r.saturating_sub(1);
            }
        }
        p.runtime.statuses.retain(|s| {
            s.rounds != Some(0)
                && (p.hp > 0
                    || if automatic {
                        !(s.kind.starts_with("Burn") || s.kind.contains("Poison"))
                    } else {
                        !["Burn", "Burn 2", "Poison"].contains(&s.kind.as_str())
                    })
        });
    }
    Ok(())
}
// Reviewed definitions are exact-name whitelists; all others retain visible adjudication.
fn no_effect(c: &Campaign, name: &str, cat: &Catalog) -> Result<bool> {
    if completion::ordinary(c, name) {
        return Ok(true);
    }
    let m = move_entry(cat, name)?;
    Ok([
        "Tackle",
        "Swift",
        "Slash",
        "Quick Attack",
        "Extreme Speed",
        "Splash",
    ]
    .contains(&name)
        || (m["Effect"].as_str() == Some("Single Target.")
            && m["AddedEffects"].as_object().is_some_and(|v| v.is_empty())
            && m["Attributes"].as_object().is_some_and(|v| v.is_empty())))
}
fn chance_effect(name: &str) -> Option<(&str, u32)> {
    match name {
        "Thunder Shock" | "Thunderbolt" | "Thunder Punch" => Some(("Paralysis", 1)),
        "Spark" => Some(("Paralysis", 3)),
        "Confusion" => Some(("Confusion", 1)),
        "Ice Beam" | "Ice Punch" | "Blizzard" | "Powder Snow" => Some(("Frozen Solid", 1)),
        "Thunder" => Some(("Paralysis", 3)),
        "Hurricane" => Some(("Confusion", 3)),
        "Hyper Fang" => Some(("Flinch", 1)),
        _ => None,
    }
}
fn effect_dice(c: &Campaign, q: &QueuedAction, cat: &Catalog) -> Result<u32> {
    let chance = items::chance_dice(c, q, cat)?;
    base_effect_dice(c, q, cat)?
        .saturating_sub(items::native_item_flinch_dice(c, q, cat)?)
        .checked_add(items::recoil_dice(c, q, cat)?)
        .and_then(|n| n.checked_add(chance))
        .filter(|n| *n <= 100)
        .ok_or_else(|| error("Effect pool outside 0-100 dice"))
}
fn base_effect_dice(c: &Campaign, q: &QueuedAction, _cat: &Catalog) -> Result<u32> {
    if provenance::enabled(c) && q.sheer_force && !provenance::retained_attributes(q, _cat)? {
        return Ok(0);
    }
    if let Some(n) = completion::effect_dice(c, q)? {
        return Ok(n);
    }
    if entry_hazards::handles(c, &q.move_name) {
        return Ok(0);
    }
    if cure_protection::handles(c, &q.move_name) {
        return Ok(0);
    }
    if let Some(n) = recurring::effect_dice(c, q, _cat)? {
        return Ok(n);
    }
    if let Some(n) = compound::effect_dice(c, q)? {
        return Ok(n);
    }
    if let Some(n) = chance_status::effect_dice(c, q, _cat)? {
        return Ok(n);
    }
    if let Some(n) = damaging_stats::effect_dice(c, q)? {
        return Ok(n);
    }
    if let Some(n) = interactions::effect_dice(c, q)? {
        return Ok(n);
    }
    if let Some(n) = special::effect_dice(c, q, _cat)? {
        return Ok(n);
    }
    if !field::enabled(c)
        && [
            "Ice Beam",
            "Ice Punch",
            "Blizzard",
            "Powder Snow",
            "Thunder",
            "Hurricane",
        ]
        .contains(&q.move_name.as_str())
    {
        return Ok(0);
    }
    Ok(if q.move_name == "Submission" {
        if abilities::enabled(c)
            && !house::ring(c, fighter(c, &q.actor_id)?)
            && (fighter(c, &q.actor_id)?.has_ability("Magic Guard")
                || (extra::enabled(c) && fighter(c, &q.actor_id)?.has_ability("Rock Head")))
        {
            0
        } else {
            q.raw_damage_successes
        }
    } else {
        chance_effect(&q.move_name).map_or(0, |(kind, n)| {
            let mut n = n
                + items::completion::loaded(c, &q.actor_id)
                + u32::from(
                    kind == "Frozen Solid"
                        && matches!(
                            field::weather(c, None),
                            Some(field::Weather::Snow | field::Weather::Hail)
                        ),
                );
            if extra::enabled(c) {
                if fighter(c, &q.actor_id).is_ok_and(|p| p.has_ability("Serene Grace")) {
                    n += 2;
                }
                n += field_ops::water_pledge(c);
                if fighter(c, &q.target_id).is_ok_and(|p| p.has_ability("Wonder Skin")) {
                    n = n.saturating_sub(2);
                }
            }
            n
        })
    })
}
fn lucky_effect_pool(
    c: &Campaign,
    q: &QueuedAction,
    count: u32,
    cat: &Catalog,
) -> Result<Option<(std::ops::Range<usize>, u8)>> {
    if lucky_rolls::enabled(c)
        || count == 0
        || !fighter(c, &q.actor_id).is_ok_and(|p| field_ops::lucky(c, p))
    {
        return Ok(None);
    }
    if q.move_name == "Lunar Dance" {
        return Ok(Some((0..count as usize, 4)));
    }
    let recoil = items::recoil_dice(c, q, cat)? as usize;
    let item_chance = items::chance_dice(c, q, cat)? as usize;
    let end = count as usize;
    let m = move_entry(cat, &q.move_name)?;
    let native_chance = m["Attributes"]["Recoil"] != true
        && (chance_status::effect_dice(c, q, cat)?.is_some()
            || damaging_stats::effect_dice(c, q)?.is_some()
            || interactions::effect_dice(c, q)?.is_some()
            || chance_effect(&q.move_name).is_some()
            || q.move_name == "Springtide Storm");
    let chance_end = if native_chance {
        end
    } else {
        (recoil + item_chance).min(end)
    };
    Ok((chance_end > recoil).then_some((recoil..chance_end, 6)))
}

fn effects(c: &mut Campaign, q: &QueuedAction, dice: &[u8], cat: &Catalog) -> Result<()> {
    let m = move_entry(cat, &q.move_name)?;
    if items::completion::added_immune(c, &q.target_id, &m)
        && q.actor_id != q.target_id
        && !reviewed::extreme(c, &reviewed::source(c, q)?)
    {
        if decoys::unreviewed_user_clause(&m["AddedEffects"]) {
            return Err(AppError::new(
                "manual_rule",
                "Safety Goggles blocks target effects; adjudicate this card's separate user clause",
            ));
        }
        return Ok(());
    }
    if m["Category"] == "Support" && decoys::blocks_effects(c, q, &m) {
        return Ok(());
    }
    if let Some(redirected) = tactics::effect_target(c, q, cat)? {
        if redirected.cancelled {
            return Ok(());
        }
        let result = effects_inner(c, &redirected, dice, cat);
        tactics::clear_payer(c);
        return result;
    }
    effects_inner(c, q, dice, cat)
}
fn effects_inner(c: &mut Campaign, q: &QueuedAction, dice: &[u8], cat: &Catalog) -> Result<()> {
    let recoil = items::recoil_dice(c, q, cat)? as usize;
    let chance = items::chance_dice(c, q, cat)? as usize;
    if recoil > 0 || chance > 0 {
        if recoil > 0 {
            items::apply_recoil(c, q, &dice[..recoil], cat)?;
        }
        if chance > 0 {
            items::apply_chance(c, q, &dice[recoil..recoil + chance], cat)?;
        }
        let m = move_entry(cat, &q.move_name)?;
        if no_effect(c, &q.move_name, cat)?
            || special::formula_name(&q.move_name)
            || (q.ice && m["Attributes"]["MustRecharge"] != true)
        {
            return Ok(());
        }
        return effects_inner_base(c, q, &dice[recoil + chance..], cat);
    }
    effects_inner_base(c, q, dice, cat)
}
fn effects_inner_base(
    c: &mut Campaign,
    q: &QueuedAction,
    dice: &[u8],
    cat: &Catalog,
) -> Result<()> {
    if provenance::enabled(c) && q.sheer_force && !provenance::retained_attributes(q, cat)? {
        return Ok(());
    }
    if forms::move_effect(c, q, cat)? {
        return Ok(());
    }
    if items::recycle_effect(c, q, cat)? {
        return Ok(());
    }
    if items::resolved_effects(c, q) {
        return Ok(());
    }
    if tactics::move_effect(c, q, cat)? {
        return Ok(());
    }
    if completion::effect(c, q, dice, cat)? {
        return Ok(());
    }
    if entry_hazards::effect(c, q)? {
        return Ok(());
    }
    if cure_protection::effect(c, q, cat)? {
        return Ok(());
    }
    if recurring::effect(c, q, dice, cat)? {
        return Ok(());
    }
    if compound::effect(c, q, dice, cat)? {
        return Ok(());
    }
    if damaging_stats::effect(c, q, dice, cat)? {
        return Ok(());
    }
    if chance_status::effect(c, q, dice, cat)? {
        return Ok(());
    }
    if special::effects(c, q, dice, cat)? {
        return Ok(());
    }
    let data = move_entry(cat, &q.move_name)?;
    if decoys::blocks_effects(c, q, &data) {
        if ["Burn Up", "Double Shock"].contains(&q.move_name.as_str()) {
            field::move_effect(c, q, cat)?;
        } else if decoys::unreviewed_user_clause(&data["AddedEffects"]) {
            return Err(AppError::new("manual_rule", "Decoy blocks target effects, but this move has an unsupported user effect; record its GM resolution explicitly"));
        }
        return Ok(());
    }
    if !field::enabled(c)
        && [
            "Ice Beam",
            "Ice Punch",
            "Blizzard",
            "Powder Snow",
            "Thunder",
            "Hurricane",
        ]
        .contains(&q.move_name.as_str())
    {
        return Err(AppError::new(
            "manual_rule",
            "This effect requires the battlefield rules upgrade",
        ));
    }
    if !reviewed::extreme(c, &reviewed::source(c, q)?)
        && extra::effects_immune(
            c,
            fighter(c, &q.target_id)?,
            &move_entry(cat, &q.move_name)?,
        )
    {
        return Ok(());
    }
    if q.move_name == "Spite" && flow(c)?.spite {
        if !special::target_effects_blocked(c, q, &data)
            && (reviewed::extreme(c, &reviewed::source(c, q)?)
                || !abilities::move_immune(c, fighter(c, &q.target_id)?, &data))
        {
            let rt = &mut fighter_mut(c, &q.target_id)?.runtime;
            rt.will = rt.will.min(1);
            will::reset(rt);
        }
        return Ok(());
    }
    if direct_status::effect(c, q, cat)? {
        return Ok(());
    }
    if will::effect(c, q, cat)? {
        return Ok(());
    }
    if ability_changes::move_effect(c, q, cat)? {
        return Ok(());
    }
    if interactions::move_effect(c, q, dice, cat)? {
        return Ok(());
    }
    if extra::move_effect(c, q)? {
        return Ok(());
    }
    if field::move_effect(c, q, cat)? {
        return Ok(());
    }
    let data = move_entry(cat, &q.move_name)?;
    if !reviewed::extreme(c, fighter(c, &q.actor_id)?)
        && abilities::move_immune(c, fighter(c, &q.target_id)?, &data)
    {
        return Ok(());
    }
    match q.move_name.as_str() {
        "Protect" => {
            fighter_mut(c, &q.actor_id)?.runtime.shield = 3;
        }
        "Recover" | "Slack Off" | "Soft Boiled" => {
            let p = fighter_mut(c, &q.actor_id)?;
            if p.runtime.will < 1 {
                return Err(error("Healing requires one Will"));
            }
            let amount = 3.min(3 - p.runtime.healed).min(p.max_hp - p.hp);
            if p.hp == 0 {
                return Err(error("Healing cannot revive a fainted combatant"));
            }
            p.runtime.will -= 1;
            p.hp += amount;
            p.runtime.healed += amount;
        }
        "Agility" => {
            fighter_mut(c, &q.actor_id)?
                .runtime
                .modifiers
                .insert("Dexterity".into(), 2);
        }
        "Hyper Beam" => {
            let round = battle(c)?.round;
            let rt = &mut fighter_mut(c, &q.actor_id)?.runtime;
            rt.recharge_actions += 1;
            rt.recharge_round = round + 1;
        }
        "Submission" => {
            let damage = if abilities::enabled(c)
                && !house::ring(c, fighter(c, &q.actor_id)?)
                && (fighter(c, &q.actor_id)?.has_ability("Magic Guard")
                    || (extra::enabled(c) && fighter(c, &q.actor_id)?.has_ability("Rock Head")))
            {
                0
            } else {
                rules::successes(dice)
            };
            let p = fighter_mut(c, &q.actor_id)?;
            p.hp = (p.hp - damage).max(0);
        }
        name if chance_effect(name).is_some() => {
            let (kind, _) = chance_effect(name).unwrap();
            let source = reviewed::source(c, q)?;
            let resolved = field::move_data(c, &source, &data);
            if completion::sport(c, &resolved) {
                interactions::apply_status_chance(c, q, dice, kind, cat)?;
                return Ok(());
            }

            let already_flinched = kind == "Flinch"
                && fighter(c, &q.target_id)?.runtime.flinch_round == battle(c)?.round;
            let dust = abilities::enabled(c)
                && fighter(c, &q.target_id)?.has_ability("Shield Dust")
                && fighter(c, &q.actor_id)?.side != fighter(c, &q.target_id)?.side;
            if dice.contains(&6) && !already_flinched && !dust {
                if let Err(e) =
                    abilities::inflict(c, &q.actor_id, &q.target_id, kind, "", None, cat)
                {
                    if ![
                        "Species type is immune to this condition",
                        "Selected ability is immune to this condition",
                        "Battlefield prevents this condition",
                    ]
                    .contains(&e.message.as_str())
                    {
                        return Err(e);
                    }
                }
            }
        }
        _ if no_effect(c, &q.move_name, cat)? => {}
        _ => {
            return Err(AppError::new(
                "manual_rule",
                "Added effect has no reviewed executable definition; GM must adjudicate explicitly",
            ))
        }
    }
    Ok(())
}

/// Diagnostic only: probe the current effect pipeline, not accuracy, damage or card completeness.
#[cfg(any(test, feature = "test-support"))]
pub fn audit_effect_route(c: &mut Campaign, q: &QueuedAction, cat: &Catalog) -> Result<()> {
    let n = effect_dice(c, q, cat)?;
    effects(c, q, &vec![6; n as usize], cat)
}
