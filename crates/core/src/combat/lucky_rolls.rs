//! Saved Lucky Chant adoption and explicit independent success-pool boundaries.
//! Physical replacement faces are appended to the validated action vector. The
//! inner engine receives only effective base faces; selection lanes stay intact.
use super::*;
use std::ops::Range;

pub fn enabled(c: &Campaign) -> bool {
    flow(c).is_ok_and(|f| f.completion.lucky_all_rolls)
}
fn has_marks(c: &Campaign) -> bool {
    enabled(c) && flow(c).is_ok_and(|f| f.battlefield.rules.iter().any(|r| r.kind == "Lucky Chant"))
}
pub(super) fn should_plan(c: &Campaign, a: &Action) -> bool {
    has_marks(c) && !processing(c, a)
}
pub(super) fn eligible(c: &Campaign, id: &str) -> bool {
    enabled(c) && special::registered(c, id).is_ok_and(|p| field_ops::lucky(c, p))
}
#[derive(Debug)]
struct Pool {
    range: Range<usize>,
    threshold: u8,
    owner: String,
    shared: Option<String>,
}
fn owner_id(source: &str) -> &str {
    ["field-user:", "ability:", "hazard:"]
        .iter()
        .find_map(|p| source.strip_prefix(p))
        .unwrap_or(source)
}
fn push(c: &Campaign, pools: &mut Vec<Pool>, range: Range<usize>, threshold: u8, owner: &str) {
    let owner = owner_id(owner);
    if !range.is_empty() && eligible(c, owner) {
        pools.push(Pool {
            range,
            threshold,
            owner: owner.into(),
            shared: None,
        });
    }
}
fn damage_could_hurt_source(c: &Campaign, q: &QueuedAction, cat: &Catalog) -> Result<bool> {
    let source = fighter(c, &q.actor_id)?;
    let m = move_entry(cat, &q.move_name)?;
    if items::recoil_applies(c, q, cat)? {
        return Ok(true);
    }
    if m["Attributes"]["Recoil"] == true
        && !special::recoil_immune(c, source)
        && !special::indirect_immune(c, &q.actor_id)
    {
        return Ok(true);
    }
    if q.move_name == "Submission" && m["Attributes"]["Recoil"] != true {
        let immune = abilities::enabled(c)
            && !house::ring(c, source)
            && (source.has_ability("Magic Guard")
                || (extra::enabled(c) && source.has_ability("Rock Head")));
        if !immune {
            return Ok(true);
        }
    }
    if special::drain(&q.move_name) && !special::indirect_immune(c, &q.actor_id) {
        // Shared damage is one roll. If any recipient could later reverse its
        // drain, do not spend a reroll before an owner choice can prevent harm.
        let ids: Vec<_> = if q.targets.is_empty() {
            vec![q.target_id.as_str()]
        } else {
            q.targets
                .iter()
                .filter(|t| !t.avoided)
                .map(|t| t.target_id.as_str())
                .collect()
        };
        if ids
            .iter()
            .any(|id| fighter(c, id).is_ok_and(|p| p.has_ability("Liquid Ooze")))
        {
            return Ok(true);
        }
    }
    Ok(false)
}
fn effect_pools(c: &Campaign, cat: &Catalog, n: usize, pools: &mut Vec<Pool>) -> Result<()> {
    let q = current(c)?;
    let actor = &q.actor_id;
    if q.move_name == "Lunar Dance" {
        push(c, pools, 0..n, 4, actor);
        return Ok(());
    }
    let item_recoil = items::recoil_dice(c, q, cat)? as usize;
    let item_chance = items::chance_dice(c, q, cat)? as usize;
    push(c, pools, item_recoil..item_recoil + item_chance, 6, actor);
    let start = item_recoil + item_chance;
    let m = move_entry(cat, &q.move_name)?;
    if m["Attributes"]["Recoil"] == true || q.move_name == "Submission" {
        // Native self-damage is harmful. Independent outgoing Chance follows it.
        let native_chance = special::chance_dice(c, q)? as usize;
        if native_chance > 0 && n >= native_chance && !(provenance::enabled(c) && q.sheer_force) {
            push(c, pools, n - native_chance..n, 6, actor);
        }
        return Ok(());
    }
    if let Some((kind, d)) = completion::definition(c, &q.move_name) {
        match kind {
            "cost-stat" => return Ok(()), // HP-cost dice are intentionally not rerolled.
            "initiative-op" => {
                if ["grapple", "ambush"].contains(&d["op"].as_str().unwrap_or("")) {
                    push(c, pools, start..n, 4, &q.target_id);
                }
                return Ok(());
            }
            "trigger-op" => {
                if d["op"] == "flame-burst" {
                    for i in start..n {
                        push(c, pools, i..i + 1, 4, actor);
                    }
                }
                return Ok(()); // Curse is harmful; Powder installs a future event.
            }
            "accuracy" | "stack-stat" | "stat" => {
                if d["dice"].as_u64().unwrap_or(0) > 0 {
                    push(c, pools, start..n, 6, actor);
                }
                return Ok(());
            }
            "scene-op" => {
                if d["op"] == "springtide" {
                    push(c, pools, start..n, 6, actor);
                }
                return Ok(());
            }
            _ => {}
        }
    }
    if let Some(d) = compound::definition(c, &q.move_name) {
        let merged = items::native_item_flinch_dice(c, q, cat)? > 0;
        let mut offset = start;
        for p in &d.effects {
            if merged && p.kind == "Flinch" && p.dice > 0 {
                continue;
            }
            let count = compound::adjusted(c, q, p)? as usize;
            push(c, pools, offset..offset + count, 6, actor);
            offset += count;
        }
        if offset != n {
            return Err(error("Lucky Chant compound pool boundaries changed"));
        }
        return Ok(());
    }
    if chance_status::effect_dice(c, q, cat)?.is_some()
        || damaging_stats::effect_dice(c, q)?.is_some()
        || interactions::effect_dice(c, q)?.is_some()
        || chance_effect(&q.move_name).is_some()
        || special::chance(&q.move_name).is_some()
    {
        push(c, pools, start..n, 6, actor);
    }
    Ok(())
}
fn processing(c: &Campaign, a: &Action) -> bool {
    flow(c).is_ok_and(|f| {
        f.completion.lucky_processing.as_ref().is_some_and(|key| {
            serde_json::to_string(a)
                .as_ref()
                .is_ok_and(|action| action == key)
        })
    })
}
fn plan(c: &Campaign, a: &Action, cat: &Catalog, base: u32) -> Result<Vec<Pool>> {
    let mut pools = vec![];
    if !has_marks(c) || processing(c, a) {
        return Ok(pools);
    }
    let n = base as usize;
    if let Some((_, k)) = sequencing::check(c, a)? {
        let id = match a {
            Action::Accuracy { combatant_id, .. }
            | Action::AccuracyTargets { combatant_id, .. }
            | Action::React { combatant_id, .. }
            | Action::CoverAlly { combatant_id, .. }
            | Action::BreakIce { combatant_id, .. }
            | Action::StatusCheck { combatant_id, .. } => Some(combatant_id),
            Action::Tactics {
                command: tactics::TacticsCommand::Reaction { combatant_id, .. },
                ..
            }
            | Action::SpecialMove {
                command:
                    special::SpecialCommand::Release { combatant_id }
                    | special::SpecialCommand::Successive { combatant_id, .. },
                ..
            }
            | Action::HeldItem {
                command: items::ItemCommand::Retrieve { combatant_id, .. },
                ..
            } => Some(combatant_id),
            _ => None,
        };
        if let Some(id) = id {
            push(c, &mut pools, 0..k as usize, 4, id);
        }
    }
    match a {
        Action::ResolveEffect { .. } => effect_pools(c, cat, n, &mut pools)?,
        Action::Damage { .. } => {
            let q = current(c)?;
            if !q.ice && (q.actor_id == q.target_id || damage_could_hurt_source(c, q, cat)?) {
                return Ok(pools);
            }
            let lanes = if sequencing::parental(c, a) { 2 } else { 1 };
            let lane_size = n / lanes;
            for lane in 0..lanes {
                if lane_size == 0 || !eligible(c, &q.actor_id) {
                    continue;
                }
                let shared = (!q.targets.is_empty())
                    .then(|| format!("{}:{}:{}:{lane}", q.actor_id, q.sequence, q.special_index));
                let spent = shared.as_ref().is_some_and(|key| {
                    flow(c).unwrap().completion.lucky_shared_spent.contains(key)
                });
                // All-success prefixes discard their reserve. Later suffixes may
                // reserve a fresh face until the one actual reroll is used. No
                // future random outcome is stored in visible campaign state.
                if !spent {
                    pools.push(Pool {
                        range: lane * lane_size..(lane + 1) * lane_size,
                        threshold: 4,
                        owner: q.actor_id.clone(),
                        shared,
                    });
                }
            }
        }
        Action::SpecialMove { command, .. } => match command {
            special::SpecialCommand::HelpAnother { combatant_id, .. } => {
                push(c, &mut pools, 0..n, 6, combatant_id)
            }
            special::SpecialCommand::ResolvePowder { combatant_id } => {
                if let Some(source) = flow(c)?.completion.powder_sources.get(combatant_id) {
                    if source != combatant_id {
                        push(c, &mut pools, 0..n, 4, source);
                    }
                }
            }
            special::SpecialCommand::GrudgeCheck { target_id } => {
                push(c, &mut pools, 0..n, 4, target_id)
            }
            special::SpecialCommand::ResistHoldHands {
                sequence,
                resist: true,
            } => {
                if let Some(d) = flow(c)?.completion.hold_hands.get(sequence) {
                    push(c, &mut pools, 0..n, 4, &d.target_id);
                }
            }
            special::SpecialCommand::Tick { index } => {
                if let Some(e) = flow(c)?.special.effects.get(*index as usize) {
                    let harmful = owner_id(&e.source) == e.target
                        || (e.name == "Leech Seed"
                            && fighter(c, &e.target).is_ok_and(|p| p.has_ability("Liquid Ooze"))
                            && !special::indirect_immune(c, owner_id(&e.source)));
                    if !harmful {
                        push(c, &mut pools, 0..n, 4, &e.source);
                    }
                }
            }
            _ => {}
        },
        Action::RecurringMove {
            command: recurring::RecurringCommand::Loyalty { combatant_id },
            ..
        } => push(c, &mut pools, 0..n, 4, combatant_id),
        Action::Form {
            command:
                forms::FormCommand::Missile {
                    combatant_id,
                    target_id,
                    ..
                },
            ..
        } => {
            if combatant_id != target_id {
                push(c, &mut pools, 0..n, 4, combatant_id);
            }
        }
        Action::ResolveAbility {
            event_id, choice, ..
        } if n > 0 && choice != "manual" => {
            if let Some(e) = flow(c)?
                .ability_events
                .first()
                .filter(|e| &e.id == event_id)
            {
                match e.kind.as_str() {
                    "contact" => push(
                        c,
                        &mut pools,
                        0..n - usize::from(e.ability == "Effect Spore"),
                        6,
                        &e.combatant_id,
                    ),
                    "retaliate" if e.combatant_id != e.target_id => {
                        push(c, &mut pools, 0..n, 4, &e.combatant_id)
                    }
                    "extra-disable" | "extra-poison" | "extra-cure" | "extra-heal-chance"
                    | "extra-shed" | "extra-quickdraw" => {
                        push(c, &mut pools, 0..n, 6, &e.combatant_id)
                    }
                    _ => {}
                }
            }
        }
        Action::Battlefield {
            command: field::FieldCommand::Resolve { accept: true, .. },
            ..
        } => {
            if let Some(e) = flow(c)?.battlefield.events.first() {
                match e.kind.as_str() {
                    "check" | "drown" => push(c, &mut pools, 0..n, 4, &e.target),
                    "weather-contest" | "terrain-contest" => {
                        let sources: Vec<_> = if e.kind == "weather-contest" {
                            e.contenders.iter().map(|w| w.source.as_str()).collect()
                        } else {
                            e.terrains.iter().map(|t| t.source.as_str()).collect()
                        };
                        let mut offset = 0;
                        for source in sources {
                            let id = owner_id(source);
                            let k = special::registered(c, id).map_or(0, |p| {
                                c.sheets[&p.sheet_id]
                                    .workflow
                                    .as_ref()
                                    .map_or(p.runtime.will, |w| w.max_will)
                                    .max(0)
                            }) as usize;
                            push(c, &mut pools, offset..offset + k, 4, id);
                            offset += k;
                        }
                        if offset != n {
                            return Err(AppError::new(
                                "manual_rule",
                                "Lucky Chant contest requires identifiable recorded source pools",
                            ));
                        }
                    }
                    "toxic-spikes" => {
                        if let Ok(target) = special::registered(c, &e.target) {
                            if let Some(rule) = flow(c)?.battlefield.rules.iter().find(|r| {
                                r.kind == "Toxic Spikes" && field::applies(&r.scope, target)
                            }) {
                                if owner_id(&rule.source) != e.target {
                                    push(c, &mut pools, 0..n, 6, &rule.source);
                                }
                            }
                        }
                    }
                    _ => {} // ownerless adverse environmental Chance is not a beneficial roll.
                }
            }
        }
        _ => {}
    }
    let mut covered = BTreeSet::new();
    for pool in &pools {
        if pool.range.end > n {
            return Err(error("Lucky Chant pool exceeds the validated base dice"));
        }
        if pool.range.clone().any(|i| !covered.insert(i)) {
            return Err(error("Lucky Chant independent success pools overlap"));
        }
    }
    Ok(pools)
}
pub(super) fn count(c: &Campaign, a: &Action, cat: &Catalog, base: u32) -> Result<u32> {
    let pools = plan(c, a, cat, base)?;
    base.checked_add(pools.len() as u32)
        .ok_or_else(|| error("Lucky Chant roll overflow"))
}
pub(super) fn transition(
    c: &Campaign,
    actor: &str,
    a: &Action,
    physical: &[u8],
    cat: &Catalog,
) -> Result<Option<(Campaign, String)>> {
    if !has_marks(c) || processing(c, a) {
        return Ok(None);
    }
    let base = legacy_dice_count(c, a, cat)?;
    let pools = plan(c, a, cat, base)?;
    if pools.is_empty() {
        return Ok(None);
    }
    check_count(physical, base + pools.len() as u32)?;
    let mut temp = c.clone();
    let mut effective = physical[..base as usize].to_vec();
    let mut offset = base as usize;
    let mut notes = vec![];
    for pool in pools {
        let replacement = physical[offset];
        offset += 1;
        let failed = pool.range.clone().find(|i| effective[*i] < pool.threshold);
        if let Some(key) = &pool.shared {
            if failed.is_some() {
                flow_mut(&mut temp)
                    .completion
                    .lucky_shared_spent
                    .insert(key.clone());
            }
        }
        if let Some(i) = failed {
            effective[i] = replacement;
        }
        notes.push(format!(
            "{} {:?} {}+: replacement {replacement}, {}",
            pool.owner,
            pool.range,
            pool.threshold,
            if failed.is_some() { "used" } else { "unused" }
        ));
    }
    let evidence = format!(
        "Lucky Chant: {}; effective dice {effective:?}",
        notes.join("; ")
    );
    flow_mut(&mut temp).completion.lucky_processing =
        Some(serde_json::to_string(a).map_err(|_| error("Cannot identify Lucky Chant action"))?);
    let (mut next, log) = super::transition_legacy(&temp, actor, a, effective, cat)?;
    flow_mut(&mut next).completion.lucky_processing = flow(c)?.completion.lucky_processing.clone();
    // The feature guard and shared spent marker belong to the same rollback as
    // the action, not a separate state mutation before the checkpoint.
    if let Some(cp) = next.battle_undo.last_mut() {
        if cp.event_sequence == c.revision + 1 {
            cp.battle = c.battle.clone().unwrap();
        }
    }
    Ok(Some((next, format!("{log} {evidence}"))))
}
