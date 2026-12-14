use crate::{catalog::Catalog, model::*, sync};

// Dice results are injected, making transitions reproducible and testable.
pub fn transition(
    current: &Campaign,
    actor: &str,
    action: &Action,
    dice: Vec<u8>,
    catalog: &Catalog,
) -> Result<(Campaign, String)> {
    let (mut next, log) = transition_with_history(current, actor, action, dice, catalog)?;
    // Finished battles are not kept. Once no battle is active, its rollback
    // steps and any archived battles are discarded, so ending a battle cannot
    // be rolled back. The just-ended battle stays in `battle` until the next
    // one starts.
    if !next.battle.as_ref().is_some_and(|b| b.active) {
        next.battle_undo.clear();
        next.finished_battles.clear();
    }
    // The battle's own revision moves with every change to the battle,
    // rollbacks included (they restore its content, not its revision).
    next.battle_revision =
        if serde_json::to_string(&current.battle)? != serde_json::to_string(&next.battle)? {
            current
                .battle_revision
                .checked_add(1)
                .ok_or_else(|| AppError::new("limit", "Battle revision exhausted"))?
        } else {
            current.battle_revision
        };
    Ok((next, log))
}

fn append_new_companion(c: &Campaign, sheet: &mut Sheet) {
    if sheet.kind == "pokemon" && !c.sheets.contains_key(&sheet.id) {
        sheet.squad_order = c
            .sheets
            .values()
            .filter(|s| s.kind == "pokemon" && s.trainer_id == sheet.trainer_id)
            .map(|s| s.squad_order)
            .max()
            .map_or(0, |n| n.saturating_add(1));
    }
}

fn transition_with_history(
    current: &Campaign,
    actor: &str,
    action: &Action,
    dice: Vec<u8>,
    catalog: &Catalog,
) -> Result<(Campaign, String)> {
    if let Action::SetPortrait { trainer_id, .. } | Action::SetBackground { trainer_id, .. } =
        action
    {
        if !current
            .sheets
            .get(trainer_id)
            .is_some_and(|s| s.kind == "trainer" && s.owner_id == actor && !s.archived)
        {
            return Err(AppError::new(
                "permission",
                "Only the trainer owner can change appearance",
            ));
        }
        let mut next = current.clone();
        match action {
            Action::SetBackground {
                region, previous, ..
            } => {
                if current.backgrounds.get(trainer_id) != previous.as_ref() {
                    return Err(AppError::new(
                        "stale",
                        "Background changed on another device",
                    ));
                }
                if !matches!(
                    region.as_str(),
                    "Default"
                        | "Kanto"
                        | "Johto"
                        | "Hoenn"
                        | "Sinnoh"
                        | "Unova"
                        | "Kalos"
                        | "Alola"
                        | "Galar"
                        | "Hisui"
                        | "Paldea"
                ) {
                    return Err(AppError::new("validation", "Unknown region"));
                }
                next.backgrounds.insert(trainer_id.clone(), region.clone());
            }
            Action::SetPortrait {
                previous_version,
                width,
                height,
                crop,
                x,
                y,
                rgba,
                ..
            } => {
                let old = current.portraits.get(trainer_id).map_or(0, |p| p.version);
                if old != *previous_version {
                    return Err(AppError::new("stale", "Portrait changed on another device"));
                }
                let valid = if rgba.is_empty() {
                    *width == 0 && *height == 0 && old != 0
                } else {
                    *width > 0
                        && *height > 0
                        && *width <= 1024
                        && *height <= 1024
                        && width * height <= 80000
                        && rgba.len() <= 426668
                };
                if !valid || *x > 100 || *y > 100 {
                    return Err(AppError::new(
                        "validation",
                        "Invalid portrait dimensions or framing",
                    ));
                }
                next.portraits.insert(
                    trainer_id.clone(),
                    PortraitRef {
                        version: old
                            .checked_add(1)
                            .ok_or_else(|| AppError::new("limit", "Portrait version exhausted"))?,
                        width: *width,
                        height: *height,
                        crop: *crop,
                        x: *x,
                        y: *y,
                    },
                );
            }
            _ => unreachable!(),
        }
        return Ok((next, "Trainer appearance updated".into()));
    }
    // Trainer records are independent of battle turns and rollback checkpoints.
    if let Action::TrainerRoll {
        trainer_id,
        revision,
        keys,
        secret,
    } = action
    {
        let trainer = current
            .sheets
            .get(trainer_id)
            .filter(|s| s.owner_id == actor)
            .ok_or_else(|| AppError::new("permission", "Only the trainer owner can roll"))?;
        let count = crate::rules::trainer_pool(current, trainer_id, *revision, keys)?;
        if dice.len() != count as usize || dice.iter().any(|d| !(1..=6).contains(d)) {
            return Err(AppError::new("validation", "Invalid trainer dice"));
        }
        let audience = if *secret {
            "Secret (roller and GM)"
        } else {
            "Campaign"
        };
        return Ok((
            current.clone(),
            format!("{audience} · {} rolled {count}d6", trainer.name),
        ));
    }
    if let Action::SetBalance {
        trainer_id,
        balance,
        previous_revision,
        reason,
    } = action
    {
        validate_reason(reason)?;
        let trainer = current
            .sheets
            .get(trainer_id)
            .filter(|s| {
                s.kind == "trainer"
                    && !s.archived
                    && (s.owner_id == actor || current.gm_id == actor)
            })
            .ok_or_else(|| {
                AppError::new(
                    "permission",
                    "Only the trainer owner or GM can edit this balance",
                )
            })?;
        if *balance > 999_999_999 || reason.len() > 240 {
            return Err(AppError::new(
                "validation",
                "Enter up to 999999999 and a reason of at most 240 bytes",
            ));
        }
        let mut next = current.clone();
        let history = next.wallets.entry(trainer.id.clone()).or_default();
        if history.last().map_or(0, |e| e.revision) != *previous_revision {
            return Err(AppError::new(
                "stale",
                "Balance changed. Reopen the wallet and review recent transactions.",
            ));
        }
        history.push(WalletEntry {
            balance: *balance,
            actor: actor.into(),
            reason: reason.trim().into(),
            revision: previous_revision
                .checked_add(1)
                .ok_or_else(|| AppError::new("limit", "Wallet revision exhausted"))?,
        });
        return Ok((next, "Trainer record updated".into()));
    }
    if [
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
        TARGET_ENGINE,
        TURN_ENGINE,
    ]
    .contains(&current.engine.as_str())
    {
        let (mut next, log) = crate::combat::transition(current, actor, action, dice, catalog)?;
        crate::combat::judgment::observe(current, &mut next, actor, action, &log, catalog)?;
        return Ok((next, log));
    }
    if crate::combat::field::start_setup(action).is_some() {
        return Err(AppError::new(
            "version",
            "Upgrade between battles to configure the starting battlefield",
        ));
    }
    let mut c = current.clone();
    let gm = actor == c.gm_id;
    let gm_only = || {
        if gm {
            Ok(())
        } else {
            Err(AppError::new(
                "permission",
                "Only the GM can resolve or change the battle",
            ))
        }
    };
    let description = match action {
        Action::SetPortrait { .. }
        | Action::SetBackground { .. }
        | Action::TrainerRoll { .. }
        | Action::SetBalance { .. } => {
            unreachable!()
        }
        Action::Standalone { .. }
        | Action::Tactics { .. }
        | Action::RecurringMove { .. }
        | Action::CompoundMove { .. }
        | Action::SpecialMove { .. }
        | Action::BattleStat { .. }
        | Action::Battlefield { .. }
        | Action::ResolveAbility { .. }
        | Action::HeldItem { .. }
        | Action::Form { .. }
        | Action::ChooseSheerForce { .. }
        | Action::InflictStatus { .. }
        | Action::AccuracyTargets { .. }
        | Action::SetBattleRange { .. }
        | Action::CoverAlly { .. }
        | Action::AdjudicateField { .. }
        | Action::RemoveFieldEffect { .. }
        | Action::StartTurns
        | Action::AdjustWill { .. }
        | Action::TakeHeldTurn { .. }
        | Action::BreakIce { .. }
        | Action::AdjudicateStatus { .. }
        | Action::AuthorizeWill { .. }
        | Action::PassTurn { .. }
        | Action::React { .. }
        | Action::PassReaction { .. }
        | Action::ResolveEffect { .. }
        | Action::AdjudicateEffect { .. }
        | Action::SetStatus { .. }
        | Action::StatusCheck { .. }
        | Action::SpendWill { .. } => {
            return Err(AppError::new(
                "version",
                "Adopt the new engine between battles",
            ))
        }
        Action::StartTeamBattle {
            environment: _,
            sheet_ids,
            sides,
            active_sheet_ids,
            slots_per_side,
        } => {
            return crate::teams::start(
                current,
                actor,
                sheet_ids,
                sides,
                active_sheet_ids,
                *slots_per_side,
                catalog,
            );
        }
        Action::SwitchPokemon {
            outgoing_id,
            incoming_id,
            gm_override,
            reason,
        } => {
            let (next, description) = crate::teams::switch(
                current,
                actor,
                outgoing_id,
                incoming_id,
                *gm_override,
                reason,
            )?;
            c = next;
            description
        }
        Action::AdoptCatalog
        | Action::PublishTraining { .. }
        | Action::CancelTraining { .. }
        | Action::ResolveTraining { .. } => {
            return crate::encounter::transition(current, actor, action, catalog);
        }
        Action::SetRulesProfile { profile, reason } => {
            gm_only()?;
            validate_reason(reason)?;
            if c.battle.as_ref().is_some_and(|b| b.active)
                || !crate::creation::valid_profile(profile)
            {
                return Err(AppError::new(
                    "validation",
                    "Choose a supported rules profile between battles",
                ));
            }
            c.rules_profile = profile.clone();
            format!("GM set campaign rules profile: {reason}")
        }
        Action::ProposeWorkflow { request } => {
            if request.sheet.owner_id != actor {
                return Err(AppError::new(
                    "ownership",
                    "Only propose changes to your own character",
                ));
            }
            if c.proposals.len() >= 50 {
                return Err(AppError::new(
                    "limit",
                    "Resolve pending proposals before adding more",
                ));
            }
            if c.proposals.iter().any(|p| p.id == request.operation_id) {
                return Err(AppError::new("duplicate", "Proposal already submitted"));
            }
            let mut req = request.as_ref().clone();
            let old = c.sheets.get(&req.sheet.id);
            req.expected_revision = old.map_or(0, |s| s.revision);
            req.trainer_revision = req
                .sheet
                .trainer_id
                .as_ref()
                .and_then(|id| c.sheets.get(id))
                .map(|t| t.revision);
            c.proposals.push(WorkflowProposal {
                id: req.operation_id.clone(),
                actor_id: actor.into(),
                request: req,
            });
            format!(
                "Submitted {} proposal for {}: {}",
                request.kind, request.sheet.name, request.reason
            )
        }
        Action::ApproveWorkflow {
            proposal_id,
            accept,
            reason,
        } => {
            gm_only()?;
            validate_reason(reason)?;
            let index = c
                .proposals
                .iter()
                .position(|p| p.id == *proposal_id)
                .ok_or_else(|| AppError::new("missing", "Unknown proposal"))?;
            let proposal = c.proposals[index].clone();
            let req = &proposal.request;
            if *accept {
                if c.battle.as_ref().is_some_and(|b| {
                    b.active && b.combatants.iter().any(|p| p.sheet_id == req.sheet.id)
                }) {
                    return Err(AppError::new(
                        "battle_locked",
                        "Cannot approve changes to active combatants",
                    ));
                }
                let old = c.sheets.get(&req.sheet.id);
                if old.is_some_and(|s| s.owner_id != proposal.actor_id) {
                    return Err(AppError::new("ownership", "Proposal owner mismatch"));
                }
                let trainer = req
                    .sheet
                    .trainer_id
                    .as_ref()
                    .and_then(|id| c.sheets.get(id));
                let mut next =
                    crate::creation::apply(old, trainer, req, catalog, Some((&c.id, actor)))?;
                append_new_companion(&c, &mut next);
                next.workflow
                    .as_mut()
                    .unwrap()
                    .ledger
                    .last_mut()
                    .unwrap()
                    .approval_reason = Some(reason.clone());
                if next.workflow.as_ref().unwrap().profile != c.rules_profile {
                    return Err(AppError::new(
                        "profile",
                        "Character rules profile must match the campaign",
                    ));
                }
                catalog.validate(&next)?;
                c.sheets.insert(next.id.clone(), next);
            }
            c.proposals.remove(index);
            format!(
                "GM {} progression proposal for {}: {reason}",
                if *accept { "accepted" } else { "rejected" },
                req.sheet.name
            )
        }
        Action::CommitWorkflow { request } => {
            let req = request.as_ref();
            if req.sheet.owner_id != actor {
                return Err(AppError::new(
                    "ownership",
                    "Only change your own characters",
                ));
            }
            let old = c.sheets.get(&req.sheet.id);
            if old.is_some_and(|s| s.owner_id != actor || s.kind != req.sheet.kind) {
                return Err(AppError::new(
                    "ownership",
                    "Character kind and owner are immutable",
                ));
            }
            frozen_in_battle(&c, &req.sheet.id)?;
            let trainer = match req.sheet.trainer_id.as_ref() {
                Some(trainer_id) => {
                    let trainer = c.sheets.get(trainer_id).ok_or_else(|| {
                        AppError::new("validation", "Bring the trainer into this campaign first")
                    })?;
                    if trainer.owner_id != actor || trainer.kind != "trainer" || trainer.archived {
                        return Err(AppError::new(
                            "validation",
                            "The trainer must be your own active trainer",
                        ));
                    }
                    Some(trainer)
                }
                None if req.sheet.kind == "pokemon" => {
                    return Err(AppError::new("validation", "Select a trainer first"));
                }
                None => None,
            };
            // The GM approves changes to the GM's own characters (opponents)
            // directly; players' changes that need approval are proposed.
            let campaign_id = c.id.clone();
            let approval = gm.then_some((campaign_id.as_str(), actor));
            let mut next = crate::creation::apply(old, trainer, req, catalog, approval)?;
            append_new_companion(&c, &mut next);
            if next.workflow.as_ref().map(|b| &b.profile) != Some(&c.rules_profile) {
                return Err(AppError::new(
                    "profile",
                    "Character rules profile must match the campaign",
                ));
            }
            catalog.validate(&next)?;
            let description = format!("{} {}: {}", req.kind, next.name, req.reason.trim());
            c.sheets.insert(next.id.clone(), next);
            description
        }
        Action::EditSheet { sheet, reason } => {
            validate_reason(reason)?;
            let old = c
                .sheets
                .get(&sheet.id)
                .ok_or_else(|| AppError::new("missing", "Unknown character"))?;
            if old.owner_id != actor || sheet.owner_id != actor || old.kind != sheet.kind {
                return Err(AppError::new(
                    "ownership",
                    "Only edit your own characters; kind and owner are immutable",
                ));
            }
            if old.revision != sheet.revision {
                return Err(AppError::new(
                    "stale",
                    "Character changed; review the latest version before saving",
                ));
            }
            if crate::creation::fingerprint(old)? != crate::creation::fingerprint(sheet)?
                || old.hp != sheet.hp
                || old.conditions != sheet.conditions
                || old.workflow.as_ref().map(|b| b.will) != sheet.workflow.as_ref().map(|b| b.will)
                || old.workflow.as_ref().map(|b| &b.ledger)
                    != sheet.workflow.as_ref().map(|b| &b.ledger)
            {
                return Err(AppError::new(
                    "workflow_required",
                    "Use a creation or progression operation for mechanical changes",
                ));
            }
            frozen_in_battle(&c, &sheet.id)?;
            let mut next = sheet.as_ref().clone();
            next.revision = old
                .revision
                .checked_add(1)
                .ok_or_else(|| AppError::new("limit", "Revision exhausted"))?;
            catalog.validate(&next)?;
            let description = format!("Edited {}: {}", next.name, reason.trim());
            c.sheets.insert(next.id.clone(), next);
            description
        }
        Action::ReorderSquad {
            trainer_id,
            ordered,
        } => {
            let trainer = c
                .sheets
                .get(trainer_id)
                .filter(|s| s.kind == "trainer" && !s.archived && s.owner_id == actor)
                .ok_or_else(|| AppError::new("ownership", "Select your own active trainer"))?;
            frozen_in_battle(&c, trainer_id)?;
            let description = format!("Reordered {}'s squad", trainer.name);
            let mut remaining: std::collections::BTreeSet<_> = c
                .sheets
                .values()
                .filter(|s| {
                    s.kind == "pokemon"
                        && !s.archived
                        && s.trainer_id.as_ref() == Some(trainer_id)
                        && s.owner_id == actor
                })
                .map(|s| s.id.clone())
                .collect();
            if remaining.is_empty() || remaining.len() != ordered.len() {
                return Err(AppError::new(
                    "stale",
                    "Review the current squad before swapping",
                ));
            }
            for (index, (id, revision)) in ordered.iter().enumerate() {
                if !remaining.remove(id) || c.sheets[id].revision != *revision {
                    return Err(AppError::new(
                        "stale",
                        "Review the current squad before swapping",
                    ));
                }
                if c.sheets[id].squad_order != index as i32 {
                    frozen_in_battle(&c, id)?;
                    let sheet = c.sheets.get_mut(id).unwrap();
                    sheet.squad_order = index as i32;
                    sheet.revision = sheet
                        .revision
                        .checked_add(1)
                        .ok_or_else(|| AppError::new("limit", "Revision exhausted"))?;
                }
            }
            description
        }
        Action::TransferItem { request: req, .. } | Action::TransferPoints { request: req } => {
            let (Some(trainer), Some(pokemon)) =
                (c.sheets.get(&req.trainer_id), c.sheets.get(&req.pokemon_id))
            else {
                return Err(AppError::new(
                    "missing",
                    "Select a trainer and one of its Pokémon in this campaign",
                ));
            };
            if trainer.owner_id != actor || pokemon.owner_id != actor {
                return Err(AppError::new(
                    "ownership",
                    "Only transfer resources between your own characters",
                ));
            }
            frozen_in_battle(&c, &trainer.id)?;
            frozen_in_battle(&c, &pokemon.id)?;
            // Ownership of the pair, revisions, balances and limits.
            let result = match action {
                Action::TransferItem { give, take, .. } => crate::points::apply_item(
                    trainer,
                    pokemon,
                    req,
                    crate::points::ItemChange {
                        give: give.clone(),
                        take: take.clone(),
                    },
                    catalog,
                )?,
                _ => crate::points::apply(trainer, pokemon, req, catalog)?,
            };
            for s in [&result.trainer, &result.pokemon] {
                if s.workflow.as_ref().map(|b| &b.profile) != Some(&c.rules_profile) {
                    return Err(AppError::new(
                        "profile",
                        "Character rules profile must match the campaign",
                    ));
                }
            }
            let description = if matches!(action, Action::TransferItem { .. }) {
                format!("Changed held equipment for {}", result.pokemon.name)
            } else {
                format!(
                    "Distributed {} Training Points from {} to {}: {}",
                    req.amount,
                    result.trainer.name,
                    result.pokemon.name,
                    req.reason.trim()
                )
            };
            c.sheets.insert(result.trainer.id.clone(), result.trainer);
            c.sheets.insert(result.pokemon.id.clone(), result.pokemon);
            description
        }
        Action::ProposeMove {
            move_id,
            sheets,
            reason,
        } => {
            validate_reason(reason)?;
            if move_id.trim().is_empty() || move_id.len() > 200 {
                return Err(AppError::new("validation", "A move request needs an ID"));
            }
            if c.moves.iter().any(|m| m.id == *move_id) {
                return Err(AppError::new("duplicate", "Move request already submitted"));
            }
            if c.moves.len() >= 50 {
                return Err(AppError::new(
                    "limit",
                    "The GM must resolve pending move requests before more are sent",
                ));
            }
            // Moved characters belong to the player who moves them.
            let mut moved = sheets.clone();
            for sheet in &mut moved {
                sheet.owner_id = actor.into();
            }
            check_move(&c, actor, &moved, catalog)?;
            let count = moved.len();
            c.moves.push(CharacterMove {
                id: move_id.clone(),
                actor_id: actor.into(),
                reason: reason.trim().into(),
                sheets: moved,
            });
            format!(
                "Asked the GM to move {count} characters into the campaign: {}",
                reason.trim()
            )
        }
        Action::ResolveMove {
            move_id,
            accept,
            reason,
        } => {
            if !gm {
                return Err(AppError::new(
                    "permission",
                    "Only the GM can accept or reject move requests",
                ));
            }
            validate_reason(reason)?;
            let index = c
                .moves
                .iter()
                .position(|m| m.id == *move_id)
                .ok_or_else(|| AppError::new("missing", "Unknown move request"))?;
            let request = c.moves.remove(index);
            let count = request.sheets.len();
            if *accept {
                // The campaign may have changed since the request was sent.
                check_move(&c, &request.actor_id, &request.sheets, catalog)?;
                for mut sheet in request.sheets {
                    sheet.revision = 1;
                    // Built for other rules: the player reviews it in the
                    // campaign (the legacy-review path), with the GM.
                    if let Some(build) = sheet.workflow.as_mut() {
                        if build.profile != c.rules_profile
                            || build.version != crate::creation::VERSION
                        {
                            build.status = "review".into();
                        }
                    }
                    c.sheets.insert(sheet.id.clone(), sheet);
                }
            }
            format!(
                "GM {} moving {count} characters into the campaign: {}",
                if *accept { "accepted" } else { "rejected" },
                reason.trim()
            )
        }
        Action::GmAdjust { request } => {
            if !gm {
                return Err(AppError::new(
                    "permission",
                    "Only the GM can adjust characters directly",
                ));
            }
            let req = request.as_ref();
            if !crate::creation::GM_ADJUSTMENTS.contains(&req.kind.as_str()) {
                return Err(AppError::new(
                    "validation",
                    "The GM adjusts Training Points, inventory, healing, Will, conditions, Happiness and Loyalty",
                ));
            }
            let old = c
                .sheets
                .get(&req.sheet.id)
                .ok_or_else(|| AppError::new("missing", "Unknown character"))?;
            frozen_in_battle(&c, &old.id)?;
            let trainer = old.trainer_id.as_ref().and_then(|id| c.sheets.get(id));
            // Identity, revisions and the rules; the GM is the approver.
            let mut next =
                crate::creation::apply(Some(old), trainer, req, catalog, Some((&c.id, actor)))?;
            next.workflow
                .as_mut()
                .unwrap()
                .ledger
                .last_mut()
                .unwrap()
                .approval_reason = Some(req.reason.trim().into());
            if next.workflow.as_ref().map(|b| &b.profile) != Some(&c.rules_profile) {
                return Err(AppError::new(
                    "profile",
                    "Character rules profile must match the campaign",
                ));
            }
            catalog.validate(&next)?;
            let description = format!(
                "GM adjusted {} ({}): {}",
                next.name,
                req.kind,
                req.reason.trim()
            );
            c.sheets.insert(next.id.clone(), next);
            description
        }
        Action::BattleConfig {
            automatic_validation,
            reason,
        } => {
            gm_only()?;
            validate_reason(reason)?;
            active(&mut c)?.automatic_validation = *automatic_validation;
            format!(
                "GM set automatic battle rule checks {}: {reason}",
                if *automatic_validation {
                    "ON"
                } else {
                    "OFF (manual adjudication)"
                }
            )
        }
        Action::BattleStats {
            combatant_id,
            stats,
            skills,
            max_hp,
            reason,
        } => {
            gm_only()?;
            validate_reason(reason)?;
            if !(1..=999).contains(max_hp)
                || stats.len() > 30
                || skills.len() > 30
                || stats
                    .iter()
                    .chain(skills.iter())
                    .any(|(k, v)| k.trim().is_empty() || k.len() > 50 || !(0..=999).contains(v))
            {
                return Err(AppError::new(
                    "validation",
                    "Battle overrides require bounded names, 0–999 scores and 1–999 maximum HP",
                ));
            }
            let p = combatant(active(&mut c)?, combatant_id)?;
            p.stat_overrides = stats.clone();
            p.skill_overrides = skills.clone();
            p.max_hp = *max_hp;
            p.hp = p.hp.min(*max_hp);
            format!("GM corrected battle-only stats for {}: {reason}", p.name)
        }
        Action::AbilityTransfer { .. } => {
            return Err(AppError::new(
                "version",
                "Ability transfer requires the current engine",
            ))
        }
        Action::RollbackBattle {
            event_sequence,
            reason,
        } => {
            gm_only()?;
            validate_reason(reason)?;
            if c.battle_undo
                .last()
                .is_some_and(|step| step.event_sequence != *event_sequence)
            {
                return Err(AppError::new(
                    "stale",
                    "The last battle step changed; review it before rolling back",
                ));
            }
            let checkpoint = c
                .battle_undo
                .pop()
                .ok_or_else(|| AppError::new("battle", "No battle step available to roll back"))?;
            if c.battle
                .as_ref()
                .is_none_or(|b| b.id != checkpoint.battle.id)
            {
                return Err(AppError::new(
                    "battle",
                    "Cannot roll back a different encounter",
                ));
            }
            if let Some(inheritance) = checkpoint.ability_inheritance {
                c.ability_inheritance = inheritance;
            }
            c.form_memory = checkpoint.form_memory;
            c.battle = Some(checkpoint.battle);
            c.finished_battles
                .truncate(checkpoint.finished_count as usize);
            for (key, resource) in checkpoint.resources {
                let s = c
                    .sheets
                    .get_mut(&key)
                    .ok_or_else(|| AppError::new("missing", "Missing rollback sheet"))?;
                if s.hp != resource.hp
                    || s.conditions != resource.conditions
                    || s.workflow.as_ref().map(|w| w.will) != resource.will
                {
                    if let (Some(will), Some(build)) = (resource.will, s.workflow.as_mut()) {
                        build.will = will;
                    }
                    s.hp = resource.hp;
                    s.conditions = resource.conditions;
                    s.revision = s
                        .revision
                        .checked_add(1)
                        .ok_or_else(|| AppError::new("limit", "Sheet revision exhausted"))?;
                }
                if let Some(equipment) = resource.equipment {
                    if s.held_items != equipment.held_items
                        || s.stored_items != equipment.stored_items
                        || s.inventory != equipment.inventory
                        || s.medical != equipment.medical
                    {
                        s.held_items = equipment.held_items;
                        s.stored_items = equipment.stored_items;
                        s.inventory = equipment.inventory;
                        s.medical = equipment.medical;
                        s.revision = s
                            .revision
                            .checked_add(1)
                            .ok_or_else(|| AppError::new("limit", "Sheet revision exhausted"))?;
                    }
                }
            }
            format!(
                "GM rolled back battle step #{} ({}): {reason}. Original events and dice retained",
                checkpoint.event_sequence, checkpoint.description
            )
        }
        Action::AssignGm { player_id } => {
            if actor != c.host_id() {
                return Err(AppError::new(
                    "permission",
                    "Only the server can appoint the GM",
                ));
            }
            if player_id.is_empty() || player_id.len() > 100 {
                return Err(AppError::new("validation", "Select a room member"));
            }
            c.host_id = c.host_id().to_string();
            c.gm_id = player_id.clone();
            format!("Server appointed GM: {player_id}. The server continues to validate actions.")
        }
        Action::UpgradeRules => {
            gm_only()?;
            if c.battle.as_ref().is_some_and(|b| b.active) {
                return Err(AppError::new(
                    "battle_locked",
                    "Upgrade rules between battles",
                ));
            }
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
                TARGET_ENGINE,
                TURN_ENGINE,
                PREVIOUS_ENGINE,
                LEGACY_ENGINE,
            ]
            .contains(&c.engine.as_str())
            {
                return Err(AppError::new("version", "Unsupported campaign engine"));
            }
            c.engine = ENGINE.into();
            "GM enabled verified Pokerole 3.0 core rolls; prior battle records preserved".into()
        }
        Action::Initiative { combatant_id } => {
            if !core_engine(&c.engine) {
                return Err(AppError::new(
                    "version",
                    "Upgrade campaign to enable core rolls",
                ));
            }
            validate_roll(1, "Initiative", &dice)?;
            let p = combatant(active(&mut c)?, combatant_id)?.clone();
            crate::teams::ready(&p, c.battle.as_ref().unwrap().round)?;
            if p.initiative_rolled && !gm {
                return Err(AppError::new(
                    "permission",
                    "Only the GM can reroll initiative to break a tie",
                ));
            }
            if !gm && p.owner_id != actor {
                return Err(AppError::new(
                    "permission",
                    "Only roll for your own combatant",
                ));
            }
            let s = crate::rules::effective_sheet(&c, &p)?;
            if s.rank == "Champion" && s.workflow.is_none() {
                return Err(AppError::new(
                    "manual_rule",
                    "Champion modifiers require GM adjudication",
                ));
            }
            let base = crate::rules::score(&s, "Dexterity")?
                + crate::rules::score(&s, "Alert")?
                + if crate::creation::rank(&s.rank).is_some_and(|r| r >= 6) {
                    3
                } else {
                    0
                };
            let item_bonus = crate::combat::items::initiative_bonus(&c, combatant_id);
            let total = base + i32::from(dice[0]) + item_bonus;
            let p_mut = combatant(active(&mut c)?, combatant_id)?;
            p_mut.initiative = total;
            p_mut.initiative_rolled = true;
            if item_bonus == 0 {
                format!("{} initiative: Dexterity + Alert ({base}) + {} = {total}; ties use base score, then GM reroll", p.name, dice[0])
            } else {
                format!("{} initiative: Dexterity + Alert ({base}) + {} + held-item bonus {item_bonus} = {total}; ties use base score, then GM reroll", p.name, dice[0])
            }
        }
        Action::Accuracy {
            combatant_id,
            target_id,
            move_name,
            pool_modifier,
            success_modifier,
            reason,
        } => {
            if let Some(target) = target_id {
                combatant(active(&mut c)?, target)?;
            }
            if combatant(active(&mut c)?, combatant_id)?
                .pending_damage
                .is_some()
            {
                return Err(AppError::new(
                    "battle",
                    "Resolve or cancel the pending damage first",
                ));
            }
            let sequence = c
                .revision
                .checked_add(1)
                .ok_or_else(|| AppError::new("limit", "Revision exhausted"))?;
            if !(-20..=20).contains(success_modifier) {
                return Err(AppError::new(
                    "validation",
                    "Success modifier must be between -20 and 20",
                ));
            }
            if !gm && (*pool_modifier != 0 || *success_modifier != 0) {
                return Err(AppError::new(
                    "permission",
                    "Only the GM can adjust core roll modifiers",
                ));
            }
            let (count, m) =
                crate::rules::accuracy(&c, combatant_id, move_name, *pool_modifier, catalog)?;
            validate_roll(count, reason, &dice)?;
            let p_snapshot = combatant(active(&mut c)?, combatant_id)?.clone();
            let sheet = crate::rules::effective_sheet(&c, &p_snapshot)?;
            let attribute = m["Accuracy1"].as_str().unwrap_or_default();
            let pain_exempt = attribute.split('/').any(|a| a.trim() == "Vitality")
                && crate::rules::score(&sheet, "Vitality")?
                    == crate::rules::score(&sheet, attribute)?;
            let p = combatant(active(&mut c)?, combatant_id)?;
            if !gm && p.owner_id != actor {
                return Err(AppError::new(
                    "permission",
                    "Only roll for your own combatant",
                ));
            }
            let required = p.actions + 1;
            let pain = if pain_exempt {
                0
            } else {
                crate::rules::pain(p.hp, p.max_hp)
            };
            let low = m["Attributes"]["AccuracyReduction"]
                .as_i64()
                .unwrap_or(0)
                .min(0) as i32;
            let raw = crate::rules::successes(&dice);
            let net = (raw - pain + low + success_modifier).max(0);
            let critical_margin = if m["Attributes"]["HighCritical"].as_bool() == Some(true) {
                2
            } else {
                3
            };
            let outcome = if net >= required as i32 + critical_margin {
                if m["Category"].as_str() == Some("Support") {
                    "exceptional accuracy (support move; no damage bonus)"
                } else {
                    "critical hit (+2 damage dice before other effects)"
                }
            } else if net >= required as i32 {
                "accuracy succeeded; resolve reactions before damage"
            } else if required as i32 - net >= 3 {
                "critical failure; GM determines consequences"
            } else {
                "accuracy failed"
            };
            p.actions += 1;
            if net >= required as i32 && m["Category"].as_str() != Some("Support") {
                p.pending_damage = target_id.as_ref().map(|target| PendingDamage {
                    sequence,
                    target_id: target.clone(),
                    move_name: move_name.clone(),
                    critical: net >= required as i32 + critical_margin,
                });
            }
            if !p.used_moves.contains(move_name) {
                p.used_moves.push(move_name.clone());
            }
            format!("{} — {}: {count} dice ({pool_modifier:+} GM pool); {raw} raw successes − {pain} pain {low:+} low accuracy {success_modifier:+} GM successes = {net}; requires {required}: {outcome}. {reason}", p.name, move_name)
        }
        Action::Damage {
            combatant_id,
            sequence,
            pool_modifier,
            success_modifier,
            damage_modifier,
            reason,
        } => {
            if !gm && (*pool_modifier != 0 || *success_modifier != 0 || *damage_modifier != 0) {
                return Err(AppError::new(
                    "permission",
                    "Only the GM can adjust damage modifiers",
                ));
            }
            if !(-20..=20).contains(success_modifier) || !(-20..=20).contains(damage_modifier) {
                return Err(AppError::new(
                    "validation",
                    "Success modifier must be between -20 and 20",
                ));
            }
            let p = combatant(active(&mut c)?, combatant_id)?.clone();
            if !gm && p.owner_id != actor {
                return Err(AppError::new("permission", "Only resolve your own attack"));
            }
            let pending = crate::rules::pending(&c, combatant_id, *sequence)?.clone();
            let result =
                crate::rules::damage_pool(&c, combatant_id, *sequence, *pool_modifier, catalog)?;
            validate_roll(result.dice, reason, &dice)?;
            let raw = crate::rules::successes(&dice);
            let net = (raw - result.pain + success_modifier).max(0);
            let damage = if result.immune {
                0
            } else {
                (net.max(1)
                    + if result.effectiveness > 0 && net == 0 {
                        0
                    } else {
                        result.effectiveness
                    }
                    + damage_modifier)
                    .max(0)
            };
            let target = combatant(active(&mut c)?, &pending.target_id)?;
            let before = target.hp;
            target.hp = (target.hp - damage).max(0);
            let target_name = target.name.clone();
            let after = target.hp;
            combatant(active(&mut c)?, combatant_id)?.pending_damage = None;
            format!("{} — {} damage to {}: {} dice (attribute {} + power {} − defense {}, STAB +{}, critical +{}, GM pool {pool_modifier:+}); {raw} successes − {} pain {success_modifier:+} GM successes = {net}; type {:+}, immune {}, GM damage {damage_modifier:+}; {} damage, HP {before} → {after}. Added effects, abilities, shields and lethal wounds require GM adjudication. {reason}", p.name, pending.move_name, target_name, result.dice, result.attribute, result.power, result.defense, result.stab, result.critical, result.pain, result.effectiveness, result.immune, damage)
        }
        Action::CancelDamage {
            combatant_id,
            sequence,
            reason,
        } => {
            gm_only()?;
            validate_roll(0, reason, &dice)?;
            crate::rules::pending(&c, combatant_id, *sequence)?;
            let p = combatant(active(&mut c)?, combatant_id)?;
            p.pending_damage = None;
            format!("{} pending damage cancelled: {reason}", p.name)
        }
        Action::Sync { sheets } => {
            if sheets
                .iter()
                .map(|s| &s.sheet.id)
                .collect::<std::collections::BTreeSet<_>>()
                .len()
                != sheets.len()
            {
                return Err(AppError::new("duplicate", "Submit each sheet once"));
            }
            if sheets.len() > 100 {
                return Err(AppError::new("limit", "Submit at most 100 sheets"));
            }
            for submitted in sheets {
                let s = &submitted.sheet;
                if s.owner_id != actor
                    || submitted
                        .baseline
                        .as_ref()
                        .is_some_and(|b| b.id != s.id || b.owner_id != actor)
                {
                    return Err(AppError::new(
                        "ownership",
                        "Cannot submit another player's sheet",
                    ));
                }
                if c.battle
                    .as_ref()
                    .is_some_and(|b| b.active && b.combatants.iter().any(|p| p.sheet_id == s.id))
                {
                    return Err(AppError::new(
                        "battle_locked",
                        "Participating sheets are frozen until battle ends",
                    ));
                }
                let mut merged = if let Some(remote) = c.sheets.get(&s.id) {
                    if remote.owner_id != actor {
                        return Err(AppError::new(
                            "ownership",
                            "Sheet ID belongs to another player",
                        ));
                    }
                    let base = submitted.baseline.as_ref().ok_or_else(|| {
                        AppError::new(
                            "conflict",
                            "Existing sheet requires its synchronization baseline",
                        )
                    })?;
                    sync::merge(base, s, remote, &submitted.resolutions)?
                } else {
                    // Synchronization only brings final changes to characters
                    // already in the campaign; new ones are moved, and the GM
                    // accepts them.
                    return Err(AppError::new(
                        "use_move",
                        "This character is not in the campaign yet; use Move to campaign",
                    ));
                };
                merged.revision = c.sheets.get(&s.id).map_or(1, |s| s.revision + 1);
                catalog.validate(&merged)?;
                c.sheets.insert(merged.id.clone(), merged);
            }
            for s in c.sheets.values().filter(|s| s.kind == "pokemon") {
                if !c.sheets.values().any(|t| {
                    Some(&t.id) == s.trainer_id.as_ref()
                        && t.kind == "trainer"
                        && t.owner_id == s.owner_id
                }) {
                    return Err(AppError::new(
                        "validation",
                        "Submit the Pokémon's trainer together with its squad",
                    ));
                }
            }
            for submitted in sheets {
                let merged = &c.sheets[&submitted.sheet.id];
                if core_engine(&c.engine) && merged.workflow.is_none() {
                    return Err(AppError::new(
                        "review_required",
                        "Unversioned characters need guided creation or GM review",
                    ));
                }
                let trainer = merged.trainer_id.as_ref().and_then(|id| c.sheets.get(id));
                if !crate::points::has_transfers(c.sheets.values()) {
                    crate::creation::verify_sync(
                        current.sheets.get(&merged.id),
                        merged,
                        trainer,
                        catalog,
                    )?;
                }
                if merged
                    .workflow
                    .as_ref()
                    .is_some_and(|b| b.profile != c.rules_profile)
                {
                    return Err(AppError::new(
                        "profile",
                        "Character and campaign rules profiles differ; request a reviewed rebuild",
                    ));
                }
            }
            if crate::points::has_transfers(c.sheets.values()) {
                crate::points::verify_batch(
                    &current.sheets,
                    &c.sheets,
                    &sheets
                        .iter()
                        .map(|s| s.sheet.id.clone())
                        .collect::<Vec<_>>(),
                    catalog,
                )?;
            }
            format!("Synchronized {} sheets", sheets.len())
        }
        Action::StartBattle {
            sheet_ids, sides, ..
        } => {
            gm_only()?;
            if c.battle.as_ref().is_some_and(|b| b.active) {
                return Err(AppError::new("battle", "End the current battle first"));
            }
            if sheet_ids.is_empty() || sheet_ids.len() > 32 {
                return Err(AppError::new("validation", "Choose 1–32 combatants"));
            }
            let mut combatants = vec![];
            for key in sheet_ids {
                if combatants.iter().any(|p: &Combatant| p.sheet_id == *key) {
                    return Err(AppError::new("validation", "Duplicate combatant"));
                }
                let s = c
                    .sheets
                    .get(key)
                    .filter(|s| !s.archived)
                    .ok_or_else(|| AppError::new("missing", "Unknown or archived combatant"))?;
                if core_engine(&c.engine)
                    && s.workflow.as_ref().is_none_or(|b| {
                        !["strict", "exception"].contains(&b.status.as_str())
                            || b.profile != c.rules_profile
                    })
                {
                    return Err(AppError::new(
                        "review_required",
                        "Review this character and match the campaign rules profile before battle",
                    ));
                }
                combatants.push(Combatant {
                    runtime: Default::default(),
                    deployed: true,
                    field_slot: None,
                    available_round: 0,
                    id: id(),
                    sheet_id: s.id.clone(),
                    owner_id: s.owner_id.clone(),
                    name: s.name.clone(),
                    side: sides.get(key).cloned().unwrap_or_else(|| "Players".into()),
                    hp: s.hp,
                    max_hp: s.max_hp,
                    conditions: s.conditions.clone(),
                    actions: 0,
                    reactions: 0,
                    initiative: 0,
                    used_moves: vec![],
                    initiative_rolled: false,
                    stat_overrides: Default::default(),
                    skill_overrides: Default::default(),
                    pending_damage: None,
                    rules_profile: s
                        .workflow
                        .as_ref()
                        .map_or_else(RulesProfile::default, |b| b.profile.clone()),
                    selected_ability: s.ability.clone(),
                });
            }
            c.battle = Some(Battle {
                flow: None,
                slots_per_side: 0,
                trainer_switches: Default::default(),
                trainer_actions: Default::default(),
                id: id(),
                active: true,
                round: 1,
                phase: "GM declaration".into(),
                combatants,
                automatic_validation: core_engine(&c.engine),
            });
            format!(
                "Battle started with engine {}; roll initiative before taking turns",
                c.engine
            )
        }
        Action::NextRound => {
            gm_only()?;
            let b = active(&mut c)?;
            if b.combatants.iter().any(|p| p.pending_damage.is_some()) {
                return Err(AppError::new(
                    "battle",
                    "Resolve or cancel pending damage before the next round",
                ));
            }
            b.round = b
                .round
                .checked_add(1)
                .ok_or_else(|| AppError::new("limit", "Round limit reached"))?;
            for p in &mut b.combatants {
                p.actions = 0;
                p.reactions = 0;
                p.used_moves.clear();
                p.pending_damage = None;
            }
            b.trainer_switches.clear();
            b.trainer_actions.clear();
            format!("Round {} started; GM resolves duration effects", b.round)
        }
        Action::SetPhase { phase } => {
            gm_only()?;
            if phase.trim().is_empty() || phase.len() > 100 {
                return Err(AppError::new("validation", "Enter a short phase name"));
            }
            active(&mut c)?.phase = phase.clone();
            format!("Phase: {phase}")
        }
        Action::EndBattle => {
            gm_only()?;
            if active(&mut c)?
                .combatants
                .iter()
                .any(|p| p.pending_damage.is_some())
            {
                return Err(AppError::new(
                    "battle",
                    "Resolve or cancel pending damage before ending battle",
                ));
            }
            let b = active(&mut c)?;
            b.active = false;
            let finished = b.clone();
            let combatants = b.combatants.clone();
            c.finished_battles.push(finished);
            for p in combatants {
                if let Some(s) = c.sheets.get_mut(&p.sheet_id) {
                    s.hp = p.hp.clamp(0, s.max_hp);
                    s.conditions = p.conditions;
                    s.revision += 1;
                }
            }
            "Battle ended; HP and conditions persisted to campaign sheets".into()
        }
        Action::Roll {
            combatant_id,
            dice: count,
            reason,
            use_action,
        } => {
            validate_roll(*count, reason, &dice)?;
            let b = active(&mut c)?;
            let automatic = b.automatic_validation;
            let round = b.round;
            let p = combatant(b, combatant_id)?;
            crate::teams::ready(p, round)?;
            if !gm && p.owner_id != actor {
                return Err(AppError::new(
                    "permission",
                    "You can only roll for your own combatant",
                ));
            }
            if *use_action {
                check_action(p, automatic)?;
                p.actions = p
                    .actions
                    .checked_add(1)
                    .ok_or_else(|| AppError::new("limit", "Action counter exhausted"))?;
            }
            format!(
                "{} rolled {} dice: {} (GM determines successes and legality)",
                p.name, count, reason
            )
        }
        Action::Resolve {
            combatant_id,
            target_id,
            move_name,
            dice: count,
            hp_delta,
            condition,
            use_action,
            reason,
        } => {
            gm_only()?;
            if move_name.len() > 200 {
                return Err(AppError::new(
                    "validation",
                    "Move name exceeds 200 characters",
                ));
            }
            validate_roll(*count, reason, &dice)?;
            let b = active(&mut c)?;
            let source = b
                .combatants
                .iter()
                .find(|p| p.id == *combatant_id)
                .ok_or_else(|| AppError::new("missing", "Unknown acting combatant"))?
                .clone();
            crate::teams::ready(&source, b.round)?;
            let automatic = b.automatic_validation;
            if automatic && !move_name.is_empty() {
                let sheet = c
                    .sheets
                    .get(&source.sheet_id)
                    .ok_or_else(|| AppError::new("missing", "Missing source sheet"))?;
                if !sheet.moves.contains(move_name) {
                    return Err(AppError::new(
                        "validation",
                        "Acting Pokémon has not learned this move",
                    ));
                }
            }
            let b = active(&mut c)?;
            if *use_action {
                let round = b.round;
                let p = combatant(b, combatant_id)?;
                crate::teams::ready(p, round)?;
                check_action(p, automatic)?;
                if automatic && !move_name.is_empty() && p.used_moves.contains(move_name) {
                    return Err(AppError::new("battle", "Move already used this round"));
                }
                p.actions = p
                    .actions
                    .checked_add(1)
                    .ok_or_else(|| AppError::new("limit", "Action counter exhausted"))?;
                if !move_name.is_empty() && !p.used_moves.contains(move_name) {
                    p.used_moves.push(move_name.clone());
                }
            }
            let target = combatant(b, target_id)?;
            target.hp = target.hp.saturating_add(*hp_delta).clamp(0, target.max_hp);
            if let Some(condition) = condition {
                if condition.len() > 100 {
                    return Err(AppError::new("validation", "Condition name too long"));
                }
                if !condition.trim().is_empty() && !target.conditions.contains(condition) {
                    target.conditions.push(condition.clone());
                }
            }
            format!(
                "GM resolved {} → {}: {}; HP {:+}; {}",
                source.name, target.name, move_name, hp_delta, reason
            )
        }
        Action::Override {
            combatant_id,
            hp,
            conditions,
            actions,
            reactions,
            initiative,
            reason,
        } => {
            gm_only()?;
            if reason.trim().is_empty()
                || reason.len() > 1000
                || conditions.len() > 30
                || conditions.iter().any(|s| s.len() > 100)
                || *actions > 1000
                || *reactions > 1000
            {
                return Err(AppError::new(
                    "validation",
                    "Override requires a reason and bounded counters/conditions",
                ));
            }
            let p = combatant(active(&mut c)?, combatant_id)?;
            if *hp < 0 || *hp > p.max_hp {
                return Err(AppError::new("validation", "HP outside combatant bounds"));
            }
            p.hp = *hp;
            p.conditions = conditions.clone();
            p.actions = *actions;
            p.reactions = *reactions;
            p.initiative = *initiative;
            format!("GM override for {}: {}", p.name, reason)
        }
        Action::Reward {
            sheet_id,
            xp,
            reason,
        } => {
            gm_only()?;
            if *xp <= 0 || reason.trim().is_empty() || reason.len() > 1000 {
                return Err(AppError::new(
                    "validation",
                    "Reward needs positive Training Points and a reason",
                ));
            }
            if c.battle.as_ref().is_some_and(|b| b.active) {
                return Err(AppError::new("battle_locked", "Issue rewards after battle"));
            }
            if !c
                .sheets
                .get(sheet_id)
                .is_some_and(|s| s.kind == "trainer" && !s.archived && s.workflow.is_some())
            {
                return Err(AppError::new(
                    "validation",
                    "Award Training Points to a reviewed trainer pool",
                ));
            }
            if let Some(s) = c.sheets.get(sheet_id).filter(|s| s.workflow.is_some()) {
                let req = WorkflowRequest {
                    operation_id: id(),
                    expected_revision: s.revision,
                    trainer_revision: s
                        .trainer_id
                        .as_ref()
                        .and_then(|id| c.sheets.get(id))
                        .map(|t| t.revision),
                    rules_version: crate::creation::VERSION,
                    catalog_hash: catalog.hash.clone(),
                    kind: "award".into(),
                    sheet: s.clone(),
                    move_name: String::new(),
                    replacement: String::new(),
                    method: String::new(),
                    target_species: String::new(),
                    amount: *xp,
                    reason: reason.clone(),
                };
                let next = crate::creation::apply(
                    Some(s),
                    s.trainer_id.as_ref().and_then(|id| c.sheets.get(id)),
                    &req,
                    catalog,
                    Some((&c.id, actor)),
                )?;
                let name = next.name.clone();
                c.sheets.insert(next.id.clone(), next);
                format!("Awarded {xp} Training Points to {name}: {reason}")
            } else {
                unreachable!("Reviewed trainer pool checked above")
            }
        }
    };
    // Rollback restores battle/resources and campaign ability inheritance, never identities, receipts or event history.
    if matches!(
        action,
        Action::StartBattle { .. }
            | Action::StartTeamBattle { .. }
            | Action::Sync { .. }
            | Action::CommitWorkflow { .. }
            | Action::EditSheet { .. }
            | Action::TransferItem { .. }
            | Action::ReorderSquad { .. }
            | Action::TransferPoints { .. }
            | Action::GmAdjust { .. }
            | Action::ResolveMove { .. }
            | Action::Reward { .. }
            | Action::UpgradeRules
            | Action::ApproveWorkflow { .. }
            | Action::SetRulesProfile { .. }
    ) {
        c.battle_undo.clear();
    } else if !matches!(
        action,
        Action::RollbackBattle { .. } | Action::AssignGm { .. }
    ) {
        if let Some(b) = current.battle.as_ref().filter(|b| b.active) {
            let resources = crate::combat::items::resource_sheets(current, &c)
                .into_iter()
                .filter_map(|sheet_id| {
                    current.sheets.get(&sheet_id).map(|s| {
                        (
                            s.id.clone(),
                            BattleResources {
                                equipment: crate::combat::items::enabled(current)
                                    .then(|| crate::combat::items::EquipmentResources::snapshot(s)),
                                will: s.workflow.as_ref().map(|w| w.will),
                                hp: s.hp,
                                conditions: s.conditions.clone(),
                            },
                        )
                    })
                })
                .collect();
            c.battle_undo.push(BattleCheckpoint {
                event_sequence: current
                    .revision
                    .checked_add(1)
                    .ok_or_else(|| AppError::new("limit", "Revision exhausted"))?,
                description: description.clone(),
                battle: b.clone(),
                form_memory: current.form_memory.clone(),
                ability_inheritance: Some(current.ability_inheritance.clone()),
                resources,
                finished_count: current.finished_battles.len() as u32,
            });
            if c.battle_undo.len() > 20 {
                c.battle_undo.remove(0);
            }
        }
    }
    Ok((c, description))
}
/// Checks characters moving into the campaign for `actor`: new, distinct
/// IDs (not in the campaign nor in another pending request), each Pokémon
/// with its trainer (in the request, or the actor's own already in the
/// campaign), and every sheet valid for the catalog.
fn check_move(c: &Campaign, actor: &str, sheets: &[Sheet], catalog: &Catalog) -> Result<()> {
    if sheets.is_empty() || sheets.len() > 100 {
        return Err(AppError::new("limit", "Move 1 to 100 characters at a time"));
    }
    let mut ids = std::collections::BTreeSet::new();
    for sheet in sheets {
        if sheet.id.trim().is_empty() || sheet.id.len() > 200 || !ids.insert(sheet.id.as_str()) {
            return Err(AppError::new(
                "validation",
                "Each moved character needs its own ID",
            ));
        }
        if !["trainer", "pokemon"].contains(&sheet.kind.as_str()) {
            return Err(AppError::new(
                "validation",
                "Move trainers and Pokémon only",
            ));
        }
        if c.sheets.contains_key(&sheet.id)
            || c.moves
                .iter()
                .any(|m| m.sheets.iter().any(|s| s.id == sheet.id))
        {
            return Err(AppError::new(
                "duplicate",
                format!(
                    "{} is already in this campaign or waiting to join it",
                    sheet.name
                ),
            ));
        }
    }
    for sheet in sheets.iter().filter(|s| s.kind == "pokemon") {
        let trainer_id = sheet.trainer_id.as_deref().unwrap_or_default();
        let with_trainer = sheets
            .iter()
            .any(|t| t.id == trainer_id && t.kind == "trainer")
            || c.sheets
                .get(trainer_id)
                .is_some_and(|t| t.kind == "trainer" && t.owner_id == actor && !t.archived);
        if !with_trainer {
            return Err(AppError::new(
                "validation",
                format!("Move {} with its trainer", sheet.name),
            ));
        }
    }
    for sheet in sheets {
        catalog.validate(sheet)?;
    }
    Ok(())
}
/// Characters fighting in an active battle change only through the battle.
fn frozen_in_battle(c: &Campaign, sheet_id: &str) -> Result<()> {
    if c.battle
        .as_ref()
        .is_some_and(|b| b.active && b.combatants.iter().any(|p| p.sheet_id == sheet_id))
    {
        return Err(AppError::new(
            "battle_locked",
            "This character is in an active battle; change it after the battle",
        ));
    }
    Ok(())
}
fn validate_reason(reason: &str) -> Result<()> {
    if reason.trim().is_empty() || reason.len() > 1000 {
        Err(AppError::new(
            "validation",
            "Provide a reason of at most 1000 characters",
        ))
    } else {
        Ok(())
    }
}
fn check_action(p: &Combatant, automatic: bool) -> Result<()> {
    if p.actions >= 1000 {
        return Err(AppError::new("limit", "Action counter limit reached"));
    }
    if automatic && (p.hp == 0 || p.actions >= 5) {
        return Err(AppError::new(
            "battle",
            "Combatant is fainted or has used all five actions",
        ));
    }
    Ok(())
}
fn active(c: &mut Campaign) -> Result<&mut Battle> {
    c.battle
        .as_mut()
        .filter(|b| b.active)
        .ok_or_else(|| AppError::new("battle", "No active battle"))
}
fn combatant<'a>(b: &'a mut Battle, key: &str) -> Result<&'a mut Combatant> {
    b.combatants
        .iter_mut()
        .find(|p| p.id == key && p.deployed)
        .ok_or_else(|| AppError::new("missing", "Unknown combatant"))
}
fn validate_roll(count: u32, reason: &str, dice: &[u8]) -> Result<()> {
    if count > 100
        || reason.trim().is_empty()
        || reason.len() > 1000
        || dice.len() != count as usize
        || dice.iter().any(|d| !(1..=6).contains(d))
    {
        return Err(AppError::new("validation", "Enter a reason and 0–100 dice"));
    }
    Ok(())
}
