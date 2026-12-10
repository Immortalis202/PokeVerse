use super::targeting_tests::{damage_command, pass, roll};
use super::*;
use pokeverse_core::combat::{completion, decoys, special};

pub(super) fn p<'a>(c: &'a Campaign, id: &str) -> &'a Combatant {
    c.battle
        .as_ref()
        .unwrap()
        .combatants
        .iter()
        .find(|p| p.id == id)
        .unwrap()
}
pub(super) fn pm<'a>(c: &'a mut Campaign, id: &str) -> &'a mut Combatant {
    c.battle
        .as_mut()
        .unwrap()
        .combatants
        .iter_mut()
        .find(|p| p.id == id)
        .unwrap()
}
pub(super) fn setup(name: &str) -> (Campaign, String, String) {
    let (mut c, a, t) = special_tests::setup(name);
    c.engine = ENGINE.into();
    for p in &mut c.battle.as_mut().unwrap().combatants {
        p.hp = 100;
        p.max_hp = 100;
    }
    let f = c.battle.as_mut().unwrap().flow.as_mut().unwrap();
    f.completion = Box::new(completion::initial(ENGINE));
    f.reviewed_rules = true;
    f.interaction_rules = true;
    let sid = p(&c, &t).sheet_id.clone();
    c.sheets.get_mut(&sid).unwrap().species_id = Some(
        catalog().find("species", "Name", "Shuckle").unwrap()["AppId"]
            .as_str()
            .unwrap()
            .into(),
    );
    let round = c.battle.as_ref().unwrap().round;
    let entered = c
        .battle
        .as_ref()
        .unwrap()
        .combatants
        .iter()
        .filter(|p| p.deployed)
        .map(|p| (p.id.clone(), round))
        .collect();
    c.battle
        .as_mut()
        .unwrap()
        .flow
        .as_mut()
        .unwrap()
        .completion
        .entered = entered;
    (c, a, t)
}
pub(super) fn q(c: &Campaign) -> pokeverse_core::combat::QueuedAction {
    c.battle.as_ref().unwrap().flow.as_ref().unwrap().queue[0].clone()
}
pub(super) fn cmd(c: &Campaign) -> Action {
    Action::ResolveEffect {
        sequence: q(c).sequence,
        reason: "Complete source-reviewed move".into(),
    }
}
pub(super) fn pending(c: &Campaign, a: &str, t: &str, name: &str) -> Campaign {
    let action = Action::Accuracy {
        combatant_id: a.into(),
        target_id: Some(t.into()),
        move_name: name.into(),
        pool_modifier: 0,
        success_modifier: 0,
        reason: "Owner move accuracy".into(),
    };
    let mut c = roll(c, &p(c, a).owner_id, &action, 6);
    if c.battle.as_ref().unwrap().flow.as_ref().unwrap().window {
        c = pass(&c);
    }
    if catalog().find("moves", "Name", name).unwrap()["Category"] != "Support" {
        c = roll(&c, "gm", &damage_command(&c), 1);
    }
    c
}
pub(super) fn resolve(c: &Campaign) -> Campaign {
    roll(c, "gm", &cmd(c), 6)
}
pub(super) fn turn(c: &mut Campaign, a: &str, name: &str) {
    let sid = p(c, a).sheet_id.clone();
    c.sheets.get_mut(&sid).unwrap().moves.push(name.into());
    pm(c, a).used_moves.clear();
    pm(c, a).actions = 0;
    let f = c.battle.as_mut().unwrap().flow.as_mut().unwrap();
    f.queue.clear();
    f.window = false;
    f.order = vec![a.into()];
    f.started = true;
    f.cursor = 0;
    f.turn += 1;
}
pub(super) fn reserve(c: &mut Campaign, id_: &str) -> String {
    let mut new = p(c, id_).clone();
    let mut s = c.sheets[&new.sheet_id].clone();
    s.id = id();
    s.trainer_id = Some("move-trainer".into());
    c.sheets.get_mut(&new.sheet_id).unwrap().trainer_id = s.trainer_id.clone();
    new.sheet_id = s.id.clone();
    new.id = id();
    new.deployed = false;
    new.field_slot = None;
    c.sheets.insert(s.id.clone(), s);
    let key = new.id.clone();
    let b = c.battle.as_mut().unwrap();
    b.slots_per_side = 1;
    b.combatants.push(new);
    key
}

#[test]
fn completion_a03_all_seven_traps_use_public_effect_commands_and_reject_bad_authority() {
    for name in [
        "Anchor Shot",
        "Block",
        "Jaw Lock",
        "Mean Look",
        "Snap Trap",
        "Spirit Shackle",
        "Thousand Waves",
    ] {
        let (c, a, t) = setup(name);
        let c = pending(&c, &a, &t, name);
        assert_eq!(rules::dice_count(&c, &cmd(&c), &catalog()).unwrap(), 0);
        assert!(battle::transition(&c, "intruder", &cmd(&c), vec![], &catalog()).is_err());
        assert!(battle::transition(&c, "gm", &cmd(&c), vec![6], &catalog()).is_err());
        let hp = p(&c, &t).hp;
        let sheets = serde_json::to_value(&c.sheets).unwrap();
        let c = resolve(&c);
        assert!(completion::blocked(&c, &t), "{name}");
        assert_eq!(completion::blocked(&c, &a), name == "Jaw Lock", "{name}");
        assert_eq!(p(&c, &t).hp, hp);
        assert_eq!(serde_json::to_value(&c.sheets).unwrap(), sheets);
        assert!(
            !c.battle
                .as_ref()
                .unwrap()
                .flow
                .as_ref()
                .unwrap()
                .special
                .effects
                .iter()
                .any(|e| e.name == "Snap Trap"),
            "no invented ongoing tick"
        );
    }
}
#[test]
fn completion_a03_switch_and_forced_switch_are_blocked_with_explicit_gm_override() {
    let (mut c, a, t) = setup("Block");
    let incoming = reserve(&mut c, &t);
    let mut c = resolve(&pending(&c, &a, &t, "Block"));
    let before = serde_json::to_value(&c).unwrap();
    let action = Action::SwitchPokemon {
        outgoing_id: t.clone(),
        incoming_id: incoming.clone(),
        gm_override: false,
        reason: "Attempt recall".into(),
    };
    assert!(battle::transition(&c, "gm", &action, vec![], &catalog()).is_err());
    assert_eq!(serde_json::to_value(&c).unwrap(), before);
    c.battle
        .as_mut()
        .unwrap()
        .flow
        .as_mut()
        .unwrap()
        .tactics
        .enabled = true;
    turn(&mut c, &a, "Roar");
    let c = resolve(&pending(&c, &a, &t, "Roar"));
    assert!(
        c.battle
            .as_ref()
            .unwrap()
            .flow
            .as_ref()
            .unwrap()
            .tactics
            .switches
            .is_empty(),
        "Blocking stops forced Switcher effects"
    );
    let action = Action::SwitchPokemon {
        outgoing_id: t.clone(),
        incoming_id: incoming.clone(),
        gm_override: true,
        reason: "Explicit GM escape ruling".into(),
    };
    let done = decision(&c, "gm", action);
    assert!(!p(&done, &t).deployed);
    assert!(p(&done, &incoming).deployed);
}
#[test]
fn completion_a03_run_away_shields_decoys_and_type_immunity() {
    for name in ["Block", "Anchor Shot"] {
        let (mut c, a, t) = setup(name);
        pm(&mut c, &t).selected_ability = "Run Away".into();
        let c = resolve(&pending(&c, &a, &t, name));
        assert!(!completion::blocked(&c, &t));
        for shield in [false, true] {
            let (c, a, t) = setup(name);
            let mut c = pending(&c, &a, &t, name);
            let round = c.battle.as_ref().unwrap().round;
            let f = c.battle.as_mut().unwrap().flow.as_mut().unwrap();
            if shield {
                f.special.shields.insert(
                    t.clone(),
                    special::Shield {
                        name: "Protect".into(),
                        source: t.clone(),
                        round,
                        armed_turn: 0,
                        available: true,
                    },
                );
            } else {
                f.decoys.enabled = true;
                f.decoys.active.insert(
                    t.clone(),
                    decoys::Decoy {
                        hp: 5,
                        defenses: [2, 2],
                        source: t.clone(),
                        move_name: "Substitute".into(),
                    },
                );
            }
            assert!(!completion::blocked(&resolve(&c), &t));
        }
    }
    let (mut c, a, t) = setup("Block");
    let sid = p(&c, &t).sheet_id.clone();
    c.sheets.get_mut(&sid).unwrap().species_id = Some(
        catalog().find("species", "Name", "Gengar").unwrap()["AppId"]
            .as_str()
            .unwrap()
            .into(),
    );
    assert!(
        completion::blocked(&resolve(&pending(&c, &a, &t, "Block")), &t),
        "no imported blanket Ghost trapping immunity"
    );
    let (mut c, a, t) = setup("Thousand Waves");
    pm(&mut c, &t).selected_ability = "Levitate".into();
    let c = resolve(&pending(&c, &a, &t, "Thousand Waves"));
    assert!(!completion::blocked(&c, &t));
}
#[test]
fn completion_a03_source_departure_jaw_pair_release_save_and_rollback() {
    for name in ["Mean Look", "Jaw Lock"] {
        let (c, a, t) = setup(name);
        let c = pending(&c, &a, &t, name);
        let before = serde_json::to_value(&c.battle).unwrap();
        let c = resolve(&c);
        let c: Campaign = serde_json::from_value(serde_json::to_value(&c).unwrap()).unwrap();
        assert!(completion::blocked(&c, &t));
        let restored = decision(
            &c,
            "gm",
            Action::RollbackBattle {
                event_sequence: c.battle_undo.last().unwrap().event_sequence,
                reason: "Undo trap".into(),
            },
        );
        assert_eq!(serde_json::to_value(&restored.battle).unwrap(), before);
        let mut departed = c.clone();
        pm(&mut departed, &a).deployed = false;
        special::lifecycle(&c, &mut departed, &catalog()).unwrap();
        assert_eq!(completion::blocked(&departed, &t), name != "Jaw Lock");
        let mut fainted = c.clone();
        pm(&mut fainted, &a).hp = 0;
        special::lifecycle(&c, &mut fainted, &catalog()).unwrap();
        assert_eq!(completion::blocked(&fainted, &t), name != "Jaw Lock");
    }
}
#[test]
fn completion_a03_area_recipients_reflection_and_historical_adoption() {
    let (mut c, a, t) = setup("Thousand Waves");
    let mut third = p(&c, &t).clone();
    third.id = id();
    third.selected_ability = "Run Away".into();
    let u = third.id.clone();
    c.battle.as_mut().unwrap().combatants.push(third);
    c.battle
        .as_mut()
        .unwrap()
        .flow
        .as_mut()
        .unwrap()
        .tactics
        .enabled = true;
    let action = targeting_tests::attack(&a, vec![t.clone(), u.clone()], "Thousand Waves");
    let mut c = roll(&c, "gm", &action, 6);
    c = pass(&pass(&c));
    for _ in 0..2 {
        c = roll(&c, "gm", &damage_command(&c), 1);
        c = resolve(&c);
    }
    assert!(completion::blocked(&c, &t));
    assert!(!completion::blocked(&c, &u));
    let (mut c, a, t) = setup("Mean Look");
    pm(&mut c, &t).selected_ability = "Magic Bounce".into();
    c.battle
        .as_mut()
        .unwrap()
        .flow
        .as_mut()
        .unwrap()
        .tactics
        .enabled = true;
    let c = resolve(&pending(&c, &a, &t, "Mean Look"));
    assert!(completion::blocked(&c, &a));
    assert!(!completion::blocked(&c, &t));
    let (mut c, a, t) = setup("Block");
    c.battle
        .as_mut()
        .unwrap()
        .flow
        .as_mut()
        .unwrap()
        .completion
        .blocks
        .clear();
    let c = pending(&c, &a, &t, "Block");
    assert_eq!(
        battle::transition(&c, "gm", &cmd(&c), vec![], &catalog())
            .unwrap_err()
            .code,
        "manual_rule"
    );
    let mut data = serde_json::to_value(&c).unwrap();
    data["battle"]["flow"]
        .as_object_mut()
        .unwrap()
        .remove("completion");
    let old: Campaign = serde_json::from_value(data).unwrap();
    assert!(old
        .battle
        .unwrap()
        .flow
        .unwrap()
        .completion
        .blocks
        .is_empty());
}

fn ongoing(c: &Campaign, t: &str) -> (usize, pokeverse_core::combat::special::TimedEffect) {
    c.battle
        .as_ref()
        .unwrap()
        .flow
        .as_ref()
        .unwrap()
        .special
        .effects
        .iter()
        .enumerate()
        .find(|(_, e)| e.target == t && e.name.starts_with("ongoing:"))
        .map(|(i, e)| (i, e.clone()))
        .unwrap()
}
fn tick_action(c: &Campaign, t: &str) -> Action {
    Action::SpecialMove {
        command: pokeverse_core::combat::special::SpecialCommand::Tick {
            index: ongoing(c, t).0 as u32,
        },
        reason: "Resolve due ongoing damage".into(),
    }
}
fn round_end(c: &Campaign) -> Campaign {
    let mut c = c.clone();
    c.battle
        .as_mut()
        .unwrap()
        .flow
        .as_mut()
        .unwrap()
        .order
        .clear();
    decision(&c, "gm", Action::NextRound)
}
#[test]
fn completion_a04_all_ten_moves_tick_once_per_round_and_expire_after_four_ticks() {
    for name in [
        "Bind",
        "Clamp",
        "Fire Spin",
        "Infestation",
        "Sand Tomb",
        "Thunder Cage",
        "Whirlpool",
        "Wrap",
        "Ceaseless Edge",
        "Stone Axe",
    ] {
        let (c, a, t) = setup(name);
        let c = pending(&c, &a, &t, name);
        let hp = p(&c, &t).hp;
        let mut c = resolve(&c);
        assert_eq!(ongoing(&c, &t).1.rounds, Some(4));
        assert_eq!(
            completion::blocked(&c, &t),
            !["Ceaseless Edge", "Stone Axe"].contains(&name)
        );
        assert_eq!(completion::blocked(&c, &a), name == "Clamp");
        assert!(
            rules::dice_count(&c, &tick_action(&c, &t), &catalog()).is_err(),
            "no early ticks"
        );
        for i in 0..4 {
            let round = c.battle.as_ref().unwrap().round;
            c = round_end(&c);
            assert_eq!(
                c.battle.as_ref().unwrap().round,
                round,
                "end phase must wait for damage"
            );
            let action = tick_action(&c, &t);
            assert_eq!(rules::dice_count(&c, &action, &catalog()).unwrap(), 2);
            assert!(battle::transition(&c, "intruder", &action, vec![6, 1], &catalog()).is_err());
            assert!(battle::transition(&c, "gm", &action, vec![6], &catalog()).is_err());
            c = battle::transition(&c, "gm", &action, vec![6, 1], &catalog())
                .unwrap()
                .0;
            assert_eq!(
                p(&c, &t).hp,
                hp - i - 1,
                "{name}: two raw damage dice, no defense subtraction"
            );
            assert!(
                battle::transition(&c, "gm", &action, vec![6, 6], &catalog()).is_err(),
                "no second tick"
            );
            c = round_end(&c);
            assert_eq!(c.battle.as_ref().unwrap().round, round + 1);
        }
        assert!(!c
            .battle
            .as_ref()
            .unwrap()
            .flow
            .as_ref()
            .unwrap()
            .special
            .effects
            .iter()
            .any(|e| e.target == t && e.name.starts_with("ongoing:")));
        assert!(!completion::blocked(&c, &t));
        assert!(!completion::blocked(&c, &a));
    }
}
#[test]
fn completion_a04_first_source_priority_cleanup_and_unrelated_scene_block() {
    let (c, a, t) = setup("Wrap");
    let mut c = resolve(&pending(&c, &a, &t, "Wrap"));
    turn(&mut c, &a, "Fire Spin");
    c = resolve(&pending(&c, &a, &t, "Fire Spin"));
    assert_eq!(ongoing(&c, &t).1.name, "ongoing:Wrap");
    assert_eq!(
        c.battle
            .as_ref()
            .unwrap()
            .flow
            .as_ref()
            .unwrap()
            .special
            .effects
            .iter()
            .filter(|e| e.name.starts_with("ongoing:"))
            .count(),
        1
    );
    turn(&mut c, &a, "Mean Look");
    c = resolve(&pending(&c, &a, &t, "Mean Look"));
    c.battle
        .as_mut()
        .unwrap()
        .flow
        .as_mut()
        .unwrap()
        .compound
        .enabled = true;
    turn(&mut c, &t, "Mortal Spin");
    c = resolve(&pending(&c, &t, &a, "Mortal Spin"));
    let effects = &c
        .battle
        .as_ref()
        .unwrap()
        .flow
        .as_ref()
        .unwrap()
        .special
        .effects;
    assert!(!effects.iter().any(|e| e.target == t
        && (e.name.starts_with("ongoing:")
            || ["move-block:Wrap", "move-block:Fire Spin"].contains(&e.name.as_str()))));
    assert!(
        completion::blocked(&c, &t),
        "Mean Look is not an ongoing-damage effect"
    );
    let (c, a, t) = setup("Clamp");
    let mut c = resolve(&pending(&c, &a, &t, "Clamp"));
    completion::cleanse(&mut c, &t);
    assert!(!completion::blocked(&c, &a));
    assert!(!completion::blocked(&c, &t));
}
#[test]
fn completion_a04_damage_immunity_is_live_and_caster_can_leave_without_cancelling_ticks() {
    for ability in ["Magic Guard", "Wonder Guard", ""] {
        let (c, a, t) = setup("Bind");
        let mut c = resolve(&pending(&c, &a, &t, "Bind"));
        pm(&mut c, &t).selected_ability = ability.into();
        pm(&mut c, &a).deployed = false;
        let before = c.clone();
        special::lifecycle(&before, &mut c, &catalog()).unwrap();
        let c: Campaign = serde_json::from_value(serde_json::to_value(&c).unwrap()).unwrap();
        let c = round_end(&c);
        let hp = p(&c, &t).hp;
        let before = serde_json::to_value(&c.battle).unwrap();
        let action = tick_action(&c, &t);
        let done = battle::transition(&c, "player", &action, vec![6, 6], &catalog())
            .unwrap()
            .0;
        assert_eq!(
            p(&done, &t).hp,
            hp - if ability.is_empty() { 2 } else { 0 },
            "{ability}"
        );
        let restored = decision(
            &done,
            "gm",
            Action::RollbackBattle {
                event_sequence: done.battle_undo.last().unwrap().event_sequence,
                reason: "Undo ongoing tick".into(),
            },
        );
        assert_eq!(serde_json::to_value(&restored.battle).unwrap(), before);
    }
    let (mut c, a, t) = setup("Bind");
    pm(&mut c, &t).selected_ability = "Run Away".into();
    let c = resolve(&pending(&c, &a, &t, "Bind"));
    assert!(!completion::blocked(&c, &t));
    assert!(ongoing(&c, &t).1.name.ends_with("Bind"));
}
#[test]
fn completion_a04_sheer_force_recognizes_metadata_empty_ongoing_and_old_blocks_stay_old() {
    let (mut c, a, t) = setup("Ceaseless Edge");
    c.battle
        .as_mut()
        .unwrap()
        .flow
        .as_mut()
        .unwrap()
        .provenance_rules = true;
    pm(&mut c, &a).selected_ability = "Sheer Force".into();
    c = pokeverse_core::combat::provenance::choose_sheer_force(
        &c,
        "player",
        &a,
        true,
        "Trade effects for damage",
        &[],
    )
    .unwrap()
    .0;
    let c = hit(&c, &a, &t, "Ceaseless Edge");
    assert!(q(&c).sheer_force);
    let c = pass(&c);
    let c = roll(&c, "gm", &damage_command(&c), 1);
    assert!(c
        .battle
        .as_ref()
        .unwrap()
        .flow
        .as_ref()
        .unwrap()
        .queue
        .is_empty());
    assert!(!c
        .battle
        .as_ref()
        .unwrap()
        .flow
        .as_ref()
        .unwrap()
        .special
        .effects
        .iter()
        .any(|e| e.name.starts_with("ongoing:")));
    assert_eq!(
        completion::initial(BASIC_BLOCK_ENGINE)
            .blocks
            .into_iter()
            .collect::<Vec<_>>(),
        vec!["MOVE-A03"]
    );
    let (mut c, a, t) = setup("Bind");
    c.battle.as_mut().unwrap().flow.as_mut().unwrap().completion =
        Box::new(completion::initial(BASIC_BLOCK_ENGINE));
    let c = pending(&c, &a, &t, "Bind");
    assert_eq!(
        battle::transition(&c, "gm", &cmd(&c), vec![], &catalog())
            .unwrap_err()
            .code,
        "manual_rule"
    );
}

fn set_species(c: &mut Campaign, t: &str, name: &str) {
    let sid = p(c, t).sheet_id.clone();
    c.sheets.get_mut(&sid).unwrap().species_id = Some(
        catalog().find("species", "Name", name).unwrap()["AppId"]
            .as_str()
            .unwrap()
            .into(),
    );
}
#[test]
fn completion_a05_magma_storm_has_three_typed_dice_and_live_fire_immunity() {
    for ability in ["", "Flash Fire", "Magic Guard"] {
        let (c, a, t) = setup("Magma Storm");
        let mut c = resolve(&pending(&c, &a, &t, "Magma Storm"));
        assert!(completion::blocked(&c, &t));
        assert_eq!(ongoing(&c, &t).1.rounds, Some(4));
        pm(&mut c, &t).selected_ability = ability.into();
        let c = round_end(&c);
        let hp = p(&c, &t).hp;
        let action = tick_action(&c, &t);
        assert_eq!(rules::dice_count(&c, &action, &catalog()).unwrap(), 3);
        let c = battle::transition(&c, "gm", &action, vec![6, 6, 1], &catalog())
            .unwrap()
            .0;
        assert_eq!(
            p(&c, &t).hp,
            hp - if ability.is_empty() { 2 } else { 0 },
            "{ability}"
        );
    }
}
#[test]
fn completion_a05_salt_cure_overrides_initial_typing_and_adds_one_flat_ongoing_damage() {
    for (species, adjustment, extra) in [
        ("Mawile", 1, 1),
        ("Mudkip", 1, 1),
        ("Empoleon", 1, 1),
        ("Eevee", 0, 0),
        ("Charizard", 2, 0),
    ] {
        let (mut c, a, t) = setup("Salt Cure");
        set_species(&mut c, &t, species);
        let c = hit(&c, &a, &t, "Salt Cure");
        let c = pass(&c);
        let c = roll(&c, "gm", &damage_command(&c), 6);
        assert_eq!(
            q(&c).damage,
            q(&c).raw_damage_successes as i32 + adjustment,
            "{species}"
        );
        let c = resolve(&c);
        assert!(!completion::blocked(&c, &t));
        let c = round_end(&c);
        let hp = p(&c, &t).hp;
        let action = tick_action(&c, &t);
        assert_eq!(rules::dice_count(&c, &action, &catalog()).unwrap(), 2);
        let c = battle::transition(&c, "gm", &action, vec![1, 1], &catalog())
            .unwrap()
            .0;
        assert_eq!(
            p(&c, &t).hp,
            hp - extra,
            "{species}: fixed extra damage is not another die and both types do not stack"
        );
    }
}
#[test]
fn completion_a05_salt_cure_uses_live_types_and_retains_earlier_encounter_typing() {
    let (mut c, a, t) = setup("Salt Cure");
    set_species(&mut c, &t, "Mudkip");
    let c = resolve(&pending(&c, &a, &t, "Salt Cure"));
    let c = round_end(&c);
    let c = decision(
        &c,
        "gm",
        Action::Battlefield {
            command: pokeverse_core::combat::field::FieldCommand::Typing {
                combatant_id: t.clone(),
                mode: "replace".into(),
                types: vec!["Normal".into()],
            },
            reason: "Change live typing before ongoing damage".into(),
        },
    );
    let hp = p(&c, &t).hp;
    let action = tick_action(&c, &t);
    let c = battle::transition(&c, "gm", &action, vec![1, 1], &catalog())
        .unwrap()
        .0;
    assert_eq!(p(&c, &t).hp, hp);
    let (mut c, a, t) = setup("Salt Cure");
    set_species(&mut c, &t, "Mawile");
    c.battle.as_mut().unwrap().flow.as_mut().unwrap().completion =
        Box::new(completion::initial(ONGOING_MOVES_ENGINE));
    let c = hit(&c, &a, &t, "Salt Cure");
    let c = pass(&c);
    let c = roll(&c, "gm", &damage_command(&c), 6);
    assert_eq!(q(&c).damage, (q(&c).raw_damage_successes as i32 - 1).max(0));
    assert_eq!(
        battle::transition(&c, "gm", &cmd(&c), vec![], &catalog())
            .unwrap_err()
            .code,
        "manual_rule"
    );
}
#[test]
fn completion_a06_all_68_ordinary_attacks_finish_after_damage_without_sheet_mutation() {
    let registry: serde_json::Value =
        serde_json::from_str(include_str!("../../../../rules/move-completion.json")).unwrap();
    let moves = registry["blocks"]["MOVE-A06"]["moves"].as_object().unwrap();
    assert_eq!(moves.len(), 68);
    for name in moves.keys() {
        let (c, a, t) = setup(name);
        let sheets = serde_json::to_value(&c.sheets).unwrap();
        let c = pending(&c, &a, &t, name);
        assert!(
            c.battle
                .as_ref()
                .unwrap()
                .flow
                .as_ref()
                .unwrap()
                .queue
                .is_empty(),
            "{name}"
        );
        assert_eq!(p(&c, &a).actions, 1, "{name}");
        assert_eq!(serde_json::to_value(&c.sheets).unwrap(), sheets, "{name}");
    }
}
#[test]
fn completion_a06_retains_historical_manual_route_and_optional_item_chance() {
    let (mut c, a, t) = setup("Pound");
    c.battle.as_mut().unwrap().flow.as_mut().unwrap().completion =
        Box::new(completion::initial(ONGOING_EXCEPTIONS_ENGINE));
    let old = pending(&c, &a, &t, "Pound");
    assert!(!old
        .battle
        .as_ref()
        .unwrap()
        .flow
        .as_ref()
        .unwrap()
        .queue
        .is_empty());
    let (mut c, a, t) = setup("Pound");
    let sid = p(&c, &a).sheet_id.clone();
    let mut s = c.sheets[&sid].clone();
    s.inventory.insert("Razor Fang".into(), 1);
    c.sheets.insert(
        sid,
        pokeverse_core::combat::items::equip(&s, "Razor Fang", "ordinary-item", &catalog())
            .unwrap(),
    );
    let f = c.battle.as_mut().unwrap().flow.as_mut().unwrap();
    f.items.enabled = true;
    f.items.completion.enabled = true;
    pokeverse_core::combat::items::initialize(&mut c, &catalog()).unwrap();
    pokeverse_core::combat::items::completion::initialize(&mut c, &catalog());
    let c = pending(&c, &a, &t, "Pound");
    assert_eq!(rules::dice_count(&c, &cmd(&c), &catalog()).unwrap(), 1);
    let c = resolve(&c);
    assert!(p(&c, &t)
        .runtime
        .statuses
        .iter()
        .any(|s| s.kind == "Flinch"));
    assert!(c
        .battle
        .as_ref()
        .unwrap()
        .flow
        .as_ref()
        .unwrap()
        .queue
        .is_empty());
}
#[test]
fn completion_a07_ten_stat_attacks_use_exact_pools_recipients_and_six_only_success() {
    let registry: serde_json::Value =
        serde_json::from_str(include_str!("../../../../rules/move-completion.json")).unwrap();
    let moves = registry["blocks"]["MOVE-A07"]["moves"].as_object().unwrap();
    assert_eq!(moves.len(), 10);
    for (name, d) in moves {
        let (c, a, t) = setup(name);
        let c = pending(&c, &a, &t, name);
        let n = rules::dice_count(&c, &cmd(&c), &catalog()).unwrap();
        assert_eq!(n, d["dice"].as_u64().unwrap() as u32, "{name}");
        assert!(
            battle::transition(&c, "intruder", &cmd(&c), vec![6; n as usize], &catalog()).is_err()
        );
        assert!(
            battle::transition(&c, "gm", &cmd(&c), vec![6; n as usize + 1], &catalog()).is_err()
        );
        for face in [5, 6] {
            let after = roll(&c, "gm", &cmd(&c), face);
            let recipient = if d["user"] == true { &a } else { &t };
            let other = if d["user"] == true { &t } else { &a };
            for key in d["keys"].as_array().unwrap() {
                let key = key.as_str().unwrap();
                assert_eq!(
                    p(&after, recipient)
                        .runtime
                        .modifiers
                        .get(key)
                        .copied()
                        .unwrap_or(0),
                    if n == 0 || face == 6 {
                        d["amount"].as_i64().unwrap() as i32
                    } else {
                        0
                    },
                    "{name}"
                );
                assert_eq!(
                    p(&after, other)
                        .runtime
                        .modifiers
                        .get(key)
                        .copied()
                        .unwrap_or(0),
                    0,
                    "{name}"
                );
            }
            assert_eq!(p(&after, &t).hp, p(&c, &t).hp);
            assert_eq!(
                serde_json::to_value(&after.sheets).unwrap(),
                serde_json::to_value(&c.sheets).unwrap()
            );
        }
    }
}
#[test]
fn completion_a07_stat_protections_chance_modifiers_and_historical_adoption() {
    for (name, ability, expected) in [
        ("Lumina Crash", "Clear Body", 0),
        ("Lumina Crash", "Contrary", 2),
        ("Lumina Crash", "Simple", -3),
        ("Liquidation", "Shield Dust", 0),
    ] {
        let (mut c, a, t) = setup(name);
        pm(&mut c, &t).selected_ability = ability.into();
        let c = resolve(&pending(&c, &a, &t, name));
        let key = if name == "Liquidation" {
            "Defense"
        } else {
            "SpecialDefense"
        };
        assert_eq!(
            special::modifier(&c, p(&c, &t), key).unwrap_or(0),
            expected,
            "{ability}"
        );
    }
    let (mut c, a, t) = setup("Moonblast");
    pm(&mut c, &a).selected_ability = "Serene Grace".into();
    let c = pending(&c, &a, &t, "Moonblast");
    assert_eq!(rules::dice_count(&c, &cmd(&c), &catalog()).unwrap(), 5);
    let (mut c, a, t) = setup("Moonblast");
    c.battle.as_mut().unwrap().flow.as_mut().unwrap().completion =
        Box::new(completion::initial(ORDINARY_ATTACKS_ENGINE));
    assert!(pokeverse_core::combat::damaging_stats::definition(&c, "Moonblast").is_none());
    let c = pending(&c, &a, &t, "Moonblast");
    assert_eq!(
        battle::transition(&c, "gm", &cmd(&c), vec![], &catalog())
            .unwrap_err()
            .code,
        "manual_rule"
    );
}
fn support_cast(c: &Campaign, a: &str, targets: Vec<String>, name: &str) -> Campaign {
    let action = super::targeting_tests::attack(a, targets, name);
    let mut c = roll(c, &p(c, a).owner_id, &action, 6);
    while c.battle.as_ref().unwrap().flow.as_ref().unwrap().window {
        c = pass(&c);
    }
    while !c
        .battle
        .as_ref()
        .unwrap()
        .flow
        .as_ref()
        .unwrap()
        .queue
        .is_empty()
    {
        c = resolve(&c);
    }
    c
}
fn stat(c: &Campaign, id: &str, key: &str) -> i32 {
    special::modifier(c, p(c, id), key).unwrap_or(0)
}
#[test]
fn completion_a08_self_buffs_follow_prose_and_non_ghost_condition() {
    for (name, changes) in [
        (
            "Meditate",
            vec![("Special", 1), ("SpecialDefense", 1), ("Strength", 0)],
        ),
        ("Growth", vec![("Strength", 1), ("Special", 1)]),
        (
            "Curse (Non-Ghost)",
            vec![("Strength", 1), ("Defense", 1), ("Dexterity", -1)],
        ),
    ] {
        let (c, a, _) = setup(name);
        let after = support_cast(&c, &a, vec![a.clone()], name);
        for (key, n) in changes {
            assert_eq!(stat(&after, &a, key), n, "{name}: {key}");
        }
        assert_eq!(
            serde_json::to_value(&c.sheets).unwrap(),
            serde_json::to_value(&after.sheets).unwrap()
        );
    }
    let (mut c, a, _) = setup("Growth");
    c.battle
        .as_mut()
        .unwrap()
        .flow
        .as_mut()
        .unwrap()
        .battlefield
        .natural = Some(pokeverse_core::combat::field::Weather::Sunny);
    let c = support_cast(&c, &a, vec![a.clone()], "Growth");
    assert_eq!(stat(&c, &a, "Strength"), 2);
    assert_eq!(stat(&c, &a, "Special"), 2);
    let (mut c, a, _) = setup("Curse (Non-Ghost)");
    set_species(&mut c, &a, "Gengar");
    let c = support_cast(&c, &a, vec![a.clone()], "Curse (Non-Ghost)");
    assert_eq!(stat(&c, &a, "Strength"), 0);
}
#[test]
fn completion_a08_type_restricted_allies_and_coaching_exclude_the_user() {
    for (name, key) in [
        ("Gear Up", "Strength"),
        ("Magnetic Flux", "Defense"),
        ("Coaching", "Strength"),
    ] {
        let (mut c, a, t) = setup(name);
        let side = p(&c, &a).side.clone();
        pm(&mut c, &t).side = side;
        set_species(&mut c, &t, "Mawile");
        let targets = if name == "Magnetic Flux" {
            vec![a.clone(), t.clone()]
        } else {
            vec![t.clone()]
        };
        let after = support_cast(&c, &a, targets, name);
        assert_eq!(stat(&after, &t, key), 1, "{name}");
        assert_eq!(stat(&after, &a, key), 0, "{name}");
        if name == "Gear Up" {
            set_species(&mut c, &t, "Eevee");
            let after = support_cast(&c, &a, vec![t.clone()], name);
            assert_eq!(stat(&after, &t, key), 0);
        }
        if name == "Coaching" {
            let action = super::targeting_tests::attack(&a, vec![a.clone()], name);
            assert!(rules::dice_count(&c, &action, &catalog()).is_err());
        }
    }
}
#[test]
fn completion_a08_battlefield_grass_effects_include_both_sides_and_retain_historical_gate() {
    for (name, keys) in [
        ("Flower Shield", vec!["Defense"]),
        ("Rototiller", vec!["Strength", "Special"]),
    ] {
        let (mut c, a, t) = setup(name);
        set_species(&mut c, &a, "Bulbasaur");
        set_species(&mut c, &t, "Oddish");
        let after = support_cast(&c, &a, vec![], name);
        for key in keys {
            assert_eq!(stat(&after, &a, key), 1);
            assert_eq!(stat(&after, &t, key), 1);
        }
        set_species(&mut c, &t, "Eevee");
        let after = support_cast(&c, &a, vec![], name);
        assert_eq!(stat(&after, &t, "Defense"), 0);
        assert_eq!(stat(&after, &t, "Strength"), 0);
    }
    let (mut c, a, _) = setup("Meditate");
    c.battle.as_mut().unwrap().flow.as_mut().unwrap().completion =
        Box::new(completion::initial(REMAINING_STAT_ATTACKS_ENGINE));
    assert!(completion::definition(&c, "Meditate").is_none());
    assert!(!completion::excludes_self(&c, "Coaching"));
    assert_eq!(stat(&c, &a, "Special"), 0);
}
fn queued_damage_pool(c: &Campaign) -> rules::DamagePool {
    let mut temp = c.clone();
    let q = q(c);
    pm(&mut temp, &q.actor_id).pending_damage = Some(PendingDamage {
        sequence: q.sequence,
        target_id: q.target_id.clone(),
        move_name: q.move_name.clone(),
        critical: q.critical,
    });
    rules::damage_pool(&temp, &q.actor_id, q.sequence, 0, &catalog()).unwrap()
}
fn ordinary_accuracy(c: &Campaign, a: &str, t: &str, name: &str) -> Campaign {
    let m = catalog().find("moves", "Name", name).unwrap();
    let action = Action::Accuracy {
        combatant_id: a.into(),
        target_id: Some(t.into()),
        move_name: name.into(),
        pool_modifier: 0,
        success_modifier: 1 - m["Attributes"]["AccuracyReduction"].as_i64().unwrap_or(0) as i32,
        reason: "Exactly one success after printed difficulty".into(),
    };
    let mut c = roll(c, "gm", &action, 1);
    if c.battle.as_ref().unwrap().flow.as_ref().unwrap().window {
        c = pass(&c);
    }
    c
}
#[test]
fn completion_a09_all_ten_damage_rules_finish_without_manual_effects() {
    for name in [
        "Darkest Lariat",
        "Sacred Sword",
        "Psyshock",
        "Psystrike",
        "Secret Sword",
        "Frost Breath",
        "Storm Throw",
        "Wicked Blow",
        "Flower Trick",
        "Weather Ball",
    ] {
        let (c, a, t) = setup(name);
        let c = ordinary_accuracy(&c, &a, &t, name);
        assert_eq!(q(&c).successes, 1, "{name}");
        let expected =
            ["Frost Breath", "Storm Throw", "Wicked Blow", "Flower Trick"].contains(&name);
        assert_eq!(q(&c).critical, expected, "{name}");
        let pool = queued_damage_pool(&c);
        assert_eq!(pool.critical > 0, expected, "{name}");
        if ["Darkest Lariat", "Sacred Sword"].contains(&name) {
            assert_eq!(pool.defense, 0, "{name}");
        }
        let after = roll(&c, "gm", &damage_command(&c), 4);
        assert!(
            after
                .battle
                .as_ref()
                .unwrap()
                .flow
                .as_ref()
                .unwrap()
                .queue
                .is_empty(),
            "{name}"
        );
        assert_eq!(p(&after, &a).actions, 1);
    }
}
#[test]
fn completion_a09_special_attacks_resist_with_physical_defense_without_category_change() {
    for name in ["Psyshock", "Psystrike", "Secret Sword"] {
        let (mut c, a, t) = setup(name);
        let sid = p(&c, &t).sheet_id.clone();
        c.sheets
            .get_mut(&sid)
            .unwrap()
            .stats
            .insert("Vitality".into(), 5);
        c.sheets
            .get_mut(&sid)
            .unwrap()
            .stats
            .insert("Insight".into(), 1);
        let queued = ordinary_accuracy(&c, &a, &t, name);
        assert_eq!(q(&queued).defense_key, "Defense");
        let pool = queued_damage_pool(&queued);
        let target = rules::effective_sheet(&queued, p(&queued, &t)).unwrap();
        assert_eq!(
            pool.defense,
            pokeverse_core::creation::profile_stats(&target)["Defense"]
        );
        assert_eq!(
            catalog().find("moves", "Name", name).unwrap()["Category"],
            "Special"
        );
        c.battle.as_mut().unwrap().flow.as_mut().unwrap().completion =
            Box::new(completion::initial(SUPPORT_STAT_MOVES_ENGINE));
        let old = ordinary_accuracy(&c, &a, &t, name);
        assert_eq!(q(&old).defense_key, "SpecialDefense");
        let oldpool = queued_damage_pool(&old);
        assert_eq!(
            oldpool.defense,
            pokeverse_core::creation::profile_stats(&target)["SpecialDefense"]
        );
    }
}
#[test]
fn completion_a09_weather_ball_preserves_all_weather_types_and_two_bonus_dice() {
    use pokeverse_core::combat::field::{self, Weather};
    for (w, expected) in [
        (Weather::Sunny, "Fire"),
        (Weather::Rain, "Water"),
        (Weather::Snow, "Ice"),
        (Weather::Hail, "Ice"),
        (Weather::Sandstorm, "Rock"),
        (Weather::StrongWinds, "Flying"),
    ] {
        let (mut c, a, t) = setup("Weather Ball");
        c.battle
            .as_mut()
            .unwrap()
            .flow
            .as_mut()
            .unwrap()
            .battlefield
            .natural = Some(w);
        let m = catalog().find("moves", "Name", "Weather Ball").unwrap();
        let resolved = field::move_data(&c, p(&c, &a), &m);
        assert_eq!(resolved["Type"], expected);
        let mut control = resolved.clone();
        control["Name"] = "Weather control".into();
        assert_eq!(
            field::bonus(&c, p(&c, &a), &resolved) - field::bonus(&c, p(&c, &a), &control),
            2
        );
        let c = pending(&c, &a, &t, "Weather Ball");
        assert!(c
            .battle
            .as_ref()
            .unwrap()
            .flow
            .as_ref()
            .unwrap()
            .queue
            .is_empty());
    }
}
#[test]
fn completion_a10_all_eleven_losses_use_exact_chance_and_remove_successes_not_dice() {
    let r: serde_json::Value =
        serde_json::from_str(include_str!("../../../../rules/move-completion.json")).unwrap();
    for (name, d) in r["blocks"]["MOVE-A10"]["moves"].as_object().unwrap() {
        let (c, a, t) = setup(name);
        let c = pending(&c, &a, &t, name);
        let n = rules::dice_count(&c, &cmd(&c), &catalog()).unwrap();
        assert_eq!(n, d["dice"].as_u64().unwrap() as u32, "{name}");
        for face in [5, 6] {
            let after = roll(&c, "gm", &cmd(&c), face);
            let loss = completion::accuracy_loss(&after, &t);
            assert_eq!(
                loss,
                if n == 0 || face == 6 {
                    d["amount"].as_i64().unwrap() as i32
                } else {
                    0
                },
                "{name}"
            );
            assert_eq!(p(&after, &t).hp, p(&c, &t).hp);
            let mut affected = after.clone();
            turn(&mut affected, &t, "Tackle");
            let mut control = affected.clone();
            control
                .battle
                .as_mut()
                .unwrap()
                .flow
                .as_mut()
                .unwrap()
                .special
                .effects
                .retain(|e| !e.name.starts_with("accuracy-loss:"));
            let action = super::targeting_tests::attack(&t, vec![a.clone()], "Tackle");
            assert_eq!(
                rules::dice_count(&affected, &action, &catalog()).unwrap(),
                rules::dice_count(&control, &action, &catalog()).unwrap(),
                "{name}: pool dice unchanged"
            );
            let outcome = ordinary_accuracy(&affected, &t, &a, "Tackle");
            assert_eq!(
                outcome
                    .battle
                    .as_ref()
                    .unwrap()
                    .flow
                    .as_ref()
                    .unwrap()
                    .queue
                    .is_empty(),
                loss > 0,
                "{name}: exactly one success"
            );
        }
    }
}
#[test]
fn completion_a10_losses_do_not_stack_and_keen_eye_protection_remains_live() {
    let (c, a, t) = setup("Sand Attack");
    let mut c = resolve(&pending(&c, &a, &t, "Sand Attack"));
    turn(&mut c, &a, "Mud Slap");
    let mut c = resolve(&pending(&c, &a, &t, "Mud Slap"));
    assert_eq!(completion::accuracy_loss(&c, &t), 1);
    turn(&mut c, &a, "Spacial Rend");
    let mut c = resolve(&pending(&c, &a, &t, "Spacial Rend"));
    assert_eq!(completion::accuracy_loss(&c, &t), 5);
    pm(&mut c, &t).selected_ability = "Keen Eye".into();
    turn(&mut c, &t, "Tackle");
    let after = ordinary_accuracy(&c, &t, &a, "Tackle");
    assert!(!after
        .battle
        .as_ref()
        .unwrap()
        .flow
        .as_ref()
        .unwrap()
        .queue
        .is_empty());
    let saved: Campaign = serde_json::from_value(serde_json::to_value(&c).unwrap()).unwrap();
    assert_eq!(completion::accuracy_loss(&saved, &t), 5);
    pm(&mut c, &t).selected_ability.clear();
    pm(&mut c, &t).deployed = false;
    special::lifecycle(&saved, &mut c, &catalog()).unwrap();
    assert_eq!(completion::accuracy_loss(&c, &t), 0);
}
#[test]
fn completion_a10_reflection_shield_dust_chance_modifiers_and_historical_gate() {
    let (mut c, a, t) = setup("Mud Slap");
    pm(&mut c, &t).selected_ability = "Mirror Armor".into();
    let c = resolve(&pending(&c, &a, &t, "Mud Slap"));
    assert_eq!(completion::accuracy_loss(&c, &a), 1);
    assert_eq!(completion::accuracy_loss(&c, &t), 0);
    let (mut c, a, t) = setup("Leaf Tornado");
    pm(&mut c, &t).selected_ability = "Shield Dust".into();
    let c = resolve(&pending(&c, &a, &t, "Leaf Tornado"));
    assert_eq!(completion::accuracy_loss(&c, &t), 0);
    let (mut c, a, t) = setup("Leaf Tornado");
    pm(&mut c, &a).selected_ability = "Serene Grace".into();
    pm(&mut c, &t).selected_ability = "Wonder Skin".into();
    let c = pending(&c, &a, &t, "Leaf Tornado");
    assert_eq!(rules::dice_count(&c, &cmd(&c), &catalog()).unwrap(), 5);
    let (mut c, a, t) = setup("Sand Attack");
    c.battle.as_mut().unwrap().flow.as_mut().unwrap().completion =
        Box::new(completion::initial(DAMAGE_RULE_ATTACKS_ENGINE));
    let c = pending(&c, &a, &t, "Sand Attack");
    assert_eq!(
        battle::transition(&c, "gm", &cmd(&c), vec![], &catalog())
            .unwrap_err()
            .code,
        "manual_rule"
    );
}
#[test]
fn completion_a10_clear_amulet_sheer_force_and_independent_area_chance() {
    let (mut c, a, t) = setup("Mud Slap");
    let sid = p(&c, &t).sheet_id.clone();
    let mut s = c.sheets[&sid].clone();
    s.inventory.insert("Clear Amulet".into(), 1);
    c.sheets.insert(
        sid,
        pokeverse_core::combat::items::equip(&s, "Clear Amulet", "accuracy-amulet", &catalog())
            .unwrap(),
    );
    let f = c.battle.as_mut().unwrap().flow.as_mut().unwrap();
    f.items.enabled = true;
    f.items.completion.enabled = true;
    pokeverse_core::combat::items::initialize(&mut c, &catalog()).unwrap();
    pokeverse_core::combat::items::completion::initialize(&mut c, &catalog());
    let c = resolve(&pending(&c, &a, &t, "Mud Slap"));
    assert_eq!(completion::accuracy_loss(&c, &t), 0);
    let (mut c, a, t) = setup("Spacial Rend");
    c.battle
        .as_mut()
        .unwrap()
        .flow
        .as_mut()
        .unwrap()
        .provenance_rules = true;
    pm(&mut c, &a).selected_ability = "Sheer Force".into();
    let c = decision(
        &c,
        "gm",
        Action::ChooseSheerForce {
            combatant_id: a.clone(),
            ignore_added_effects: true,
            reason: "Retain damage instead of accuracy loss".into(),
        },
    );
    let c = pending(&c, &a, &t, "Spacial Rend");
    assert!(c
        .battle
        .as_ref()
        .unwrap()
        .flow
        .as_ref()
        .unwrap()
        .queue
        .is_empty());
    assert_eq!(completion::accuracy_loss(&c, &t), 0);
    let (mut c, a, t) = setup("Muddy Water");
    let b = c.battle.as_mut().unwrap();
    let mut third = b.combatants[1].clone();
    third.id = id();
    let other = third.id.clone();
    b.combatants.push(third);
    b.flow.as_mut().unwrap().tactics.enabled = true;
    let action = super::targeting_tests::attack(&a, vec![t.clone(), other.clone()], "Muddy Water");
    let mut c = roll(&c, "gm", &action, 6);
    c = pass(&pass(&c));
    let first = q(&c).target_id;
    for face in [5, 6] {
        c = roll(&c, "gm", &damage_command(&c), 1);
        c = roll(&c, "gm", &cmd(&c), face);
    }
    assert_eq!(completion::accuracy_loss(&c, &first), 0);
    assert_eq!(
        completion::accuracy_loss(&c, if first == t { &other } else { &t }),
        1
    );
}
#[test]
fn completion_a10_tactics_reaction_uses_success_loss_and_live_keen_eye() {
    for keen in [false, true] {
        let (mut c, a, t) = setup("Sand Attack");
        c.battle
            .as_mut()
            .unwrap()
            .flow
            .as_mut()
            .unwrap()
            .tactics
            .enabled = true;
        let mut c = resolve(&pending(&c, &a, &t, "Sand Attack"));
        turn(&mut c, &a, "Tackle");
        let sid = p(&c, &t).sheet_id.clone();
        c.sheets
            .get_mut(&sid)
            .unwrap()
            .moves
            .push("Quick Attack".into());
        if keen {
            pm(&mut c, &t).selected_ability = "Keen Eye".into();
        }
        let incoming = Action::Accuracy {
            combatant_id: a.clone(),
            target_id: Some(t.clone()),
            move_name: "Tackle".into(),
            pool_modifier: 0,
            success_modifier: 1,
            reason: "Incoming move with one success".into(),
        };
        let c = roll(&c, "gm", &incoming, 1);
        let reaction = Action::Tactics {
            command: pokeverse_core::combat::tactics::TacticsCommand::Reaction {
                combatant_id: t.clone(),
                move_name: "Quick Attack".into(),
                target_ids: vec![a.clone()],
            },
            reason: "One-success move reaction".into(),
        };
        let n = rules::dice_count(&c, &reaction, &catalog()).unwrap();
        let mut faces = vec![1; n as usize];
        faces[0] = 6;
        let after = battle::transition(&c, "gm", &reaction, faces, &catalog())
            .unwrap()
            .0;
        assert_eq!(
            after
                .battle
                .as_ref()
                .unwrap()
                .flow
                .as_ref()
                .unwrap()
                .queue
                .iter()
                .any(|q| q.actor_id == t),
            keen
        );
    }
}
#[test]
fn completion_a11_all_four_explicit_stacks_stop_at_three_and_keep_chance_pools() {
    let r: serde_json::Value =
        serde_json::from_str(include_str!("../../../../rules/move-completion.json")).unwrap();
    for (name, d) in r["blocks"]["MOVE-A11"]["moves"].as_object().unwrap() {
        let (mut c, a, t) = setup(name);
        let target = if d["user"] == true {
            a.clone()
        } else {
            t.clone()
        };
        if d["dice"].as_u64().unwrap() > 0 {
            let queued = pending(&c, &a, &target, name);
            assert_eq!(
                rules::dice_count(&queued, &cmd(&queued), &catalog()).unwrap(),
                5
            );
            c = roll(&queued, "gm", &cmd(&queued), 5);
            assert_eq!(stat(&c, &target, d["keys"][0].as_str().unwrap()), 0);
            turn(&mut c, &a, name);
        }
        for cast in 1..=4 {
            c = resolve(&pending(&c, &a, &target, name));
            assert_eq!(
                stat(&c, &target, d["keys"][0].as_str().unwrap()),
                cast.min(3) * d["amount"].as_i64().unwrap() as i32,
                "{name} cast {cast}"
            );
            turn(&mut c, &a, name);
        }
    }
}
#[test]
fn completion_a11_stacking_protections_reflection_and_each_simple_increment() {
    for (ability, multiplier) in [("Simple", -2), ("Contrary", 1), ("Mirror Armor", -1)] {
        let (mut c, a, t) = setup("Syrup Bomb");
        pm(&mut c, &t).selected_ability = ability.into();
        for cast in 1..=3 {
            c = resolve(&pending(&c, &a, &t, "Syrup Bomb"));
            let recipient = if ability == "Mirror Armor" { &a } else { &t };
            assert_eq!(
                stat(&c, recipient, "Dexterity"),
                cast * multiplier,
                "{ability} cast {cast}"
            );
            if ability == "Mirror Armor" {
                assert_eq!(stat(&c, &t, "Dexterity"), 0);
            }
            turn(&mut c, &a, "Syrup Bomb");
        }
    }
    let (mut c, a, t) = setup("Syrup Bomb");
    pm(&mut c, &t).selected_ability = "Clear Body".into();
    c = resolve(&pending(&c, &a, &t, "Syrup Bomb"));
    assert_eq!(stat(&c, &t, "Dexterity"), 0);
    pm(&mut c, &t).selected_ability.clear();
    turn(&mut c, &a, "Syrup Bomb");
    c = resolve(&pending(&c, &a, &t, "Syrup Bomb"));
    assert_eq!(stat(&c, &t, "Dexterity"), -1);
}
#[test]
fn completion_a11_save_and_clear_preserve_named_counters_without_changing_historical_states() {
    let (c, a, t) = setup("Syrup Bomb");
    let c = resolve(&pending(&c, &a, &t, "Syrup Bomb"));
    let mut saved: Campaign = serde_json::from_value(serde_json::to_value(&c).unwrap()).unwrap();
    turn(&mut saved, &a, "Syrup Bomb");
    let mut saved = resolve(&pending(&saved, &a, &t, "Syrup Bomb"));
    assert_eq!(stat(&saved, &t, "Dexterity"), -2);
    special::clear_modifiers(&mut saved, &t);
    pm(&mut saved, &t).runtime.modifiers.clear();
    turn(&mut saved, &a, "Syrup Bomb");
    let saved = resolve(&pending(&saved, &a, &t, "Syrup Bomb"));
    assert_eq!(stat(&saved, &t, "Dexterity"), -1);
    let (mut c, a, t) = setup("Syrup Bomb");
    c.battle.as_mut().unwrap().flow.as_mut().unwrap().completion =
        Box::new(completion::initial(ACCURACY_LOSS_MOVES_ENGINE));
    let c = pending(&c, &a, &t, "Syrup Bomb");
    assert_eq!(
        battle::transition(&c, "gm", &cmd(&c), vec![], &catalog())
            .unwrap_err()
            .code,
        "manual_rule"
    );
}
#[test]
fn completion_a11_stat_transfer_captures_effective_simple_stacks_once() {
    let (mut c, a, t) = setup("Sharpen");
    pm(&mut c, &a).selected_ability = "Simple".into();
    c.battle
        .as_mut()
        .unwrap()
        .flow
        .as_mut()
        .unwrap()
        .stat_channels
        .enabled = true;
    for _ in 0..3 {
        c = resolve(&pending(&c, &a, &a, "Sharpen"));
        turn(&mut c, &a, "Sharpen");
    }
    assert_eq!(stat(&c, &a, "Strength"), 6);
    let side = p(&c, &a).side.clone();
    pm(&mut c, &t).side = side;
    pokeverse_core::combat::stat_channels::transfer(&mut c, &a, &t, "Baton Pass").unwrap();
    assert_eq!(stat(&c, &t, "Strength"), 6);
}
fn saved_field_rule(
    c: &mut Campaign,
    kind: &str,
    source: &str,
    scope: &str,
    rounds: Option<u32>,
    parameter: i32,
) {
    let started_round = c.battle.as_ref().unwrap().round;
    c.battle
        .as_mut()
        .unwrap()
        .flow
        .as_mut()
        .unwrap()
        .battlefield
        .rules
        .push(pokeverse_core::combat::field::FieldRule {
            id: id(),
            kind: kind.into(),
            source: source.into(),
            scope: scope.into(),
            rounds,
            parameter,
            started_round,
        });
}
#[test]
fn completion_a12_rapid_spin_cleans_own_side_and_ongoing_without_removing_scene_blocks() {
    use pokeverse_core::combat::field;
    let (c, a, t) = setup("Bind");
    let mut c = resolve(&pending(&c, &a, &t, "Bind"));
    turn(&mut c, &a, "Mean Look");
    let mut c = resolve(&pending(&c, &a, &t, "Mean Look"));
    let own = format!("side:{}", p(&c, &t).side);
    let other = format!("side:{}", p(&c, &a).side);
    saved_field_rule(&mut c, "Spikes", "spin-fixture", "all", None, 0);
    saved_field_rule(&mut c, "Sticky Web", "spin-fixture", &own, None, 0);
    saved_field_rule(&mut c, "Stealth Rock", "spin-fixture", &other, None, 0);
    saved_field_rule(&mut c, "Grassy Terrain", "spin-fixture", "all", Some(4), 0);
    saved_field_rule(&mut c, "Reflect", "spin-fixture", &own, Some(4), 0);
    c.battle
        .as_mut()
        .unwrap()
        .flow
        .as_mut()
        .unwrap()
        .special
        .effects
        .push(special::TimedEffect {
            name: "Leech Seed".into(),
            source: a.clone(),
            target: t.clone(),
            rounds: None,
            amount: 2,
            started: 0,
            slot: String::new(),
        });
    turn(&mut c, &t, "Rapid Spin");
    let c = resolve(&pending(&c, &t, &a, "Rapid Spin"));
    assert_eq!(stat(&c, &t, "Dexterity"), 1);
    assert!(completion::blocked(&c, &t), "Mean Look remains");
    assert!(!c
        .battle
        .as_ref()
        .unwrap()
        .flow
        .as_ref()
        .unwrap()
        .special
        .effects
        .iter()
        .any(|e| e.target == t && (e.name.starts_with("ongoing:") || e.name == "Leech Seed")));
    assert!(!field::has(&c, "Spikes", p(&c, &t)));
    assert!(!field::has(&c, "Sticky Web", p(&c, &t)));
    assert!(
        field::has(&c, "Spikes", p(&c, &a)),
        "global hazard retained on other side"
    );
    assert!(field::has(&c, "Stealth Rock", p(&c, &a)));
    assert!(!field::has(&c, "Grassy Terrain", p(&c, &t)));
    assert!(field::has(&c, "Grassy Terrain", p(&c, &a)));
    assert!(field::has(&c, "Reflect", p(&c, &t)));
}
#[test]
fn completion_a12_terrain_attacks_validate_declaration_and_remove_all_terrain_scopes() {
    use pokeverse_core::combat::field;
    for name in ["Ice Spinner", "Steel Roller"] {
        let (mut c, a, t) = setup(name);
        let action = super::targeting_tests::attack(&a, vec![t.clone()], name);
        assert_eq!(
            rules::dice_count(&c, &action, &catalog()).is_err(),
            name == "Steel Roller"
        );
        let own = format!("side:{}", p(&c, &a).side);
        let other = format!("side:{}", p(&c, &t).side);
        saved_field_rule(
            &mut c,
            "Grassy Terrain",
            "terrain-fixture",
            &own,
            Some(4),
            0,
        );
        saved_field_rule(
            &mut c,
            "Electric Terrain",
            "terrain-fixture",
            &other,
            Some(3),
            0,
        );
        saved_field_rule(&mut c, "Reflect", "terrain-fixture", &own, Some(2), 0);
        let c = resolve(&pending(&c, &a, &t, name));
        assert!(!c
            .battle
            .as_ref()
            .unwrap()
            .flow
            .as_ref()
            .unwrap()
            .battlefield
            .rules
            .iter()
            .any(|r| r.kind.ends_with("Terrain")));
        assert!(field::has(&c, "Reflect", p(&c, &a)));
    }
}
#[test]
fn completion_a12_terrain_cleanup_survives_target_faint_and_old_encounters_keep_fallback() {
    use pokeverse_core::combat::field;
    let (mut c, a, t) = setup("Ice Spinner");
    pm(&mut c, &t).hp = 1;
    saved_field_rule(
        &mut c,
        "Grassy Terrain",
        "terrain-fixture",
        "all",
        Some(4),
        0,
    );
    let c = pending(&c, &a, &t, "Ice Spinner");
    assert_eq!(p(&c, &t).hp, 0);
    let c = resolve(&c);
    assert!(!field::has(&c, "Grassy Terrain", p(&c, &a)));
    let (mut c, a, t) = setup("Ice Spinner");
    c.battle.as_mut().unwrap().flow.as_mut().unwrap().completion =
        Box::new(completion::initial(STACK_STAT_MOVES_ENGINE));
    let c = pending(&c, &a, &t, "Ice Spinner");
    assert_eq!(
        battle::transition(&c, "gm", &cmd(&c), vec![], &catalog())
            .unwrap_err()
            .code,
        "manual_rule"
    );
}
#[test]
fn completion_a12_immunity_and_sheer_force_preserve_terrain_when_effect_is_blocked() {
    use pokeverse_core::combat::field;
    let (mut c, a, t) = setup("Ice Spinner");
    pm(&mut c, &t).selected_ability = "Wonder Guard".into();
    saved_field_rule(
        &mut c,
        "Grassy Terrain",
        "terrain-fixture",
        "all",
        Some(4),
        0,
    );
    let c = resolve(&pending(&c, &a, &t, "Ice Spinner"));
    assert!(field::has(&c, "Grassy Terrain", p(&c, &a)));
    let (mut c, a, t) = setup("Ice Spinner");
    pm(&mut c, &a).selected_ability = "Sheer Force".into();
    c.battle
        .as_mut()
        .unwrap()
        .flow
        .as_mut()
        .unwrap()
        .provenance_rules = true;
    saved_field_rule(
        &mut c,
        "Grassy Terrain",
        "terrain-fixture",
        "all",
        Some(4),
        0,
    );
    let c = decision(
        &c,
        "gm",
        Action::ChooseSheerForce {
            combatant_id: a.clone(),
            ignore_added_effects: true,
            reason: "Trade terrain removal for damage".into(),
        },
    );
    let c = pending(&c, &a, &t, "Ice Spinner");
    assert!(c
        .battle
        .as_ref()
        .unwrap()
        .flow
        .as_ref()
        .unwrap()
        .queue
        .is_empty());
    assert!(field::has(&c, "Grassy Terrain", p(&c, &a)));
}
fn refresh_field(c: &mut Campaign) {
    let before = c.clone();
    pokeverse_core::combat::field::lifecycle(&before, c, &catalog()).unwrap();
}
#[test]
fn completion_a13_source_type_attacks_use_current_main_or_secondary_type_with_stab() {
    use pokeverse_core::combat::field;
    for name in [
        "Ivy Cudgel",
        "Raging Bull",
        "Multi-Attack",
        "Revelation Dance",
    ] {
        let (mut c, a, t) = setup(name);
        set_species(&mut c, &a, "Charizard");
        set_species(&mut c, &t, "Mawile");
        refresh_field(&mut c);
        let secondary = ["Ivy Cudgel", "Raging Bull"].contains(&name);
        let m = catalog().find("moves", "Name", name).unwrap();
        let resolved = field::move_data(&c, p(&c, &a), &m);
        assert_eq!(
            resolved["Type"],
            if secondary { "Flying" } else { "Fire" },
            "{name}"
        );
        let queued = ordinary_accuracy(&c, &a, &t, name);
        let pool = queued_damage_pool(&queued);
        assert_eq!(pool.stab, 1, "{name}");
        assert_eq!(pool.effectiveness, if secondary { -1 } else { 1 }, "{name}");
        let after = roll(&queued, "gm", &damage_command(&queued), 1);
        assert!(after
            .battle
            .as_ref()
            .unwrap()
            .flow
            .as_ref()
            .unwrap()
            .queue
            .is_empty());
        set_species(&mut c, &a, "Eevee");
        refresh_field(&mut c);
        assert_eq!(
            field::move_data(&c, p(&c, &a), &m)["Type"],
            "Normal",
            "{name} single-type fallback"
        );
        let command = Action::Battlefield {
            command: field::FieldCommand::Typing {
                combatant_id: a.clone(),
                mode: "replace".into(),
                types: vec!["Water".into(), "Electric".into()],
            },
            reason: "Confirm current battle typing".into(),
        };
        let c = decision(&c, "gm", command);
        assert_eq!(
            field::move_data(&c, p(&c, &a), &m)["Type"],
            if secondary { "Electric" } else { "Water" }
        );
    }
}
#[test]
fn completion_a13_terrain_pulse_and_psyblade_use_exact_context_bonuses() {
    use pokeverse_core::combat::field;
    for (terrain, tpe) in [
        ("Electric Terrain", "Electric"),
        ("Grassy Terrain", "Grass"),
        ("Misty Terrain", "Fairy"),
        ("Psychic Terrain", "Psychic"),
    ] {
        let (mut c, a, t) = setup("Terrain Pulse");
        let scope = format!("side:{}", p(&c, &a).side);
        saved_field_rule(&mut c, terrain, "context-fixture", &scope, Some(4), 0);
        refresh_field(&mut c);
        let m = catalog().find("moves", "Name", "Terrain Pulse").unwrap();
        let m = field::move_data(&c, p(&c, &a), &m);
        assert_eq!(m["Type"], tpe);
        let mut control = m.clone();
        control["Name"] = "Terrain control".into();
        assert_eq!(
            field::bonus(&c, p(&c, &a), &m) - field::bonus(&c, p(&c, &a), &control),
            2
        );
        let after = pending(&c, &a, &t, "Terrain Pulse");
        assert!(after
            .battle
            .as_ref()
            .unwrap()
            .flow
            .as_ref()
            .unwrap()
            .queue
            .is_empty());
    }
    let (mut c, a, t) = setup("Psyblade");
    let m = catalog().find("moves", "Name", "Psyblade").unwrap();
    assert_eq!(completion::damage_bonus(&c, p(&c, &a), &m), 0);
    let scope = format!("side:{}", p(&c, &t).side);
    saved_field_rule(
        &mut c,
        "Electric Terrain",
        "context-fixture",
        &scope,
        Some(4),
        0,
    );
    assert_eq!(
        completion::damage_bonus(&c, p(&c, &a), &m),
        0,
        "opposing terrain does not reach user"
    );
    saved_field_rule(
        &mut c,
        "Electric Terrain",
        "context-fixture",
        "all",
        Some(4),
        0,
    );
    assert_eq!(completion::damage_bonus(&c, p(&c, &a), &m), 2);
    let after = pending(&c, &a, &t, "Psyblade");
    assert!(after
        .battle
        .as_ref()
        .unwrap()
        .flow
        .as_ref()
        .unwrap()
        .queue
        .is_empty());
}
#[test]
fn completion_a13_acrobatics_uses_held_item_presence_and_old_encounters_keep_original_type() {
    use pokeverse_core::combat::{field, items};
    let (mut c, a, t) = setup("Acrobatics");
    let m = catalog().find("moves", "Name", "Acrobatics").unwrap();
    assert_eq!(completion::damage_bonus(&c, p(&c, &a), &m), 0);
    let sid = p(&c, &a).sheet_id.clone();
    let mut s = c.sheets[&sid].clone();
    s.inventory.insert("Leftovers".into(), 1);
    c.sheets.insert(
        sid,
        items::equip(&s, "Leftovers", "acrobatics-item", &catalog()).unwrap(),
    );
    let f = c.battle.as_mut().unwrap().flow.as_mut().unwrap();
    f.items.enabled = true;
    f.items.completion.enabled = true;
    items::initialize(&mut c, &catalog()).unwrap();
    items::completion::initialize(&mut c, &catalog());
    assert_eq!(completion::damage_bonus(&c, p(&c, &a), &m), -2);
    let after = pending(&c, &a, &t, "Acrobatics");
    assert!(after
        .battle
        .as_ref()
        .unwrap()
        .flow
        .as_ref()
        .unwrap()
        .queue
        .is_empty());
    let (mut c, a, _) = setup("Revelation Dance");
    set_species(&mut c, &a, "Charizard");
    refresh_field(&mut c);
    c.battle.as_mut().unwrap().flow.as_mut().unwrap().completion =
        Box::new(completion::initial(FIELD_CLEANSE_MOVES_ENGINE));
    let m = catalog().find("moves", "Name", "Revelation Dance").unwrap();
    assert_eq!(field::move_data(&c, p(&c, &a), &m)["Type"], m["Type"]);
}
#[test]
fn completion_a14_self_damage_uses_exact_half_hp_dice_and_flat_damage() {
    for (name, hp, max_hp, dice, loss, keys, amount) in [
        ("Belly Drum", 11, 21, 10, 10, vec!["Strength"], 3),
        (
            "Clangorous Soul",
            9,
            21,
            10,
            10,
            vec![
                "Strength",
                "Dexterity",
                "Special",
                "Defense",
                "SpecialDefense",
            ],
            1,
        ),
        (
            "Fillet Away",
            9,
            21,
            0,
            2,
            vec!["Strength", "Dexterity", "Special"],
            2,
        ),
    ] {
        let (mut c, a, _) = setup(name);
        pm(&mut c, &a).hp = hp;
        pm(&mut c, &a).max_hp = max_hp;
        // Keep the actor conscious to inspect buffs when the whole self-damage pool succeeds.
        if name == "Clangorous Soul" {
            pm(&mut c, &a).hp = 15;
        }
        let c = pending(&c, &a, &a, name);
        let hp = p(&c, &a).hp;
        assert_eq!(
            rules::dice_count(&c, &cmd(&c), &catalog()).unwrap(),
            dice,
            "{name}"
        );
        assert!(
            battle::transition(&c, "gm", &cmd(&c), vec![6; dice as usize + 1], &catalog()).is_err()
        );
        let after = roll(&c, "gm", &cmd(&c), 4);
        assert_eq!(p(&after, &a).hp, (hp - loss).max(0), "{name}");
        for key in keys {
            assert_eq!(stat(&after, &a, key), amount, "{name} {key}");
        }
        assert_eq!(
            serde_json::to_value(&c.sheets).unwrap(),
            serde_json::to_value(&after.sheets).unwrap()
        );
    }
    let (mut c, a, _) = setup("Belly Drum");
    pm(&mut c, &a).hp = 10;
    pm(&mut c, &a).max_hp = 21;
    let cast = super::targeting_tests::attack(&a, vec![a.clone()], "Belly Drum");
    let error = rules::dice_count(&c, &cast, &catalog()).unwrap_err();
    assert!(error.message.contains("could faint"));
}
#[test]
fn completion_a14_self_damage_is_not_chance_and_retains_indirect_protection() {
    let (mut c, a, _) = setup("Belly Drum");
    pm(&mut c, &a).selected_ability = "Serene Grace".into();
    pm(&mut c, &a).hp = 11;
    pm(&mut c, &a).max_hp = 21;
    let c = pending(&c, &a, &a, "Belly Drum");
    assert_eq!(rules::dice_count(&c, &cmd(&c), &catalog()).unwrap(), 10);
    let after = roll(&c, "gm", &cmd(&c), 1);
    assert_eq!(p(&after, &a).hp, 11);
    assert_eq!(stat(&after, &a, "Strength"), 3);
    for name in ["Belly Drum", "Clangorous Soul", "Fillet Away"] {
        let (mut c, a, _) = setup(name);
        pm(&mut c, &a).selected_ability = "Magic Guard".into();
        let c = resolve(&pending(&c, &a, &a, name));
        assert_eq!(p(&c, &a).hp, 100, "{name}");
        assert!(stat(&c, &a, "Strength") > 0);
    }
}
#[test]
fn completion_a14_no_retreat_and_octolock_block_independently_of_stat_protection() {
    let (c, a, _) = setup("No Retreat");
    let c = resolve(&pending(&c, &a, &a, "No Retreat"));
    assert!(completion::blocked(&c, &a));
    for key in [
        "Strength",
        "Dexterity",
        "Special",
        "Defense",
        "SpecialDefense",
    ] {
        assert_eq!(stat(&c, &a, key), 1);
    }
    for ability in ["", "Clear Body", "Run Away"] {
        let (mut c, a, t) = setup("Octolock");
        pm(&mut c, &t).selected_ability = ability.into();
        let c = resolve(&pending(&c, &a, &t, "Octolock"));
        assert_eq!(completion::blocked(&c, &t), ability != "Run Away");
        for key in ["Defense", "SpecialDefense"] {
            assert_eq!(
                stat(&c, &t, key),
                if ability == "Clear Body" { 0 } else { -1 }
            );
        }
    }
    let (mut c, a, _) = setup("Belly Drum");
    c.battle.as_mut().unwrap().flow.as_mut().unwrap().completion =
        Box::new(completion::initial(CONTEXT_DAMAGE_MOVES_ENGINE));
    let c = pending(&c, &a, &a, "Belly Drum");
    assert_eq!(
        battle::transition(&c, "gm", &cmd(&c), vec![], &catalog())
            .unwrap_err()
            .code,
        "manual_rule"
    );
}
#[test]
fn completion_a15_taunt_blocks_support_moves_preserves_maneuvers_and_expires_after_four_rounds() {
    let (c, a, t) = setup("Taunt");
    let mut c = resolve(&pending(&c, &a, &t, "Taunt"));
    for _ in 0..4 {
        turn(&mut c, &t, "Rest");
        let support = super::targeting_tests::attack(&t, vec![t.clone()], "Rest");
        assert!(rules::dice_count(&c, &support, &catalog()).is_err());
        let attack = super::targeting_tests::attack(&t, vec![a.clone()], "Tackle");
        rules::dice_count(&c, &attack, &catalog()).expect("Taunt must permit Tackle");
        turn(&mut c, &t, "Evasion");
        let maneuver = super::targeting_tests::attack(&t, vec![t.clone()], "Evasion");
        rules::dice_count(&c, &maneuver, &catalog()).expect("Taunt must permit Evasion");
        c = round_end(&c);
    }
    turn(&mut c, &t, "Rest");
    assert!(rules::dice_count(
        &c,
        &super::targeting_tests::attack(&t, vec![t.clone()], "Rest"),
        &catalog()
    )
    .is_ok());
}
#[test]
fn completion_a15_throat_chop_blocks_sound_and_survives_public_switching_until_faint() {
    let (mut c, a, t) = setup("Throat Chop");
    let incoming = reserve(&mut c, &t);
    let mut c = resolve(&pending(&c, &a, &t, "Throat Chop"));
    turn(&mut c, &t, "Hyper Voice");
    let sound = super::targeting_tests::attack(&t, vec![a.clone()], "Hyper Voice");
    assert!(rules::dice_count(&c, &sound, &catalog()).is_err());
    let attack = super::targeting_tests::attack(&t, vec![a.clone()], "Tackle");
    assert!(rules::dice_count(&c, &attack, &catalog()).is_ok());
    let c = decision(
        &c,
        "gm",
        Action::SwitchPokemon {
            outgoing_id: t.clone(),
            incoming_id: incoming.clone(),
            gm_override: false,
            reason: "Switch while silenced".into(),
        },
    );
    assert!(!p(&c, &t).deployed);
    assert!(c
        .battle
        .as_ref()
        .unwrap()
        .flow
        .as_ref()
        .unwrap()
        .special
        .effects
        .iter()
        .any(|e| e.name == "Throat Chop" && e.target == t));
    assert!(!c
        .battle
        .as_ref()
        .unwrap()
        .flow
        .as_ref()
        .unwrap()
        .special
        .effects
        .iter()
        .any(|e| e.name == "Throat Chop" && e.target == incoming));
    let mut saved: Campaign = serde_json::from_value(serde_json::to_value(&c).unwrap()).unwrap();
    pm(&mut saved, &t).hp = 0;
    special::lifecycle(&c, &mut saved, &catalog()).unwrap();
    assert!(!saved
        .battle
        .as_ref()
        .unwrap()
        .flow
        .as_ref()
        .unwrap()
        .special
        .effects
        .iter()
        .any(|e| e.name == "Throat Chop"));
}
#[test]
fn completion_a15_imprison_uses_current_caster_moves_and_ends_on_caster_departure() {
    let (c, a, t) = setup("Imprison");
    let mut c = resolve(&pending(&c, &a, &a, "Imprison"));
    turn(&mut c, &t, "Tackle");
    let attack = super::targeting_tests::attack(&t, vec![a.clone()], "Tackle");
    assert!(rules::dice_count(&c, &attack, &catalog()).is_err());
    let sid = p(&c, &a).sheet_id.clone();
    c.sheets
        .get_mut(&sid)
        .unwrap()
        .moves
        .retain(|n| n != "Tackle");
    assert!(rules::dice_count(&c, &attack, &catalog()).is_ok());
    c.sheets.get_mut(&sid).unwrap().moves.push("Tackle".into());
    assert!(rules::dice_count(&c, &attack, &catalog()).is_err());
    let before = c.clone();
    pm(&mut c, &a).deployed = false;
    special::lifecycle(&before, &mut c, &catalog()).unwrap();
    assert!(!c
        .battle
        .as_ref()
        .unwrap()
        .flow
        .as_ref()
        .unwrap()
        .special
        .effects
        .iter()
        .any(|e| e.name == "Imprison"));
}
#[test]
fn completion_a15_protection_gm_clearing_and_historical_states_keep_authority() {
    let (mut c, a, t) = setup("Taunt");
    pm(&mut c, &t).selected_ability = "Aroma Veil".into();
    let c = resolve(&pending(&c, &a, &t, "Taunt"));
    assert!(!c
        .battle
        .as_ref()
        .unwrap()
        .flow
        .as_ref()
        .unwrap()
        .special
        .effects
        .iter()
        .any(|e| e.name == "Taunt"));
    let (c, a, t) = setup("Taunt");
    let c = resolve(&pending(&c, &a, &t, "Taunt"));
    let clear = Action::SetStatus {
        combatant_id: t.clone(),
        kind: "Taunt".into(),
        detail: String::new(),
        rounds: None,
        remove: true,
        reason: "GM ends Taunt".into(),
    };
    assert!(battle::transition(&c, "intruder", &clear, vec![], &catalog()).is_err());
    let mut c = decision(&c, "gm", clear);
    turn(&mut c, &t, "Rest");
    assert!(rules::dice_count(
        &c,
        &super::targeting_tests::attack(&t, vec![t.clone()], "Rest"),
        &catalog()
    )
    .is_ok());
    let (mut c, a, t) = setup("Taunt");
    c.battle.as_mut().unwrap().flow.as_mut().unwrap().completion =
        Box::new(completion::initial(COST_STAT_MOVES_ENGINE));
    let c = pending(&c, &a, &t, "Taunt");
    assert_eq!(
        battle::transition(&c, "gm", &cmd(&c), vec![], &catalog())
            .unwrap_err()
            .code,
        "manual_rule"
    );
}
#[test]
fn completion_a16_previous_round_limits_record_public_attempts_and_allow_after_a_gap() {
    for name in ["Blood Moon", "Gigaton Hammer"] {
        let (c, a, t) = setup(name);
        let c = pending(&c, &a, &t, name);
        assert!(c
            .battle
            .as_ref()
            .unwrap()
            .flow
            .as_ref()
            .unwrap()
            .queue
            .is_empty());
        assert!(c
            .battle
            .as_ref()
            .unwrap()
            .flow
            .as_ref()
            .unwrap()
            .completion
            .uses
            .iter()
            .any(|u| u.actor == a && u.name == name && u.round == 1));
        let mut next = round_end(&c);
        turn(&mut next, &a, name);
        let action = super::targeting_tests::attack(&a, vec![t.clone()], name);
        assert!(
            rules::dice_count(&next, &action, &catalog()).is_err(),
            "{name}"
        );
        let mut next = round_end(&next);
        turn(&mut next, &a, name);
        assert!(
            rules::dice_count(&next, &action, &catalog()).is_ok(),
            "{name}"
        );
    }
}
#[test]
fn completion_a16_failed_clash_counts_as_using_blood_moon() {
    let (mut c, a, t) = setup("Tackle");
    let sid = p(&c, &t).sheet_id.clone();
    c.sheets
        .get_mut(&sid)
        .unwrap()
        .moves
        .push("Blood Moon".into());
    let action = super::targeting_tests::attack(&a, vec![t.clone()], "Tackle");
    let c = roll(&c, "gm", &action, 6);
    let clash = Action::React {
        combatant_id: t.clone(),
        kind: "clash".into(),
        move_name: "Blood Moon".into(),
        reason: "Attempt Blood Moon Clash".into(),
    };
    let c = roll(&c, "gm", &clash, 1);
    assert!(c
        .battle
        .as_ref()
        .unwrap()
        .flow
        .as_ref()
        .unwrap()
        .completion
        .uses
        .iter()
        .any(|u| u.actor == t && u.name == "Blood Moon"));
    let c = roll(&c, "gm", &damage_command(&c), 1);
    let mut c = round_end(&c);
    turn(&mut c, &t, "Blood Moon");
    assert!(rules::dice_count(
        &c,
        &super::targeting_tests::attack(&t, vec![a.clone()], "Blood Moon"),
        &catalog()
    )
    .is_err());
}
#[test]
fn completion_a16_disable_selects_only_last_move_and_replaces_the_previous_disable() {
    let (mut c, a, t) = setup("Disable");
    let action = super::targeting_tests::attack(&a, vec![t.clone()], "Disable");
    assert!(rules::dice_count(&c, &action, &catalog()).is_err());
    turn(&mut c, &t, "Tackle");
    let mut c = pending(&c, &t, &a, "Tackle");
    turn(&mut c, &a, "Disable");
    let mut c = resolve(&pending(&c, &a, &t, "Disable"));
    turn(&mut c, &t, "Tackle");
    assert!(rules::dice_count(
        &c,
        &super::targeting_tests::attack(&t, vec![a.clone()], "Tackle"),
        &catalog()
    )
    .is_err());
    turn(&mut c, &t, "Quick Attack");
    let mut c = pending(&c, &t, &a, "Quick Attack");
    turn(&mut c, &a, "Disable");
    let mut c = resolve(&pending(&c, &a, &t, "Disable"));
    let effects = &c
        .battle
        .as_ref()
        .unwrap()
        .flow
        .as_ref()
        .unwrap()
        .special
        .effects;
    assert_eq!(
        effects
            .iter()
            .filter(|e| e.target == t && e.name.starts_with("Disable:"))
            .count(),
        1
    );
    assert!(effects
        .iter()
        .any(|e| e.target == t && e.name == "Disable:Quick Attack"));
    turn(&mut c, &t, "Tackle");
    assert!(rules::dice_count(
        &c,
        &super::targeting_tests::attack(&t, vec![a.clone()], "Tackle"),
        &catalog()
    )
    .is_ok());
    turn(&mut c, &t, "Quick Attack");
    assert!(rules::dice_count(
        &c,
        &super::targeting_tests::attack(&t, vec![a.clone()], "Quick Attack"),
        &catalog()
    )
    .is_err());
}
#[test]
fn completion_a16_torment_tracks_the_previous_round_dynamically() {
    let (mut c, a, t) = setup("Torment");
    turn(&mut c, &t, "Tackle");
    let mut c = pending(&c, &t, &a, "Tackle");
    turn(&mut c, &a, "Torment");
    let c = resolve(&pending(&c, &a, &t, "Torment"));
    let mut c = round_end(&c);
    turn(&mut c, &t, "Tackle");
    assert!(rules::dice_count(
        &c,
        &super::targeting_tests::attack(&t, vec![a.clone()], "Tackle"),
        &catalog()
    )
    .is_err());
    turn(&mut c, &t, "Quick Attack");
    let c = pending(&c, &t, &a, "Quick Attack");
    let mut c = round_end(&c);
    turn(&mut c, &t, "Tackle");
    assert!(rules::dice_count(
        &c,
        &super::targeting_tests::attack(&t, vec![a.clone()], "Tackle"),
        &catalog()
    )
    .is_ok());
    turn(&mut c, &t, "Quick Attack");
    assert!(rules::dice_count(
        &c,
        &super::targeting_tests::attack(&t, vec![a.clone()], "Quick Attack"),
        &catalog()
    )
    .is_err());
}
#[test]
fn completion_a16_history_survives_save_and_undo_and_old_states_default_empty() {
    let (c, a, t) = setup("Blood Moon");
    let action = super::targeting_tests::attack(&a, vec![t.clone()], "Blood Moon");
    let c = roll(&c, "gm", &action, 6);
    assert_eq!(
        c.battle
            .as_ref()
            .unwrap()
            .flow
            .as_ref()
            .unwrap()
            .completion
            .uses
            .len(),
        1
    );
    let saved: Campaign = serde_json::from_value(serde_json::to_value(&c).unwrap()).unwrap();
    assert_eq!(
        saved
            .battle
            .as_ref()
            .unwrap()
            .flow
            .as_ref()
            .unwrap()
            .completion
            .uses[0]
            .name,
        "Blood Moon"
    );
    let restored = decision(
        &c,
        "gm",
        Action::RollbackBattle {
            event_sequence: c.battle_undo.last().unwrap().event_sequence,
            reason: "Undo move declaration and history".into(),
        },
    );
    assert!(restored
        .battle
        .as_ref()
        .unwrap()
        .flow
        .as_ref()
        .unwrap()
        .completion
        .uses
        .is_empty());
    let state: completion::MoveCompletionState =
        serde_json::from_value(serde_json::json!({"blocks":["MOVE-A15"]})).unwrap();
    assert!(state.uses.is_empty());
    assert!(state.entered.is_empty());
    let (mut c, a, t) = setup("Blood Moon");
    c.battle.as_mut().unwrap().flow.as_mut().unwrap().completion =
        Box::new(completion::initial(MOVE_RESTRICTIONS_ENGINE));
    let c = pending(&c, &a, &t, "Blood Moon");
    assert_eq!(
        battle::transition(&c, "gm", &cmd(&c), vec![], &catalog())
            .unwrap_err()
            .code,
        "manual_rule"
    );
}
#[test]
fn completion_a16_public_switch_records_actual_deployment_round_without_guessing_eligibility() {
    let (mut c, a, _) = setup("Blood Moon");
    let incoming = reserve(&mut c, &a);
    let round = c.battle.as_ref().unwrap().round;
    let c = decision(
        &c,
        "gm",
        Action::SwitchPokemon {
            outgoing_id: a.clone(),
            incoming_id: incoming.clone(),
            gm_override: false,
            reason: "Record reserve deployment".into(),
        },
    );
    assert_eq!(
        c.battle
            .as_ref()
            .unwrap()
            .flow
            .as_ref()
            .unwrap()
            .completion
            .entered
            .get(&incoming),
        Some(&round)
    );
    assert_eq!(p(&c, &incoming).available_round, round + 1);
}
fn bypass_attack(c: &Campaign, a: &str, t: &str, name: &str) -> Campaign {
    let c = ordinary_accuracy(c, a, t, name);
    let mut c = roll(&c, "gm", &damage_command(&c), 6);
    if !c
        .battle
        .as_ref()
        .unwrap()
        .flow
        .as_ref()
        .unwrap()
        .queue
        .is_empty()
    {
        c = resolve(&c);
    }
    c
}
#[test]
fn completion_a17_all_four_bypass_shields_and_only_printed_force_fields() {
    for name in [
        "Hyper Drill",
        "Hyperspace Hole",
        "Mighty Cleave",
        "Hyperspace Fury",
    ] {
        let (mut c, a, t) = setup(name);
        set_species(&mut c, &t, "Eevee");
        refresh_field(&mut c);
        let baseline = bypass_attack(&c, &a, &t, name);
        let base = 100 - p(&baseline, &t).hp;
        let side = format!("side:{}", p(&c, &t).side);
        saved_field_rule(&mut c, "Reflect", "bypass-fixture", &side, Some(4), 3);
        saved_field_rule(&mut c, "Light Screen", "bypass-fixture", &side, Some(4), 3);
        let round = c.battle.as_ref().unwrap().round;
        c.battle
            .as_mut()
            .unwrap()
            .flow
            .as_mut()
            .unwrap()
            .special
            .shields
            .insert(
                t.clone(),
                special::Shield {
                    name: "Protect".into(),
                    source: t.clone(),
                    round,
                    armed_turn: 1,
                    available: true,
                },
            );
        let after = bypass_attack(&c, &a, &t, name);
        let damage = 100 - p(&after, &t).hp;
        assert_eq!(
            damage,
            if name == "Hyper Drill" {
                (base - 3).max(0)
            } else {
                base
            },
            "{name}"
        );
        assert_eq!(
            stat(&after, &a, "Defense"),
            if name == "Hyperspace Fury" { -1 } else { 0 },
            "{name}"
        );
        assert!(after
            .battle
            .as_ref()
            .unwrap()
            .flow
            .as_ref()
            .unwrap()
            .queue
            .is_empty());
    }
}
#[test]
fn completion_a17_mighty_cleave_retains_environment_reduction_and_earlier_engine_behavior() {
    use pokeverse_core::combat::field;
    let (mut c, a, t) = setup("Mighty Cleave");
    let side = format!("side:{}", p(&c, &t).side);
    saved_field_rule(&mut c, "Reflect", "bypass-fixture", &side, Some(4), 3);
    saved_field_rule(&mut c, "flowers", "bypass-fixture", "all", Some(4), 0);
    let m = field::move_data(
        &c,
        p(&c, &a),
        &catalog().find("moves", "Name", "Mighty Cleave").unwrap(),
    );
    assert_eq!(
        field::reduction(&c, p(&c, &a), p(&c, &t), &m),
        2,
        "environment still applies"
    );
    c.battle.as_mut().unwrap().flow.as_mut().unwrap().completion =
        Box::new(completion::initial(MOVE_HISTORY_ENGINE));
    assert_eq!(
        field::reduction(&c, p(&c, &a), p(&c, &t), &m),
        5,
        "historical field reduction remains"
    );
    let c = pending(&c, &a, &t, "Mighty Cleave");
    assert_eq!(
        battle::transition(&c, "gm", &cmd(&c), vec![], &catalog())
            .unwrap_err()
            .code,
        "manual_rule"
    );
}
#[test]
fn completion_a17_hyperspace_hole_ignores_defense_and_fury_self_drop_survives_target_faint() {
    let (c, a, t) = setup("Hyperspace Hole");
    let queued = ordinary_accuracy(&c, &a, &t, "Hyperspace Hole");
    assert_eq!(queued_damage_pool(&queued).defense, 0);
    let (mut c, a, t) = setup("Hyperspace Fury");
    pm(&mut c, &t).hp = 1;
    let c = pending(&c, &a, &t, "Hyperspace Fury");
    assert_eq!(p(&c, &t).hp, 0);
    let c = resolve(&c);
    assert_eq!(stat(&c, &a, "Defense"), -1);
}
#[test]
fn completion_a18_all_nine_attack_paths_finish_and_install_only_printed_grounding() {
    for name in [
        "Earthquake",
        "Gust",
        "Sky Uppercut",
        "Surf",
        "Freeze Dry",
        "Origin Pulse",
        "Precipice Blades",
        "Smack Down",
        "Thousand Arrows",
    ] {
        let (c, a, t) = setup(name);
        let mut c = pending(&c, &a, &t, name);
        let grounding = ["Smack Down", "Thousand Arrows"].contains(&name);
        if grounding {
            c = resolve(&c);
        }
        assert!(
            c.battle
                .as_ref()
                .unwrap()
                .flow
                .as_ref()
                .unwrap()
                .queue
                .is_empty(),
            "{name}"
        );
        assert_eq!(completion::grounded(&c, p(&c, &t)), grounding, "{name}");
    }
}
#[test]
fn completion_a18_public_attacks_reach_only_the_reviewed_hidden_charge_targets() {
    for (name, hidden) in [
        ("Earthquake", "Dig"),
        ("Gust", "Fly"),
        ("Sky Uppercut", "Bounce"),
        ("Surf", "Dive"),
        ("Freeze Dry", "Dive"),
        ("Origin Pulse", "Phantom Force"),
        ("Precipice Blades", "Shadow Force"),
        ("Smack Down", "Fly"),
    ] {
        let (c, a, t) = setup(hidden);
        let charge = super::targeting_tests::attack(&a, vec![t.clone()], hidden);
        let mut c = roll(&c, "gm", &charge, 6);
        assert!(
            c.battle
                .as_ref()
                .unwrap()
                .flow
                .as_ref()
                .unwrap()
                .special
                .charges
                .contains_key(&a),
            "{hidden}"
        );
        turn(&mut c, &t, name);
        let mut after = pending(&c, &t, &a, name);
        if name == "Smack Down" {
            after = resolve(&after);
        }
        assert!(
            after
                .battle
                .as_ref()
                .unwrap()
                .flow
                .as_ref()
                .unwrap()
                .queue
                .is_empty(),
            "{name} against {hidden}"
        );
    }
    let (c, a, t) = setup("Dive");
    let charge = super::targeting_tests::attack(&a, vec![t.clone()], "Dive");
    let mut c = roll(&c, "gm", &charge, 6);
    turn(&mut c, &t, "Freeze Dry");
    assert!(special::vulnerable(&c, &a, "Freeze Dry"));
    turn(&mut c, &t, "Gust");
    assert!(rules::dice_count(
        &c,
        &super::targeting_tests::attack(&t, vec![a.clone()], "Gust"),
        &catalog()
    )
    .is_err());
}
#[test]
fn completion_a18_water_effectiveness_and_printed_type_immunities_use_real_damage_pools() {
    for species in ["Mudkip", "Gyarados", "Empoleon"] {
        let (mut c, a, t) = setup("Freeze Dry");
        set_species(&mut c, &t, species);
        refresh_field(&mut c);
        let queued = ordinary_accuracy(&c, &a, &t, "Freeze Dry");
        assert_eq!(queued_damage_pool(&queued).effectiveness, 1, "{species}");
    }
    for (name, ability, species) in [
        ("Origin Pulse", "Water Absorb", "Eevee"),
        ("Precipice Blades", "Levitate", "Charizard"),
        ("Thousand Arrows", "Levitate", "Charizard"),
        ("Thousand Arrows", "Wonder Guard", "Eevee"),
    ] {
        let (mut c, a, t) = setup(name);
        set_species(&mut c, &t, species);
        pm(&mut c, &t).selected_ability = ability.into();
        refresh_field(&mut c);
        let queued = ordinary_accuracy(&c, &a, &t, name);
        assert!(!queued_damage_pool(&queued).immune, "{name} {ability}");
    }
}
#[test]
fn completion_a18_grounding_removes_ground_move_immunity_until_public_recall() {
    use pokeverse_core::combat::field;
    for name in ["Smack Down", "Thousand Arrows"] {
        let (mut c, a, t) = setup(name);
        let incoming = reserve(&mut c, &t);
        set_species(&mut c, &t, "Charizard");
        pm(&mut c, &t).selected_ability = "Levitate".into();
        refresh_field(&mut c);
        let mut c = resolve(&pending(&c, &a, &t, name));
        assert!(field::grounded(&c, p(&c, &t), &catalog()));
        turn(&mut c, &a, "Earthquake");
        let queued = ordinary_accuracy(&c, &a, &t, "Earthquake");
        assert!(!queued_damage_pool(&queued).immune);
        let mut c = roll(&queued, "gm", &damage_command(&queued), 1);
        turn(&mut c, &t, "Tackle");
        let c = decision(
            &c,
            "gm",
            Action::SwitchPokemon {
                outgoing_id: t.clone(),
                incoming_id: incoming,
                gm_override: false,
                reason: "Recall grounded target".into(),
            },
        );
        assert!(!completion::grounded(&c, p(&c, &t)));
        assert!(!c
            .battle
            .as_ref()
            .unwrap()
            .flow
            .as_ref()
            .unwrap()
            .special
            .effects
            .iter()
            .any(|e| e.target == t && e.slot == "ground-immunity"));
    }
}
#[test]
fn completion_a18_shields_still_block_grounding_and_older_encounters_keep_immunity() {
    let (mut c, a, t) = setup("Thousand Arrows");
    set_species(&mut c, &t, "Charizard");
    let round = c.battle.as_ref().unwrap().round;
    c.battle
        .as_mut()
        .unwrap()
        .flow
        .as_mut()
        .unwrap()
        .special
        .shields
        .insert(
            t.clone(),
            special::Shield {
                name: "Protect".into(),
                source: t.clone(),
                round,
                armed_turn: 1,
                available: true,
            },
        );
    let c = resolve(&pending(&c, &a, &t, "Thousand Arrows"));
    assert!(!completion::grounded(&c, p(&c, &t)));
    let (mut c, a, t) = setup("Thousand Arrows");
    set_species(&mut c, &t, "Charizard");
    refresh_field(&mut c);
    c.battle.as_mut().unwrap().flow.as_mut().unwrap().completion =
        Box::new(completion::initial(BYPASS_ATTACKS_ENGINE));
    let queued = ordinary_accuracy(&c, &a, &t, "Thousand Arrows");
    assert!(queued_damage_pool(&queued).immune);
}
fn completion_item_command(command: pokeverse_core::combat::items::ItemCommand) -> Action {
    Action::HeldItem {
        command,
        reason: "Prepare existing move item context".into(),
    }
}
fn existing_item_move(name: &str, prepare: bool) -> (Campaign, String, String, String) {
    use pokeverse_core::combat::items::{self, ItemCommand};
    let (mut c, a, t) = setup(name);
    let sid = p(&c, &a).sheet_id.clone();
    let mut s = c.sheets[&sid].clone();
    s.inventory.insert("Oran Berry".into(), 1);
    c.sheets.insert(
        sid,
        items::equip(&s, "Oran Berry", "move-completion-item", &catalog()).unwrap(),
    );
    let f = c.battle.as_mut().unwrap().flow.as_mut().unwrap();
    f.items.enabled = true;
    f.items.completion.enabled = true;
    items::initialize(&mut c, &catalog()).unwrap();
    items::completion::initialize(&mut c, &catalog());
    let unit = items::held(&c, &a)[0].id.clone();
    if prepare {
        let owner = p(&c, &a).owner_id.clone();
        if name == "Natural Gift" {
            c = decision(
                &c,
                "gm",
                completion_item_command(ItemCommand::BerryFlavor {
                    unit_id: unit.clone(),
                    flavor: "Spicy".into(),
                }),
            );
            c = decision(
                &c,
                &owner,
                completion_item_command(ItemCommand::NaturalGift {
                    combatant_id: a.clone(),
                    unit_id: unit.clone(),
                }),
            );
        } else {
            c = decision(
                &c,
                &owner,
                completion_item_command(ItemCommand::Fling {
                    combatant_id: a.clone(),
                    unit_id: Some(unit.clone()),
                }),
            );
        }
    }
    (c, a, t, unit)
}
#[test]
fn completion_a19_cut_and_both_strength_names_finish_battle_damage_without_narrative_mutation() {
    for name in ["Cut", "Strength", "Strength "] {
        let (c, a, t) = setup(name);
        let sheets = serde_json::to_value(&c.sheets).unwrap();
        let after = pending(&c, &a, &t, name);
        assert!(
            after
                .battle
                .as_ref()
                .unwrap()
                .flow
                .as_ref()
                .unwrap()
                .queue
                .is_empty(),
            "{name:?}"
        );
        assert_eq!(serde_json::to_value(&after.sheets).unwrap(), sheets);
    }
    assert_eq!(
        catalog().find("moves", "Name", "Strength ").unwrap()["Name"],
        "Strength"
    );
}
#[test]
fn completion_a19_prepared_item_moves_finish_after_damage_and_keep_physical_unit_spending() {
    use pokeverse_core::combat::items;
    for name in ["Fling", "Natural Gift"] {
        let (c, a, t, unit) = existing_item_move(name, true);
        let after = pending(&c, &a, &t, name);
        assert!(
            after
                .battle
                .as_ref()
                .unwrap()
                .flow
                .as_ref()
                .unwrap()
                .queue
                .is_empty(),
            "{name}"
        );
        assert!(items::held(&after, &a).is_empty(), "{name}");
        assert_ne!(
            after
                .battle
                .as_ref()
                .unwrap()
                .flow
                .as_ref()
                .unwrap()
                .items
                .units[&unit]
                .state,
            "held"
        );
    }
    let (mut c, a, t) = setup("Fling");
    c.battle
        .as_mut()
        .unwrap()
        .flow
        .as_mut()
        .unwrap()
        .items
        .enabled = true;
    items::initialize(&mut c, &catalog()).unwrap();
    let c = pending(&c, &a, &t, "Fling");
    assert!(
        c.battle
            .as_ref()
            .unwrap()
            .flow
            .as_ref()
            .unwrap()
            .queue
            .is_empty(),
        "unarmed Fling is valid"
    );
}
#[test]
fn completion_a19_item_preparation_and_historical_completion_remain_explicit() {
    for name in ["Fling", "Natural Gift"] {
        let (c, a, t, _) = existing_item_move(name, false);
        let action = super::targeting_tests::attack(&a, vec![t.clone()], name);
        assert!(
            rules::dice_count(&c, &action, &catalog()).is_err(),
            "{name} needs selected ingredient/projectile"
        );
        let (mut c, a, t, _) = existing_item_move(name, true);
        c.battle.as_mut().unwrap().flow.as_mut().unwrap().completion =
            Box::new(completion::initial(RANGE_IMMUNITY_MOVES_ENGINE));
        let c = pending(&c, &a, &t, name);
        assert!(
            !c.battle
                .as_ref()
                .unwrap()
                .flow
                .as_ref()
                .unwrap()
                .queue
                .is_empty(),
            "{name} old extra stage"
        );
        let c = resolve(&c);
        assert!(c
            .battle
            .as_ref()
            .unwrap()
            .flow
            .as_ref()
            .unwrap()
            .queue
            .is_empty());
    }
    let (mut c, a, t) = setup("Cut");
    c.battle.as_mut().unwrap().flow.as_mut().unwrap().completion =
        Box::new(completion::initial(RANGE_IMMUNITY_MOVES_ENGINE));
    let c = pending(&c, &a, &t, "Cut");
    assert_eq!(
        battle::transition(&c, "gm", &cmd(&c), vec![], &catalog())
            .unwrap_err()
            .code,
        "manual_rule"
    );
}
#[test]
fn completion_a20_partner_fields_follow_damage_side_and_four_round_clock() {
    use pokeverse_core::combat::field;
    for (name, kind, category) in [
        ("Baddy Bad", "Reflect", "Physical"),
        ("Glitzy Glow", "Light Screen", "Special"),
    ] {
        let (c, a, t) = setup(name);
        let c = pending(&c, &a, &t, name);
        assert!(q(&c).damage > 0);
        let mut c = resolve(&c);
        assert!(field::has(&c, kind, p(&c, &a)));
        assert!(!field::has(&c, kind, p(&c, &t)));
        assert_eq!(
            field::reduction(
                &c,
                p(&c, &t),
                p(&c, &a),
                &serde_json::json!({"Name":"screen check","Type":"Normal","Category":category})
            ),
            1
        );
        assert!(c
            .battle
            .as_ref()
            .unwrap()
            .flow
            .as_ref()
            .unwrap()
            .battlefield
            .rules
            .iter()
            .any(|r| r.kind == kind && r.rounds == Some(4)));
        for _ in 0..4 {
            c = round_end(&c);
        }
        assert!(!field::has(&c, kind, p(&c, &a)));
        let (mut c, a, t) = setup(name);
        pm(&mut c, &t).selected_ability = "Wonder Guard".into();
        let c = pending(&c, &a, &t, name);
        assert_eq!(q(&c).damage, 0);
        let c = resolve(&c);
        assert!(!field::has(&c, kind, p(&c, &a)));
    }
}
#[test]
fn completion_a20_happiness_is_capped_and_zippy_zap_keeps_critical_and_reaction_two() {
    let mut pools = vec![];
    for happy in 0..=5 {
        let (mut c, a, t) = setup("Pika Papow");
        super::sequencing_tests::loyal(&mut c, &a, 3);
        let sid = p(&c, &a).sheet_id.clone();
        c.sheets
            .get_mut(&sid)
            .unwrap()
            .workflow
            .as_mut()
            .unwrap()
            .happiness = happy;
        let queued = ordinary_accuracy(&c, &a, &t, "Pika Papow");
        pools.push(queued_damage_pool(&queued).dice);
        let after = roll(&queued, "gm", &damage_command(&queued), 1);
        assert!(after
            .battle
            .as_ref()
            .unwrap()
            .flow
            .as_ref()
            .unwrap()
            .queue
            .is_empty());
    }
    assert_eq!(pools[5], pools[0] + 5);
    let (c, a, t) = setup("Zippy Zap");
    let c = ordinary_accuracy(&c, &a, &t, "Zippy Zap");
    assert!(q(&c).critical);
    let c = roll(&c, "gm", &damage_command(&c), 1);
    assert!(c
        .battle
        .as_ref()
        .unwrap()
        .flow
        .as_ref()
        .unwrap()
        .queue
        .is_empty());
    let (mut c, a, t) = setup("Tackle");
    set_species(&mut c, &t, "Eevee");
    let sid = p(&c, &t).sheet_id.clone();
    c.sheets
        .get_mut(&sid)
        .unwrap()
        .moves
        .push("Zippy Zap".into());
    c.battle
        .as_mut()
        .unwrap()
        .flow
        .as_mut()
        .unwrap()
        .tactics
        .enabled = true;
    let c = roll(
        &c,
        "gm",
        &super::targeting_tests::attack(&a, vec![t.clone()], "Tackle"),
        6,
    );
    let reaction = Action::Tactics {
        command: pokeverse_core::combat::tactics::TacticsCommand::Reaction {
            combatant_id: t.clone(),
            move_name: "Zippy Zap".into(),
            target_ids: vec![a],
        },
        reason: "Use Zippy Zap Reaction 2".into(),
    };
    let c = roll(&c, "gm", &reaction, 6);
    assert_eq!(q(&c).priority, 2);
    assert_eq!(q(&c).actor_id, t);
    assert!(q(&c).critical);
}
#[test]
fn completion_a20_final_stage_uses_forward_ordinary_edges_not_from_or_mega_links() {
    for name in ["Baddy Bad", "Glitzy Glow", "Pika Papow", "Zippy Zap"] {
        for (species, allowed) in [
            ("Eevee", true),
            ("Pikachu", true),
            ("Dunsparce", true),
            ("Ivysaur", true),
            ("Charizard", false),
            ("Vaporeon", false),
            ("Raichu", false),
            ("Mew", false),
        ] {
            let (mut c, a, t) = setup(name);
            set_species(&mut c, &a, species);
            let action = super::targeting_tests::attack(&a, vec![t], name);
            assert_eq!(
                rules::dice_count(&c, &action, &catalog()).is_ok(),
                allowed,
                "{name} {species}"
            );
        }
    }
    let (mut c, a, t) = setup("Bouncy Bubble");
    set_species(&mut c, &a, "Charizard");
    let action = super::targeting_tests::attack(&a, vec![t], "Bouncy Bubble");
    assert!(rules::dice_count(&c, &action, &catalog()).is_err());
    c.battle.as_mut().unwrap().flow.as_mut().unwrap().completion =
        Box::new(completion::initial(EXISTING_MOVE_COMPLETION_ENGINE));
    assert!(
        rules::dice_count(&c, &action, &catalog()).is_ok(),
        "historical stage guard preserved"
    );
}
#[test]
fn completion_a20_sheer_force_retains_damage_without_creating_partner_field() {
    let (mut c, a, t) = setup("Baddy Bad");
    pm(&mut c, &a).selected_ability = "Sheer Force".into();
    c.battle
        .as_mut()
        .unwrap()
        .flow
        .as_mut()
        .unwrap()
        .provenance_rules = true;
    let c = decision(
        &c,
        "gm",
        Action::ChooseSheerForce {
            combatant_id: a.clone(),
            ignore_added_effects: true,
            reason: "Trade partner field for damage".into(),
        },
    );
    let c = pending(&c, &a, &t, "Baddy Bad");
    assert!(c
        .battle
        .as_ref()
        .unwrap()
        .flow
        .as_ref()
        .unwrap()
        .queue
        .is_empty());
    assert!(!pokeverse_core::combat::field::has(
        &c,
        "Reflect",
        p(&c, &a)
    ));
}

#[test]
fn completion_a21_tailwind_live_side_stats_duration_and_non_additive_channels() {
    use pokeverse_core::combat::{extra, field};
    let (mut c, a, t) = setup("Tailwind");
    let incoming = reserve(&mut c, &a);
    let before = rules::effective_sheet(&c, p(&c, &a)).unwrap().stats["Dexterity"];
    c = support_cast(&c, &a, vec![], "Tailwind");
    assert!(field::has(&c, "Tailwind", p(&c, &a)));
    assert!(!field::has(&c, "Tailwind", p(&c, &t)));
    assert_eq!(stat(&c, &a, "Dexterity"), 2);
    assert_eq!(
        rules::effective_sheet(&c, p(&c, &a)).unwrap().stats["Dexterity"],
        before + 2
    );
    c = round_end(&c);
    turn(&mut c, &a, "Tailwind");
    c = support_cast(&c, &a, vec![], "Tailwind");
    assert_eq!(
        c.battle
            .as_ref()
            .unwrap()
            .flow
            .as_ref()
            .unwrap()
            .battlefield
            .rules
            .iter()
            .filter(|r| r.kind == "Tailwind")
            .count(),
        1
    );
    assert_eq!(
        c.battle
            .as_ref()
            .unwrap()
            .flow
            .as_ref()
            .unwrap()
            .battlefield
            .rules
            .iter()
            .find(|r| r.kind == "Tailwind")
            .unwrap()
            .rounds,
        Some(3),
        "recasting does not restart a round-duration counter"
    );
    extra::change_stat(&mut c, &a, &a, "Dexterity", 2).unwrap();
    assert_eq!(
        stat(&c, &a, "Dexterity"),
        2,
        "Agility-sized move boost does not add to Tailwind"
    );
    let mut copy: Campaign = serde_json::from_str(&serde_json::to_string(&c).unwrap()).unwrap();
    assert_eq!(stat(&copy, &a, "Dexterity"), 2);
    copy = decision(
        &copy,
        "gm",
        Action::SwitchPokemon {
            outgoing_id: a.clone(),
            incoming_id: incoming.clone(),
            gm_override: false,
            reason: "Tailwind follows the side, not the caster".into(),
        },
    );
    assert_eq!(stat(&copy, &incoming, "Dexterity"), 2);
    assert_eq!(stat(&copy, &a, "Dexterity"), 0);
    for _ in 0..2 {
        copy = round_end(&copy);
        assert_eq!(stat(&copy, &incoming, "Dexterity"), 2);
    }
    copy = round_end(&copy);
    assert_eq!(stat(&copy, &incoming, "Dexterity"), 0);
}
#[test]
fn completion_a21_tailwind_ability_channels_and_transfer_snapshot() {
    use pokeverse_core::combat::stat_channels;
    for (ability, expected) in [("", 2), ("Simple", 3), ("Contrary", -2), ("Clear Body", 0)] {
        let (mut c, a, t) = setup("Tailwind");
        let side = p(&c, &a).side.clone();
        pm(&mut c, &t).side = side;
        pm(&mut c, &t).selected_ability = ability.into();
        c = support_cast(&c, &a, vec![], "Tailwind");
        assert_eq!(stat(&c, &t, "Dexterity"), expected, "{ability}");
        if ability == "Clear Body" {
            pm(&mut c, &a).selected_ability = ability.into();
            assert_eq!(stat(&c, &a, "Dexterity"), 2);
        }
    }
    let (mut c, a, t) = setup("Tailwind");
    c.battle
        .as_mut()
        .unwrap()
        .flow
        .as_mut()
        .unwrap()
        .stat_channels
        .enabled = true;
    pm(&mut c, &a).selected_ability = "Simple".into();
    c = support_cast(&c, &a, vec![], "Tailwind");
    stat_channels::transfer(&mut c, &a, &t, "Baton Pass").unwrap();
    assert_eq!(
        stat(&c, &t, "Dexterity"),
        3,
        "snapshot captures effective field boost once"
    );
}
#[test]
fn completion_a21_fairy_lock_blocks_both_sides_and_entrants_for_one_round() {
    let (mut c, a, t) = setup("Fairy Lock");
    let incoming = reserve(&mut c, &t);
    c = support_cast(&c, &a, vec![], "Fairy Lock");
    assert!(completion::blocked(&c, &a));
    assert!(completion::blocked(&c, &t));
    let action = Action::SwitchPokemon {
        outgoing_id: t.clone(),
        incoming_id: incoming.clone(),
        gm_override: false,
        reason: "Fairy Lock check".into(),
    };
    assert!(battle::transition(&c, "gm", &action, vec![], &catalog()).is_err());
    pm(&mut c, &t).selected_ability = "Run Away".into();
    assert!(!completion::blocked(&c, &t));
    pm(&mut c, &t).selected_ability = "".into();
    c = decision(
        &c,
        "gm",
        Action::SwitchPokemon {
            outgoing_id: t.clone(),
            incoming_id: incoming.clone(),
            gm_override: true,
            reason: "GM explicitly overrides Blocking".into(),
        },
    );
    assert!(
        completion::blocked(&c, &incoming),
        "field also affects newly deployed participants"
    );
    c = round_end(&c);
    assert!(!completion::blocked(&c, &a));
    assert!(!completion::blocked(&c, &incoming));
}
#[test]
fn completion_a21_historical_fields_keep_manual_resolution() {
    for name in ["Tailwind", "Fairy Lock"] {
        let (mut c, a, _) = setup(name);
        c.battle.as_mut().unwrap().flow.as_mut().unwrap().completion =
            Box::new(completion::initial(PARTNER_MOVES_ENGINE));
        let action = super::targeting_tests::attack(&a, vec![], name);
        let mut c = roll(&c, "gm", &action, 6);
        while c.battle.as_ref().unwrap().flow.as_ref().unwrap().window {
            c = pass(&c);
        }
        assert_eq!(
            battle::transition(&c, "gm", &cmd(&c), vec![], &catalog())
                .unwrap_err()
                .code,
            "manual_rule"
        );
    }
}

fn spider_setup() -> (Campaign, String, String, String) {
    let (mut c, a, t) = setup("Spider Web");
    c.battle
        .as_mut()
        .unwrap()
        .flow
        .as_mut()
        .unwrap()
        .entry_hazards = true;
    c.battle
        .as_mut()
        .unwrap()
        .flow
        .as_mut()
        .unwrap()
        .compound
        .enabled = true;
    c.battle
        .as_mut()
        .unwrap()
        .flow
        .as_mut()
        .unwrap()
        .decoys
        .enabled = true;
    let incoming = reserve(&mut c, &t);
    (c, a, t, incoming)
}
fn spider_switch(c: &Campaign, outgoing: &str, incoming: &str, gm_override: bool) -> Campaign {
    decision(
        c,
        "gm",
        Action::SwitchPokemon {
            outgoing_id: outgoing.into(),
            incoming_id: incoming.into(),
            gm_override,
            reason: "Reviewed Spider Web entry".into(),
        },
    )
}
#[test]
fn completion_a22_spider_web_only_blocks_entrants_persists_and_does_not_stack() {
    use pokeverse_core::combat::field;
    let (c, a, t, incoming) = spider_setup();
    let mut c = support_cast(&c, &a, vec![], "Spider Web");
    assert!(
        !completion::blocked(&c, &t),
        "existing occupants are not entrants"
    );
    assert!(!field::has(&c, "Spider Web", p(&c, &a)));
    assert!(field::has(&c, "Spider Web", p(&c, &t)));
    turn(&mut c, &a, "Spider Web");
    c = support_cast(&c, &a, vec![], "Spider Web");
    assert_eq!(
        c.battle
            .as_ref()
            .unwrap()
            .flow
            .as_ref()
            .unwrap()
            .battlefield
            .rules
            .iter()
            .filter(|r| r.kind == "Spider Web")
            .count(),
        1
    );
    // No Ground predicate appears on the Spider Web card.
    pm(&mut c, &incoming).selected_ability = "Levitate".into();
    c = spider_switch(&c, &t, &incoming, false);
    assert!(completion::blocked(&c, &incoming));
    assert_eq!(
        c.battle
            .as_ref()
            .unwrap()
            .flow
            .as_ref()
            .unwrap()
            .special
            .effects
            .iter()
            .filter(|e| e.name == "move-block:Spider Web" && e.target == incoming)
            .count(),
        1
    );
    let action = Action::SwitchPokemon {
        outgoing_id: incoming.clone(),
        incoming_id: t.clone(),
        gm_override: false,
        reason: "Blocking applies to recall".into(),
    };
    assert!(battle::transition(&c, "gm", &action, vec![], &catalog()).is_err());
    let mut restored: Campaign = serde_json::from_str(&serde_json::to_string(&c).unwrap()).unwrap();
    pm(&mut restored, &a).deployed = false;
    assert!(
        completion::blocked(&restored, &incoming),
        "scene block does not depend on caster staying"
    );
    for _ in 0..5 {
        c = round_end(&c);
    }
    assert!(completion::blocked(&c, &incoming));
    c = spider_switch(&c, &incoming, &t, true);
    assert!(!completion::blocked(&c, &incoming));
    assert!(
        completion::blocked(&c, &t),
        "replacement is also an entrant"
    );
}
#[test]
fn completion_a22_entry_protection_and_historical_adoption() {
    use pokeverse_core::combat::items;
    for protection in ["Run Away", "Heavy-Duty Boots"] {
        let (mut c, a, t, incoming) = spider_setup();
        if protection == "Run Away" {
            pm(&mut c, &incoming).selected_ability = protection.into();
        } else {
            let sid = p(&c, &incoming).sheet_id.clone();
            let mut s = c.sheets[&sid].clone();
            s.inventory.insert(protection.into(), 1);
            c.sheets.insert(
                sid,
                items::equip(&s, protection, "spider-boots", &catalog()).unwrap(),
            );
            let f = c.battle.as_mut().unwrap().flow.as_mut().unwrap();
            f.items.enabled = true;
            f.items.completion.enabled = true;
            items::initialize(&mut c, &catalog()).unwrap();
            items::completion::initialize(&mut c, &catalog());
        }
        c = support_cast(&c, &a, vec![], "Spider Web");
        c = spider_switch(&c, &t, &incoming, false);
        assert!(!completion::blocked(&c, &incoming), "{protection}");
    }
    let (mut c, a, _, _) = spider_setup();
    c.battle.as_mut().unwrap().flow.as_mut().unwrap().completion =
        Box::new(completion::initial(BATTLEFIELD_SUPPORT_ENGINE));
    let action = super::targeting_tests::attack(&a, vec![], "Spider Web");
    c = roll(&c, "gm", &action, 6);
    while c.battle.as_ref().unwrap().flow.as_ref().unwrap().window {
        c = pass(&c);
    }
    assert_eq!(
        battle::transition(&c, "gm", &cmd(&c), vec![], &catalog())
            .unwrap_err()
            .code,
        "manual_rule"
    );
}
#[test]
fn completion_a22_hazard_cleanup_preserves_previously_applied_scene_blocking() {
    use pokeverse_core::combat::field;
    for name in ["Rapid Spin", "Mortal Spin", "Defog", "Tidy Up"] {
        let (c, a, t, incoming) = spider_setup();
        let c = support_cast(&c, &a, vec![], "Spider Web");
        let mut c = spider_switch(&c, &t, &incoming, false);
        // Permit the entrant to take its first turn normally next round.
        c = round_end(&c);
        turn(&mut c, &incoming, name);
        let c = match name {
            "Defog" | "Tidy Up" => support_cast(&c, &incoming, vec![], name),
            _ => resolve(&pending(&c, &incoming, &a, name)),
        };
        assert!(!field::has(&c, "Spider Web", p(&c, &incoming)), "{name}");
        assert!(
            completion::blocked(&c, &incoming),
            "{name}: hazard removal does not cure its previously applied scene block"
        );
    }
}

#[test]
fn completion_a23_ordinary_attacks_finish_without_excluded_dynamax_bonuses() {
    for name in [
        "Behemoth Bash",
        "Behemoth Blade",
        "Dynamax Cannon",
        "Grassy Glide",
    ] {
        let (c, a, t) = setup(name);
        let queued = ordinary_accuracy(&c, &a, &t, name);
        let pool = queued_damage_pool(&queued);
        assert_eq!(
            pool.power,
            if name == "Grassy Glide" { 3 } else { 4 },
            "{name}"
        );
        let c = roll(&queued, "gm", &damage_command(&queued), 1);
        assert!(
            c.battle
                .as_ref()
                .unwrap()
                .flow
                .as_ref()
                .unwrap()
                .queue
                .is_empty(),
            "{name}"
        );
        let (mut c, a, t) = setup(name);
        c.battle.as_mut().unwrap().flow.as_mut().unwrap().completion =
            Box::new(completion::initial(SPIDER_WEB_ENGINE));
        let c = pending(&c, &a, &t, name);
        assert_eq!(
            battle::transition(&c, "gm", &cmd(&c), vec![], &catalog())
                .unwrap_err()
                .code,
            "manual_rule"
        );
    }
}
#[test]
fn completion_a23_grassy_glide_conditional_priority_uses_live_field_scope_and_clock() {
    use pokeverse_core::combat::{field, tactics::TacticsCommand};
    for scope in ["none", "all", "opposing"] {
        let (mut c, a, t) = setup("Tackle");
        let sid = p(&c, &t).sheet_id.clone();
        c.sheets
            .get_mut(&sid)
            .unwrap()
            .moves
            .push("Grassy Glide".into());
        c.battle
            .as_mut()
            .unwrap()
            .flow
            .as_mut()
            .unwrap()
            .tactics
            .enabled = true;
        if scope != "none" {
            let actual = if scope == "all" {
                "all".to_string()
            } else {
                format!("side:{}", p(&c, &a).side)
            };
            saved_field_rule(&mut c, "Grassy Terrain", "move:review", &actual, Some(1), 0);
        }
        let m = catalog().find("moves", "Name", "Grassy Glide").unwrap();
        let resolved = field::move_data(&c, p(&c, &t), &m);
        assert_eq!(
            resolved["Attributes"]["Reaction"].as_str(),
            if scope == "all" { Some("1") } else { None }
        );
        c = roll(
            &c,
            "gm",
            &super::targeting_tests::attack(&a, vec![t.clone()], "Tackle"),
            6,
        );
        let action = Action::Tactics {
            command: TacticsCommand::Reaction {
                combatant_id: t.clone(),
                move_name: "Grassy Glide".into(),
                target_ids: vec![a],
            },
            reason: "Conditional Grassy Glide reaction".into(),
        };
        if scope == "all" {
            let c = roll(&c, "gm", &action, 6);
            assert_eq!(q(&c).priority, 1);
            assert_eq!(q(&c).actor_id, t);
        } else {
            assert!(battle::transition(&c, "gm", &action, vec![], &catalog()).is_err());
        }
    }
    let (mut c, a, _) = setup("Grassy Glide");
    saved_field_rule(&mut c, "Grassy Terrain", "move:review", "all", Some(1), 0);
    c = round_end(&c);
    let m = catalog().find("moves", "Name", "Grassy Glide").unwrap();
    assert!(field::move_data(&c, p(&c, &a), &m)["Attributes"]["Reaction"].is_null());
    c.battle.as_mut().unwrap().flow.as_mut().unwrap().completion =
        Box::new(completion::initial(SPIDER_WEB_ENGINE));
    assert_eq!(
        field::move_data(&c, p(&c, &a), &m)["Attributes"]["Reaction"],
        "1",
        "historical encounters retain raw printed metadata behavior"
    );
}

#[test]
fn completion_a24_first_impression_uses_eligible_round_after_switch_and_reentry() {
    let (mut c, a, t) = setup("First Impression");
    let incoming = reserve(&mut c, &a);
    let deployed = c.battle.as_ref().unwrap().round;
    c = spider_switch(&c, &a, &incoming, false);
    assert_eq!(
        c.battle
            .as_ref()
            .unwrap()
            .flow
            .as_ref()
            .unwrap()
            .completion
            .entered[&incoming],
        deployed
    );
    assert_eq!(p(&c, &incoming).available_round, deployed + 1);
    let action = super::targeting_tests::attack(&incoming, vec![t.clone()], "First Impression");
    assert!(
        battle::transition(&c, "gm", &action, vec![], &catalog()).is_err(),
        "incoming cannot act on deployment round"
    );
    c = round_end(&c);
    turn(&mut c, &incoming, "First Impression");
    let queued = ordinary_accuracy(&c, &incoming, &t, "First Impression");
    let mut c = roll(&queued, "gm", &damage_command(&queued), 1);
    assert!(c
        .battle
        .as_ref()
        .unwrap()
        .flow
        .as_ref()
        .unwrap()
        .queue
        .is_empty());
    // This is a round restriction, not a once-per-deployment use restriction.
    turn(&mut c, &incoming, "First Impression");
    assert!(rules::dice_count(&c, &action, &catalog()).is_ok());
    c = round_end(&c);
    turn(&mut c, &incoming, "First Impression");
    assert!(battle::transition(&c, "gm", &action, vec![], &catalog()).is_err());
    c = spider_switch(&c, &incoming, &a, false);
    c = round_end(&c);
    c = spider_switch(&c, &a, &incoming, false);
    c = round_end(&c);
    turn(&mut c, &incoming, "First Impression");
    let c = ordinary_accuracy(&c, &incoming, &t, "First Impression");
    assert_eq!(q(&c).move_name, "First Impression");
}
#[test]
fn completion_a24_first_impression_starting_participant_missing_history_and_initial_flow() {
    let (mut c, a, t) = setup("First Impression");
    let queued = ordinary_accuracy(&c, &a, &t, "First Impression");
    assert_eq!(q(&queued).move_name, "First Impression");
    c = round_end(&c);
    turn(&mut c, &a, "First Impression");
    let action = super::targeting_tests::attack(&a, vec![t.clone()], "First Impression");
    assert!(
        battle::transition(&c, "gm", &action, vec![], &catalog()).is_err(),
        "waiting does not defer the first eligible round"
    );
    let (mut c, a, t) = setup("First Impression");
    c.battle
        .as_mut()
        .unwrap()
        .flow
        .as_mut()
        .unwrap()
        .completion
        .entered
        .clear();
    let action = super::targeting_tests::attack(&a, vec![t.clone()], "First Impression");
    assert_eq!(
        battle::transition(&c, "gm", &action, vec![], &catalog())
            .unwrap_err()
            .code,
        "manual_rule"
    );
    let mut before = c.clone();
    before.battle.as_mut().unwrap().flow = None;
    completion::observe(&before, &mut c, &catalog()).unwrap();
    assert_eq!(
        c.battle
            .as_ref()
            .unwrap()
            .flow
            .as_ref()
            .unwrap()
            .completion
            .entered[&a],
        c.battle.as_ref().unwrap().round
    );
    let saved: Campaign = serde_json::from_str(&serde_json::to_string(&c).unwrap()).unwrap();
    assert!(rules::dice_count(&saved, &action, &catalog()).is_ok());
    let (mut c, a, t) = setup("First Impression");
    c.battle.as_mut().unwrap().flow.as_mut().unwrap().completion =
        Box::new(completion::initial(TERRAIN_REACTION_ENGINE));
    let c = pending(&c, &a, &t, "First Impression");
    assert_eq!(
        battle::transition(&c, "gm", &cmd(&c), vec![], &catalog())
            .unwrap_err()
            .code,
        "manual_rule"
    );
}
#[test]
fn completion_a24_first_impression_reaction_two_uses_the_same_eligible_round_guard() {
    use pokeverse_core::combat::tactics::TacticsCommand;
    let (mut c, a, t) = setup("Tackle");
    let incoming = reserve(&mut c, &t);
    let sid = p(&c, &incoming).sheet_id.clone();
    c.sheets
        .get_mut(&sid)
        .unwrap()
        .moves
        .push("First Impression".into());
    c.battle
        .as_mut()
        .unwrap()
        .flow
        .as_mut()
        .unwrap()
        .tactics
        .enabled = true;
    c = spider_switch(&c, &t, &incoming, false);
    c = round_end(&c);
    turn(&mut c, &a, "Tackle");
    c = roll(
        &c,
        "gm",
        &super::targeting_tests::attack(&a, vec![incoming.clone()], "Tackle"),
        6,
    );
    let action = Action::Tactics {
        command: TacticsCommand::Reaction {
            combatant_id: incoming.clone(),
            move_name: "First Impression".into(),
            target_ids: vec![a.clone()],
        },
        reason: "First eligible round reaction".into(),
    };
    let reacted = roll(&c, "gm", &action, 6);
    assert_eq!(q(&reacted).priority, 2);
    assert_eq!(q(&reacted).actor_id, incoming);
    while c.battle.as_ref().unwrap().flow.as_ref().unwrap().window {
        c = pass(&c);
    }
    c = roll(&c, "gm", &damage_command(&c), 1);
    c = round_end(&c);
    turn(&mut c, &a, "Tackle");
    c = roll(
        &c,
        "gm",
        &super::targeting_tests::attack(&a, vec![incoming], "Tackle"),
        6,
    );
    assert!(battle::transition(&c, "gm", &action, vec![], &catalog()).is_err());
}

#[test]
fn completion_a25_aura_wheel_uses_hunger_form_typing_and_user_stat_after_knockout() {
    use pokeverse_core::combat::field;
    for (form, expected) in [("Full-Belly", "Electric"), ("Hangry", "Dark")] {
        let (mut c, a, t) = setup("Aura Wheel");
        set_species(&mut c, &a, "Morpeko");
        let f = c.battle.as_mut().unwrap().flow.as_mut().unwrap();
        f.forms.enabled = true;
        f.forms.choices.insert(format!("hunger:{a}"), form.into());
        refresh_field(&mut c);
        let m = catalog().find("moves", "Name", "Aura Wheel").unwrap();
        assert_eq!(field::move_data(&c, p(&c, &a), &m)["Type"], expected);
        pm(&mut c, &t).hp = 1;
        let queued = ordinary_accuracy(&c, &a, &t, "Aura Wheel");
        assert_eq!(queued_damage_pool(&queued).power, 4);
        let c = roll(&queued, "gm", &damage_command(&queued), 6);
        assert_eq!(p(&c, &t).hp, 0);
        let c = resolve(&c);
        assert_eq!(stat(&c, &a, "Dexterity"), 1, "{form}");
        assert!(c
            .battle
            .as_ref()
            .unwrap()
            .flow
            .as_ref()
            .unwrap()
            .queue
            .is_empty());
    }
}
#[test]
fn completion_a25_aura_wheel_stat_abilities_sheer_force_and_historical_route() {
    for (ability, expected) in [("Simple", 2), ("Contrary", -1)] {
        let (mut c, a, t) = setup("Aura Wheel");
        pm(&mut c, &a).selected_ability = ability.into();
        let c = resolve(&pending(&c, &a, &t, "Aura Wheel"));
        assert_eq!(stat(&c, &a, "Dexterity"), expected);
    }
    let (mut c, a, t) = setup("Aura Wheel");
    pm(&mut c, &a).selected_ability = "Sheer Force".into();
    c.battle
        .as_mut()
        .unwrap()
        .flow
        .as_mut()
        .unwrap()
        .provenance_rules = true;
    c = decision(
        &c,
        "gm",
        Action::ChooseSheerForce {
            combatant_id: a.clone(),
            ignore_added_effects: true,
            reason: "Suppress Aura Wheel boost".into(),
        },
    );
    let c = pending(&c, &a, &t, "Aura Wheel");
    let c = if c
        .battle
        .as_ref()
        .unwrap()
        .flow
        .as_ref()
        .unwrap()
        .queue
        .is_empty()
    {
        c
    } else {
        resolve(&c)
    };
    assert_eq!(stat(&c, &a, "Dexterity"), 0);
    let (mut c, a, t) = setup("Aura Wheel");
    c.battle.as_mut().unwrap().flow.as_mut().unwrap().completion =
        Box::new(completion::initial(FIRST_IMPRESSION_ENGINE));
    let c = pending(&c, &a, &t, "Aura Wheel");
    assert_eq!(
        battle::transition(&c, "gm", &cmd(&c), vec![], &catalog())
            .unwrap_err()
            .code,
        "manual_rule"
    );
}

#[test]
fn completion_a26_sports_zero_power_and_positive_effectiveness_but_preserve_other_dice() {
    use pokeverse_core::combat::field;
    for (sport, name, target) in [
        ("Mud Sport", "Thunderbolt", "Blastoise"),
        ("Mud Sport", "Electro Drift", "Blastoise"),
        ("Mud Sport", "Thunder Punch", "Blastoise"),
        ("Water Sport", "Flamethrower", "Bulbasaur"),
        ("Water Sport", "Fire Punch", "Bulbasaur"),
    ] {
        let (mut c, a, t) = setup(sport);
        set_species(&mut c, &t, target);
        refresh_field(&mut c);
        let mut control = c.clone();
        turn(&mut control, &a, name);
        let old = queued_damage_pool(&ordinary_accuracy(&control, &a, &t, name));
        c = support_cast(&c, &a, vec![], sport);
        turn(&mut c, &a, name);
        let queued = ordinary_accuracy(&c, &a, &t, name);
        let pool = queued_damage_pool(&queued);
        assert_eq!(pool.power, 0, "{name}");
        assert_eq!(pool.effectiveness, 0, "{name}");
        assert!(!pool.immune);
        assert_eq!(pool.attribute, old.attribute);
        assert_eq!(pool.stab, old.stab);
        assert!(pool.dice > 0, "Power zero does not mean total damage zero");
        let m = catalog().find("moves", "Name", name).unwrap();
        assert_eq!(field::move_data(&c, p(&c, &a), &m)["Power"], 0);
        if name == "Electro Drift" {
            assert_eq!(
                special::bonus(&c, p(&c, &a), p(&c, &t), &m, &catalog()).unwrap(),
                0
            );
            assert_eq!(
                special::bonus(&control, p(&control, &a), p(&control, &t), &m, &catalog()).unwrap(),
                4
            );
        }

        let after = roll(&queued, "gm", &damage_command(&queued), 1);
        assert!(
            after
                .battle
                .as_ref()
                .unwrap()
                .flow
                .as_ref()
                .unwrap()
                .queue
                .is_empty()
                || q(&after).damage_done
        );
    }
}
#[test]
fn completion_a26_sports_preserve_resistance_immunity_and_use_resolved_ability_type() {
    use pokeverse_core::combat::field;
    for (sport, name, target, expected, immune) in [
        ("Mud Sport", "Thunderbolt", "Bulbasaur", -1, false),
        ("Mud Sport", "Thunderbolt", "Sandshrew", 0, true),
        ("Water Sport", "Flamethrower", "Blastoise", -1, false),
    ] {
        let (mut c, a, t) = setup(sport);
        set_species(&mut c, &t, target);
        refresh_field(&mut c);
        c = support_cast(&c, &a, vec![], sport);
        turn(&mut c, &a, name);
        let pool = queued_damage_pool(&ordinary_accuracy(&c, &a, &t, name));
        assert_eq!(pool.effectiveness, expected);
        assert_eq!(pool.immune, immune);
    }
    let (mut c, a, t) = setup("Mud Sport");
    set_species(&mut c, &t, "Blastoise");
    refresh_field(&mut c);
    c = support_cast(&c, &a, vec![], "Mud Sport");
    pm(&mut c, &a).selected_ability = "Galvanize".into();
    turn(&mut c, &a, "Tackle");
    let m = catalog().find("moves", "Name", "Tackle").unwrap();
    let m = field::move_data(&c, p(&c, &a), &m);
    assert_eq!(m["Type"], "Electric");
    assert_eq!(m["Power"], 0);
    let pool = queued_damage_pool(&ordinary_accuracy(&c, &a, &t, "Tackle"));
    assert_eq!(pool.power, 0);
    assert_eq!(pool.effectiveness, 0);
    assert_eq!(
        rules::type_matchup(&c, p(&c, &a), p(&c, &t), "Electric", &catalog())
            .unwrap()
            .0,
        1,
        "analytical type chart remains raw"
    );
    let support = catalog().find("moves", "Name", "Thunder Wave").unwrap();
    assert!(!completion::sport(&c, &support));
}
#[test]
fn completion_a26_sport_adjusted_immunity_also_blocks_secondary_status_and_stats() {
    for name in ["Thunderbolt", "Thunder Punch", "Nuzzle", "Zap Cannon"] {
        let (mut c, a, t) = setup("Mud Sport");
        set_species(&mut c, &t, "Blastoise");
        refresh_field(&mut c);
        pm(&mut c, &t).selected_ability = "Wonder Guard".into();
        c.battle
            .as_mut()
            .unwrap()
            .flow
            .as_mut()
            .unwrap()
            .chance_status = true;
        c.battle
            .as_mut()
            .unwrap()
            .flow
            .as_mut()
            .unwrap()
            .direct_status = true;
        c = support_cast(&c, &a, vec![], "Mud Sport");
        turn(&mut c, &a, name);
        let queued = ordinary_accuracy(&c, &a, &t, name);
        assert!(queued_damage_pool(&queued).immune);
        let mut c = roll(&queued, "gm", &damage_command(&queued), 6);
        if !c
            .battle
            .as_ref()
            .unwrap()
            .flow
            .as_ref()
            .unwrap()
            .queue
            .is_empty()
        {
            c = resolve(&c);
        }
        assert!(
            !p(&c, &t)
                .runtime
                .statuses
                .iter()
                .any(|s| s.kind == "Paralysis"),
            "{name}"
        );
    }
    let (mut c, a, t) = setup("Mud Sport");
    set_species(&mut c, &t, "Blastoise");
    refresh_field(&mut c);
    pm(&mut c, &t).selected_ability = "Wonder Guard".into();
    c.battle
        .as_mut()
        .unwrap()
        .flow
        .as_mut()
        .unwrap()
        .damaging_stats
        .enabled = true;
    c = support_cast(&c, &a, vec![], "Mud Sport");
    turn(&mut c, &a, "Electroweb");
    let c = resolve(&pending(&c, &a, &t, "Electroweb"));
    assert_eq!(stat(&c, &t, "Dexterity"), 0);
}
#[test]
fn completion_a26_sports_four_round_clock_recast_and_historical_scope() {
    use pokeverse_core::combat::field;
    for (sport, name) in [
        ("Mud Sport", "Thunderbolt"),
        ("Water Sport", "Flamethrower"),
    ] {
        let (c, a, _) = setup(sport);
        let mut c = support_cast(&c, &a, vec![], sport);
        c = round_end(&c);
        turn(&mut c, &a, sport);
        c = support_cast(&c, &a, vec![], sport);
        assert_eq!(
            c.battle
                .as_ref()
                .unwrap()
                .flow
                .as_ref()
                .unwrap()
                .battlefield
                .rules
                .iter()
                .find(|r| r.kind == sport)
                .unwrap()
                .rounds,
            Some(3)
        );
        for _ in 0..3 {
            c = round_end(&c);
        }
        let m = catalog().find("moves", "Name", name).unwrap();
        assert_ne!(field::move_data(&c, p(&c, &a), &m)["Power"], 0);
        let (mut c, a, t) = setup(sport);
        c.battle.as_mut().unwrap().flow.as_mut().unwrap().completion =
            Box::new(completion::initial(AURA_WHEEL_ENGINE));
        saved_field_rule(&mut c, sport, "GM:historical", "all", Some(4), 0);
        assert!(!completion::sport(&c, &m));
        let action = super::targeting_tests::attack(&a, vec![], sport);
        c = roll(&c, "gm", &action, 6);
        while c.battle.as_ref().unwrap().flow.as_ref().unwrap().window {
            c = pass(&c);
        }
        assert_eq!(
            battle::transition(&c, "gm", &cmd(&c), vec![], &catalog())
                .unwrap_err()
                .code,
            "manual_rule"
        );
        assert!(!completion::blocked(&c, &t));
    }
}

#[test]
fn completion_a27_tar_shot_stat_and_fire_vulnerability_are_independent_clauses() {
    for (ability, expected) in [("", -1), ("Clear Body", 0), ("Contrary", 1), ("Simple", -2)] {
        let (mut c, a, t) = setup("Tar Shot");
        set_species(&mut c, &t, "Blastoise");
        refresh_field(&mut c);
        pm(&mut c, &t).selected_ability = ability.into();
        let mut c = resolve(&pending(&c, &a, &t, "Tar Shot"));
        assert_eq!(stat(&c, &t, "Dexterity"), expected, "{ability}");
        turn(&mut c, &a, "Flamethrower");
        let pool = queued_damage_pool(&ordinary_accuracy(&c, &a, &t, "Flamethrower"));
        assert_eq!(pool.effectiveness, 1, "{ability}");
    }
    let (mut c, a, t) = setup("Tar Shot");
    pm(&mut c, &t).selected_ability = "Mirror Armor".into();
    let c = resolve(&pending(&c, &a, &t, "Tar Shot"));
    assert_eq!(stat(&c, &a, "Dexterity"), -1);
    assert_eq!(stat(&c, &t, "Dexterity"), 0);
    assert!(c
        .battle
        .as_ref()
        .unwrap()
        .flow
        .as_ref()
        .unwrap()
        .special
        .effects
        .iter()
        .any(|e| e.name == "Tar Shot" && e.target == t));
}
#[test]
fn completion_a27_tar_shot_respects_ability_immunity_water_sport_and_target_recall() {
    let (mut c, a, t) = setup("Tar Shot");
    set_species(&mut c, &t, "Blastoise");
    refresh_field(&mut c);
    let incoming = reserve(&mut c, &t);
    let c = resolve(&pending(&c, &a, &t, "Tar Shot"));
    let mut c: Campaign = serde_json::from_str(&serde_json::to_string(&c).unwrap()).unwrap();
    pm(&mut c, &t).selected_ability = "Flash Fire".into();
    turn(&mut c, &a, "Flamethrower");
    assert!(queued_damage_pool(&ordinary_accuracy(&c, &a, &t, "Flamethrower")).immune);
    pm(&mut c, &t).selected_ability = "".into();
    turn(&mut c, &a, "Water Sport");
    c = support_cast(&c, &a, vec![], "Water Sport");
    turn(&mut c, &a, "Flamethrower");
    assert_eq!(
        queued_damage_pool(&ordinary_accuracy(&c, &a, &t, "Flamethrower")).effectiveness,
        0,
        "Water Sport suppresses positive effectiveness"
    );
    c = spider_switch(&c, &t, &incoming, false);
    assert!(!c
        .battle
        .as_ref()
        .unwrap()
        .flow
        .as_ref()
        .unwrap()
        .special
        .effects
        .iter()
        .any(|e| e.name == "Tar Shot" && e.target == t));
}
#[test]
fn completion_a27_tar_shot_freezes_effectiveness_through_knockout_for_user_stat_effects() {
    let (mut c, a, t) = setup("Tar Shot");
    set_species(&mut c, &t, "Blastoise");
    refresh_field(&mut c);
    pm(&mut c, &t).selected_ability = "Wonder Guard".into();
    c = resolve(&pending(&c, &a, &t, "Tar Shot"));
    pm(&mut c, &t).hp = 1;
    c.battle
        .as_mut()
        .unwrap()
        .flow
        .as_mut()
        .unwrap()
        .damaging_stats
        .enabled = true;
    turn(&mut c, &a, "Flame Charge");
    let queued = ordinary_accuracy(&c, &a, &t, "Flame Charge");
    assert!(!queued_damage_pool(&queued).immune);
    let c = roll(&queued, "gm", &damage_command(&queued), 6);
    assert_eq!(p(&c, &t).hp, 0);
    assert!(!c
        .battle
        .as_ref()
        .unwrap()
        .flow
        .as_ref()
        .unwrap()
        .special
        .effects
        .iter()
        .any(|e| e.name == "Tar Shot" && e.target == t));
    let snapshot = q(&c).damage_context.unwrap().field_snapshot.unwrap();
    assert!(snapshot.fire_vulnerable.as_ref().unwrap().contains(&t));
    let c: Campaign = serde_json::from_str(&serde_json::to_string(&c).unwrap()).unwrap();
    let c = resolve(&c);
    assert_eq!(stat(&c, &a, "Dexterity"), 1);
}
#[test]
fn completion_a27_tar_shot_support_immunity_and_historical_scope() {
    let (mut c, a, t) = setup("Tar Shot");
    c.battle.as_mut().unwrap().flow.as_mut().unwrap().completion =
        Box::new(completion::initial(SPORT_FIELDS_ENGINE));
    let c = pending(&c, &a, &t, "Tar Shot");
    assert_eq!(
        battle::transition(&c, "gm", &cmd(&c), vec![], &catalog())
            .unwrap_err()
            .code,
        "manual_rule"
    );
    let (mut c, a, t) = setup("Tar Shot");
    pm(&mut c, &t).selected_ability = "Good As Gold".into();
    c.battle
        .as_mut()
        .unwrap()
        .flow
        .as_mut()
        .unwrap()
        .tactics
        .enabled = true;
    let c = support_cast(&c, &a, vec![t.clone()], "Tar Shot");
    assert_eq!(stat(&c, &t, "Dexterity"), 0);
    assert!(!c
        .battle
        .as_ref()
        .unwrap()
        .flow
        .as_ref()
        .unwrap()
        .special
        .effects
        .iter()
        .any(|e| e.name == "Tar Shot" && e.target == t));
}

#[test]
fn completion_a27_tar_shot_single_damage_snapshot_preserves_resolved_type_field_bonus() {
    use pokeverse_core::combat::field;
    for name in ["Ivy Cudgel", "Weather Ball"] {
        let (mut c, a, t) = setup("Tar Shot");
        set_species(&mut c, &a, "Charmander");
        set_species(&mut c, &t, "Blastoise");
        refresh_field(&mut c);
        c.battle
            .as_mut()
            .unwrap()
            .flow
            .as_mut()
            .unwrap()
            .battlefield
            .natural = Some(field::Weather::Sunny);
        c = resolve(&pending(&c, &a, &t, "Tar Shot"));
        turn(&mut c, &a, name);
        let queued = ordinary_accuracy(&c, &a, &t, name);
        let pool = queued_damage_pool(&queued);
        assert_eq!(pool.effectiveness, 1);
        let c = roll(&queued, "gm", &damage_command(&queued), 1);
        assert!(
            c.battle
                .as_ref()
                .unwrap()
                .flow
                .as_ref()
                .unwrap()
                .queue
                .is_empty(),
            "{name}: resolved-type damage snapshot matches its public dice preview"
        );
    }
}

#[test]
fn completion_a28_victory_dance_bonuses_do_not_stack_and_match_only_non_ranged_physical() {
    let (mut c, a, t) = setup("Victory Dance");
    c = resolve(&pending(&c, &a, &a, "Victory Dance"));
    turn(&mut c, &a, "Victory Dance");
    c = resolve(&pending(&c, &a, &a, "Victory Dance"));
    assert_eq!(stat(&c, &a, "Strength"), 1);
    assert_eq!(stat(&c, &a, "Defense"), 1);
    assert_eq!(
        c.battle
            .as_ref()
            .unwrap()
            .flow
            .as_ref()
            .unwrap()
            .special
            .effects
            .iter()
            .filter(|e| e.name == "Victory Dance" && e.target == a)
            .count(),
        1
    );
    for (name, expected) in [("Tackle", 1), ("Rock Throw", 0), ("Flamethrower", 0)] {
        let mut cast = c.clone();
        turn(&mut cast, &a, name);
        let mut control = cast.clone();
        control
            .battle
            .as_mut()
            .unwrap()
            .flow
            .as_mut()
            .unwrap()
            .special
            .effects
            .retain(|e| e.name != "Victory Dance");
        let boosted = queued_damage_pool(&ordinary_accuracy(&cast, &a, &t, name));
        let normal = queued_damage_pool(&ordinary_accuracy(&control, &a, &t, name));
        assert_eq!(
            boosted.dice,
            normal.dice + expected,
            "{name}: isolate the flat auxiliary from the Strength buff"
        );
    }
    pm(&mut c, &a).selected_ability = "Long Reach".into();
    turn(&mut c, &a, "Tackle");
    let mut control = c.clone();
    control
        .battle
        .as_mut()
        .unwrap()
        .flow
        .as_mut()
        .unwrap()
        .special
        .effects
        .retain(|e| e.name != "Victory Dance");
    assert_eq!(
        queued_damage_pool(&ordinary_accuracy(&c, &a, &t, "Tackle")).dice,
        queued_damage_pool(&ordinary_accuracy(&control, &a, &t, "Tackle")).dice
    );
}
#[test]
fn completion_a28_autotomize_halves_authoritative_weight_once_and_changes_weight_attacks() {
    use pokeverse_core::combat::standalone;
    let (mut c, a, t) = setup("Autotomize");
    set_species(&mut c, &a, "Blastoise");
    refresh_field(&mut c);
    assert_eq!(
        standalone::weight(&c, p(&c, &a), &catalog(), None).unwrap(),
        170.0
    );
    let attack = catalog().find("moves", "Name", "Grass Knot").unwrap();
    assert_eq!(
        special::bonus(&c, p(&c, &t), p(&c, &a), &attack, &catalog()).unwrap(),
        3
    );
    for _ in 0..2 {
        turn(&mut c, &a, "Autotomize");
        c = resolve(&pending(&c, &a, &a, "Autotomize"));
    }
    assert_eq!(stat(&c, &a, "Dexterity"), 2);
    assert_eq!(
        standalone::weight(&c, p(&c, &a), &catalog(), None).unwrap(),
        85.0
    );
    assert_eq!(
        special::bonus(&c, p(&c, &t), p(&c, &a), &attack, &catalog()).unwrap(),
        1,
        "legacy encounter-weight path"
    );
    c.battle
        .as_mut()
        .unwrap()
        .flow
        .as_mut()
        .unwrap()
        .standalone
        .enabled = true;
    assert_eq!(
        special::bonus(&c, p(&c, &t), p(&c, &a), &attack, &catalog()).unwrap(),
        1,
        "authoritative profile path"
    );
    let sid = p(&c, &a).sheet_id.clone();
    let species_id = c.sheets[&sid].species_id.clone();
    c.battle
        .as_mut()
        .unwrap()
        .flow
        .as_mut()
        .unwrap()
        .standalone
        .profiles
        .insert(
            a.clone(),
            standalone::BattleProfile {
                species_id,
                gender: "Unknown".into(),
                preference: "Unknown".into(),
                weight_kg: Some(170.0),
                metal_weight_kg: Some(500.0),
            },
        );
    pm(&mut c, &a).selected_ability = "Heavy Metal".into();
    assert_eq!(
        standalone::weight(&c, p(&c, &a), &catalog(), None).unwrap(),
        250.0,
        "halve the explicit metal-adjusted weight"
    );
}
#[test]
fn completion_a28_auxiliaries_serialize_clear_on_recall_and_keep_stat_ability_rules() {
    use pokeverse_core::combat::standalone;
    for (name, key, expected) in [
        ("Autotomize", "Dexterity", 3),
        ("Victory Dance", "Strength", 2),
    ] {
        let (mut c, a, _) = setup(name);
        pm(&mut c, &a).selected_ability = "Simple".into();
        let incoming = reserve(&mut c, &a);
        let c = resolve(&pending(&c, &a, &a, name));
        assert_eq!(stat(&c, &a, key), expected);
        let mut c: Campaign = serde_json::from_str(&serde_json::to_string(&c).unwrap()).unwrap();
        let original = standalone::weight(&c, p(&c, &a), &catalog(), None).unwrap();
        c = spider_switch(&c, &a, &incoming, false);
        assert!(!c
            .battle
            .as_ref()
            .unwrap()
            .flow
            .as_ref()
            .unwrap()
            .special
            .effects
            .iter()
            .any(|e| e.name == name && e.target == a));
        if name == "Autotomize" {
            assert_eq!(
                standalone::weight(&c, p(&c, &a), &catalog(), None).unwrap(),
                original * 2.0
            );
        }
    }
    for name in ["Victory Dance", "Autotomize"] {
        let (mut c, a, _) = setup(name);
        c.battle.as_mut().unwrap().flow.as_mut().unwrap().completion =
            Box::new(completion::initial(TAR_SHOT_ENGINE));
        let c = pending(&c, &a, &a, name);
        assert_eq!(
            battle::transition(&c, "gm", &cmd(&c), vec![], &catalog())
                .unwrap_err()
                .code,
            "manual_rule"
        );
    }
}

fn charged() -> (Campaign, String, String) {
    let (c, a, t) = setup("Charge");
    let c = resolve(&pending(&c, &a, &a, "Charge"));
    (c, a, t)
}
fn charge_ready(c: &Campaign, a: &str) -> bool {
    c.battle
        .as_ref()
        .unwrap()
        .flow
        .as_ref()
        .unwrap()
        .special
        .effects
        .iter()
        .any(|e| e.name == "Charge" && e.target == a && e.slot == "self-support")
}
#[test]
fn completion_a29_charge_preserves_support_and_non_electric_moves_then_adds_two_once() {
    let (mut c, a, t) = charged();
    c.battle
        .as_mut()
        .unwrap()
        .flow
        .as_mut()
        .unwrap()
        .direct_status = true;
    turn(&mut c, &a, "Thunder Wave");
    c = resolve(&pending(&c, &a, &t, "Thunder Wave"));
    assert!(charge_ready(&c, &a));
    turn(&mut c, &a, "Tackle");
    c = pending(&c, &a, &t, "Tackle");
    assert!(charge_ready(&c, &a));
    turn(&mut c, &a, "Thunderbolt");
    let mut control = c.clone();
    control
        .battle
        .as_mut()
        .unwrap()
        .flow
        .as_mut()
        .unwrap()
        .special
        .effects
        .retain(|e| e.name != "Charge");
    let queued = ordinary_accuracy(&c, &a, &t, "Thunderbolt");
    let uncharged = ordinary_accuracy(&control, &a, &t, "Thunderbolt");
    assert_eq!(
        queued_damage_pool(&queued).dice,
        queued_damage_pool(&uncharged).dice + 2
    );
    assert!(!charge_ready(&queued, &a));
    let mut c = roll(&queued, "gm", &damage_command(&queued), 1);
    if !c
        .battle
        .as_ref()
        .unwrap()
        .flow
        .as_ref()
        .unwrap()
        .queue
        .is_empty()
    {
        c = resolve(&c);
    }
    assert!(!c
        .battle
        .as_ref()
        .unwrap()
        .flow
        .as_ref()
        .unwrap()
        .special
        .effects
        .iter()
        .any(|e| e.name == "Charge" && e.target == a));
}
#[test]
fn completion_a29_charge_miss_undo_recall_and_resolved_type_are_authoritative() {
    let (mut c, a, t) = charged();
    turn(&mut c, &a, "Thunderbolt");
    let action = super::targeting_tests::attack(&a, vec![t.clone()], "Thunderbolt");
    let missed = roll(&c, "gm", &action, 1);
    assert!(missed
        .battle
        .as_ref()
        .unwrap()
        .flow
        .as_ref()
        .unwrap()
        .queue
        .is_empty());
    assert!(!charge_ready(&missed, &a));
    let restored = decision(
        &missed,
        "gm",
        Action::RollbackBattle {
            event_sequence: missed.battle_undo.last().unwrap().event_sequence,
            reason: "Restore consumed Charge after missed attempt".into(),
        },
    );
    assert!(charge_ready(&restored, &a));
    let saved: Campaign = serde_json::from_str(&serde_json::to_string(&restored).unwrap()).unwrap();
    assert!(charge_ready(&saved, &a));
    for (ability, name, consumed) in [
        ("Galvanize", "Tackle", true),
        ("Normalize", "Thunderbolt", false),
    ] {
        let (mut c, a, t) = charged();
        pm(&mut c, &a).selected_ability = ability.into();
        turn(&mut c, &a, name);
        let c = ordinary_accuracy(&c, &a, &t, name);
        assert_eq!(!charge_ready(&c, &a), consumed, "{ability}");
    }
    let (mut c, a, _) = charged();
    let incoming = reserve(&mut c, &a);
    let c = spider_switch(&c, &a, &incoming, false);
    assert!(!charge_ready(&c, &a));
}
#[test]
fn completion_a29_charge_is_bound_to_all_area_recipients_and_separate_from_ability_charge() {
    let (mut c, a, t) = charged();
    pm(&mut c, &a)
        .runtime
        .ability
        .counters
        .insert("charged-electric".into(), 2);
    let other = reserve(&mut c, &t);
    pm(&mut c, &other).deployed = true;
    pm(&mut c, &other).field_slot = Some(1);
    c.battle.as_mut().unwrap().slots_per_side = 2;
    c.battle
        .as_mut()
        .unwrap()
        .flow
        .as_mut()
        .unwrap()
        .tactics
        .enabled = true;
    turn(&mut c, &a, "Discharge");
    let action = super::targeting_tests::attack(&a, vec![t.clone(), other.clone()], "Discharge");
    c = roll(&c, "gm", &action, 6);
    while c.battle.as_ref().unwrap().flow.as_ref().unwrap().window {
        c = pass(&c);
    }
    let mut control = c.clone();
    control
        .battle
        .as_mut()
        .unwrap()
        .flow
        .as_mut()
        .unwrap()
        .special
        .effects
        .retain(|e| e.name != "Charge");
    assert_eq!(
        queued_damage_pool(&c).dice,
        queued_damage_pool(&control).dice + 2,
        "ability charge is present on both sides of this comparison"
    );
    c = roll(&c, "gm", &damage_command(&c), 1);
    assert_eq!(q(&c).damage_context.as_ref().unwrap().field_bonus, 2);
    c = resolve(&c);
    assert!(!q(&c).damage_done);
    assert_eq!(q(&c).damage_context.as_ref().unwrap().field_bonus, 2);
    c = roll(&c, "gm", &damage_command(&c), 1);
    c = resolve(&c);
    assert!(c
        .battle
        .as_ref()
        .unwrap()
        .flow
        .as_ref()
        .unwrap()
        .queue
        .is_empty());
    assert!(!c
        .battle
        .as_ref()
        .unwrap()
        .flow
        .as_ref()
        .unwrap()
        .special
        .effects
        .iter()
        .any(|e| e.name == "Charge"));
}
#[test]
fn completion_a29_charge_recast_does_not_stack_and_historical_effect_remains_manual() {
    let (mut c, a, t) = charged();
    turn(&mut c, &a, "Charge");
    c = resolve(&pending(&c, &a, &a, "Charge"));
    assert_eq!(
        c.battle
            .as_ref()
            .unwrap()
            .flow
            .as_ref()
            .unwrap()
            .special
            .effects
            .iter()
            .filter(|e| e.name == "Charge")
            .count(),
        1
    );
    turn(&mut c, &a, "Thunderbolt");
    let mut control = c.clone();
    control
        .battle
        .as_mut()
        .unwrap()
        .flow
        .as_mut()
        .unwrap()
        .special
        .effects
        .retain(|e| e.name != "Charge");
    assert_eq!(
        queued_damage_pool(&ordinary_accuracy(&c, &a, &t, "Thunderbolt")).dice,
        queued_damage_pool(&ordinary_accuracy(&control, &a, &t, "Thunderbolt")).dice + 2
    );
    let (mut c, a, _) = setup("Charge");
    c.battle.as_mut().unwrap().flow.as_mut().unwrap().completion =
        Box::new(completion::initial(SELF_AUXILIARY_MOVES_ENGINE));
    let c = pending(&c, &a, &a, "Charge");
    assert_eq!(
        battle::transition(&c, "gm", &cmd(&c), vec![], &catalog())
            .unwrap_err()
            .code,
        "manual_rule"
    );
}

fn charged_clash_case(
    move_name: &str,
    sport: bool,
    tar: bool,
    wonder: bool,
) -> (Campaign, String, String) {
    let (mut c, a, t) = charged();
    set_species(&mut c, &t, "Blastoise");
    refresh_field(&mut c);
    if sport {
        turn(&mut c, &a, "Mud Sport");
        c = support_cast(&c, &a, vec![], "Mud Sport");
    }
    if tar {
        turn(&mut c, &a, "Tar Shot");
        c = resolve(&pending(&c, &a, &t, "Tar Shot"));
    }
    if wonder {
        pm(&mut c, &t).selected_ability = "Wonder Guard".into();
    }
    let sid = p(&c, &a).sheet_id.clone();
    c.sheets.get_mut(&sid).unwrap().moves.push(move_name.into());
    turn(&mut c, &t, "Tackle");
    let mut action = super::targeting_tests::attack(&t, vec![a.clone()], "Tackle");
    if let Action::AccuracyTargets {
        success_modifier, ..
    } = &mut action
    {
        *success_modifier = 1;
    }
    c = roll(&c, "gm", &action, 1);
    (c, a, t)
}
#[test]
fn completion_a29_clash_consumes_charge_on_success_or_failure_without_inventing_pool_dice() {
    for face in [1, 6] {
        let (c, a, t) = charged_clash_case("Thunder Punch", false, false, false);
        let before = p(&c, &t).hp;
        let c = roll(
            &c,
            "gm",
            &Action::React {
                combatant_id: a.clone(),
                kind: "clash".into(),
                move_name: "Thunder Punch".into(),
                reason: "Charge's next damaging attempt is a Clash".into(),
            },
            face,
        );
        assert!(!charge_ready(&c, &a));
        if face == 6 {
            assert_eq!(
                before - p(&c, &t).hp,
                2,
                "Electric is super-effective against Water, but Charge adds no fixed Clash damage"
            );
        } else {
            assert_eq!(before, p(&c, &t).hp);
        }
    }
}
#[test]
fn completion_a29_clash_uses_sport_tar_shot_and_wonder_guard_matchups() {
    for (name, sport, tar, wonder, damage) in [
        ("Thunder Punch", true, false, false, 1),
        ("Thunder Punch", true, false, true, 0),
        ("Flame Wheel", false, true, true, 2),
    ] {
        let (c, a, t) = charged_clash_case(name, sport, tar, wonder);
        let before = p(&c, &t).hp;
        let c = roll(
            &c,
            "gm",
            &Action::React {
                combatant_id: a.clone(),
                kind: "clash".into(),
                move_name: name.into(),
                reason: "Use the same field-adjusted matchup for Clash".into(),
            },
            6,
        );
        assert_eq!(
            before - p(&c, &t).hp,
            damage,
            "{name}, sport={sport}, tar={tar}, WG={wonder}"
        );
        assert_eq!(charge_ready(&c, &a), name == "Flame Wheel");
    }
}

fn focused() -> (Campaign, String, String) {
    let (c, a, t) = setup("Laser Focus");
    let c = resolve(&pending(&c, &a, &a, "Laser Focus"));
    (c, a, t)
}
fn focus_ready(c: &Campaign, a: &str) -> bool {
    c.battle
        .as_ref()
        .unwrap()
        .flow
        .as_ref()
        .unwrap()
        .special
        .effects
        .iter()
        .any(|e| e.name == "Laser Focus" && e.target == a && e.slot == "self-support")
}
fn exact_accuracy(c: &Campaign, a: &str, t: &str, name: &str, successes: i32) -> Campaign {
    let m = catalog().find("moves", "Name", name).unwrap();
    let action = Action::Accuracy {
        combatant_id: a.into(),
        target_id: Some(t.into()),
        move_name: name.into(),
        pool_modifier: 0,
        success_modifier: successes
            - m["Attributes"]["AccuracyReduction"].as_i64().unwrap_or(0) as i32,
        reason: "Exercise the exact five-extra-successes boundary".into(),
    };
    let mut c = roll(c, "gm", &action, 1);
    while c.battle.as_ref().unwrap().flow.as_ref().unwrap().window {
        c = pass(&c);
    }
    c
}
#[test]
fn completion_a30_laser_focus_requires_five_extra_successes_and_is_independent_of_critical() {
    for (prior, net, ignored) in [
        (0, 5, false),
        (0, 6, true),
        (0, 9, true),
        (2, 7, false),
        (2, 8, true),
    ] {
        let (mut c, a, t) = focused();
        pm(&mut c, &t).selected_ability = "Battle Armor".into();
        turn(&mut c, &a, "Tackle");
        pm(&mut c, &a).actions = prior;
        let c = exact_accuracy(&c, &a, &t, "Tackle", net);
        let pool = queued_damage_pool(&c);
        assert_eq!(
            pool.defense == 0,
            ignored,
            "prior actions={prior}, net={net}"
        );
        assert_eq!(
            pool.critical, 0,
            "Battle Armor blocks Critical bonus but not Laser Focus's separate condition"
        );
        assert!(!focus_ready(&c, &a));
    }
}
#[test]
fn completion_a30_laser_focus_preserves_support_and_consumes_misses_with_saved_undo() {
    let (mut c, a, t) = focused();
    turn(&mut c, &a, "Growth");
    c = resolve(&pending(&c, &a, &a, "Growth"));
    assert!(focus_ready(&c, &a));
    turn(&mut c, &a, "Tackle");
    let missed = exact_accuracy(&c, &a, &t, "Tackle", 0);
    assert!(missed
        .battle
        .as_ref()
        .unwrap()
        .flow
        .as_ref()
        .unwrap()
        .queue
        .is_empty());
    assert!(!focus_ready(&missed, &a));
    let restored = decision(
        &missed,
        "gm",
        Action::RollbackBattle {
            event_sequence: missed.battle_undo.last().unwrap().event_sequence,
            reason: "Restore prepared Laser Focus after a missed attempt".into(),
        },
    );
    assert!(focus_ready(&restored, &a));
    let c: Campaign = serde_json::from_str(&serde_json::to_string(&restored).unwrap()).unwrap();
    let c = exact_accuracy(&c, &a, &t, "Tackle", 6);
    let c: Campaign = serde_json::from_str(&serde_json::to_string(&c).unwrap()).unwrap();
    assert_eq!(queued_damage_pool(&c).defense, 0);
}
#[test]
fn completion_a30_laser_focus_keeps_force_fields_and_type_ability_immunity() {
    let (mut c, a, t) = focused();
    turn(&mut c, &a, "Tackle");
    let mut c = exact_accuracy(&c, &a, &t, "Tackle", 6);
    let before = queued_damage_pool(&c);
    let unshielded = roll(&c, "gm", &damage_command(&c), 6);
    let scope = format!("side:{}", p(&c, &t).side);
    saved_field_rule(&mut c, "Reflect", "move:test", &scope, Some(4), 1);
    let pool = queued_damage_pool(&c);
    assert_eq!(pool.defense, 0);
    assert_eq!(pool.dice, before.dice);
    let shielded = roll(&c, "gm", &damage_command(&c), 6);
    assert_eq!(
        p(&shielded, &t).hp,
        p(&unshielded, &t).hp + 1,
        "Force Fields reduce final damage, independently of ignored defenses"
    );
    for (species, ability) in [("Gastly", ""), ("Shuckle", "Wonder Guard")] {
        let (mut c, a, t) = focused();
        set_species(&mut c, &t, species);
        refresh_field(&mut c);
        pm(&mut c, &t).selected_ability = ability.into();
        turn(&mut c, &a, "Tackle");
        let c = exact_accuracy(&c, &a, &t, "Tackle", 6);
        let pool = queued_damage_pool(&c);
        assert_eq!(pool.defense, 0);
        assert!(pool.immune, "{species}, {ability}");
    }
}
#[test]
fn completion_a30_laser_focus_area_checks_saved_per_target_successes_and_survives_source_faint() {
    let (mut c, a, t) = focused();
    let other = reserve(&mut c, &t);
    pm(&mut c, &other).deployed = true;
    pm(&mut c, &other).field_slot = Some(1);
    c.battle.as_mut().unwrap().slots_per_side = 2;
    c.battle
        .as_mut()
        .unwrap()
        .flow
        .as_mut()
        .unwrap()
        .tactics
        .enabled = true;
    turn(&mut c, &a, "Air Cutter");
    let mut action =
        super::targeting_tests::attack(&a, vec![t.clone(), other.clone()], "Air Cutter");
    if let Action::AccuracyTargets {
        success_modifier, ..
    } = &mut action
    {
        *success_modifier = 6;
    }
    c = roll(&c, "gm", &action, 1);
    while c.battle.as_ref().unwrap().flow.as_ref().unwrap().window {
        c = pass(&c);
    }
    let first = q(&c).target_id;
    assert_eq!(queued_damage_pool(&c).defense, 0);
    let mut mixed = c.clone();
    for v in &mut mixed.battle.as_mut().unwrap().flow.as_mut().unwrap().queue[0].targets {
        v.successes = Some(if v.target_id == first { 6 } else { 5 });
    }
    mixed = roll(&mixed, "gm", &damage_command(&mixed), 1);
    mixed = resolve(&mixed);
    assert_ne!(q(&mixed).target_id, first);
    assert!(
        queued_damage_pool(&mixed).defense > 0,
        "five net successes is below the per-target six-success threshold"
    );
    c = roll(&c, "gm", &damage_command(&c), 1);
    c = resolve(&c);
    assert!(q(&c).damage_context.is_some());
    let before = c.clone();
    pm(&mut c, &a).hp = 0;
    special::lifecycle(&before, &mut c, &catalog()).unwrap();
    assert_eq!(
        queued_damage_pool(&c).defense,
        0,
        "a queued frozen cast retains its prepared effect after source fainting"
    );
    c = roll(&c, "gm", &damage_command(&c), 1);
    c = resolve(&c);
    assert!(c
        .battle
        .as_ref()
        .unwrap()
        .flow
        .as_ref()
        .unwrap()
        .queue
        .is_empty());
}
#[test]
fn completion_a30_laser_focus_recall_and_historical_route() {
    let (mut c, a, _) = focused();
    let incoming = reserve(&mut c, &a);
    let c = spider_switch(&c, &a, &incoming, false);
    assert!(!focus_ready(&c, &a));
    let (mut c, a, _) = setup("Laser Focus");
    c.battle.as_mut().unwrap().flow.as_mut().unwrap().completion =
        Box::new(completion::initial(CHARGE_MOVE_ENGINE));
    let c = pending(&c, &a, &a, "Laser Focus");
    assert_eq!(
        battle::transition(&c, "gm", &cmd(&c), vec![], &catalog())
            .unwrap_err()
            .code,
        "manual_rule"
    );
}

fn cheer_setup() -> (Campaign, String, String) {
    let (mut c, a, t) = setup("Dragon Cheer");
    let side = p(&c, &a).side.clone();
    pm(&mut c, &t).side = side;
    pm(&mut c, &t).field_slot = Some(1);
    c.battle.as_mut().unwrap().slots_per_side = 2;
    set_species(&mut c, &t, "Dragonite");
    refresh_field(&mut c);
    (c, a, t)
}
#[test]
fn completion_a31_dragon_cheer_uses_catalog_allies_pattern_and_separates_dragon_stats() {
    use pokeverse_core::combat::field;
    let (c, a, t) = cheer_setup();
    let missing = super::targeting_tests::attack(&a, vec![t.clone()], "Dragon Cheer");
    assert!(
        rules::dice_count(&c, &missing, &catalog()).is_err(),
        "preserve the supplied All Allies user requirement"
    );
    let c = support_cast(&c, &a, vec![a.clone(), t.clone()], "Dragon Cheer");
    assert_eq!(stat(&c, &a, "Strength"), 0);
    assert_eq!(stat(&c, &a, "Special"), 0);
    assert_eq!(stat(&c, &t, "Strength"), 1);
    assert_eq!(stat(&c, &t, "Special"), 1);
    for id in [&a, &t] {
        for name in ["Tackle", "Flamethrower"] {
            let m = catalog().find("moves", "Name", name).unwrap();
            assert_eq!(
                field::move_data(&c, p(&c, id), &m)["Attributes"]["HighCritical"],
                true
            );
        }
        let m = catalog().find("moves", "Name", "Growth").unwrap();
        assert!(field::move_data(&c, p(&c, id), &m)["Attributes"]["HighCritical"].is_null());
    }
    let mut cast = c.clone();
    turn(&mut cast, &a, "Tackle");
    let cast = exact_accuracy(&cast, &a, &t, "Tackle", 3);
    assert!(q(&cast).critical);
    let mut control = c.clone();
    control
        .battle
        .as_mut()
        .unwrap()
        .flow
        .as_mut()
        .unwrap()
        .special
        .effects
        .retain(|e| e.name != "Dragon Cheer");
    turn(&mut control, &a, "Tackle");
    let control = exact_accuracy(&control, &a, &t, "Tackle", 3);
    assert!(!q(&control).critical);
}
#[test]
fn completion_a31_dragon_cheer_stat_protection_and_stat_abilities_do_not_change_high_critical() {
    use pokeverse_core::combat::field;
    for (ability, expected) in [("Clear Body", 0), ("Simple", 2), ("Contrary", -1)] {
        let (mut c, a, t) = cheer_setup();
        pm(&mut c, &t).selected_ability = ability.into();
        let mut c = support_cast(&c, &a, vec![a.clone(), t.clone()], "Dragon Cheer");
        assert_eq!(stat(&c, &t, "Strength"), expected, "{ability}");
        assert_eq!(stat(&c, &t, "Special"), expected);
        turn(&mut c, &a, "Dragon Cheer");
        c = support_cast(&c, &a, vec![a.clone(), t.clone()], "Dragon Cheer");
        assert_eq!(stat(&c, &t, "Strength"), expected, "recast does not stack");
        let m = catalog().find("moves", "Name", "Tackle").unwrap();
        assert_eq!(
            field::move_data(&c, p(&c, &t), &m)["Attributes"]["HighCritical"],
            true
        );
    }
    let (mut c, a, t) = cheer_setup();
    set_species(&mut c, &t, "Eevee");
    refresh_field(&mut c);
    field::change_type(&mut c, &t, "replace", &["Dragon".into()]).unwrap();
    let c = support_cast(&c, &a, vec![a.clone(), t.clone()], "Dragon Cheer");
    assert_eq!(
        stat(&c, &t, "Strength"),
        1,
        "use the ally's current battle type"
    );
}
#[test]
fn completion_a31_dragon_cheer_saved_scene_lifetime_and_historical_scope() {
    use pokeverse_core::combat::field;
    let (mut c, a, t) = cheer_setup();
    let incoming = reserve(&mut c, &a);
    c.battle.as_mut().unwrap().slots_per_side = 2;
    let c = support_cast(&c, &a, vec![a.clone(), t.clone()], "Dragon Cheer");
    let mut c: Campaign = serde_json::from_str(&serde_json::to_string(&c).unwrap()).unwrap();
    c = spider_switch(&c, &a, &incoming, false);
    let m = catalog().find("moves", "Name", "Tackle").unwrap();
    assert_eq!(
        field::move_data(&c, p(&c, &t), &m)["Attributes"]["HighCritical"],
        true,
        "ally effect persists after caster departure"
    );
    assert!(field::move_data(&c, p(&c, &a), &m)["Attributes"]["HighCritical"].is_null());
    let before = c.clone();
    pm(&mut c, &t).hp = 0;
    special::lifecycle(&before, &mut c, &catalog()).unwrap();
    assert!(field::move_data(&c, p(&c, &t), &m)["Attributes"]["HighCritical"].is_null());
    let (mut c, a, t) = cheer_setup();
    c.battle.as_mut().unwrap().flow.as_mut().unwrap().completion =
        Box::new(completion::initial(LASER_FOCUS_ENGINE));
    let action = super::targeting_tests::attack(&a, vec![a.clone(), t], "Dragon Cheer");
    c = roll(&c, "gm", &action, 6);
    while c.battle.as_ref().unwrap().flow.as_ref().unwrap().window {
        c = pass(&c);
    }
    assert_eq!(
        battle::transition(&c, "gm", &cmd(&c), vec![], &catalog())
            .unwrap_err()
            .code,
        "manual_rule"
    );
}

fn sheltered() -> (Campaign, String, String) {
    let (c, a, t) = setup("Shelter");
    let c = resolve(&pending(&c, &a, &a, "Shelter"));
    (c, a, t)
}
fn equip_accuracy(c: &mut Campaign, id: &str, name: &str) {
    use pokeverse_core::combat::items;
    let sid = p(c, id).sheet_id.clone();
    let mut sheet = c.sheets[&sid].clone();
    sheet.inventory.insert(name.into(), 1);
    c.sheets.insert(
        sid,
        items::equip(&sheet, name, &format!("accuracy-{id}-{name}"), &catalog()).unwrap(),
    );
    let f = c.battle.as_mut().unwrap().flow.as_mut().unwrap();
    f.items.initialized = false;
    f.items.enabled = true;
    f.items.completion.enabled = true;
    items::initialize(c, &catalog()).unwrap();
    items::completion::initialize(c, &catalog());
}
#[test]
fn completion_a32_shelter_stats_and_foe_accuracy_loss_are_independent_and_non_stacking() {
    for (ability, expected) in [("", 1), ("Simple", 2), ("Contrary", -1)] {
        let (mut c, a, t) = setup("Shelter");
        pm(&mut c, &a).selected_ability = ability.into();
        for _ in 0..2 {
            turn(&mut c, &a, "Shelter");
            c = resolve(&pending(&c, &a, &a, "Shelter"));
        }
        assert_eq!(stat(&c, &a, "Defense"), expected);
        assert_eq!(stat(&c, &a, "SpecialDefense"), expected);
        turn(&mut c, &t, "Tackle");
        let c = exact_accuracy(&c, &t, &a, "Tackle", 3);
        assert_eq!(q(&c).successes, 2, "{ability}");
    }
    let (mut c, a, t) = sheltered();
    let side = p(&c, &a).side.clone();
    pm(&mut c, &t).side = side;
    turn(&mut c, &t, "Tackle");
    let c = exact_accuracy(&c, &t, &a, "Tackle", 3);
    assert_eq!(q(&c).successes, 3, "only foes lose successes");
    let (mut c, a, t) = sheltered();
    pm(&mut c, &t).selected_ability = "Keen Eye".into();
    turn(&mut c, &t, "Tackle");
    let c = exact_accuracy(&c, &t, &a, "Tackle", 3);
    assert_eq!(q(&c).successes, 3);
}
#[test]
fn completion_a32_shelter_accuracy_shares_the_move_item_loss_channel_and_preserves_printed_difficulty(
) {
    let (mut c, a, t) = sheltered();
    turn(&mut c, &a, "Sand Attack");
    c = resolve(&pending(&c, &a, &t, "Sand Attack"));
    equip_accuracy(&mut c, &a, "Bright Powder");
    turn(&mut c, &t, "Tackle");
    let c = exact_accuracy(&c, &t, &a, "Tackle", 4);
    assert_eq!(
        q(&c).successes,
        3,
        "Sand Attack, Shelter and Bright Powder share the strongest -1 channel"
    );
    let (mut c, a, t) = sheltered();
    equip_accuracy(&mut c, &a, "Bright Powder");
    equip_accuracy(&mut c, &t, "Zoom Lens");
    turn(&mut c, &t, "Tackle");
    let c = exact_accuracy(&c, &t, &a, "Tackle", 3);
    assert_eq!(
        q(&c).successes,
        3,
        "reviewed Zoom Lens removes the combined loss"
    );
    let (mut c, a, t) = sheltered();
    turn(&mut c, &t, "Rock Tomb");
    let action = Action::Accuracy {
        combatant_id: t.clone(),
        target_id: Some(a),
        move_name: "Rock Tomb".into(),
        pool_modifier: 0,
        success_modifier: 4,
        reason: "Printed Low Accuracy remains separate from Shelter's trait loss".into(),
    };
    let mut c = roll(&c, "gm", &action, 1);
    while c.battle.as_ref().unwrap().flow.as_ref().unwrap().window {
        c = pass(&c);
    }
    let m = catalog().find("moves", "Name", "Rock Tomb").unwrap();
    assert_eq!(
        q(&c).successes,
        4 + m["Attributes"]["AccuracyReduction"].as_i64().unwrap_or(0) as i32 - 1
    );
}
fn shelter_area() -> (Campaign, String, String, String) {
    let (mut c, a, t) = sheltered();
    let other = reserve(&mut c, &a);
    pm(&mut c, &other).deployed = true;
    pm(&mut c, &other).field_slot = Some(1);
    c.battle.as_mut().unwrap().slots_per_side = 2;
    let f = c.battle.as_mut().unwrap().flow.as_mut().unwrap();
    f.tactics.enabled = true;
    (c, a, t, other)
}
#[test]
fn completion_a32_main_area_accuracy_records_each_recipient_and_skips_only_the_missed_one() {
    for net in [1, 3] {
        let (mut c, a, t, other) = shelter_area();
        turn(&mut c, &t, "Air Cutter");
        let mut action =
            super::targeting_tests::attack(&t, vec![a.clone(), other.clone()], "Air Cutter");
        if let Action::AccuracyTargets {
            success_modifier, ..
        } = &mut action
        {
            *success_modifier = net;
        }
        c = roll(&c, "gm", &action, 1);
        let targets = q(&c).targets;
        assert_eq!(
            targets.iter().find(|v| v.target_id == a).unwrap().successes,
            Some(net - 1)
        );
        assert_eq!(
            targets
                .iter()
                .find(|v| v.target_id == other)
                .unwrap()
                .successes,
            Some(net)
        );
        assert_eq!(
            targets.iter().find(|v| v.target_id == a).unwrap().avoided,
            net == 1
        );
        assert!(
            !targets
                .iter()
                .find(|v| v.target_id == other)
                .unwrap()
                .avoided
        );
        while c.battle.as_ref().unwrap().flow.as_ref().unwrap().window {
            c = pass(&c);
        }
        if net == 1 {
            assert_eq!(q(&c).target_id, other);
        }
    }
}
#[test]
fn completion_a32_move_reactions_apply_the_same_per_target_accuracy_loss() {
    use pokeverse_core::combat::tactics::TacticsCommand;
    for modern in [false, true] {
        let (mut c, a, t) = sheltered();
        let sid = p(&c, &t).sheet_id.clone();
        c.sheets
            .get_mut(&sid)
            .unwrap()
            .moves
            .push("Quick Attack".into());
        c.battle
            .as_mut()
            .unwrap()
            .flow
            .as_mut()
            .unwrap()
            .tactics
            .enabled = modern;
        turn(&mut c, &a, "Tackle");
        c = roll(
            &c,
            "gm",
            &super::targeting_tests::attack(&a, vec![t.clone()], "Tackle"),
            6,
        );
        let mut control = c.clone();
        control
            .battle
            .as_mut()
            .unwrap()
            .flow
            .as_mut()
            .unwrap()
            .special
            .effects
            .retain(|e| e.name != "Shelter");
        let defender = t.clone();
        let action = if modern {
            Action::Tactics {
                command: TacticsCommand::Reaction {
                    combatant_id: t.clone(),
                    move_name: "Quick Attack".into(),
                    target_ids: vec![a],
                },
                reason: "Shelter applies to reactions that target its user".into(),
            }
        } else {
            Action::React {
                combatant_id: t,
                kind: "move".into(),
                move_name: "Quick Attack".into(),
                reason: "Legacy reaction uses the same Shelter penalty".into(),
            }
        };
        let c = roll(&c, "gm", &action, 6);
        let control = roll(&control, "gm", &action, 6);
        let net = |c: &Campaign| {
            c.battle
                .as_ref()
                .unwrap()
                .flow
                .as_ref()
                .unwrap()
                .queue
                .iter()
                .find(|q| q.actor_id == defender)
                .unwrap()
                .successes
        };
        assert_eq!(net(&c) + 1, net(&control), "modern={modern}");
    }
    let (mut c, a, t, other) = shelter_area();
    let sid = p(&c, &t).sheet_id.clone();
    c.sheets
        .get_mut(&sid)
        .unwrap()
        .moves
        .push("Air Cutter".into());
    pm(&mut c, &t).selected_ability = "Gale Wings".into();
    turn(&mut c, &a, "Tackle");
    c = roll(
        &c,
        "gm",
        &super::targeting_tests::attack(&a, vec![t.clone()], "Tackle"),
        6,
    );
    let action = Action::Tactics {
        command: TacticsCommand::Reaction {
            combatant_id: t,
            move_name: "Air Cutter".into(),
            target_ids: vec![a.clone(), other.clone()],
        },
        reason: "Mixed Shelter recipients in one area reaction".into(),
    };
    let c = roll(&c, "gm", &action, 6);
    let targets = q(&c).targets;
    assert_eq!(
        targets
            .iter()
            .find(|v| v.target_id == a)
            .unwrap()
            .successes
            .unwrap()
            + 1,
        targets
            .iter()
            .find(|v| v.target_id == other)
            .unwrap()
            .successes
            .unwrap()
    );
}
#[test]
fn completion_a32_shelter_scene_serialization_recall_and_historical_scope() {
    let (mut c, a, t) = sheltered();
    let incoming = reserve(&mut c, &a);
    let c: Campaign = serde_json::from_str(&serde_json::to_string(&c).unwrap()).unwrap();
    assert_eq!(completion::shelter_loss(&c, p(&c, &t), p(&c, &a)), 1);
    let c = spider_switch(&c, &a, &incoming, false);
    assert_eq!(completion::shelter_loss(&c, p(&c, &t), p(&c, &a)), 0);
    let (mut c, a, _) = setup("Shelter");
    c.battle.as_mut().unwrap().flow.as_mut().unwrap().completion =
        Box::new(completion::initial(DRAGON_CHEER_ENGINE));
    let c = pending(&c, &a, &a, "Shelter");
    assert_eq!(
        battle::transition(&c, "gm", &cmd(&c), vec![], &catalog())
            .unwrap_err()
            .code,
        "manual_rule"
    );
}

fn seed_reset_changes(c: &mut Campaign, id: &str) {
    use pokeverse_core::combat::extra;
    for (key, n) in [
        ("Strength", 2),
        ("Dexterity", 1),
        ("Vitality", 1),
        ("Special", -1),
        ("Insight", -1),
        ("Defense", 1),
        ("SpecialDefense", -1),
    ] {
        extra::change_stat(c, id, id, key, n).unwrap();
    }
    extra::boost(c, id, "Strength", 3).unwrap();
    extra::boost(c, id, "Defense", 1).unwrap();
    let amount = special::record_modifier(c, id, id, "AccuracyPool", 2).unwrap();
    pm(c, id)
        .runtime
        .modifiers
        .insert("AccuracyPool".into(), amount);
    let amount = special::record_modifier(c, id, id, "HighCritical", 1).unwrap();
    pm(c, id)
        .runtime
        .modifiers
        .insert("HighCritical".into(), amount);
    let started = c.battle.as_ref().unwrap().round;
    c.battle
        .as_mut()
        .unwrap()
        .flow
        .as_mut()
        .unwrap()
        .special
        .effects
        .push(special::TimedEffect {
            name: "accuracy-loss:Sand Attack".into(),
            source: id.into(),
            target: id.into(),
            rounds: None,
            amount: 1,
            started,
            slot: "accuracy-success".into(),
        });
    pm(c, id).runtime.will = 4;
}
#[test]
fn completion_a33_all_three_reset_exact_attribute_trait_scopes_without_touching_resources_or_tags()
{
    use pokeverse_core::combat::{interactions, stat_channels};
    for (name, traits) in [
        ("Clear Smog", false),
        ("Haze", true),
        ("Freezy Frost", true),
    ] {
        let (mut c, a, t) = setup(name);
        seed_reset_changes(&mut c, &t);
        turn(&mut c, &a, name);
        let c = if name == "Haze" {
            support_cast(&c, &a, vec![], name)
        } else {
            resolve(&pending(&c, &a, &t, name))
        };
        for key in ["Strength", "Dexterity", "Vitality", "Special", "Insight"] {
            assert_eq!(stat(&c, &t, key), 0, "{name}: {key}");
            assert_eq!(stat_channels::channel(&c, p(&c, &t), key), (0, 0));
        }
        assert_eq!(stat(&c, &t, "Defense"), if traits { 0 } else { 1 });
        assert_eq!(stat(&c, &t, "SpecialDefense"), if traits { 0 } else { -1 });
        assert_eq!(
            stat_channels::channel(&c, p(&c, &t), "Defense").0,
            if traits { 0 } else { 1 }
        );
        assert_eq!(
            interactions::trait_value(&c, p(&c, &t), "AccuracyPool"),
            if traits { 0 } else { 2 }
        );
        assert_eq!(
            completion::accuracy_loss(&c, &t),
            if traits { 0 } else { 1 }
        );
        assert_eq!(
            interactions::trait_value(&c, p(&c, &t), "HighCritical"),
            1,
            "High Critical is a move tag, not one of the printed numeric Traits"
        );
        assert_eq!(p(&c, &t).runtime.will, 4);
    }
}
#[test]
fn completion_a33_reset_preserves_active_weather_items_fields_and_non_stat_auxiliaries() {
    use pokeverse_core::combat::{extra, field, stat_channels};
    let (mut c, a, t) = setup("Haze");
    set_species(&mut c, &t, "Bulbasaur");
    refresh_field(&mut c);
    pm(&mut c, &t).selected_ability = "Chlorophyll".into();
    c.battle
        .as_mut()
        .unwrap()
        .flow
        .as_mut()
        .unwrap()
        .battlefield
        .natural = Some(field::Weather::Sunny);
    equip_accuracy(&mut c, &t, "Eviolite");
    let scope = format!("side:{}", p(&c, &t).side);
    saved_field_rule(
        &mut c,
        "Tailwind",
        &format!("field-user:{t}"),
        &scope,
        Some(4),
        1,
    );
    let before = rules::effective_sheet(&c, p(&c, &t)).unwrap();
    let expected = pokeverse_core::creation::profile_stats(&before);
    extra::change_stat(&mut c, &t, &t, "Dexterity", 1).unwrap();
    extra::change_stat(&mut c, &t, &t, "Strength", 2).unwrap();
    extra::change_stat(&mut c, &t, &t, "Defense", 1).unwrap();
    let c = support_cast(&c, &a, vec![], "Haze");
    let after = rules::effective_sheet(&c, p(&c, &t)).unwrap();
    let actual = pokeverse_core::creation::profile_stats(&after);
    assert_eq!(after.stats["Dexterity"], before.stats["Dexterity"]);
    assert_eq!(actual["Defense"], expected["Defense"]);
    assert_eq!(after.stats["Strength"], before.stats["Strength"]);
    assert_eq!(stat_channels::channel(&c, p(&c, &t), "Dexterity").0, 2);
    assert!(field::has(&c, "Tailwind", p(&c, &t)));
    assert_eq!(field::weather(&c, None), Some(field::Weather::Sunny));
    assert!(!p(&c, &t).runtime.modifiers.contains_key("Strength"));
    let (mut c, a, t) = setup("Haze");
    turn(&mut c, &t, "Shelter");
    c = resolve(&pending(&c, &t, &t, "Shelter"));
    turn(&mut c, &a, "Haze");
    let c = support_cast(&c, &a, vec![], "Haze");
    assert_eq!(stat(&c, &t, "Defense"), 0);
    assert_eq!(
        completion::shelter_loss(&c, p(&c, &a), p(&c, &t)),
        1,
        "reset stat clauses, preserve the separate targeting condition"
    );
}
#[test]
fn completion_a33_triggered_ability_and_copied_changes_clear_and_can_trigger_again() {
    use pokeverse_core::combat::stat_channels::{self, StatGrant};
    let (mut c, a, t) = setup("Tackle");
    pm(&mut c, &t).selected_ability = "Stamina".into();
    let queued = ordinary_accuracy(&c, &a, &t, "Tackle");
    c = roll(&queued, "gm", &damage_command(&queued), 6);
    assert_eq!(stat_channels::channel(&c, p(&c, &t), "Defense").0, 1);
    turn(&mut c, &a, "Haze");
    c = support_cast(&c, &a, vec![], "Haze");
    assert_eq!(stat_channels::channel(&c, p(&c, &t), "Defense").0, 0);
    assert!(!p(&c, &t).runtime.ability.flags.contains("Stamina"));
    turn(&mut c, &a, "Tackle");
    let queued = ordinary_accuracy(&c, &a, &t, "Tackle");
    c = roll(&queued, "gm", &damage_command(&queued), 6);
    assert_eq!(
        stat_channels::channel(&c, p(&c, &t), "Defense").0,
        1,
        "a later hit can apply a new Stamina increase"
    );
    let (mut c, a, t) = setup("Haze");
    let f = c.battle.as_mut().unwrap().flow.as_mut().unwrap();
    f.stat_channels.enabled = true;
    for channel in ["move", "ability"] {
        f.stat_channels.grants.push(StatGrant {
            source: a.clone(),
            target: t.clone(),
            cause: "Costar".into(),
            key: "Strength".into(),
            channel: channel.into(),
            positive: 2,
            negative: 0,
        });
    }
    c = support_cast(&c, &a, vec![], "Haze");
    assert!(!c
        .battle
        .as_ref()
        .unwrap()
        .flow
        .as_ref()
        .unwrap()
        .stat_channels
        .grants
        .iter()
        .any(|g| g.target == t && g.key == "Strength"));
}
#[test]
fn completion_a33_haze_affects_both_sides_and_unavailable_entrants_and_freezy_checks_evolution() {
    use pokeverse_core::combat::extra;
    let (mut c, a, t) = setup("Haze");
    extra::change_stat(&mut c, &a, &a, "Strength", 2).unwrap();
    extra::change_stat(&mut c, &t, &t, "Strength", 2).unwrap();
    let round = c.battle.as_ref().unwrap().round;
    pm(&mut c, &t).available_round = round + 1;
    pm(&mut c, &t).selected_ability = "Good As Gold".into();
    c.battle
        .as_mut()
        .unwrap()
        .flow
        .as_mut()
        .unwrap()
        .tactics
        .enabled = true;
    let c = support_cast(&c, &a, vec![], "Haze");
    assert_eq!(stat(&c, &a, "Strength"), 0);
    assert_eq!(
        stat(&c, &t, "Strength"),
        0,
        "field reset includes current occupants even before their first eligible action"
    );
    let (mut c, a, t) = setup("Freezy Frost");
    set_species(&mut c, &a, "Charizard");
    let action = super::targeting_tests::attack(&a, vec![t], "Freezy Frost");
    assert!(rules::dice_count(&c, &action, &catalog())
        .unwrap_err()
        .message
        .contains("final ordinary evolution"));
    let (mut c, a, t) = setup("Clear Smog");
    set_species(&mut c, &t, "Steelix");
    refresh_field(&mut c);
    extra::change_stat(&mut c, &t, &t, "Strength", 2).unwrap();
    let c = resolve(&pending(&c, &a, &t, "Clear Smog"));
    assert_eq!(
        stat(&c, &t, "Strength"),
        2,
        "Poison immunity prevents the target effect"
    );
}
#[test]
fn completion_a33_curious_medicine_adopts_the_ruling_and_historical_moves_remain_manual() {
    use pokeverse_core::combat::{extra, field};
    let (mut c, a, t) = setup("Haze");
    let side = p(&c, &a).side.clone();
    pm(&mut c, &t).side = side;
    pm(&mut c, &t).field_slot = Some(1);
    let incoming = reserve(&mut c, &a);
    c.battle.as_mut().unwrap().slots_per_side = 2;
    pm(&mut c, &incoming).selected_ability = "Curious Medicine".into();
    pm(&mut c, &t).selected_ability = "Chlorophyll".into();
    c.battle
        .as_mut()
        .unwrap()
        .flow
        .as_mut()
        .unwrap()
        .battlefield
        .natural = Some(field::Weather::Sunny);
    seed_reset_changes(&mut c, &t);
    extra::boost(&mut c, &t, "Special", 2).unwrap();
    let c = spider_switch(&c, &a, &incoming, false);
    assert_eq!(stat(&c, &t, "Strength"), 0);
    assert_eq!(
        p(&c, &t).runtime.ability.counters.get("boost:Special"),
        None
    );
    assert_eq!(
        pokeverse_core::combat::stat_channels::channel(&c, p(&c, &t), "Dexterity").0,
        2
    );
    let saved: Campaign = serde_json::from_str(&serde_json::to_string(&c).unwrap()).unwrap();
    assert_eq!(stat(&saved, &t, "Strength"), 0);
    for name in ["Clear Smog", "Haze", "Freezy Frost"] {
        let (mut c, a, t) = setup(name);
        c.battle.as_mut().unwrap().flow.as_mut().unwrap().completion =
            Box::new(completion::initial(SHELTER_ENGINE));
        if name == "Haze" {
            let action = super::targeting_tests::attack(&a, vec![], name);
            c = roll(&c, "gm", &action, 6);
            while c.battle.as_ref().unwrap().flow.as_ref().unwrap().window {
                c = pass(&c);
            }
        } else {
            c = pending(&c, &a, &t, name);
        }
        assert_eq!(
            battle::transition(&c, "gm", &cmd(&c), vec![], &catalog())
                .unwrap_err()
                .code,
            "manual_rule"
        );
    }
}

fn detection_attack(c: &Campaign, a: &str, t: &str, name: &str) -> Campaign {
    let mut c = c.clone();
    turn(&mut c, a, name);
    let mut action = super::targeting_tests::attack(a, vec![t.into()], name);
    if let Action::AccuracyTargets {
        success_modifier, ..
    } = &mut action
    {
        *success_modifier = 3;
    }
    roll(&c, "gm", &action, 1)
}
#[test]
fn completion_a34_detection_prevents_only_evade_and_only_against_the_marking_caster() {
    for name in ["Foresight", "Odor Sleuth"] {
        let (mut c, a, t) = setup(name);
        let other = reserve(&mut c, &a);
        pm(&mut c, &other).deployed = true;
        pm(&mut c, &other).field_slot = Some(1);
        c.battle.as_mut().unwrap().slots_per_side = 2;
        let c = resolve(&pending(&c, &a, &t, name));
        let incoming = detection_attack(&c, &a, &t, "Tackle");
        let evade = Action::React {
            combatant_id: t.clone(),
            kind: "evade".into(),
            move_name: "Evasion".into(),
            reason: "A marked foe cannot Evade this caster".into(),
        };
        assert!(rules::dice_count(&incoming, &evade, &catalog())
            .unwrap_err()
            .message
            .contains("detection"));
        let clash = Action::React {
            combatant_id: t.clone(),
            kind: "clash".into(),
            move_name: "Tackle".into(),
            reason: "Detection does not forbid Clash".into(),
        };
        assert!(rules::dice_count(&incoming, &clash, &catalog()).is_ok());
        let incoming = detection_attack(&c, &other, &t, "Tackle");
        assert!(
            rules::dice_count(&incoming, &evade, &catalog()).is_ok(),
            "third-party moves remain evadable"
        );
    }
}
#[test]
fn completion_a34_detection_bypasses_only_its_specific_innate_ghost_immunity_pairs() {
    for name in ["Foresight", "Odor Sleuth"] {
        for (target, attack, effect) in [
            ("Gastly", "Tackle", 0),
            ("Sableye", "Karate Chop", 1),
            ("Eevee", "Lick", 0),
            ("Obstagoon", "Lick", -1),
        ] {
            let (mut c, a, t) = setup(name);
            set_species(&mut c, &t, target);
            refresh_field(&mut c);
            let other = reserve(&mut c, &a);
            pm(&mut c, &other).deployed = true;
            pm(&mut c, &other).field_slot = Some(1);
            c.battle.as_mut().unwrap().slots_per_side = 2;
            c = resolve(&pending(&c, &a, &t, name));
            turn(&mut c, &a, attack);
            let queued = ordinary_accuracy(&c, &a, &t, attack);
            let pool = queued_damage_pool(&queued);
            assert!(!pool.immune, "{name}: {target}, {attack}");
            assert_eq!(pool.effectiveness, effect);
            turn(&mut c, &other, attack);
            let queued = ordinary_accuracy(&c, &other, &t, attack);
            assert!(
                queued_damage_pool(&queued).immune,
                "detection is specific to the marking caster"
            );
        }
        let (mut c, a, t) = setup(name);
        set_species(&mut c, &t, "Gastly");
        refresh_field(&mut c);
        pm(&mut c, &t).selected_ability = "Wonder Guard".into();
        c = resolve(&pending(&c, &a, &t, name));
        turn(&mut c, &a, "Tackle");
        assert!(
            queued_damage_pool(&ordinary_accuracy(&c, &a, &t, "Tackle")).immune,
            "innate Ghost immunity bypass does not bypass Wonder Guard"
        );
    }
}
#[test]
fn completion_a34_sweet_scent_affects_each_foe_against_all_attackers() {
    let (mut c, a, t) = setup("Sweet Scent");
    let other = reserve(&mut c, &t);
    pm(&mut c, &other).deployed = true;
    pm(&mut c, &other).field_slot = Some(1);
    let ally = reserve(&mut c, &a);
    pm(&mut c, &ally).deployed = true;
    pm(&mut c, &ally).field_slot = Some(1);
    c.battle.as_mut().unwrap().slots_per_side = 2;
    c.battle
        .as_mut()
        .unwrap()
        .flow
        .as_mut()
        .unwrap()
        .tactics
        .enabled = true;
    let c = support_cast(&c, &a, vec![t.clone(), other.clone()], "Sweet Scent");
    for target in [&t, &other] {
        for source in [&a, &ally] {
            assert!(completion::cannot_evade(&c, source, target));
        }
        let incoming = detection_attack(&c, &ally, target, "Tackle");
        let action = Action::React {
            combatant_id: target.clone(),
            kind: "evade".into(),
            move_name: "Evasion".into(),
            reason: "Sweet Scent prevents Evading another attacker's move too".into(),
        };
        assert!(rules::dice_count(&incoming, &action, &catalog()).is_err());
    }
    assert!(!completion::cannot_evade(&c, &t, &a));
}
#[test]
fn completion_a34_saved_detection_survives_knockout_for_user_stat_effects_and_clears_on_recall() {
    let (mut c, a, t) = setup("Foresight");
    set_species(&mut c, &t, "Sableye");
    refresh_field(&mut c);
    pm(&mut c, &t).selected_ability = "Wonder Guard".into();
    c.battle
        .as_mut()
        .unwrap()
        .flow
        .as_mut()
        .unwrap()
        .damaging_stats
        .enabled = true;
    c = resolve(&pending(&c, &a, &t, "Foresight"));
    pm(&mut c, &t).hp = 1;
    turn(&mut c, &a, "Superpower");
    let queued = exact_accuracy(&c, &a, &t, "Superpower", 6);
    assert!(!queued_damage_pool(&queued).immune);
    let c = roll(&queued, "gm", &damage_command(&queued), 6);
    assert_eq!(p(&c, &t).hp, 0);
    assert!(!completion::cannot_evade(&c, &a, &t));
    assert!(q(&c)
        .damage_context
        .as_ref()
        .unwrap()
        .field_snapshot
        .as_ref()
        .unwrap()
        .detected_pairs
        .as_ref()
        .unwrap()
        .contains(&(a.clone(), t.clone())));
    let c: Campaign = serde_json::from_str(&serde_json::to_string(&c).unwrap()).unwrap();
    let c = resolve(&c);
    assert_eq!(stat(&c, &a, "Strength"), -1);
    assert_eq!(stat(&c, &a, "Defense"), -1);
    for name in ["Foresight", "Odor Sleuth", "Sweet Scent"] {
        let (mut c, a, t) = setup(name);
        let incoming = reserve(&mut c, &t);
        let c = if name == "Sweet Scent" {
            support_cast(&c, &a, vec![t.clone()], name)
        } else {
            resolve(&pending(&c, &a, &t, name))
        };
        let c = spider_switch(&c, &t, &incoming, false);
        assert!(!completion::cannot_evade(&c, &a, &t));
        let (mut c, a, t) = setup(name);
        c.battle.as_mut().unwrap().flow.as_mut().unwrap().completion =
            Box::new(completion::initial(STAT_RESET_MOVES_ENGINE));
        if name == "Sweet Scent" {
            let action = super::targeting_tests::attack(&a, vec![t], name);
            c = roll(&c, "gm", &action, 6);
            while c.battle.as_ref().unwrap().flow.as_ref().unwrap().window {
                c = pass(&c);
            }
        } else {
            c = pending(&c, &a, &t, name);
        }
        assert_eq!(
            battle::transition(&c, "gm", &cmd(&c), vec![], &catalog())
                .unwrap_err()
                .code,
            "manual_rule"
        );
    }
}

fn telekinetic_case() -> (Campaign, String, String) {
    let (c, a, t) = setup("Telekinesis");
    let c = resolve(&pending(&c, &a, &t, "Telekinesis"));
    (c, a, t)
}
#[test]
fn completion_a35_telekinesis_grants_ground_immunity_hovering_and_no_evade_for_two_rounds() {
    use pokeverse_core::combat::field;
    let (mut c, a, t) = telekinetic_case();
    assert!(completion::telekinetic(&c, p(&c, &t)));
    assert!(!field::grounded(&c, p(&c, &t), &catalog()));
    turn(&mut c, &a, "Mud Shot");
    assert!(queued_damage_pool(&ordinary_accuracy(&c, &a, &t, "Mud Shot")).immune);
    let incoming = detection_attack(&c, &a, &t, "Tackle");
    let action = Action::React {
        combatant_id: t.clone(),
        kind: "evade".into(),
        move_name: "Evasion".into(),
        reason: "Telekinesis prevents Evading".into(),
    };
    assert!(rules::dice_count(&incoming, &action, &catalog()).is_err());
    c = round_end(&c);
    assert_eq!(
        c.battle
            .as_ref()
            .unwrap()
            .flow
            .as_ref()
            .unwrap()
            .special
            .effects
            .iter()
            .find(|e| e.name == "Telekinesis" && e.target == t)
            .unwrap()
            .rounds,
        Some(1)
    );
    turn(&mut c, &a, "Telekinesis");
    c = resolve(&pending(&c, &a, &t, "Telekinesis"));
    assert_eq!(
        c.battle
            .as_ref()
            .unwrap()
            .flow
            .as_ref()
            .unwrap()
            .special
            .effects
            .iter()
            .find(|e| e.name == "Telekinesis" && e.target == t)
            .unwrap()
            .rounds,
        Some(1),
        "recast cannot restart the counter"
    );
    c = round_end(&c);
    assert!(!completion::telekinetic(&c, p(&c, &t)));
    assert!(!completion::cannot_evade(&c, &a, &t));
    assert!(field::grounded(&c, p(&c, &t), &catalog()));
}
#[test]
fn completion_a35_grounding_removes_only_telekinesis_ground_clause_and_attack_bypass_is_scoped() {
    use pokeverse_core::combat::field;
    for mode in ["Gravity", "Iron Ball", "Smack Down"] {
        let (mut c, a, t) = telekinetic_case();
        match mode {
            "Gravity" => saved_field_rule(&mut c, "Gravity", "move:review", "all", Some(4), 0),
            "Iron Ball" => equip_accuracy(&mut c, &t, "Iron Ball"),
            _ => {
                turn(&mut c, &a, "Smack Down");
                c = resolve(&pending(&c, &a, &t, "Smack Down"));
            }
        }
        assert!(!completion::telekinetic(&c, p(&c, &t)), "{mode}");
        assert!(completion::cannot_evade(&c, &a, &t));
        assert!(field::grounded(&c, p(&c, &t), &catalog()));
        turn(&mut c, &a, "Mud Shot");
        assert!(
            !queued_damage_pool(&ordinary_accuracy(&c, &a, &t, "Mud Shot")).immune,
            "{mode}"
        );
    }
    for mode in ["Mold Breaker", "Precipice Blades"] {
        let (mut c, a, t) = telekinetic_case();
        let name = if mode == "Mold Breaker" {
            pm(&mut c, &a).selected_ability = mode.into();
            "Mud Shot"
        } else {
            mode
        };
        turn(&mut c, &a, name);
        assert!(
            !queued_damage_pool(&ordinary_accuracy(&c, &a, &t, name)).immune,
            "{mode}"
        );
        assert!(
            completion::telekinetic(&c, p(&c, &t)),
            "attack-scoped bypass leaves the target's status intact"
        );
    }
}
#[test]
fn completion_a35_clash_obeys_telekinesis_and_explicit_ground_immunity_bypass() {
    for (name, damage) in [("Mud Slap", 0), ("Precipice Blades", 1)] {
        let (mut c, a, t) = telekinetic_case();
        let sid = p(&c, &a).sheet_id.clone();
        c.sheets.get_mut(&sid).unwrap().moves.push(name.into());
        turn(&mut c, &t, "Tackle");
        let mut action = super::targeting_tests::attack(&t, vec![a.clone()], "Tackle");
        if let Action::AccuracyTargets {
            success_modifier, ..
        } = &mut action
        {
            *success_modifier = 1;
        }
        c = roll(&c, "gm", &action, 1);
        let before = p(&c, &t).hp;
        let action = Action::React {
            combatant_id: a,
            kind: "clash".into(),
            move_name: name.into(),
            reason: "Ground immunity and explicit bypass are consistent in Clash".into(),
        };
        let c = roll(&c, "gm", &action, 6);
        assert_eq!(before - p(&c, &t).hp, damage, "{name}");
    }
}
#[test]
fn completion_a35_telekinesis_serialization_caster_departure_recall_and_historical_route() {
    let (mut c, a, t) = telekinetic_case();
    let incoming = reserve(&mut c, &t);
    let mut saved: Campaign = serde_json::from_str(&serde_json::to_string(&c).unwrap()).unwrap();
    let before = saved.clone();
    pm(&mut saved, &a).deployed = false;
    special::lifecycle(&before, &mut saved, &catalog()).unwrap();
    assert!(
        completion::telekinetic(&saved, p(&saved, &t)),
        "target effect persists after caster departure"
    );
    let c = spider_switch(&c, &t, &incoming, false);
    assert!(!completion::telekinetic(&c, p(&c, &t)));
    assert!(!completion::cannot_evade(&c, &a, &t));
    let (mut c, a, t) = setup("Telekinesis");
    c.battle.as_mut().unwrap().flow.as_mut().unwrap().completion =
        Box::new(completion::initial(DETECTION_MOVES_ENGINE));
    let c = pending(&c, &a, &t, "Telekinesis");
    assert_eq!(
        battle::transition(&c, "gm", &cmd(&c), vec![], &catalog())
            .unwrap_err()
            .code,
        "manual_rule"
    );
}
#[test]
fn completion_a36_host_power_is_saved_once_and_spans_all_six_faces() {
    let (c, a, t) = setup("Fickle Beam");
    let c = ordinary_accuracy(&c, &a, &t, "Fickle Beam");
    assert!(rules::dice_count(&c, &damage_command(&c), &catalog())
        .unwrap_err()
        .message
        .contains("Host-roll Fickle Beam"));
    let random = Action::SpecialMove {
        command: special::SpecialCommand::Randomize {
            sequence: q(&c).sequence,
        },
        reason: "Host power die".into(),
    };
    assert_eq!(rules::dice_count(&c, &random, &catalog()).unwrap(), 1);
    let mut pools = Vec::new();
    for face in 1..=6 {
        let saved = roll(&c, "gm", &random, face);
        assert!(rules::dice_count(&saved, &random, &catalog()).is_err());
        let saved: Campaign =
            serde_json::from_str(&serde_json::to_string(&saved).unwrap()).unwrap();
        pools.push(rules::dice_count(&saved, &damage_command(&saved), &catalog()).unwrap());
        let done = roll(&saved, "gm", &damage_command(&saved), 1);
        assert!(done
            .battle
            .as_ref()
            .unwrap()
            .flow
            .as_ref()
            .unwrap()
            .queue
            .is_empty());
    }
    for pair in pools.windows(2) {
        assert_eq!(pair[1], pair[0] + 1);
    }
}
#[test]
fn completion_a36_keeps_json_special_and_historical_gate() {
    let (mut c, a, t) = setup("Fickle Beam");
    let m = pokeverse_core::combat::field::move_data(
        &c,
        p(&c, &a),
        &catalog().find("moves", "Name", "Fickle Beam").unwrap(),
    );
    assert_eq!(m["Damage1"], "Special");
    assert_eq!(m["Type"], "Dragon");
    c.battle
        .as_mut()
        .unwrap()
        .flow
        .as_mut()
        .unwrap()
        .completion
        .blocks
        .remove("MOVE-A36");
    let c = ordinary_accuracy(&c, &a, &t, "Fickle Beam");
    let random = Action::SpecialMove {
        command: special::SpecialCommand::Randomize {
            sequence: q(&c).sequence,
        },
        reason: "Historical cast".into(),
    };
    assert!(rules::dice_count(&c, &random, &catalog()).is_err());
}
#[test]
fn completion_a37_false_swipe_caps_real_damage_without_consuming_sash() {
    for hp in [1, 2, 5] {
        let (mut c, a, t) = setup("False Swipe");
        equip_accuracy(&mut c, &t, "Focus Sash");
        pm(&mut c, &t).selected_ability = "Sturdy".into();
        pm(&mut c, &t).hp = hp;
        let c = ordinary_accuracy(&c, &a, &t, "False Swipe");
        let mut damage = damage_command(&c);
        if let Action::Damage {
            damage_modifier, ..
        } = &mut damage
        {
            *damage_modifier = 20;
        }
        let done = roll(&c, "gm", &damage, 6);
        assert_eq!(p(&done, &t).hp, 1);
        assert!(!p(&done, &t).runtime.ability.flags.contains("Sturdy"));
        assert!(done
            .battle
            .as_ref()
            .unwrap()
            .flow
            .as_ref()
            .unwrap()
            .items
            .completion
            .used
            .iter()
            .all(|k| !k.starts_with("sash:")));
        assert!(done
            .battle
            .as_ref()
            .unwrap()
            .flow
            .as_ref()
            .unwrap()
            .queue
            .is_empty());
    }
}
#[test]
fn completion_a37_clash_cannot_faint_and_historical_damage_is_unchanged() {
    let (mut c, a, t) = setup("False Swipe");
    let sid = p(&c, &t).sheet_id.clone();
    c.sheets.get_mut(&sid).unwrap().species_id = Some(
        catalog().find("species", "Name", "Blastoise").unwrap()["AppId"]
            .as_str()
            .unwrap()
            .into(),
    );
    refresh_field(&mut c);
    pm(&mut c, &t).hp = 1;
    turn(&mut c, &t, "Tackle");
    let mut attack = super::targeting_tests::attack(&t, vec![a.clone()], "Tackle");
    if let Action::AccuracyTargets {
        success_modifier, ..
    } = &mut attack
    {
        *success_modifier = 1;
    }
    let c = roll(&c, "gm", &attack, 1);
    let action = Action::React {
        combatant_id: a.clone(),
        kind: "clash".into(),
        move_name: "False Swipe".into(),
        reason: "Non-fainting Clash".into(),
    };
    let done = roll(&c, "gm", &action, 6);
    assert_eq!(p(&done, &t).hp, 1);
    let mut old = c.clone();
    old.battle
        .as_mut()
        .unwrap()
        .flow
        .as_mut()
        .unwrap()
        .completion
        .blocks
        .remove("MOVE-A37");
    let done = roll(&old, "gm", &action, 6);
    assert_eq!(p(&done, &t).hp, 0);
}
#[test]
fn completion_a37_decoy_damage_is_not_capped_by_recipient_hp() {
    let (mut c, a, t) = setup("False Swipe");
    pm(&mut c, &t).hp = 1;
    let f = c.battle.as_mut().unwrap().flow.as_mut().unwrap();
    f.decoys.enabled = true;
    f.decoys.active.insert(
        t.clone(),
        decoys::Decoy {
            hp: 5,
            defenses: [2, 2],
            source: t.clone(),
            move_name: "Substitute".into(),
        },
    );
    let c = ordinary_accuracy(&c, &a, &t, "False Swipe");
    let mut damage = damage_command(&c);
    if let Action::Damage {
        damage_modifier, ..
    } = &mut damage
    {
        *damage_modifier = 20;
    }
    let done = roll(&c, "gm", &damage, 6);
    assert_eq!(p(&done, &t).hp, 1);
    assert!(!done
        .battle
        .as_ref()
        .unwrap()
        .flow
        .as_ref()
        .unwrap()
        .decoys
        .active
        .contains_key(&t));
    assert_eq!(completion::non_fainting_damage(&done, "Tackle", 1, 10), 10);
    assert_eq!(
        completion::non_fainting_damage(&done, "False Swipe", 0, 10),
        10
    );
}
#[test]
fn completion_a38_area_finishes_all_recipients_before_self_fainting() {
    for name in ["Explosion", "Self Destruct", "Misty Explosion"] {
        let (mut c, a, t) = setup(name);
        let other = reserve(&mut c, &t);
        pm(&mut c, &other).deployed = true;
        pm(&mut c, &other).field_slot = Some(1);
        c.battle.as_mut().unwrap().slots_per_side = 2;
        c.battle
            .as_mut()
            .unwrap()
            .flow
            .as_mut()
            .unwrap()
            .tactics
            .enabled = true;
        turn(&mut c, &a, name);
        c = roll(
            &c,
            "gm",
            &super::targeting_tests::attack(&a, vec![t.clone(), other.clone()], name),
            6,
        );
        while c.battle.as_ref().unwrap().flow.as_ref().unwrap().window {
            c = pass(&c);
        }
        c = roll(&c, "gm", &damage_command(&c), 1);
        assert!(
            p(&c, &a).hp > 0,
            "{name}: first recipient must preserve source"
        );
        assert!(!c
            .battle
            .as_ref()
            .unwrap()
            .flow
            .as_ref()
            .unwrap()
            .queue
            .is_empty());
        c = serde_json::from_str(&serde_json::to_string(&c).unwrap()).unwrap();
        c = roll(&c, "gm", &damage_command(&c), 1);
        assert_eq!(p(&c, &a).hp, 0, "{name}");
        assert!(c
            .battle
            .as_ref()
            .unwrap()
            .flow
            .as_ref()
            .unwrap()
            .queue
            .is_empty());
    }
}
#[test]
fn completion_a38_miss_still_faints_but_damp_rejects_before_attempt() {
    for name in ["Explosion", "Self Destruct", "Misty Explosion"] {
        let (mut c, a, t) = setup(name);
        let action = super::targeting_tests::attack(&a, vec![t.clone()], name);
        pm(&mut c, &t).selected_ability = "Damp".into();
        assert!(rules::dice_count(&c, &action, &catalog())
            .unwrap_err()
            .message
            .contains("Damp"));
        pm(&mut c, &t).selected_ability.clear();
        let done = roll(&c, "gm", &action, 1);
        assert_eq!(p(&done, &a).hp, 0, "{name}");
        let mut old = c.clone();
        old.battle
            .as_mut()
            .unwrap()
            .flow
            .as_mut()
            .unwrap()
            .completion
            .blocks
            .remove("MOVE-A38");
        let done = roll(&old, "gm", &action, 1);
        assert!(p(&done, &a).hp > 0);
    }
}
#[test]
fn completion_a38_misty_terrain_adds_exactly_four_pool_dice() {
    let (mut c, a, t) = setup("Misty Explosion");
    let side = p(&c, &a).side.clone();
    let ordinary = ordinary_accuracy(&c, &a, &t, "Misty Explosion");
    let base = queued_damage_pool(&ordinary).dice;
    saved_field_rule(&mut c, "Misty Terrain", &a, "all", Some(4), 0);
    let c = ordinary_accuracy(&c, &a, &t, "Misty Explosion");
    assert_eq!(
        queued_damage_pool(&c).dice,
        base + 4,
        "terrain scope {side}"
    );
}
#[test]
fn completion_a38_immunity_preserves_target_but_does_not_prevent_self_fainting() {
    let (mut c, a, t) = setup("Explosion");
    set_species(&mut c, &t, "Gengar");
    refresh_field(&mut c);
    let c = ordinary_accuracy(&c, &a, &t, "Explosion");
    let before = p(&c, &t).hp;
    let done = roll(&c, "gm", &damage_command(&c), 6);
    assert_eq!(p(&done, &t).hp, before);
    assert_eq!(p(&done, &a).hp, 0);
}
#[test]
fn completion_a39_magic_powder_replaces_both_types_and_clears_on_recall() {
    use pokeverse_core::combat::field;
    let (mut c, a, t) = setup("Magic Powder");
    set_species(&mut c, &t, "Charizard");
    refresh_field(&mut c);
    let species = c.sheets[&p(&c, &t).sheet_id].species_id.clone();
    let incoming = reserve(&mut c, &t);
    c = support_cast(&c, &a, vec![t.clone()], "Magic Powder");
    assert_eq!(
        field::types(&c, p(&c, &t), &catalog()).unwrap(),
        vec!["Psychic"]
    );
    assert_eq!(c.sheets[&p(&c, &t).sheet_id].species_id, species);
    turn(&mut c, &a, "Magic Powder");
    c = support_cast(&c, &a, vec![t.clone()], "Magic Powder");
    assert_eq!(
        c.battle
            .as_ref()
            .unwrap()
            .flow
            .as_ref()
            .unwrap()
            .battlefield
            .rules
            .iter()
            .filter(|r| r.source == "completion-type")
            .count(),
        1
    );
    c = serde_json::from_str(&serde_json::to_string(&c).unwrap()).unwrap();
    c = spider_switch(&c, &t, &incoming, false);
    assert_eq!(
        field::types(&c, p(&c, &t), &catalog()).unwrap(),
        vec!["Fire", "Flying"]
    );
}
#[test]
fn completion_a39_powder_respects_grass_overcoat_goggles_and_support_protection() {
    use pokeverse_core::combat::field;
    for protection in ["Grass", "Overcoat", "Safety Goggles", "Good As Gold"] {
        let (mut c, a, t) = setup("Magic Powder");
        c.battle
            .as_mut()
            .unwrap()
            .flow
            .as_mut()
            .unwrap()
            .tactics
            .enabled = true;
        match protection {
            "Grass" => set_species(&mut c, &t, "Bulbasaur"),
            "Safety Goggles" => equip_accuracy(&mut c, &t, "Safety Goggles"),
            name => pm(&mut c, &t).selected_ability = name.into(),
        }
        refresh_field(&mut c);
        let before = field::types(&c, p(&c, &t), &catalog()).unwrap();
        let c = support_cast(&c, &a, vec![t.clone()], "Magic Powder");
        assert_eq!(
            field::types(&c, p(&c, &t), &catalog()).unwrap(),
            before,
            "{protection}"
        );
    }
}
#[test]
fn completion_a39_uses_current_grass_type_and_preserves_historical_fallback() {
    use pokeverse_core::combat::field;
    let (mut c, a, t) = setup("Magic Powder");
    field::change_type(&mut c, &t, "replace", &["Grass".into()]).unwrap();
    let c = support_cast(&c, &a, vec![t.clone()], "Magic Powder");
    assert_eq!(
        field::types(&c, p(&c, &t), &catalog()).unwrap(),
        vec!["Grass"]
    );
    let (mut old, a, t) = setup("Magic Powder");
    old.battle
        .as_mut()
        .unwrap()
        .flow
        .as_mut()
        .unwrap()
        .completion
        .blocks
        .remove("MOVE-A39");
    let c = pending(&old, &a, &t, "Magic Powder");
    assert!(battle::transition(&c, "gm", &cmd(&c), vec![], &catalog()).is_err());
}
#[test]
fn completion_a39_dark_typing_does_not_block_support_and_magic_bounce_reflects() {
    use pokeverse_core::combat::field;
    let (mut c, a, t) = setup("Magic Powder");
    set_species(&mut c, &t, "Umbreon");
    refresh_field(&mut c);
    let c = support_cast(&c, &a, vec![t.clone()], "Magic Powder");
    assert_eq!(
        field::types(&c, p(&c, &t), &catalog()).unwrap(),
        vec!["Psychic"]
    );
    let (mut c, a, t) = setup("Magic Powder");
    pm(&mut c, &t).selected_ability = "Magic Bounce".into();
    c.battle
        .as_mut()
        .unwrap()
        .flow
        .as_mut()
        .unwrap()
        .tactics
        .enabled = true;
    let before = field::types(&c, p(&c, &t), &catalog()).unwrap();
    let c = resolve(&pending(&c, &a, &t, "Magic Powder"));
    assert_eq!(
        field::types(&c, p(&c, &a), &catalog()).unwrap(),
        vec!["Psychic"]
    );
    assert_eq!(field::types(&c, p(&c, &t), &catalog()).unwrap(), before);
}
fn magnet_risen_case() -> (Campaign, String, String) {
    let (mut c, a, t) = setup("Magnet Rise");
    turn(&mut c, &t, "Magnet Rise");
    let c = support_cast(&c, &t, vec![t.clone()], "Magnet Rise");
    (c, a, t)
}
#[test]
fn completion_a40_magnet_rise_grants_scene_immunity_without_no_evade_or_type_changes() {
    use pokeverse_core::combat::field;
    let (mut c, a, t) = magnet_risen_case();
    assert!(completion::lifted(&c, p(&c, &t)));
    assert!(!completion::telekinetic(&c, p(&c, &t)));
    assert!(!completion::cannot_evade(&c, &a, &t));
    assert!(!field::grounded(&c, p(&c, &t), &catalog()));
    assert_eq!(
        field::types(&c, p(&c, &t), &catalog()).unwrap(),
        vec!["Bug", "Rock"]
    );
    turn(&mut c, &a, "Mud Shot");
    let hit = ordinary_accuracy(&c, &a, &t, "Mud Shot");
    assert!(queued_damage_pool(&hit).immune);
    let incoming = detection_attack(&c, &a, &t, "Tackle");
    assert!(rules::dice_count(
        &incoming,
        &Action::React {
            combatant_id: t.clone(),
            kind: "evade".into(),
            move_name: "Evasion".into(),
            reason: "Magnet Rise permits Evasion".into()
        },
        &catalog()
    )
    .is_ok());
    c = round_end(&c);
    c = round_end(&c);
    c = round_end(&c);
    assert!(completion::lifted(&c, p(&c, &t)));
    turn(&mut c, &t, "Magnet Rise");
    c = support_cast(&c, &t, vec![t.clone()], "Magnet Rise");
    assert_eq!(
        c.battle
            .as_ref()
            .unwrap()
            .flow
            .as_ref()
            .unwrap()
            .special
            .effects
            .iter()
            .filter(|e| e.name == "Magnet Rise")
            .count(),
        1
    );
}
#[test]
fn completion_a40_grounding_and_explicit_bypasses_override_only_immunity() {
    for mode in [
        "Gravity",
        "Iron Ball",
        "Smack Down",
        "Mold Breaker",
        "Precipice Blades",
    ] {
        let (mut c, a, t) = magnet_risen_case();
        match mode {
            "Gravity" => saved_field_rule(&mut c, "Gravity", &a, "all", Some(4), 0),
            "Iron Ball" => equip_accuracy(&mut c, &t, "Iron Ball"),
            "Smack Down" => {
                turn(&mut c, &a, "Smack Down");
                c = resolve(&pending(&c, &a, &t, "Smack Down"));
            }
            "Mold Breaker" => pm(&mut c, &a).selected_ability = "Mold Breaker".into(),
            _ => {}
        }
        let name = if mode == "Precipice Blades" {
            "Precipice Blades"
        } else {
            "Mud Shot"
        };
        turn(&mut c, &a, name);
        let hit = ordinary_accuracy(&c, &a, &t, name);
        assert!(!queued_damage_pool(&hit).immune, "{mode}");
    }
}
#[test]
fn completion_a40_recall_faint_serialization_and_historical_gate() {
    let (mut c, _a, t) = magnet_risen_case();
    let incoming = reserve(&mut c, &t);
    let c: Campaign = serde_json::from_str(&serde_json::to_string(&c).unwrap()).unwrap();
    assert!(completion::lifted(&c, p(&c, &t)));
    let gone = spider_switch(&c, &t, &incoming, false);
    assert!(!completion::lifted(&gone, p(&gone, &t)));
    let mut faint = c.clone();
    pm(&mut faint, &t).hp = 0;
    special::lifecycle(&c, &mut faint, &catalog()).unwrap();
    assert!(!completion::lifted(&faint, p(&faint, &t)));
    let (mut old, a, _t) = setup("Magnet Rise");
    old.battle
        .as_mut()
        .unwrap()
        .flow
        .as_mut()
        .unwrap()
        .completion
        .blocks
        .remove("MOVE-A40");
    let c = pending(&old, &a, &a, "Magnet Rise");
    assert!(battle::transition(&c, "gm", &cmd(&c), vec![], &catalog()).is_err());
}
fn converted_move(c: &Campaign, id: &str, name: &str) -> serde_json::Value {
    pokeverse_core::combat::field::move_data(
        c,
        p(c, id),
        &catalog().find("moves", "Name", name).unwrap(),
    )
}
fn plasma_case() -> (Campaign, String, String) {
    let (c, a, t) = setup("Plasma Fists");
    let c = resolve(&pending(&c, &a, &t, "Plasma Fists"));
    (c, a, t)
}
#[test]
fn completion_a41_ion_deluge_is_scene_wide_damage_only_and_survives_caster_departure() {
    let (mut c, a, t) = setup("Ion Deluge");
    c = support_cast(&c, &a, vec![], "Ion Deluge");
    for id in [&a, &t] {
        assert_eq!(converted_move(&c, id, "Tackle")["Type"], "Electric");
        assert_eq!(converted_move(&c, id, "Howl")["Type"], "Normal");
        assert_eq!(converted_move(&c, id, "Flamethrower")["Type"], "Fire");
    }
    turn(&mut c, &a, "Ion Deluge");
    c = support_cast(&c, &a, vec![], "Ion Deluge");
    assert_eq!(
        c.battle
            .as_ref()
            .unwrap()
            .flow
            .as_ref()
            .unwrap()
            .battlefield
            .rules
            .iter()
            .filter(|r| r.kind == "Ion Deluge")
            .count(),
        1
    );
    c = round_end(&c);
    let before = c.clone();
    pm(&mut c, &a).deployed = false;
    pokeverse_core::combat::field::lifecycle(&before, &mut c, &catalog()).unwrap();
    assert_eq!(converted_move(&c, &t, "Tackle")["Type"], "Electric");
}
#[test]
fn completion_a41_plasma_fists_converts_only_its_user_including_support_and_clears_on_recall() {
    let (mut c, a, t) = plasma_case();
    assert_eq!(converted_move(&c, &a, "Tackle")["Type"], "Electric");
    assert_eq!(converted_move(&c, &a, "Howl")["Type"], "Electric");
    assert_eq!(converted_move(&c, &t, "Tackle")["Type"], "Normal");
    let incoming = reserve(&mut c, &a);
    let c = spider_switch(&c, &a, &incoming, false);
    assert_eq!(converted_move(&c, &a, "Tackle")["Type"], "Normal");
}
#[test]
fn completion_a41_conversion_follows_other_typing_and_precedes_sport_suppression() {
    let (mut c, a, t) = plasma_case();
    pm(&mut c, &a).selected_ability = "Pixilate".into();
    assert_eq!(converted_move(&c, &a, "Tackle")["Type"], "Fairy");
    pm(&mut c, &a).selected_ability = "Normalize".into();
    assert_eq!(converted_move(&c, &a, "Flamethrower")["Type"], "Electric");
    turn(&mut c, &a, "Mud Sport");
    c = support_cast(&c, &a, vec![], "Mud Sport");
    let m = converted_move(&c, &a, "Flamethrower");
    assert_eq!(m["Type"], "Electric");
    assert_eq!(m["Power"], 0);
    let _ = t;
}
#[test]
fn completion_a41_plasma_pending_area_typing_survives_source_faint_and_save() {
    let (mut c, a, t) = plasma_case();
    let other = reserve(&mut c, &t);
    pm(&mut c, &other).deployed = true;
    pm(&mut c, &other).field_slot = Some(1);
    c.battle.as_mut().unwrap().slots_per_side = 2;
    c.battle
        .as_mut()
        .unwrap()
        .flow
        .as_mut()
        .unwrap()
        .tactics
        .enabled = true;
    turn(&mut c, &a, "Hyper Voice");
    c = roll(
        &c,
        "gm",
        &super::targeting_tests::attack(&a, vec![t.clone(), other.clone()], "Hyper Voice"),
        6,
    );
    while c.battle.as_ref().unwrap().flow.as_ref().unwrap().window {
        c = pass(&c);
    }
    c = roll(&c, "gm", &damage_command(&c), 1);
    assert!(q(&c)
        .damage_context
        .as_ref()
        .unwrap()
        .field_snapshot
        .as_ref()
        .unwrap()
        .normal_electric
        .as_ref()
        .unwrap()
        .contains(&a));
    let before = c.clone();
    pm(&mut c, &a).hp = 0;
    special::lifecycle(&before, &mut c, &catalog()).unwrap();
    let c: Campaign = serde_json::from_str(&serde_json::to_string(&c).unwrap()).unwrap();
    assert_eq!(converted_move(&c, &a, "Hyper Voice")["Type"], "Electric");
    let done = roll(&c, "gm", &damage_command(&c), 1);
    assert!(done
        .battle
        .as_ref()
        .unwrap()
        .flow
        .as_ref()
        .unwrap()
        .queue
        .is_empty());
}
#[test]
fn completion_a41_immune_hit_cannot_prepare_plasma_and_historical_states_keep_fallback() {
    let (mut c, a, t) = setup("Plasma Fists");
    set_species(&mut c, &t, "Golem");
    refresh_field(&mut c);
    let c = resolve(&pending(&c, &a, &t, "Plasma Fists"));
    assert_eq!(converted_move(&c, &a, "Tackle")["Type"], "Normal");
    for name in ["Ion Deluge", "Plasma Fists"] {
        let (mut c, a, t) = setup(name);
        c.battle
            .as_mut()
            .unwrap()
            .flow
            .as_mut()
            .unwrap()
            .completion
            .blocks
            .remove("MOVE-A41");
        let c = if name == "Ion Deluge" {
            let mut c = roll(
                &c,
                "gm",
                &super::targeting_tests::attack(&a, vec![], name),
                6,
            );
            while c.battle.as_ref().unwrap().flow.as_ref().unwrap().window {
                c = pass(&c);
            }
            c
        } else {
            pending(&c, &a, &t, name)
        };
        assert!(battle::transition(&c, "gm", &cmd(&c), vec![], &catalog()).is_err());
        assert_eq!(converted_move(&c, &a, "Tackle")["Type"], "Normal");
    }
}
fn electrified_case() -> (Campaign, String, String) {
    let (c, a, t) = setup("Electrify");
    let c = resolve(&pending(&c, &a, &t, "Electrify"));
    (c, a, t)
}
fn electrify_ready(c: &Campaign, id: &str) -> bool {
    c.battle
        .as_ref()
        .unwrap()
        .flow
        .as_ref()
        .unwrap()
        .special
        .effects
        .iter()
        .any(|e| e.name == "Electrify" && e.target == id && e.slot == "self-support")
}
#[test]
fn completion_a42_support_preserves_preparation_and_damaging_miss_consumes_it() {
    let (mut c, a, t) = electrified_case();
    assert!(electrify_ready(&c, &t));
    assert_eq!(converted_move(&c, &t, "Howl")["Type"], "Normal");
    turn(&mut c, &t, "Howl");
    c = support_cast(&c, &t, vec![t.clone()], "Howl");
    assert!(electrify_ready(&c, &t));
    turn(&mut c, &t, "Flamethrower");
    let c = roll(
        &c,
        "gm",
        &super::targeting_tests::attack(&t, vec![a.clone()], "Flamethrower"),
        1,
    );
    assert!(!electrify_ready(&c, &t));
    assert_eq!(converted_move(&c, &t, "Flamethrower")["Type"], "Fire");
}
#[test]
fn completion_a42_conversion_is_bound_to_the_whole_saved_area_cast() {
    let (mut c, a, t) = electrified_case();
    let other = reserve(&mut c, &a);
    pm(&mut c, &other).deployed = true;
    pm(&mut c, &other).field_slot = Some(1);
    c.battle.as_mut().unwrap().slots_per_side = 2;
    c.battle
        .as_mut()
        .unwrap()
        .flow
        .as_mut()
        .unwrap()
        .tactics
        .enabled = true;
    turn(&mut c, &t, "Hyper Voice");
    c = roll(
        &c,
        "gm",
        &super::targeting_tests::attack(&t, vec![a.clone(), other.clone()], "Hyper Voice"),
        6,
    );
    while c.battle.as_ref().unwrap().flow.as_ref().unwrap().window {
        c = pass(&c);
    }
    assert!(!electrify_ready(&c, &t));
    assert_eq!(converted_move(&c, &t, "Hyper Voice")["Type"], "Electric");
    c = roll(&c, "gm", &damage_command(&c), 1);
    let before = c.clone();
    pm(&mut c, &t).hp = 0;
    special::lifecycle(&before, &mut c, &catalog()).unwrap();
    c = serde_json::from_str(&serde_json::to_string(&c).unwrap()).unwrap();
    assert_eq!(converted_move(&c, &t, "Hyper Voice")["Type"], "Electric");
    c = roll(&c, "gm", &damage_command(&c), 1);
    assert_eq!(converted_move(&c, &t, "Hyper Voice")["Type"], "Normal");
}
#[test]
fn completion_a42_charge_and_protean_use_the_converted_type() {
    let (mut c, a, t) = electrified_case();
    pm(&mut c, &t).selected_ability = "Protean".into();
    turn(&mut c, &t, "Charge");
    c = support_cast(&c, &t, vec![t.clone()], "Charge");
    assert!(electrify_ready(&c, &t));
    turn(&mut c, &t, "Flamethrower");
    let c = ordinary_accuracy(&c, &t, &a, "Flamethrower");
    assert_eq!(
        pokeverse_core::combat::field::types(&c, p(&c, &t), &catalog()).unwrap(),
        vec!["Electric"]
    );
    assert!(!charge_ready(&c, &t));
    let pool = queued_damage_pool(&c).dice;
    let mut control = c.clone();
    control
        .battle
        .as_mut()
        .unwrap()
        .flow
        .as_mut()
        .unwrap()
        .special
        .effects
        .retain(|e| e.name != "Charge");
    assert_eq!(pool, queued_damage_pool(&control).dice + 2);
}
#[test]
fn completion_a42_clash_consumes_preparation_and_uses_electric_damage() {
    let (c, a, t) = electrified_case();
    let mut c = c;
    set_species(&mut c, &a, "Blastoise");
    refresh_field(&mut c);
    let mut c = detection_attack(&c, &a, &t, "Tackle");
    let sid = p(&c, &t).sheet_id.clone();
    c.sheets
        .get_mut(&sid)
        .unwrap()
        .moves
        .push("Flamethrower".into());
    let before = p(&c, &a).hp;
    let c = roll(
        &c,
        "gm",
        &Action::React {
            combatant_id: t.clone(),
            kind: "clash".into(),
            move_name: "Flamethrower".into(),
            reason: "Electrify applies to Clash".into(),
        },
        6,
    );
    assert!(!electrify_ready(&c, &t));
    assert_eq!(before - p(&c, &a).hp, 2);
}
#[test]
fn completion_a42_recall_and_historical_fallback() {
    let (mut c, _a, t) = electrified_case();
    let incoming = reserve(&mut c, &t);
    let c = spider_switch(&c, &t, &incoming, false);
    assert!(!electrify_ready(&c, &t));
    let (mut old, a, t) = setup("Electrify");
    old.battle
        .as_mut()
        .unwrap()
        .flow
        .as_mut()
        .unwrap()
        .completion
        .blocks
        .remove("MOVE-A42");
    let c = pending(&old, &a, &t, "Electrify");
    assert!(battle::transition(&c, "gm", &cmd(&c), vec![], &catalog()).is_err());
}
fn crash_action(id: &str) -> Action {
    Action::CompoundMove {
        command: pokeverse_core::combat::compound::CompoundCommand::Crash {
            combatant_id: id.into(),
        },
        reason: "Resolve source-sized crash".into(),
    }
}
#[test]
fn completion_a43_crashes_use_exact_owned_pools_and_survive_save_and_undo() {
    for (name, n) in [
        ("Jump Kick", 4),
        ("High Jump Kick", 5),
        ("Supercell Slam", 4),
    ] {
        let (mut c, a, t) = setup(name);
        c.battle
            .as_mut()
            .unwrap()
            .flow
            .as_mut()
            .unwrap()
            .compound
            .enabled = true;
        pm(&mut c, &a)
            .runtime
            .modifiers
            .insert("Defense".into(), 100);
        c = roll(
            &c,
            "gm",
            &super::targeting_tests::attack(&a, vec![t], name),
            1,
        );
        let action = crash_action(&a);
        assert_eq!(rules::dice_count(&c, &action, &catalog()).unwrap(), n);
        assert!(rules::dice_count(&c, &Action::NextRound, &catalog()).is_err());
        assert!(
            battle::transition(&c, "intruder", &action, vec![6; n as usize], &catalog()).is_err()
        );
        c = serde_json::from_str(&serde_json::to_string(&c).unwrap()).unwrap();
        let before = p(&c, &a).hp;
        let done = roll(&c, "gm", &action, 6);
        assert_eq!(p(&done, &a).hp, before - n as i32);
        assert!(rules::dice_count(&done, &action, &catalog()).is_err());
        let restored = decision(
            &done,
            "gm",
            Action::RollbackBattle {
                event_sequence: done.battle_undo.last().unwrap().event_sequence,
                reason: "Undo crash pool and HP".into(),
            },
        );
        assert_eq!(p(&restored, &a).hp, before);
        assert_eq!(
            rules::dice_count(&restored, &action, &catalog()).unwrap(),
            n
        );
    }
}
#[test]
fn completion_a43_successful_accuracy_never_crashes_even_when_target_is_immune() {
    for (name, species) in [
        ("Jump Kick", "Gengar"),
        ("High Jump Kick", "Gengar"),
        ("Supercell Slam", "Golem"),
    ] {
        let (mut c, a, t) = setup(name);
        c.battle
            .as_mut()
            .unwrap()
            .flow
            .as_mut()
            .unwrap()
            .compound
            .enabled = true;
        set_species(&mut c, &t, species);
        refresh_field(&mut c);
        let c = ordinary_accuracy(&c, &a, &t, name);
        let before = p(&c, &t).hp;
        let c = roll(&c, "gm", &damage_command(&c), 6);
        assert_eq!(p(&c, &t).hp, before);
        assert!(c
            .battle
            .as_ref()
            .unwrap()
            .flow
            .as_ref()
            .unwrap()
            .compound
            .crashes
            .is_empty());
        assert!(c
            .battle
            .as_ref()
            .unwrap()
            .flow
            .as_ref()
            .unwrap()
            .queue
            .is_empty());
    }
}
#[test]
fn completion_a43_failed_clash_uses_five_dice_and_legacy_axe_defaults_to_four() {
    let (mut c, a, t) = setup("Tackle");
    c.battle
        .as_mut()
        .unwrap()
        .flow
        .as_mut()
        .unwrap()
        .compound
        .enabled = true;
    let sid = p(&c, &t).sheet_id.clone();
    c.sheets
        .get_mut(&sid)
        .unwrap()
        .moves
        .push("High Jump Kick".into());
    let c = detection_attack(&c, &a, &t, "Tackle");
    let c = roll(
        &c,
        "gm",
        &Action::React {
            combatant_id: t.clone(),
            kind: "clash".into(),
            move_name: "High Jump Kick".into(),
            reason: "Failed five-die crash Clash".into(),
        },
        1,
    );
    assert_eq!(
        rules::dice_count(&c, &crash_action(&t), &catalog()).unwrap(),
        5
    );
    let (mut c, a, t) = setup("Axe Kick");
    c.battle
        .as_mut()
        .unwrap()
        .flow
        .as_mut()
        .unwrap()
        .compound
        .enabled = true;
    let c = roll(
        &c,
        "gm",
        &super::targeting_tests::attack(&a, vec![t], "Axe Kick"),
        1,
    );
    let mut saved = serde_json::to_value(&c).unwrap();
    saved["battle"]["flow"]["compound"]
        .as_object_mut()
        .unwrap()
        .remove("crash_pools");
    let old: Campaign = serde_json::from_value(saved).unwrap();
    assert_eq!(
        rules::dice_count(&old, &crash_action(&a), &catalog()).unwrap(),
        4
    );
}
#[test]
fn completion_a43_historical_misses_do_not_add_new_crash_rules() {
    let (mut c, a, t) = setup("High Jump Kick");
    let f = c.battle.as_mut().unwrap().flow.as_mut().unwrap();
    f.compound.enabled = true;
    f.completion.blocks.remove("MOVE-A43");
    let c = roll(
        &c,
        "gm",
        &super::targeting_tests::attack(&a, vec![t], "High Jump Kick"),
        1,
    );
    assert!(c
        .battle
        .as_ref()
        .unwrap()
        .flow
        .as_ref()
        .unwrap()
        .compound
        .crashes
        .is_empty());
}
fn order_up_cover_case(form: &str) -> (Campaign, String, String, String) {
    let (mut c, a, foe) = setup("Order Up");
    let ally = reserve(&mut c, &a);
    pm(&mut c, &ally).deployed = true;
    pm(&mut c, &ally).field_slot = Some(1);
    c.battle.as_mut().unwrap().slots_per_side = 2;
    set_species(&mut c, &ally, &format!("Tatsugiri ({form} Form)"));
    refresh_field(&mut c);
    super::sequencing_tests::loyal(&mut c, &a, 3);
    c.battle
        .as_mut()
        .unwrap()
        .flow
        .as_mut()
        .unwrap()
        .tactics
        .enabled = true;
    c = detection_attack(&c, &foe, &ally, "Tackle");
    c = roll(
        &c,
        "gm",
        &Action::CoverAlly {
            combatant_id: a.clone(),
            ally_id: ally.clone(),
            reason: "Cover exact source Tatsugiri form".into(),
        },
        6,
    );
    while c.battle.as_ref().unwrap().flow.as_ref().unwrap().window {
        c = pass(&c);
    }
    c = roll(&c, "gm", &damage_command(&c), 1);
    assert_eq!(
        c.battle
            .as_ref()
            .unwrap()
            .flow
            .as_ref()
            .unwrap()
            .covers
            .get(&ally),
        Some(&a)
    );
    turn(&mut c, &a, "Order Up");
    (c, a, foe, ally)
}
#[test]
fn completion_a44_public_cover_grants_exact_color_stat_and_does_not_stack() {
    for (form, key) in [
        ("Curly", "Strength"),
        ("Droopy", "Defense"),
        ("Stretchy", "Dexterity"),
    ] {
        let (c, a, t, ally) = order_up_cover_case(form);
        let c = pending(&c, &a, &t, "Order Up");
        assert!(!c
            .battle
            .as_ref()
            .unwrap()
            .flow
            .as_ref()
            .unwrap()
            .covers
            .contains_key(&ally));
        let mut c = resolve(&c);
        assert_eq!(stat(&c, &a, key), 1, "{form}");
        for other in ["Strength", "Defense", "Dexterity"] {
            if other != key {
                assert_eq!(stat(&c, &a, other), 0);
            }
        }
        c.battle
            .as_mut()
            .unwrap()
            .flow
            .as_mut()
            .unwrap()
            .covers
            .insert(ally, a.clone());
        turn(&mut c, &a, "Order Up");
        let c = resolve(&pending(&c, &a, &t, "Order Up"));
        assert_eq!(stat(&c, &a, key), 1);
    }
}
#[test]
fn completion_a44_saved_cast_preserves_declared_color_and_applies_after_knockout() {
    let (mut c, a, t, ally) = order_up_cover_case("Curly");
    pm(&mut c, &t).hp = 1;
    let c = ordinary_accuracy(&c, &a, &t, "Order Up");
    let mut c = roll(&c, "gm", &damage_command(&c), 6);
    assert_eq!(p(&c, &t).hp, 0);
    c = serde_json::from_str(&serde_json::to_string(&c).unwrap()).unwrap();
    set_species(&mut c, &ally, "Tatsugiri (Droopy Form)");
    let c = resolve(&c);
    assert_eq!(stat(&c, &a, "Strength"), 1);
    assert_eq!(stat(&c, &a, "Defense"), 0);
    assert!(c
        .battle
        .as_ref()
        .unwrap()
        .flow
        .as_ref()
        .unwrap()
        .special
        .effects
        .iter()
        .all(|e| !e.slot.starts_with("order-up-cast:")));
}
#[test]
fn completion_a44_simple_contrary_and_immune_targets_keep_existing_stat_rules() {
    for (ability, expected) in [("Simple", 2), ("Contrary", -1)] {
        let (mut c, a, t, _) = order_up_cover_case("Curly");
        pm(&mut c, &a).selected_ability = ability.into();
        let c = resolve(&pending(&c, &a, &t, "Order Up"));
        assert_eq!(stat(&c, &a, "Strength"), expected);
    }
    let (mut c, a, t, _) = order_up_cover_case("Curly");
    set_species(&mut c, &t, "Sylveon");
    refresh_field(&mut c);
    let c = resolve(&pending(&c, &a, &t, "Order Up"));
    assert_eq!(stat(&c, &a, "Strength"), 0);
}
#[test]
fn completion_a44_without_tatsugiri_cover_and_historical_states_have_no_new_bonus() {
    let (c, a, t) = setup("Order Up");
    let c = resolve(&pending(&c, &a, &t, "Order Up"));
    assert_eq!(stat(&c, &a, "Strength"), 0);
    let (mut c, a, t, ally) = order_up_cover_case("Curly");
    set_species(&mut c, &ally, "Eevee");
    let c = resolve(&pending(&c, &a, &t, "Order Up"));
    assert_eq!(stat(&c, &a, "Strength"), 0);
    let (mut c, a, t, _) = order_up_cover_case("Curly");
    c.battle
        .as_mut()
        .unwrap()
        .flow
        .as_mut()
        .unwrap()
        .completion
        .blocks
        .remove("MOVE-A44");
    let c = pending(&c, &a, &t, "Order Up");
    assert!(battle::transition(&c, "gm", &cmd(&c), vec![], &catalog()).is_err());
}
#[test]
fn completion_a44_miss_discards_the_cover_snapshot_without_a_bonus() {
    let (c, a, t, _) = order_up_cover_case("Curly");
    let c = roll(
        &c,
        "gm",
        &super::targeting_tests::attack(&a, vec![t], "Order Up"),
        1,
    );
    assert_eq!(stat(&c, &a, "Strength"), 0);
    assert!(c
        .battle
        .as_ref()
        .unwrap()
        .flow
        .as_ref()
        .unwrap()
        .special
        .effects
        .iter()
        .all(|e| !e.slot.starts_with("order-up-cast:")));
}

fn hold_decision(command: special::SpecialCommand) -> Action {
    Action::SpecialMove {
        command,
        reason: "Source-backed Hold Hands decision".into(),
    }
}
fn hold_prepare() -> (Campaign, String, String, u32) {
    let (c, a, t) = setup("Hold Hands");
    let c = pending(&c, &a, &t, "Hold Hands");
    let sequence = q(&c).sequence;
    let c = roll(
        &c,
        "gm",
        &hold_decision(special::SpecialCommand::PrepareHoldHands { sequence }),
        6,
    );
    (c, a, t, sequence)
}
#[test]
fn completion_a45_hold_hands_declining_resistance_ends_through_normal_persistence_and_undo() {
    let (c, a, t, sequence) = hold_prepare();
    let before_will = p(&c, &t).runtime.will;
    let c = roll(
        &c,
        "other",
        &hold_decision(special::SpecialCommand::ResistHoldHands {
            sequence,
            resist: false,
        }),
        6,
    );
    assert_eq!(p(&c, &t).runtime.will, before_will);
    let saved: Campaign = serde_json::from_str(&serde_json::to_string(&c).unwrap()).unwrap();
    let ended = roll(
        &saved,
        "gm",
        &hold_decision(special::SpecialCommand::RuleHoldHands {
            sequence,
            end_battle: true,
        }),
        6,
    );
    assert!(!ended.battle.as_ref().unwrap().active);
    assert_eq!(
        ended.finished_battles.len(),
        saved.finished_battles.len() + 1
    );
    assert_eq!(
        ended.sheets[&p(&saved, &a).sheet_id].hp,
        p(&saved, &a)
            .hp
            .min(ended.sheets[&p(&saved, &a).sheet_id].max_hp)
    );
    assert_eq!(
        ended
            .battle
            .as_ref()
            .unwrap()
            .flow
            .as_ref()
            .unwrap()
            .completion
            .hold_hands[&sequence]
            .end_battle,
        Some(true)
    );
    let checkpoint = ended.battle_undo.last().unwrap().event_sequence;
    let restored = roll(
        &ended,
        "gm",
        &Action::RollbackBattle {
            event_sequence: checkpoint,
            reason: "Undo Hold Hands ending".into(),
        },
        6,
    );
    assert!(restored.battle.as_ref().unwrap().active);
    assert_eq!(q(&restored).sequence, sequence);
    assert_eq!(
        restored.finished_battles.len(),
        saved.finished_battles.len()
    );
    assert_eq!(
        restored
            .battle
            .as_ref()
            .unwrap()
            .flow
            .as_ref()
            .unwrap()
            .completion
            .hold_hands[&sequence]
            .end_battle,
        None
    );
}
#[test]
fn completion_a45_hold_hands_will_score_tie_resists_without_spending_and_cannot_reroll() {
    let (mut c, _, t, sequence) = hold_prepare();
    let will = c
        .battle
        .as_ref()
        .unwrap()
        .flow
        .as_ref()
        .unwrap()
        .completion
        .hold_hands[&sequence]
        .will_dice;
    assert!(will > 0);
    c.battle
        .as_mut()
        .unwrap()
        .flow
        .as_mut()
        .unwrap()
        .completion
        .hold_hands
        .get_mut(&sequence)
        .unwrap()
        .accuracy = will as i32;
    pm(&mut c, &t).runtime.will = 1;
    let resist = hold_decision(special::SpecialCommand::ResistHoldHands {
        sequence,
        resist: true,
    });
    assert_eq!(rules::dice_count(&c, &resist, &catalog()).unwrap(), will);
    let c = roll(&c, "other", &resist, 6);
    assert_eq!(p(&c, &t).runtime.will, 1);
    let d = &c
        .battle
        .as_ref()
        .unwrap()
        .flow
        .as_ref()
        .unwrap()
        .completion
        .hold_hands[&sequence];
    assert_eq!(d.resisted, Some(true));
    assert_eq!(d.faces.len(), will as usize);
    assert!(battle::transition(&c, "other", &resist, vec![6; will as usize], &catalog()).is_err());
    let end = hold_decision(special::SpecialCommand::RuleHoldHands {
        sequence,
        end_battle: true,
    });
    assert!(battle::transition(&c, "gm", &end, vec![], &catalog()).is_err());
    let c = roll(
        &c,
        "gm",
        &hold_decision(special::SpecialCommand::RuleHoldHands {
            sequence,
            end_battle: false,
        }),
        6,
    );
    assert!(c.battle.as_ref().unwrap().active);
    assert!(c
        .battle
        .as_ref()
        .unwrap()
        .flow
        .as_ref()
        .unwrap()
        .queue
        .is_empty());
}
#[test]
fn completion_a45_hold_hands_requires_target_response_gm_authority_and_current_sequence() {
    let (c, _, _, sequence) = hold_prepare();
    let end = hold_decision(special::SpecialCommand::RuleHoldHands {
        sequence,
        end_battle: true,
    });
    assert!(battle::transition(&c, "gm", &end, vec![], &catalog()).is_err());
    let resist = hold_decision(special::SpecialCommand::ResistHoldHands {
        sequence,
        resist: false,
    });
    assert!(battle::transition(&c, "player", &resist, vec![], &catalog()).is_err());
    let c = roll(&c, "other", &resist, 1);
    assert!(battle::transition(&c, "other", &end, vec![], &catalog()).is_err());
    let stale = hold_decision(special::SpecialCommand::RuleHoldHands {
        sequence: sequence + 1,
        end_battle: true,
    });
    assert!(battle::transition(&c, "gm", &stale, vec![], &catalog()).is_err());
    let c = roll(
        &c,
        "gm",
        &hold_decision(special::SpecialCommand::RuleHoldHands {
            sequence,
            end_battle: false,
        }),
        6,
    );
    assert!(battle::transition(&c, "gm", &end, vec![], &catalog()).is_err());
}
#[test]
fn completion_a45_hold_hands_failed_resistance_still_requires_gm_choice_and_old_saves_stay_manual()
{
    let (c, _, _, sequence) = hold_prepare();
    let c = roll(
        &c,
        "other",
        &hold_decision(special::SpecialCommand::ResistHoldHands {
            sequence,
            resist: true,
        }),
        1,
    );
    assert!(c.battle.as_ref().unwrap().active);
    assert_eq!(
        c.battle
            .as_ref()
            .unwrap()
            .flow
            .as_ref()
            .unwrap()
            .completion
            .hold_hands[&sequence]
            .resisted,
        Some(false)
    );
    let mut disabled = c.clone();
    disabled
        .battle
        .as_mut()
        .unwrap()
        .flow
        .as_mut()
        .unwrap()
        .special
        .enabled = false;
    assert!(battle::transition(
        &disabled,
        "gm",
        &hold_decision(special::SpecialCommand::RuleHoldHands {
            sequence,
            end_battle: true
        }),
        vec![],
        &catalog()
    )
    .is_err());
    let mut old = c.clone();
    old.battle
        .as_mut()
        .unwrap()
        .flow
        .as_mut()
        .unwrap()
        .completion
        .blocks
        .remove("MOVE-A45");
    assert!(rules::dice_count(
        &old,
        &hold_decision(special::SpecialCommand::RuleHoldHands {
            sequence,
            end_battle: true
        }),
        &catalog()
    )
    .is_err());
    let c = roll(
        &c,
        "gm",
        &hold_decision(special::SpecialCommand::RuleHoldHands {
            sequence,
            end_battle: false,
        }),
        6,
    );
    assert!(c.battle.as_ref().unwrap().active);
}
#[test]
fn completion_a45_hold_hands_protection_and_reflection_choose_the_actual_recipient() {
    let (mut c, a, t) = setup("Hold Hands");
    c.battle
        .as_mut()
        .unwrap()
        .flow
        .as_mut()
        .unwrap()
        .tactics
        .enabled = true;
    pm(&mut c, &t).selected_ability = "Magic Bounce".into();
    let c = pending(&c, &a, &t, "Hold Hands");
    let sequence = q(&c).sequence;
    let c = roll(
        &c,
        "gm",
        &hold_decision(special::SpecialCommand::PrepareHoldHands { sequence }),
        6,
    );
    assert_eq!(
        c.battle
            .as_ref()
            .unwrap()
            .flow
            .as_ref()
            .unwrap()
            .completion
            .hold_hands[&sequence]
            .target_id,
        a
    );
    let (mut c, a, t) = setup("Hold Hands");
    pm(&mut c, &t).selected_ability = "Good As Gold".into();
    c.battle
        .as_mut()
        .unwrap()
        .flow
        .as_mut()
        .unwrap()
        .tactics
        .enabled = true;
    let c = pending(&c, &a, &t, "Hold Hands");
    let sequence = q(&c).sequence;
    assert!(battle::transition(
        &c,
        "gm",
        &hold_decision(special::SpecialCommand::PrepareHoldHands { sequence }),
        vec![],
        &catalog()
    )
    .is_err());
    let c = resolve(&c);
    assert!(c.battle.as_ref().unwrap().active);
}

fn metronome_cmd(command: special::SpecialCommand) -> Action {
    Action::SpecialMove {
        command,
        reason: "Reviewed Metronome draw and copy".into(),
    }
}
fn metronome_case(category_face: u8, power: u8) -> (Campaign, String, String, u32) {
    let (mut c, a, t) = setup("Metronome");
    let f = c.battle.as_mut().unwrap().flow.as_mut().unwrap();
    f.damaging_stats.enabled = true;
    f.chance_status = true;
    let c = roll(
        &c,
        "gm",
        &metronome_cmd(special::SpecialCommand::MetronomeTable {
            physical_faces: vec![1, 2, 3],
        }),
        6,
    );
    let c = battle::transition(
        &c,
        "player",
        &metronome_cmd(special::SpecialCommand::DrawMetronome {
            combatant_id: a.clone(),
        }),
        vec![category_face, power],
        &catalog(),
    )
    .unwrap()
    .0;
    let token = c
        .battle
        .as_ref()
        .unwrap()
        .flow
        .as_ref()
        .unwrap()
        .completion
        .metronome_draw
        .as_ref()
        .unwrap()
        .token;
    (c, a, t, token)
}
fn metronome_select(c: &Campaign, token: u32, name: &str) -> Campaign {
    roll(
        c,
        "gm",
        &metronome_cmd(special::SpecialCommand::SelectMetronome {
            token,
            move_name: name.into(),
        }),
        6,
    )
}
#[test]
fn completion_a46_metronome_draw_is_saved_cannot_resample_and_matches_every_power() {
    for face in 1..=6 {
        let (c, a, _, token) = metronome_case(if face % 2 == 0 { 6 } else { 1 }, face);
        let d = c
            .battle
            .as_ref()
            .unwrap()
            .flow
            .as_ref()
            .unwrap()
            .completion
            .metronome_draw
            .as_ref()
            .unwrap();
        assert_eq!(d.power, face as i32);
        assert_eq!(
            d.category,
            if face % 2 == 0 { "Special" } else { "Physical" }
        );
        assert_eq!(p(&c, &a).actions, 0);
        for name in &d.candidates {
            let m = catalog().find("moves", "Name", name).unwrap();
            assert_eq!(m["Power"], face);
            assert_eq!(m["Category"], d.category);
            assert_ne!(m["Attributes"]["Unique"], true);
            assert_ne!(name, "Sappy Seed");
        }
        if face == 1 {
            let configured = roll(
                &c,
                "gm",
                &metronome_cmd(special::SpecialCommand::Parameters {
                    combatant_id: a.clone(),
                    weight_kg: Some(10.0),
                    lift_kg: None,
                    night_override: None,
                    night: false,
                }),
                6,
            );
            assert_eq!(
                configured
                    .battle
                    .as_ref()
                    .unwrap()
                    .flow
                    .as_ref()
                    .unwrap()
                    .completion
                    .metronome_draw
                    .as_ref()
                    .unwrap()
                    .faces,
                d.faces
            );
            assert_eq!(p(&configured, &a).actions, 0);
        }
        let saved: Campaign = serde_json::from_str(&serde_json::to_string(&c).unwrap()).unwrap();
        assert_eq!(
            saved
                .battle
                .as_ref()
                .unwrap()
                .flow
                .as_ref()
                .unwrap()
                .completion
                .metronome_draw
                .as_ref()
                .unwrap()
                .faces,
            d.faces
        );
        assert!(battle::transition(
            &saved,
            "player",
            &metronome_cmd(special::SpecialCommand::DrawMetronome {
                combatant_id: a.clone()
            }),
            vec![1, 1],
            &catalog()
        )
        .is_err());
        assert!(battle::transition(
            &saved,
            "player",
            &Action::PassTurn {
                combatant_id: a,
                reason: "Cannot escape committed draw".into()
            },
            vec![],
            &catalog()
        )
        .is_err());
        assert!(battle::transition(
            &saved,
            "gm",
            &metronome_cmd(special::SpecialCommand::SelectMetronome {
                token: token + 1,
                move_name: "Tackle".into()
            }),
            vec![],
            &catalog()
        )
        .is_err());
    }
}
#[test]
fn completion_a46_metronome_copies_unlearned_effect_with_original_accuracy_and_one_action() {
    let (mut c, a, t, token) = metronome_case(1, 2);
    let sid = p(&c, &a).sheet_id.clone();
    c.sheets
        .get_mut(&sid)
        .unwrap()
        .stats
        .insert("Dexterity".into(), 1);
    assert!(!c.sheets[&sid].moves.contains(&"Flame Charge".into()));
    let sheets = serde_json::to_value(&c.sheets).unwrap();
    let c = metronome_select(&c, token, "Flame Charge");
    let cast = metronome_cmd(special::SpecialCommand::CastMetronome {
        attempts: None,
        token,
        target_id: t.clone(),
    });
    assert_eq!(rules::dice_count(&c, &cast, &catalog()).unwrap(), 9);
    assert!(battle::transition(&c, "other", &cast, vec![6; 9], &catalog()).is_err());
    let mut c = roll(&c, "player", &cast, 6);
    assert_eq!(q(&c).move_name, "Flame Charge");
    assert_eq!(p(&c, &a).actions, 1);
    assert!(p(&c, &a).used_moves.contains(&"Metronome".into()));
    assert!(!p(&c, &a).used_moves.contains(&"Flame Charge".into()));
    c = serde_json::from_str(&serde_json::to_string(&c).unwrap()).unwrap();
    while c.battle.as_ref().unwrap().flow.as_ref().unwrap().window {
        c = pass(&c);
    }
    c = roll(&c, "gm", &damage_command(&c), 1);
    let c = resolve(&c);
    assert_eq!(stat(&c, &a, "Dexterity"), 1);
    assert_eq!(serde_json::to_value(&c.sheets).unwrap(), sheets);
    assert!(c
        .battle
        .as_ref()
        .unwrap()
        .flow
        .as_ref()
        .unwrap()
        .completion
        .copied_cast
        .is_none());
    assert!(!rules::effective_sheet(&c, p(&c, &a))
        .unwrap()
        .moves
        .contains(&"Flame Charge".into()));
}
#[test]
fn completion_a46_metronome_selection_is_gm_owned_exact_and_immutable() {
    let (c, _, t, token) = metronome_case(1, 2);
    let good = metronome_cmd(special::SpecialCommand::SelectMetronome {
        token,
        move_name: "Flame Charge".into(),
    });
    assert!(battle::transition(&c, "player", &good, vec![], &catalog()).is_err());
    for name in ["Ember", "Judgment", "Sappy Seed", "Metronome", "Hyper Beam"] {
        assert!(
            battle::transition(
                &c,
                "gm",
                &metronome_cmd(special::SpecialCommand::SelectMetronome {
                    token,
                    move_name: name.into()
                }),
                vec![],
                &catalog()
            )
            .is_err(),
            "{name}"
        );
    }
    let c = metronome_select(&c, token, "Flame Charge");
    assert!(battle::transition(&c, "gm", &good, vec![], &catalog()).is_err());
    assert!(battle::transition(
        &c,
        "player",
        &metronome_cmd(special::SpecialCommand::CastMetronome {
            attempts: None,
            token,
            target_id: "missing".into()
        }),
        vec![6; 9],
        &catalog()
    )
    .is_err());
    assert!(c
        .battle
        .as_ref()
        .unwrap()
        .flow
        .as_ref()
        .unwrap()
        .completion
        .metronome_draw
        .is_some());
    let c = roll(
        &c,
        "player",
        &metronome_cmd(special::SpecialCommand::CastMetronome {
            attempts: None,
            token,
            target_id: t,
        }),
        1,
    );
    assert_eq!(c.battle.as_ref().unwrap().combatants[0].actions, 1);
    assert!(c
        .battle
        .as_ref()
        .unwrap()
        .flow
        .as_ref()
        .unwrap()
        .completion
        .copied_cast
        .is_none());
}
#[test]
fn completion_a46_metronome_discard_spends_action_and_undo_restores_committed_choice() {
    let (c, a, _, token) = metronome_case(1, 2);
    let discard = metronome_cmd(special::SpecialCommand::DiscardMetronome { token });
    assert!(battle::transition(&c, "player", &discard, vec![], &catalog()).is_err());
    let done = roll(&c, "gm", &discard, 6);
    assert_eq!(p(&done, &a).actions, 1);
    assert!(done
        .battle
        .as_ref()
        .unwrap()
        .flow
        .as_ref()
        .unwrap()
        .completion
        .metronome_draw
        .is_none());
    let event_sequence = done.battle_undo.last().unwrap().event_sequence;
    let restored = roll(
        &done,
        "gm",
        &Action::RollbackBattle {
            event_sequence,
            reason: "Restore committed random result".into(),
        },
        6,
    );
    assert_eq!(p(&restored, &a).actions, 0);
    assert_eq!(
        restored
            .battle
            .as_ref()
            .unwrap()
            .flow
            .as_ref()
            .unwrap()
            .completion
            .metronome_draw
            .as_ref()
            .unwrap()
            .token,
        token
    );
}
#[test]
fn completion_a46_metronome_requires_recorded_category_table_and_preserves_historical_rules() {
    let (c, a, t) = setup("Metronome");
    let draw = metronome_cmd(special::SpecialCommand::DrawMetronome {
        combatant_id: a.clone(),
    });
    assert!(rules::dice_count(&c, &draw, &catalog()).is_err());
    assert!(rules::dice_count(
        &c,
        &super::targeting_tests::attack(&a, vec![t], "Metronome"),
        &catalog()
    )
    .is_err());
    for physical_faces in [vec![], vec![1, 1], vec![0, 2], vec![1, 2, 3, 4, 5, 6]] {
        assert!(battle::transition(
            &c,
            "gm",
            &metronome_cmd(special::SpecialCommand::MetronomeTable { physical_faces }),
            vec![],
            &catalog()
        )
        .is_err());
    }
    assert!(battle::transition(
        &c,
        "player",
        &metronome_cmd(special::SpecialCommand::MetronomeTable {
            physical_faces: vec![1, 2, 3]
        }),
        vec![],
        &catalog()
    )
    .is_err());
    let mut old = c;
    old.battle
        .as_mut()
        .unwrap()
        .flow
        .as_mut()
        .unwrap()
        .completion
        .blocks
        .remove("MOVE-A46");
    assert!(rules::dice_count(&old, &draw, &catalog()).is_err());
}

#[test]
fn completion_a46_metronome_copied_special_status_and_cast_undo_preserve_the_draw() {
    let (c, a, t, token) = metronome_case(6, 2);
    let c = metronome_select(&c, token, "Ember");
    let mut cast = roll(
        &c,
        "player",
        &metronome_cmd(special::SpecialCommand::CastMetronome {
            attempts: None,
            token,
            target_id: t.clone(),
        }),
        6,
    );
    let event_sequence = cast.battle_undo.last().unwrap().event_sequence;
    let undone = roll(
        &cast,
        "gm",
        &Action::RollbackBattle {
            event_sequence,
            reason: "Restore copied cast for retry".into(),
        },
        6,
    );
    assert_eq!(p(&undone, &a).actions, 0);
    assert_eq!(
        undone
            .battle
            .as_ref()
            .unwrap()
            .flow
            .as_ref()
            .unwrap()
            .completion
            .metronome_draw
            .as_ref()
            .unwrap()
            .selected
            .as_deref(),
        Some("Ember")
    );
    while cast.battle.as_ref().unwrap().flow.as_ref().unwrap().window {
        cast = pass(&cast);
    }
    cast = serde_json::from_str(&serde_json::to_string(&cast).unwrap()).unwrap();
    cast = roll(&cast, "gm", &damage_command(&cast), 1);
    let cast = resolve(&cast);
    assert!(p(&cast, &t)
        .runtime
        .statuses
        .iter()
        .any(|s| s.kind.starts_with("Burn")));
}
#[test]
fn completion_a46_metronome_keeps_the_single_target_for_area_templates_and_charge_context() {
    let (c, _, t, token) = metronome_case(6, 3);
    let c = metronome_select(&c, token, "Heat Wave");
    let cast = roll(
        &c,
        "player",
        &metronome_cmd(special::SpecialCommand::CastMetronome {
            attempts: None,
            token,
            target_id: t.clone(),
        }),
        6,
    );
    assert_eq!(q(&cast).target_id, t);
    assert!(q(&cast).targets.len() <= 1);
    let (c, a, t, token) = metronome_case(6, 6);
    let c = metronome_select(&c, token, "Solar Beam");
    let mut cast = roll(
        &c,
        "player",
        &metronome_cmd(special::SpecialCommand::CastMetronome {
            attempts: None,
            token,
            target_id: t,
        }),
        6,
    );
    assert!(cast
        .battle
        .as_ref()
        .unwrap()
        .flow
        .as_ref()
        .unwrap()
        .special
        .charges
        .contains_key(&a));
    assert!(cast
        .battle
        .as_ref()
        .unwrap()
        .flow
        .as_ref()
        .unwrap()
        .completion
        .copied_cast
        .is_some());
    cast = serde_json::from_str(&serde_json::to_string(&cast).unwrap()).unwrap();
    turn(&mut cast, &a, "Metronome");
    cast = roll(
        &cast,
        "player",
        &metronome_cmd(special::SpecialCommand::Release { combatant_id: a }),
        6,
    );
    while cast.battle.as_ref().unwrap().flow.as_ref().unwrap().window {
        cast = pass(&cast);
    }
    cast = roll(&cast, "gm", &damage_command(&cast), 1);
    let cast = resolve(&cast);
    assert!(cast
        .battle
        .as_ref()
        .unwrap()
        .flow
        .as_ref()
        .unwrap()
        .completion
        .copied_cast
        .is_none());
}

#[test]
fn completion_a46_metronome_keeps_wrapper_identity_for_gorilla_and_choice_scarf() {
    let (mut c, a, t, token) = metronome_case(1, 2);
    pm(&mut c, &a).selected_ability = "Gorilla Tactics".into();
    let f = c.battle.as_mut().unwrap().flow.as_mut().unwrap();
    f.sequencing.enabled = true;
    f.sequencing.gorilla.insert(a.clone(), "Metronome".into());
    let mut c = metronome_select(&c, token, "Flame Charge");
    let events = c
        .battle
        .as_ref()
        .unwrap()
        .flow
        .as_ref()
        .unwrap()
        .ability_events
        .clone();
    for event in events {
        if event.kind == "sequence-gorilla" {
            c = roll(
                &c,
                "player",
                &Action::ResolveAbility {
                    event_id: event.id,
                    choice: "Metronome".into(),
                    reason: "Use Metronome as Gorilla Tactics entry move".into(),
                },
                6,
            );
        }
    }

    let c = roll(
        &c,
        "player",
        &metronome_cmd(special::SpecialCommand::CastMetronome {
            attempts: None,
            token,
            target_id: t,
        }),
        6,
    );
    assert_eq!(q(&c).move_name, "Flame Charge");
    assert_eq!(
        p(&c, &a).used_moves.last().map(String::as_str),
        Some("Metronome")
    );
    let (mut c, a, t, token) = metronome_case(1, 2);
    let sid = p(&c, &a).sheet_id.clone();
    c.sheets
        .get_mut(&sid)
        .unwrap()
        .inventory
        .insert("Choice Scarf".into(), 1);
    let equipped = pokeverse_core::combat::items::equip(
        &c.sheets[&sid],
        "Choice Scarf",
        "copy-scarf",
        &catalog(),
    )
    .unwrap();
    c.sheets.insert(sid, equipped);
    let f = c.battle.as_mut().unwrap().flow.as_mut().unwrap();
    f.items.enabled = true;
    f.items.completion.enabled = true;
    pokeverse_core::combat::items::initialize(&mut c, &catalog()).unwrap();
    c.battle
        .as_mut()
        .unwrap()
        .flow
        .as_mut()
        .unwrap()
        .items
        .completion
        .choices
        .insert("copy-scarf".into(), "Metronome".into());
    let c = metronome_select(&c, token, "Flame Charge");
    let c = roll(
        &c,
        "player",
        &metronome_cmd(special::SpecialCommand::CastMetronome {
            attempts: None,
            token,
            target_id: t,
        }),
        6,
    );
    let m = pokeverse_core::combat::field::move_data(
        &c,
        p(&c, &a),
        &catalog().find("moves", "Name", "Flame Charge").unwrap(),
    );
    assert_eq!(m["Attributes"]["Reaction"], "5");
    assert_eq!(
        pokeverse_core::combat::items::completion::damage_bonus(&c, p(&c, &a), &m),
        0
    );
}

#[test]
fn completion_a46_metronome_copied_successive_actions_keep_original_accuracy_for_every_hit() {
    let (c, a, t, token) = metronome_case(1, 2);
    let c = metronome_select(&c, token, "Double Kick");
    let cast = metronome_cmd(special::SpecialCommand::CastMetronome {
        token,
        target_id: t,
        attempts: Some(2),
    });
    assert_eq!(rules::dice_count(&c, &cast, &catalog()).unwrap(), 18);
    let mut c = roll(&c, "player", &cast, 6);
    assert_eq!(p(&c, &a).actions, 2);
    let mut hits = 0;
    while !c
        .battle
        .as_ref()
        .unwrap()
        .flow
        .as_ref()
        .unwrap()
        .queue
        .is_empty()
    {
        while c.battle.as_ref().unwrap().flow.as_ref().unwrap().window {
            c = pass(&c);
        }
        c = roll(&c, "gm", &damage_command(&c), 1);
        c = resolve(&c);
        hits += 1;
        assert!(hits <= 2);
    }
    assert_eq!(hits, 2);
    assert_eq!(
        p(&c, &a).used_moves.last().map(String::as_str),
        Some("Metronome")
    );
    assert!(c
        .battle
        .as_ref()
        .unwrap()
        .flow
        .as_ref()
        .unwrap()
        .completion
        .copied_cast
        .is_none());
}

fn judgment_cmd(command: special::SpecialCommand) -> Action {
    Action::SpecialMove {
        command,
        reason: "GM Judgment interpretation and mechanical outcome".into(),
    }
}
fn judgment_case(move_type: &str, power: i32, bypass_unique: bool) -> (Campaign, String, String) {
    let (mut c, a, t) = setup("Judgment");
    let sid = p(&c, &a).sheet_id.clone();
    c.sheets
        .get_mut(&sid)
        .unwrap()
        .skills
        .insert("Intimidate".into(), 3);
    let c = roll(
        &c,
        "gm",
        &judgment_cmd(special::SpecialCommand::PrepareJudgment {
            combatant_id: a.clone(),
            move_type: move_type.into(),
            power,
            bypass_unique,
        }),
        6,
    );
    (c, a, t)
}
#[test]
fn completion_a47_judgment_requires_typed_gm_parameters_and_preserves_old_encounters() {
    let (c, a, t) = setup("Judgment");
    let attack = super::targeting_tests::attack(&a, vec![t], "Judgment");
    assert!(rules::dice_count(&c, &attack, &catalog()).is_err());
    let prepare = judgment_cmd(special::SpecialCommand::PrepareJudgment {
        combatant_id: a.clone(),
        move_type: "Normal".into(),
        power: 2,
        bypass_unique: false,
    });
    assert!(battle::transition(&c, "player", &prepare, vec![], &catalog()).is_err());
    for (move_type, power) in [("Unknown", 2), ("Fire", -1), ("Fire", 101)] {
        assert!(battle::transition(
            &c,
            "gm",
            &judgment_cmd(special::SpecialCommand::PrepareJudgment {
                combatant_id: a.clone(),
                move_type: move_type.into(),
                power,
                bypass_unique: true
            }),
            vec![],
            &catalog()
        )
        .is_err());
    }
    let mut old = c.clone();
    old.battle
        .as_mut()
        .unwrap()
        .flow
        .as_mut()
        .unwrap()
        .completion
        .blocks
        .remove("MOVE-A47");
    assert!(battle::transition(&old, "gm", &prepare, vec![], &catalog()).is_err());
    let c = roll(&c, "gm", &prepare, 6);
    let preview = pokeverse_core::combat::preview(&c, &attack, &catalog()).unwrap();
    assert!(preview
        .warnings
        .iter()
        .any(|s| s.contains("Power 2") && s.contains("preserved")));
}
#[test]
fn completion_a47_judgment_power_zero_and_type_immunity_use_saved_real_damage_pools() {
    for power in [0, 4] {
        let (mut c, a, t) = judgment_case("Normal", power, true);
        set_species(&mut c, &t, "Gengar");
        refresh_field(&mut c);
        let c = ordinary_accuracy(&c, &a, &t, "Judgment");
        let pool = queued_damage_pool(&c);
        assert_eq!(pool.power, power);
        assert_eq!(pool.defense, 0);
        assert!(!pool.immune);
        let c: Campaign = serde_json::from_str(&serde_json::to_string(&c).unwrap()).unwrap();
        let before = p(&c, &t).hp;
        let c = roll(&c, "gm", &damage_command(&c), 1);
        assert!(p(&c, &t).hp < before);
        let sequence = q(&c).sequence;
        assert!(c
            .battle
            .as_ref()
            .unwrap()
            .flow
            .as_ref()
            .unwrap()
            .completion
            .judgment_prepared
            .is_empty());
        let c = roll(
            &c,
            "gm",
            &judgment_cmd(special::SpecialCommand::RuleJudgment {
                sequence,
                no_extra_effects: true,
            }),
            6,
        );
        assert!(c
            .battle
            .as_ref()
            .unwrap()
            .flow
            .as_ref()
            .unwrap()
            .queue
            .is_empty());
    }
}
#[test]
fn completion_a47_judgment_bypasses_shields_decoys_weather_and_ordinary_abilities_only_for_itself()
{
    let (mut c, a, t) = judgment_case("Fire", 2, false);
    pm(&mut c, &t).selected_ability = "Thick Fat".into();
    let c = roll(
        &c,
        "gm",
        &Action::Battlefield {
            command: pokeverse_core::combat::field::FieldCommand::Environment {
                weather: Some(pokeverse_core::combat::field::Weather::Rain),
                indoors: false,
                sunlight: true,
            },
            reason: "Rain damage-reduction fixture".into(),
        },
        6,
    );
    let mut c = c;
    let scope = format!("side:{}", p(&c, &t).side);
    let source = format!("field-user:{t}");
    saved_field_rule(&mut c, "Light Screen", &source, &scope, Some(4), 1);
    let round = c.battle.as_ref().unwrap().round;
    let f = c.battle.as_mut().unwrap().flow.as_mut().unwrap();
    f.decoys.enabled = true;
    f.decoys.active.insert(
        t.clone(),
        decoys::Decoy {
            hp: 3,
            defenses: [9, 9],
            source: t.clone(),
            move_name: "Substitute".into(),
        },
    );
    f.special.shields.insert(
        t.clone(),
        special::Shield {
            name: "Protect".into(),
            source: t.clone(),
            round,
            armed_turn: 0,
            available: true,
        },
    );
    let c = pending(&c, &a, &t, "Judgment");
    assert_eq!(q(&c).damage, 1);
    assert_eq!(
        c.battle
            .as_ref()
            .unwrap()
            .flow
            .as_ref()
            .unwrap()
            .decoys
            .active[&t]
            .hp,
        3
    );
    assert!(
        c.battle
            .as_ref()
            .unwrap()
            .flow
            .as_ref()
            .unwrap()
            .special
            .shields[&t]
            .available
    );
    assert_eq!(p(&c, &t).selected_ability, "Thick Fat");
    let sequence = q(&c).sequence;
    let mut c = roll(
        &c,
        "gm",
        &judgment_cmd(special::SpecialCommand::RuleJudgment {
            sequence,
            no_extra_effects: true,
        }),
        6,
    );
    turn(&mut c, &a, "Tackle");
    let before = p(&c, &t).hp;
    let c = pending(&c, &a, &t, "Tackle");
    assert_eq!(p(&c, &t).hp, before);
}
#[test]
fn completion_a47_judgment_unique_protection_has_an_explicit_saved_gm_outcome() {
    for ability in ["Wonder Guard", "Disguise", "Shadow Shield"] {
        for bypass_unique in [false, true] {
            let (mut c, a, t) = judgment_case("Normal", 2, bypass_unique);
            pm(&mut c, &t).selected_ability = ability.into();
            let c = pending(&c, &a, &t, "Judgment");
            assert_eq!(q(&c).damage > 0, bypass_unique, "{ability}");
            assert_eq!(p(&c, &t).selected_ability, ability);
            if ability == "Disguise" {
                assert_eq!(
                    p(&c, &t).runtime.ability.flags.contains("Disguise"),
                    !bypass_unique
                );
            }
        }
    }
}
#[test]
fn completion_a47_judgment_no_clash_but_ordinary_accuracy_and_evasion_still_apply() {
    let (c, a, t) = judgment_case("Fire", 2, true);
    let incoming = roll(
        &c,
        "player",
        &super::targeting_tests::attack(&a, vec![t.clone()], "Judgment"),
        6,
    );
    let clash = Action::React {
        combatant_id: t.clone(),
        kind: "clash".into(),
        move_name: "Tackle".into(),
        reason: "Judgment cannot be clashed".into(),
    };
    assert!(rules::dice_count(&incoming, &clash, &catalog()).is_err());
    let evade = Action::React {
        combatant_id: t.clone(),
        kind: "evade".into(),
        move_name: String::new(),
        reason: "Ordinary Evasion remains legal".into(),
    };
    assert!(rules::dice_count(&incoming, &evade, &catalog()).is_ok());
    let missed = roll(
        &c,
        "player",
        &super::targeting_tests::attack(&a, vec![t], "Judgment"),
        1,
    );
    assert_eq!(p(&missed, &a).actions, 1);
    assert!(missed
        .battle
        .as_ref()
        .unwrap()
        .flow
        .as_ref()
        .unwrap()
        .completion
        .judgment_prepared
        .is_empty());
    assert!(missed
        .battle
        .as_ref()
        .unwrap()
        .flow
        .as_ref()
        .unwrap()
        .queue
        .is_empty());
}
#[test]
fn completion_a47_judgment_ignores_cover_and_ability_redirection() {
    let (mut c, a, t) = judgment_case("Electric", 2, true);
    let rod = reserve(&mut c, &t);
    pm(&mut c, &rod).deployed = true;
    pm(&mut c, &rod).field_slot = Some(1);
    pm(&mut c, &rod).selected_ability = "Lightning Rod".into();
    c.battle.as_mut().unwrap().slots_per_side = 2;
    let f = c.battle.as_mut().unwrap().flow.as_mut().unwrap();
    f.tactics.enabled = true;
    f.covers.insert(t.clone(), rod.clone());
    let c = ordinary_accuracy(&c, &a, &t, "Judgment");
    assert_eq!(q(&c).target_id, t);
    assert!(!queued_damage_pool(&c).immune);
    let c = roll(&c, "gm", &damage_command(&c), 1);
    assert!(q(&c).damage > 0);
    assert_eq!(p(&c, &rod).hp, 100);
}
#[test]
fn completion_a47_judgment_requires_applied_mechanics_or_explicit_none_and_rejects_noops() {
    let (c, a, t) = judgment_case("Fire", 2, true);
    let c = pending(&c, &a, &t, "Judgment");
    let sequence = q(&c).sequence;
    let begin = judgment_cmd(special::SpecialCommand::BeginJudgmentEffects { sequence });
    let finish = judgment_cmd(special::SpecialCommand::RuleJudgment {
        sequence,
        no_extra_effects: false,
    });
    assert!(battle::transition(&c, "player", &begin, vec![], &catalog()).is_err());
    assert!(battle::transition(&c, "gm", &finish, vec![], &catalog()).is_err());
    assert!(battle::transition(&c, "gm", &cmd(&c), vec![], &catalog()).is_err());
    let mut c = roll(&c, "gm", &begin, 6);
    assert!(battle::transition(
        &c,
        "gm",
        &Action::BattleStat {
            source_id: a.clone(),
            combatant_id: t.clone(),
            stat: "Special".into(),
            change: 0,
            reason: "A note with no stat change is insufficient".into(),
        },
        vec![],
        &catalog()
    )
    .is_err());
    assert!(c
        .battle
        .as_ref()
        .unwrap()
        .flow
        .as_ref()
        .unwrap()
        .completion
        .judgment_casts[&sequence]
        .consequences
        .is_empty());
    assert!(battle::transition(&c, "gm", &finish, vec![], &catalog()).is_err());
    c = roll(
        &c,
        "gm",
        &Action::BattleStat {
            source_id: a,
            combatant_id: t.clone(),
            stat: "Special".into(),
            change: -1,
            reason: "Judgment removes one Special".into(),
        },
        6,
    );
    assert_eq!(stat(&c, &t, "Special"), -1);
    assert_eq!(
        c.battle
            .as_ref()
            .unwrap()
            .flow
            .as_ref()
            .unwrap()
            .completion
            .judgment_casts[&sequence]
            .consequences
            .len(),
        1
    );
    assert!(battle::transition(
        &c,
        "gm",
        &judgment_cmd(special::SpecialCommand::RuleJudgment {
            sequence,
            no_extra_effects: true
        }),
        vec![],
        &catalog()
    )
    .is_err());
    let c: Campaign = serde_json::from_str(&serde_json::to_string(&c).unwrap()).unwrap();
    let c = roll(&c, "gm", &finish, 6);
    assert!(
        c.battle
            .as_ref()
            .unwrap()
            .flow
            .as_ref()
            .unwrap()
            .completion
            .judgment_casts[&sequence]
            .complete
    );
    assert!(c
        .battle
        .as_ref()
        .unwrap()
        .flow
        .as_ref()
        .unwrap()
        .queue
        .is_empty());
}
#[test]
fn completion_a47_judgment_consequence_undo_and_profile_freezing_restore_the_right_stage() {
    let (c, a, t) = judgment_case("Fire", 4, true);
    let mut c = ordinary_accuracy(&c, &a, &t, "Judgment");
    let sequence = q(&c).sequence;
    let change = judgment_cmd(special::SpecialCommand::PrepareJudgment {
        combatant_id: a.clone(),
        move_type: "Water".into(),
        power: 1,
        bypass_unique: false,
    });
    assert!(battle::transition(&c, "gm", &change, vec![], &catalog()).is_err());
    // The in-flight cast keeps its saved profile even after the prepared ruling is gone.
    c.battle
        .as_mut()
        .unwrap()
        .flow
        .as_mut()
        .unwrap()
        .completion
        .judgment_prepared
        .remove(&a);
    c = serde_json::from_str(&serde_json::to_string(&c).unwrap()).unwrap();
    assert_eq!(queued_damage_pool(&c).power, 4);
    c = roll(&c, "gm", &damage_command(&c), 1);
    c = roll(
        &c,
        "gm",
        &judgment_cmd(special::SpecialCommand::BeginJudgmentEffects { sequence }),
        6,
    );
    let before = serde_json::to_value(&c.battle).unwrap();
    let changed = roll(
        &c,
        "gm",
        &Action::SetStatus {
            combatant_id: t,
            kind: "Poison".into(),
            detail: String::new(),
            rounds: None,
            remove: false,
            reason: "GM chooses Poison as Judgment consequence".into(),
        },
        6,
    );
    assert_eq!(
        changed
            .battle
            .as_ref()
            .unwrap()
            .flow
            .as_ref()
            .unwrap()
            .completion
            .judgment_casts[&sequence]
            .consequences
            .len(),
        1
    );
    let event_sequence = changed.battle_undo.last().unwrap().event_sequence;
    let restored = roll(
        &changed,
        "gm",
        &Action::RollbackBattle {
            event_sequence,
            reason: "Undo Judgment's chosen Poison consequence".into(),
        },
        6,
    );
    assert_eq!(serde_json::to_value(&restored.battle).unwrap(), before);
}

#[test]
fn completion_a47_judgment_equipment_receipts_are_mechanical_and_private() {
    let (mut c, a, t) = judgment_case("Fire", 2, true);
    let sid = p(&c, &t).sheet_id.clone();
    c.sheets
        .get_mut(&sid)
        .unwrap()
        .inventory
        .insert("Oran Berry".into(), 1);
    let equipped = pokeverse_core::combat::items::equip(
        &c.sheets[&sid],
        "Oran Berry",
        "judgment-private-unit",
        &catalog(),
    )
    .unwrap();
    c.sheets.insert(sid, equipped);
    c.battle
        .as_mut()
        .unwrap()
        .flow
        .as_mut()
        .unwrap()
        .items
        .enabled = true;
    pokeverse_core::combat::items::initialize(&mut c, &catalog()).unwrap();
    let c = pending(&c, &a, &t, "Judgment");
    let sequence = q(&c).sequence;
    let c = roll(
        &c,
        "gm",
        &judgment_cmd(special::SpecialCommand::BeginJudgmentEffects { sequence }),
        6,
    );
    let c = roll(
        &c,
        "gm",
        &Action::HeldItem {
            command: pokeverse_core::combat::items::ItemCommand::Lose {
                combatant_id: t,
                unit_id: "judgment-private-unit".into(),
                override_sticky_hold: false,
            },
            reason: "Judgment removes the held item".into(),
        },
        6,
    );
    let consequences = &c
        .battle
        .as_ref()
        .unwrap()
        .flow
        .as_ref()
        .unwrap()
        .completion
        .judgment_casts[&sequence]
        .consequences;
    assert_eq!(consequences.len(), 1);
    let text = serde_json::to_string(consequences).unwrap();
    assert!(!text.contains("Oran Berry"));
    assert!(!text.contains("judgment-private-unit"));
    let view = pokeverse_core::privacy::for_player(&c, "player");
    assert!(view
        .battle
        .as_ref()
        .unwrap()
        .flow
        .as_ref()
        .unwrap()
        .completion
        .judgment_casts[&sequence]
        .consequences
        .is_empty());
    let gm = pokeverse_core::privacy::for_player(&c, "gm");
    assert_eq!(
        gm.battle
            .as_ref()
            .unwrap()
            .flow
            .as_ref()
            .unwrap()
            .completion
            .judgment_casts[&sequence]
            .consequences
            .len(),
        1
    );
    let c = roll(
        &c,
        "gm",
        &judgment_cmd(special::SpecialCommand::RuleJudgment {
            sequence,
            no_extra_effects: false,
        }),
        6,
    );
    assert!(c
        .battle
        .as_ref()
        .unwrap()
        .flow
        .as_ref()
        .unwrap()
        .queue
        .is_empty());
}
#[test]
fn completion_a47_judgment_bypasses_ordinary_survival_without_consuming_sash() {
    for ability in ["Sturdy", ""] {
        let (mut c, a, t) = judgment_case("Fire", 2, true);
        pm(&mut c, &t).selected_ability = ability.into();
        pm(&mut c, &t).hp = 1;
        pm(&mut c, &t).max_hp = 1;
        if ability.is_empty() {
            let sid = p(&c, &t).sheet_id.clone();
            c.sheets
                .get_mut(&sid)
                .unwrap()
                .inventory
                .insert("Focus Sash".into(), 1);
            let equipped = pokeverse_core::combat::items::equip(
                &c.sheets[&sid],
                "Focus Sash",
                "judgment-sash",
                &catalog(),
            )
            .unwrap();
            c.sheets.insert(sid, equipped);
            let f = c.battle.as_mut().unwrap().flow.as_mut().unwrap();
            f.items.enabled = true;
            f.items.completion.enabled = true;
            pokeverse_core::combat::items::initialize(&mut c, &catalog()).unwrap();
        }
        let c = pending(&c, &a, &t, "Judgment");
        assert_eq!(p(&c, &t).hp, 0);
        if ability.is_empty() {
            assert_eq!(
                c.battle
                    .as_ref()
                    .unwrap()
                    .flow
                    .as_ref()
                    .unwrap()
                    .items
                    .units["judgment-sash"]
                    .state,
                "held"
            );
        }
    }
}

fn a48_stats(c: &mut Campaign, id: &str, values: &[(&str, i32)]) {
    let sid = p(c, id).sheet_id.clone();
    for (key, value) in values {
        c.sheets
            .get_mut(&sid)
            .unwrap()
            .stats
            .insert((*key).into(), *value);
    }
}
/// Current-engine encounters enable stat channels; the shared fixture predates them.
fn a48_setup(name: &str) -> (Campaign, String, String) {
    let (mut c, a, t) = setup(name);
    c.battle
        .as_mut()
        .unwrap()
        .flow
        .as_mut()
        .unwrap()
        .stat_channels
        .enabled = true;
    (c, a, t)
}
fn a48_sheet(c: &Campaign, id: &str, key: &str) -> i32 {
    rules::effective_sheet(c, p(c, id)).unwrap().stats[key]
}
fn a48_defenses(c: &Campaign, id: &str) -> [i32; 2] {
    let s = rules::effective_sheet(c, p(c, id)).unwrap();
    let m = pokeverse_core::combat::stat_ops::profile(c, p(c, id), &s);
    [m["Defense"], m["SpecialDefense"]]
}
/// Declare a Support cast and close its reaction window, leaving the effect pending.
fn a48_pending(c: &Campaign, a: &str, targets: Vec<String>, name: &str) -> Campaign {
    let action = super::targeting_tests::attack(a, targets, name);
    let mut c = roll(c, &p(c, a).owner_id, &action, 6);
    while c.battle.as_ref().unwrap().flow.as_ref().unwrap().window {
        c = pass(&c);
    }
    c
}
fn a48_effect(c: &Campaign, dice: Vec<u8>) -> Result<Campaign> {
    battle::transition(c, "gm", &cmd(c), dice, &catalog()).map(|v| v.0)
}
fn a48_option(c: &Campaign, actor: &str, option: &str) -> Result<Campaign> {
    battle::transition(
        c,
        actor,
        &Action::SpecialMove {
            command: special::SpecialCommand::ChooseMoveOption {
                sequence: q(c).sequence,
                option: option.into(),
            },
            reason: "Owner chooses the tied Attribute".into(),
        },
        vec![],
        &catalog(),
    )
    .map(|v| v.0)
}

#[test]
fn completion_a48_splits_and_swaps_replace_scene_bases_and_keep_changes() {
    let cases: [(&str, &[&str], fn(i32, i32) -> (i32, i32)); 3] = [
        ("Power Swap", &["Strength", "Special"], |a, t| (t, a)),
        ("Power Split", &["Strength", "Special"], |a, t| {
            ((a + t) / 2, (a + t) / 2)
        }),
        ("Speed Swap", &["Dexterity"], |a, t| (t, a)),
    ];
    for (name, keys, expect) in cases {
        let (mut c, a, t) = setup(name);
        a48_stats(
            &mut c,
            &a,
            &[("Strength", 2), ("Special", 5), ("Dexterity", 1)],
        );
        a48_stats(
            &mut c,
            &t,
            &[("Strength", 5), ("Special", 2), ("Dexterity", 6)],
        );
        pokeverse_core::combat::extra::change_stat(&mut c, &a, &a, "Strength", 1).unwrap();
        let before: Vec<_> = keys
            .iter()
            .map(|k| {
                (
                    rules::base_sheet(&c, p(&c, &a)).unwrap().stats[*k],
                    rules::base_sheet(&c, p(&c, &t)).unwrap().stats[*k],
                )
            })
            .collect();
        let c = support_cast(&c, &a, vec![t.clone()], name);
        for (key, (va, vt)) in keys.iter().zip(before) {
            let (na, nt) = expect(va, vt);
            let bonus = i32::from(*key == "Strength");
            assert_eq!(a48_sheet(&c, &a, key), na + bonus, "{name} user {key}");
            assert_eq!(a48_sheet(&c, &t, key), nt, "{name} target {key}");
        }
        assert_eq!(
            stat(&c, &a, "Strength"),
            1,
            "{name}: increases stay with their owner"
        );
        let saved: Campaign = serde_json::from_str(&serde_json::to_string(&c).unwrap()).unwrap();
        for key in keys {
            assert_eq!(
                a48_sheet(&saved, &a, key),
                a48_sheet(&c, &a, key),
                "{name} saved"
            );
            assert_eq!(
                a48_sheet(&saved, &t, key),
                a48_sheet(&c, &t, key),
                "{name} saved"
            );
        }
    }
    for (name, split) in [("Guard Swap", false), ("Guard Split", true)] {
        let (mut c, a, t) = setup(name);
        a48_stats(&mut c, &a, &[("Vitality", 2), ("Insight", 6)]);
        a48_stats(&mut c, &t, &[("Vitality", 5), ("Insight", 1)]);
        let c = support_cast(&c, &a, vec![t.clone()], name);
        let (ua, ut) = if split {
            ([3, 3], [3, 3])
        } else {
            ([5, 1], [2, 6])
        };
        assert_eq!(a48_defenses(&c, &a), ua, "{name}");
        assert_eq!(a48_defenses(&c, &t), ut, "{name}");
        assert_eq!(
            a48_sheet(&c, &a, "Vitality"),
            2,
            "{name}: Vitality itself is unchanged"
        );
    }
    for name in ["Power Trick", "Power Shift"] {
        let (mut c, a, _t) = setup(name);
        a48_stats(
            &mut c,
            &a,
            &[
                ("Strength", 2),
                ("Vitality", 5),
                ("Special", 3),
                ("Insight", 6),
            ],
        );
        let mut c = support_cast(&c, &a, vec![a.clone()], name);
        assert_eq!(a48_sheet(&c, &a, "Strength"), 5, "{name}");
        assert_eq!(a48_sheet(&c, &a, "Special"), 6, "{name}");
        assert_eq!(a48_defenses(&c, &a), [2, 3], "{name}");
        turn(&mut c, &a, name);
        let c = support_cast(&c, &a, vec![a.clone()], name);
        assert_eq!(
            a48_sheet(&c, &a, "Strength"),
            2,
            "{name}: recasting trades back"
        );
        assert_eq!(a48_defenses(&c, &a), [5, 6], "{name}");
    }
}
#[test]
fn completion_a48_scene_bases_end_when_the_owner_leaves_battle_and_old_encounters_stay_manual() {
    let (mut c, a, t) = setup("Power Swap");
    a48_stats(&mut c, &a, &[("Strength", 2)]);
    a48_stats(&mut c, &t, &[("Strength", 6)]);
    let incoming = reserve(&mut c, &t);
    let c = support_cast(&c, &a, vec![t.clone()], "Power Swap");
    assert_eq!(a48_sheet(&c, &a, "Strength"), 6);
    let gone = spider_switch(&c, &t, &incoming, false);
    assert!(!gone
        .battle
        .as_ref()
        .unwrap()
        .flow
        .as_ref()
        .unwrap()
        .completion
        .stat_bases
        .contains_key(&t));
    assert_eq!(
        a48_sheet(&gone, &a, "Strength"),
        6,
        "the user keeps its swapped base"
    );
    let mut faint = c.clone();
    pm(&mut faint, &a).hp = 0;
    let faint = round_end(&faint);
    assert!(!faint
        .battle
        .as_ref()
        .unwrap()
        .flow
        .as_ref()
        .unwrap()
        .completion
        .stat_bases
        .contains_key(&a));
    let (mut old, a, t) = setup("Power Swap");
    old.battle
        .as_mut()
        .unwrap()
        .flow
        .as_mut()
        .unwrap()
        .completion
        .blocks
        .remove("MOVE-A48");
    let c = a48_pending(&old, &a, vec![t], "Power Swap");
    assert!(a48_effect(&c, vec![]).is_err());
}
#[test]
fn completion_a48_psych_up_heart_swap_and_topsy_turvy_move_only_applied_changes() {
    let prepare = |name: &str| {
        let (mut c, a, t) = a48_setup(name);
        pokeverse_core::combat::extra::change_stat(&mut c, &t, &t, "Strength", 2).unwrap();
        pokeverse_core::combat::extra::change_stat(&mut c, &a, &t, "Defense", -1).unwrap();
        pokeverse_core::combat::extra::change_stat(&mut c, &a, &a, "Special", 1).unwrap();
        (c, a, t)
    };
    let (c, a, t) = prepare("Psych Up");
    let c = support_cast(&c, &a, vec![t.clone()], "Psych Up");
    assert_eq!(stat(&c, &a, "Strength"), 2);
    assert_eq!(stat(&c, &a, "Defense"), -1);
    assert_eq!(
        stat(&c, &a, "Special"),
        0,
        "copying replaces the user's own changes"
    );
    assert_eq!(stat(&c, &t, "Strength"), 2, "the target keeps its changes");
    assert_eq!(a48_sheet(&c, &a, "Strength"), 6);

    let (c, a, t) = prepare("Heart Swap");
    let c = support_cast(&c, &a, vec![t.clone()], "Heart Swap");
    assert_eq!(
        [
            stat(&c, &a, "Strength"),
            stat(&c, &a, "Defense"),
            stat(&c, &a, "Special")
        ],
        [2, -1, 0]
    );
    assert_eq!(
        [
            stat(&c, &t, "Strength"),
            stat(&c, &t, "Defense"),
            stat(&c, &t, "Special")
        ],
        [0, 0, 1]
    );

    let (c, a, t) = prepare("Topsy-Turvy");
    let c = support_cast(&c, &a, vec![t.clone()], "Topsy-Turvy");
    assert_eq!(stat(&c, &t, "Strength"), -2);
    assert_eq!(stat(&c, &t, "Defense"), 1);
    assert_eq!(stat(&c, &a, "Special"), 1, "the user is unaffected");

    let (mut c, a, t) = prepare("Psych Up");
    let round = c.battle.as_ref().unwrap().round;
    c.battle
        .as_mut()
        .unwrap()
        .flow
        .as_mut()
        .unwrap()
        .special
        .shields
        .insert(
            t.clone(),
            special::Shield {
                name: "Protect".into(),
                source: t.clone(),
                round,
                armed_turn: 0,
                available: true,
            },
        );
    let c = support_cast(&c, &a, vec![t.clone()], "Psych Up");
    assert_eq!(
        stat(&c, &a, "Strength"),
        0,
        "an ordinary shield stops the copy"
    );
}
#[test]
fn completion_a48_spectral_thief_steals_increases_before_damage_and_keeps_reductions() {
    let (mut c, a, t) = a48_setup("Spectral Thief");
    pokeverse_core::combat::extra::change_stat(&mut c, &t, &t, "Strength", 2).unwrap();
    pokeverse_core::combat::extra::change_stat(&mut c, &a, &t, "Dexterity", -1).unwrap();
    let before = queued_pool_for(&c, &a, &t);
    let c = ordinary_accuracy(&c, &a, &t, "Spectral Thief");
    assert!(!q(&c).damage_done);
    assert_eq!(stat(&c, &a, "Strength"), 2, "stolen before the damage roll");
    assert_eq!(stat(&c, &t, "Strength"), 0);
    assert_eq!(
        stat(&c, &t, "Dexterity"),
        -1,
        "reductions stay on the target"
    );
    assert_eq!(queued_damage_pool(&c).dice, before + 2);
    let c = roll(&c, "gm", &damage_command(&c), 1);
    let c = resolve(&c);
    assert!(c
        .battle
        .as_ref()
        .unwrap()
        .flow
        .as_ref()
        .unwrap()
        .queue
        .is_empty());
    assert_eq!(
        stat(&c, &a, "Strength"),
        2,
        "the effect step does not steal twice"
    );
}
fn queued_pool_for(c: &Campaign, a: &str, t: &str) -> u32 {
    let c = ordinary_accuracy(c, a, t, "Tackle");
    queued_damage_pool(&c).dice
}
#[test]
fn completion_a48_acupressure_draws_seven_even_outcomes_and_replaces_its_previous_increase() {
    let (c, a, _t) = setup("Acupressure");
    let pending = a48_pending(&c, &a, vec![a.clone()], "Acupressure");
    assert_eq!(
        rules::dice_count(&pending, &cmd(&pending), &catalog()).unwrap(),
        2
    );
    assert!(
        a48_effect(&pending, vec![6, 6]).is_err(),
        "double six is rerolled"
    );
    let strength = a48_effect(&pending, vec![1, 1]).unwrap();
    assert_eq!(stat(&strength, &a, "Strength"), 1);
    assert_eq!(a48_sheet(&strength, &a, "Strength"), 5);
    let mut again = strength.clone();
    turn(&mut again, &a, "Acupressure");
    let again = a48_pending(&again, &a, vec![a.clone()], "Acupressure");
    let dexterity = a48_effect(&again, vec![1, 2]).unwrap();
    assert_eq!(
        stat(&dexterity, &a, "Strength"),
        0,
        "the previous increase is removed"
    );
    assert_eq!(stat(&dexterity, &a, "Dexterity"), 1);
    let accuracy = a48_effect(&pending, vec![1, 6]).unwrap();
    assert_eq!(
        pokeverse_core::combat::interactions::trait_value(
            &accuracy,
            p(&accuracy, &a),
            "AccuracyPool"
        ),
        1
    );
    let evasion = a48_effect(&pending, vec![2, 1]).unwrap();
    let base = rules::effective_sheet(&c, p(&c, &a))
        .unwrap()
        .skills
        .get("Evasion")
        .copied()
        .unwrap_or(0);
    assert_eq!(
        rules::effective_sheet(&evasion, p(&evasion, &a))
            .unwrap()
            .skills["Evasion"],
        base + 1
    );
    let defense = a48_effect(&pending, vec![1, 4]).unwrap();
    assert_eq!(stat(&defense, &a, "Defense"), 1);
}
#[test]
fn completion_a48_mystical_power_raises_the_lowest_with_owner_choice_and_six_limit() {
    let (mut c, a, _t) = setup("Mystical Power");
    a48_stats(
        &mut c,
        &a,
        &[
            ("Strength", 3),
            ("Dexterity", 2),
            ("Vitality", 2),
            ("Special", 4),
            ("Insight", 5),
        ],
    );
    let pending = a48_pending(&c, &a, vec![a.clone()], "Mystical Power");
    assert!(
        a48_effect(&pending, vec![]).is_err(),
        "a tie needs the owner's choice"
    );
    assert!(a48_option(&pending, &p(&c, &a).owner_id, "Strength").is_err());
    assert!(a48_option(&pending, "intruder", "Vitality").is_err());
    let chosen = a48_option(&pending, &p(&c, &a).owner_id, "Vitality").unwrap();
    let done = a48_effect(&chosen, vec![]).unwrap();
    assert_eq!(stat(&done, &a, "Vitality"), 2);
    assert_eq!(stat(&done, &a, "Dexterity"), 0);

    let (mut c, a, _t) = setup("Mystical Power");
    a48_stats(&mut c, &a, &[("Strength", 3)]);
    let c = support_cast(&c, &a, vec![a.clone()], "Mystical Power");
    assert_eq!(
        stat(&c, &a, "Strength"),
        2,
        "a single lowest needs no choice"
    );

    let (mut c, a, _t) = setup("Mystical Power");
    for key in ["Strength", "Dexterity", "Vitality", "Special", "Insight"] {
        a48_stats(&mut c, &a, &[(key, 6)]);
    }
    a48_stats(&mut c, &a, &[("Insight", 6)]);
    let pending = a48_pending(&c, &a, vec![a.clone()], "Mystical Power");
    let chosen = a48_option(&pending, &p(&c, &a).owner_id, "Strength").unwrap();
    let done = a48_effect(&chosen, vec![]).unwrap();
    assert_eq!(stat(&done, &a, "Strength"), 0, "a score of 6 or more fails");
}

fn a49_types(c: &Campaign, id: &str) -> Vec<String> {
    pokeverse_core::combat::field::types(c, p(c, id), &catalog()).unwrap()
}
fn a49_species(c: &mut Campaign, id: &str, species: &str) {
    let sid = p(c, id).sheet_id.clone();
    c.sheets.get_mut(&sid).unwrap().species_id = Some(
        catalog().find("species", "Name", species).unwrap()["AppId"]
            .as_str()
            .unwrap()
            .into(),
    );
}
/// A second active combatant on `ally`'s side with its own sheet.
fn a49_second(c: &mut Campaign, ally: &str) -> String {
    let other = reserve(c, ally);
    pm(c, &other).deployed = true;
    pm(c, &other).field_slot = Some(1);
    c.battle.as_mut().unwrap().slots_per_side = 2;
    other
}
fn a49_effects(c: &Campaign, name: &str) -> usize {
    c.battle
        .as_ref()
        .unwrap()
        .flow
        .as_ref()
        .unwrap()
        .special
        .effects
        .iter()
        .filter(|e| e.name == name)
        .count()
}
/// Declare `name` against `t` with every die showing 1 and return the logged successes.
fn a49_successes(c: &Campaign, a: &str, t: &str, name: &str) -> (Campaign, i32) {
    let mut c = c.clone();
    turn(&mut c, a, name);
    let action = super::targeting_tests::attack(a, vec![t.into()], name);
    let n = rules::dice_count(&c, &action, &catalog()).unwrap();
    let (next, log) = battle::transition(
        &c,
        &p(&c, a).owner_id,
        &action,
        vec![1; n as usize],
        &catalog(),
    )
    .unwrap();
    let net = log
        .split(" successes")
        .next()
        .and_then(|s| s.rsplit(' ').next())
        .and_then(|s| s.parse().ok())
        .unwrap();
    (next, net)
}

#[test]
fn completion_a49_conversion_and_reflect_type_replace_typing_until_departure() {
    let (c, a, t) = setup("Conversion");
    assert_eq!(a49_types(&c, &a), vec!["Normal"]);
    let pending = a48_pending(&c, &a, vec![a.clone()], "Conversion");
    assert_eq!(
        rules::dice_count(&pending, &cmd(&pending), &catalog()).unwrap(),
        2
    );
    for (dice, expected) in [
        ([1, 1], "Normal"),
        ([1, 2], "Fire"),
        ([6, 6], "Fairy"),
        ([4, 1], "Normal"),
    ] {
        let done = a48_effect(&pending, dice.to_vec()).unwrap();
        assert_eq!(a49_types(&done, &a), vec![expected], "{dice:?}");
    }
    let (mut c, a, t2) = setup("Conversion");
    a49_species(&mut c, &a, "Charizard");
    let pending = a48_pending(&c, &a, vec![a.clone()], "Conversion");
    let done = a48_effect(&pending, vec![1, 3]).unwrap();
    assert_eq!(
        a49_types(&done, &a),
        vec!["Water", "Flying"],
        "the secondary type is kept"
    );
    let _ = t2;

    let (mut c, a, _t) = setup("Reflect Type");
    let incoming = reserve(&mut c, &a);
    let mut c = support_cast(&c, &a, vec![a.clone()], "Reflect Type");
    assert_eq!(a49_types(&c, &a), vec!["Bug", "Rock"]);
    c = spider_switch(&c, &a, &incoming, false);
    let back = spider_switch(&c, &incoming, &a, false);
    assert_eq!(
        a49_types(&back, &a),
        vec!["Normal"],
        "typing ends when the user leaves battle"
    );
    let _ = t;
}
#[test]
fn completion_a49_reflect_type_asks_which_foe_when_several_are_active() {
    let (mut c, a, t) = setup("Reflect Type");
    let other = a49_second(&mut c, &t);
    a49_species(&mut c, &other, "Charizard");
    let pending = a48_pending(&c, &a, vec![a.clone()], "Reflect Type");
    let open = &pending
        .battle
        .as_ref()
        .unwrap()
        .flow
        .as_ref()
        .unwrap()
        .completion
        .open_options;
    assert_eq!(open[&q(&pending).sequence].len(), 2);
    assert!(a48_effect(&pending, vec![]).is_err());
    let chosen = a48_option(&pending, &p(&c, &a).owner_id, &other).unwrap();
    let done = a48_effect(&chosen, vec![]).unwrap();
    assert_eq!(a49_types(&done, &a), vec!["Fire", "Flying"]);
}
#[test]
fn completion_a49_lock_on_and_mind_reader_add_two_successes_once() {
    let (c, a, t) = setup("Lock-On");
    let (_, plain) = a49_successes(&c, &a, &t, "Tackle");
    let c = support_cast(&c, &a, vec![a.clone()], "Lock-On");
    let (after, locked) = a49_successes(&c, &a, &t, "Tackle");
    assert_eq!(locked, plain + 2);
    assert_eq!(a49_effects(&after, "Lock-On"), 0, "spent on the next move");

    let (c, a, t) = setup("Mind Reader");
    let c = support_cast(&c, &a, vec![t.clone()], "Mind Reader");
    assert_eq!(a49_effects(&c, "Mind Reader"), 1);
    let (after, read) = a49_successes(&c, &a, &t, "Tackle");
    assert_eq!(read, plain + 2);
    assert_eq!(a49_effects(&after, "Mind Reader"), 0);

    // Mind Reader also helps the user's Evasion roll against its target.
    let (mut c, a, t) = setup("Mind Reader");
    turn(&mut c, &t, "Mind Reader");
    let c = support_cast(&c, &t, vec![a.clone()], "Mind Reader");
    let incoming = detection_attack(&c, &a, &t, "Tackle");
    let evade = Action::React {
        combatant_id: t.clone(),
        kind: "evade".into(),
        move_name: "Evasion".into(),
        reason: "Mind Reader evasion".into(),
    };
    let n = rules::dice_count(&incoming, &evade, &catalog()).unwrap();
    let (next, log) = battle::transition(
        &incoming,
        &p(&incoming, &t).owner_id,
        &evade,
        vec![1; n as usize],
        &catalog(),
    )
    .unwrap();
    assert!(
        log.contains("2 successes") || log.contains("2 success"),
        "{log}"
    );
    assert_eq!(a49_effects(&next, "Mind Reader"), 0);
}
#[test]
fn completion_a49_miracle_eye_hits_dark_blocks_evasion_and_accuracy_reductions() {
    use pokeverse_core::combat::{completion, type_ops};
    let (mut c, a, t) = setup("Miracle Eye");
    a49_species(&mut c, &t, "Umbreon");
    assert!(!completion::cannot_evade(&c, &a, &t));
    assert!(!completion::ghost_pair(
        &c,
        p(&c, &a),
        p(&c, &t),
        "Psychic",
        "Dark"
    ));
    let c = support_cast(&c, &a, vec![a.clone()], "Miracle Eye");
    assert!(completion::cannot_evade(&c, &a, &t));
    assert!(
        !completion::cannot_evade(&c, &t, &a),
        "only the user's moves"
    );
    assert!(completion::ghost_pair(
        &c,
        p(&c, &a),
        p(&c, &t),
        "Psychic",
        "Dark"
    ));
    assert!(!completion::ghost_pair(
        &c,
        p(&c, &t),
        p(&c, &a),
        "Psychic",
        "Dark"
    ));
    let tackle = catalog().find("moves", "Name", "Tackle").unwrap();
    let hurricane = catalog().find("moves", "Name", "Hurricane").unwrap();
    assert_eq!(type_ops::accuracy_floor(&c, p(&c, &a), &tackle, -2), 0);
    assert_eq!(type_ops::accuracy_floor(&c, p(&c, &t), &tackle, -2), -2);
    assert_eq!(
        type_ops::accuracy_floor(&c, p(&c, &a), &hurricane, -4),
        -2,
        "printed Low Accuracy still applies"
    );
    let mut c = c;
    turn(&mut c, &a, "Confusion");
    let mut hit = ordinary_accuracy(&c, &a, &t, "Confusion");
    hit = roll(&hit, "gm", &damage_command(&hit), 6);
    assert!(q(&hit).damage > 0, "Psychic damage reaches the Dark target");
}
#[test]
fn completion_a49_snipe_shot_ignores_redirection() {
    let (mut c, a, t) = setup("Snipe Shot");
    c.battle
        .as_mut()
        .unwrap()
        .flow
        .as_mut()
        .unwrap()
        .tactics
        .enabled = true;
    let drain = a49_second(&mut c, &t);
    pm(&mut c, &drain).selected_ability = "Storm Drain".into();
    let water = detection_attack(&c, &a, &t, "Water Gun");
    assert_eq!(
        q(&water).target_id,
        drain,
        "an ordinary Water move is redirected"
    );
    let snipe = detection_attack(&c, &a, &t, "Snipe Shot");
    assert_eq!(q(&snipe).target_id, t);
}
#[test]
fn completion_a49_moongeist_and_sunsteel_ignore_immunity_and_force_fields_but_not_clash() {
    for (name, foil) in [
        ("Moongeist Beam", "Shadow Ball"),
        ("Sunsteel Strike", "Iron Head"),
    ] {
        let (mut c, a, t) = setup(name);
        a49_species(
            &mut c,
            &t,
            if name == "Moongeist Beam" {
                "Eevee"
            } else {
                "Charizard"
            },
        );
        let sid = p(&c, &a).sheet_id.clone();
        c.sheets.get_mut(&sid).unwrap().moves.push(foil.into());
        let hit = ordinary_accuracy(&c, &a, &t, name);
        assert!(q(&hit).field_scope.is_none(), "{name} targets one foe");
        assert!(!queued_damage_pool(&hit).immune, "{name}");
        let blocked = ordinary_accuracy(&c, &a, &t, foil);
        if name == "Moongeist Beam" {
            assert!(
                queued_damage_pool(&blocked).immune,
                "Ghost cannot hit Normal"
            );
        }
        let clash = Action::React {
            combatant_id: t.clone(),
            kind: "clash".into(),
            move_name: "Tackle".into(),
            reason: "Attempt Clash".into(),
        };
        let incoming = detection_attack(&c, &a, &t, name);
        assert!(
            rules::dice_count(&incoming, &clash, &catalog()).is_err(),
            "{name}"
        );
        let damage = |field: bool, move_name: &str| {
            let mut c = c.clone();
            if field {
                let scope = format!("side:{}", p(&c, &t).side);
                let source = format!("field-user:{t}");
                let kind = if move_name == "Sunsteel Strike" || move_name == "Iron Head" {
                    "Reflect"
                } else {
                    "Light Screen"
                };
                saved_field_rule(&mut c, kind, &source, &scope, Some(4), 1);
            }
            let before = p(&c, &t).hp;
            let c = roll(
                &ordinary_accuracy(&c, &a, &t, move_name),
                "gm",
                &damage_command(&ordinary_accuracy(&c, &a, &t, move_name)),
                6,
            );
            before - p(&c, &t).hp
        };
        assert_eq!(
            damage(true, name),
            damage(false, name),
            "{name} ignores the force field"
        );
        if name == "Sunsteel Strike" {
            assert!(
                damage(true, foil) < damage(false, foil),
                "an ordinary move is reduced"
            );
        }
    }
    let (mut old, a, _t) = setup("Lock-On");
    old.battle
        .as_mut()
        .unwrap()
        .flow
        .as_mut()
        .unwrap()
        .completion
        .blocks
        .remove("MOVE-A49");
    let c = a48_pending(&old, &a, vec![a.clone()], "Lock-On");
    assert!(a48_effect(&c, vec![]).is_err());
}

/// Declare a damaging move against `t` with enough successes, closing reactions.
fn a50_hit(c: &Campaign, a: &str, t: &str, name: &str) -> Campaign {
    let mut c = detection_attack(c, a, t, name);
    while c.battle.as_ref().unwrap().flow.as_ref().unwrap().window {
        c = pass(&c);
    }
    c
}
fn a50_pool(c: &Campaign) -> Result<rules::DamagePool> {
    let mut temp = c.clone();
    let q = q(c);
    pm(&mut temp, &q.actor_id).pending_damage = Some(PendingDamage {
        sequence: q.sequence,
        target_id: q.target_id.clone(),
        move_name: q.move_name.clone(),
        critical: q.critical,
    });
    rules::damage_pool(&temp, &q.actor_id, q.sequence, 0, &catalog())
}

#[test]
fn completion_a50_hidden_power_needs_a_saved_type_and_is_always_super_effective() {
    let (mut c, a, t) = setup("Hidden Power");
    a49_species(&mut c, &t, "Gengar");
    let hit = a50_hit(&c, &a, &t, "Hidden Power");
    let open = &hit
        .battle
        .as_ref()
        .unwrap()
        .flow
        .as_ref()
        .unwrap()
        .completion
        .open_options;
    assert_eq!(open[&q(&hit).sequence].len(), 18);
    assert!(
        a50_pool(&hit).is_err(),
        "the type must be saved before damage"
    );
    assert!(a48_option(&hit, &p(&c, &a).owner_id, "Varies").is_err());
    let chosen = a48_option(&hit, &p(&c, &a).owner_id, "Normal").unwrap();
    let pool = a50_pool(&chosen).unwrap();
    assert_eq!(pool.effectiveness, 1);
    assert!(!pool.immune, "even Normal reaches a Ghost type");
    let done = roll(&chosen, "gm", &damage_command(&chosen), 6);
    assert!(q(&done).damage > 0);

    // Only Unown may repeat Hidden Power within a round.
    for (species, allowed) in [("Eevee", false), ("Unown", true)] {
        let (mut c, a, t) = setup("Hidden Power");
        a49_species(&mut c, &a, species);
        pm(&mut c, &a).used_moves.push("Hidden Power".into());
        let action = super::targeting_tests::attack(&a, vec![t.clone()], "Hidden Power");
        let n = rules::dice_count(&c, &action, &catalog());
        let ok = n.is_ok_and(|n| {
            battle::transition(
                &c,
                &p(&c, &a).owner_id,
                &action,
                vec![6; n as usize],
                &catalog(),
            )
            .is_ok()
        });
        assert_eq!(ok, allowed, "{species}");
    }
}
#[test]
fn completion_a50_physical_special_cards_use_the_saved_category() {
    for name in ["Photon Geyser", "Tera Blast"] {
        let (mut c, a, t) = setup(name);
        a48_stats(&mut c, &a, &[("Strength", 2), ("Special", 5)]);
        a48_stats(&mut c, &t, &[("Vitality", 3), ("Insight", 1)]);
        let hit = a50_hit(&c, &a, &t, name);
        assert!(a50_pool(&hit).is_err(), "{name} needs a category");
        let owner = p(&c, &a).owner_id.clone();
        let physical = a50_pool(&a48_option(&hit, &owner, "Physical").unwrap()).unwrap();
        let special = a50_pool(&a48_option(&hit, &owner, "Special").unwrap()).unwrap();
        assert_eq!((physical.attribute, physical.defense), (2, 3), "{name}");
        assert_eq!((special.attribute, special.defense), (5, 1), "{name}");
        assert_eq!(special.dice, physical.dice + 5, "{name}");
    }
}
#[test]
fn completion_a50_flying_press_and_foul_play_change_the_damage_pool() {
    let (mut c, a, t) = setup("Flying Press");
    a49_species(&mut c, &t, "Chikorita");
    let pool = a50_pool(&a50_hit(&c, &a, &t, "Flying Press")).unwrap();
    assert_eq!(
        pool.effectiveness, 1,
        "Fighting is neutral and Flying hits Grass"
    );
    a49_species(&mut c, &t, "Bulbasaur");
    let pool = a50_pool(&a50_hit(&c, &a, &t, "Flying Press")).unwrap();
    assert_eq!(
        pool.effectiveness, 0,
        "resisted Fighting plus super-effective Flying"
    );

    let (mut c, a, t) = setup("Foul Play");
    a48_stats(&mut c, &a, &[("Strength", 1)]);
    a48_stats(&mut c, &t, &[("Strength", 6), ("Special", 2)]);
    let pool = a50_pool(&a50_hit(&c, &a, &t, "Foul Play")).unwrap();
    assert_eq!(pool.attribute, 6, "the target's Strength is used");
    a48_stats(&mut c, &t, &[("Strength", 2), ("Special", 5)]);
    let pool = a50_pool(&a50_hit(&c, &a, &t, "Foul Play")).unwrap();
    assert_eq!(
        pool.attribute, 5,
        "a slash picks the target's higher attribute"
    );
}
#[test]
fn completion_a50_tera_starstorm_retypes_damaged_targets_evenly() {
    let (c, a, t) = setup("Tera Starstorm");
    let hit = a50_hit(&c, &a, &t, "Tera Starstorm");
    let chosen = a48_option(&hit, &p(&c, &a).owner_id, "Special").unwrap();
    let damaged = roll(&chosen, "gm", &damage_command(&chosen), 6);
    assert!(q(&damaged).damage > 0);
    assert_eq!(
        rules::dice_count(&damaged, &cmd(&damaged), &catalog()).unwrap(),
        2
    );
    let done = a48_effect(&damaged, vec![1, 2]).unwrap();
    assert_eq!(a49_types(&done, &t), vec!["Fire"]);
    let done = a48_effect(&damaged, vec![6, 6]).unwrap();
    assert_eq!(a49_types(&done, &t), vec!["Fairy"]);
    assert_eq!(
        a49_types(&done, &a),
        vec!["Normal"],
        "Tera types are not modelled"
    );
}
#[test]
fn completion_a50_conversion_2_offers_resisting_types_after_damage() {
    let (c, a, t) = setup("Conversion 2");
    let mut c = support_cast(&c, &a, vec![a.clone()], "Conversion 2");
    turn(&mut c, &t, "Tackle");
    let hit = ordinary_accuracy(&c, &t, &a, "Tackle");
    let hit = roll(&hit, "gm", &damage_command(&hit), 6);
    assert!(p(&hit, &a).hp < 100, "Tackle damaged the user");
    let pending = &hit
        .battle
        .as_ref()
        .unwrap()
        .flow
        .as_ref()
        .unwrap()
        .completion
        .conversion_choices;
    assert_eq!(pending[&a], vec!["Rock", "Ghost", "Steel"]);
    let convert = |c: &Campaign, actor: &str, type_name: &str| {
        battle::transition(
            c,
            actor,
            &Action::SpecialMove {
                command: special::SpecialCommand::ConvertType {
                    combatant_id: a.clone(),
                    type_name: type_name.into(),
                },
                reason: "Conversion 2 choice".into(),
            },
            vec![],
            &catalog(),
        )
        .map(|v| v.0)
    };
    assert!(convert(&hit, &p(&c, &a).owner_id, "Fire").is_err());
    assert!(convert(&hit, "intruder", "Steel").is_err());
    let done = convert(&hit, &p(&c, &a).owner_id, "Steel").unwrap();
    assert_eq!(a49_types(&done, &a), vec!["Steel"]);
    assert!(
        convert(&done, &p(&c, &a).owner_id, "Rock").is_err(),
        "one choice per hit"
    );
}
#[test]
fn completion_a50_techno_blast_completes_and_old_encounters_stay_manual() {
    let (mut c, a, t) = setup("Techno Blast");
    turn(&mut c, &a, "Techno Blast");
    let cast = super::targeting_tests::attack(&a, vec![t], "Techno Blast");
    assert!(rules::dice_count(&c, &cast, &catalog()).is_err());
    let prepare = Action::SpecialMove {
        command: special::SpecialCommand::PrepareTechnoBlast {
            combatant_id: a.clone(),
            move_type: "Fire".into(),
        },
        reason: "GM selects the type".into(),
    };
    assert!(battle::transition(&c, &p(&c, &a).owner_id, &prepare, vec![], &catalog()).is_err());
    let c = roll(&c, "gm", &prepare, 6);
    let m = catalog().find("moves", "Name", "Techno Blast").unwrap();
    let resolved = pokeverse_core::combat::field::move_data(&c, p(&c, &a), &m);
    assert_eq!(resolved["Type"], "Fire");
    assert_eq!(resolved["Power"], 5);
    let pending = pass(&roll(&c, "gm", &cast, 6));
    assert_eq!(a50_pool(&pending).unwrap().power, 5);
    let done = resolve(&roll(&pending, "gm", &damage_command(&pending), 6));
    assert!(done
        .battle
        .as_ref()
        .unwrap()
        .flow
        .as_ref()
        .unwrap()
        .queue
        .is_empty());
    let (mut old, a, _t) = setup("Conversion 2");
    old.battle
        .as_mut()
        .unwrap()
        .flow
        .as_mut()
        .unwrap()
        .completion
        .blocks
        .remove("MOVE-A50");
    let c = a48_pending(&old, &a, vec![a.clone()], "Conversion 2");
    assert!(a48_effect(&c, vec![]).is_err());
}

fn a51_attack(c: &Campaign, a: &str, t: &str, name: &str) -> Result<Campaign> {
    let mut c = c.clone();
    turn(&mut c, a, name);
    let action = super::targeting_tests::attack(a, vec![t.into()], name);
    let n = rules::dice_count(&c, &action, &catalog())?;
    battle::transition(
        &c,
        &p(&c, a).owner_id,
        &action,
        vec![6; n as usize],
        &catalog(),
    )
    .map(|v| v.0)
}
fn a51_item_event(c: &mut Campaign, from: &str, kind: &str, round: u32) {
    let f = c.battle.as_mut().unwrap().flow.as_mut().unwrap();
    f.items.enabled = true;
    f.items
        .history
        .push(pokeverse_core::combat::items::ItemEvent {
            unit_id: "test-unit".into(),
            from: from.into(),
            to: None,
            kind: kind.into(),
            reason: "Fixture item use".into(),
            round,
        });
}
fn a51_completion(
    c: &mut Campaign,
) -> &mut pokeverse_core::combat::completion::MoveCompletionState {
    &mut c.battle.as_mut().unwrap().flow.as_mut().unwrap().completion
}

#[test]
fn completion_a51_belch_last_resort_and_poltergeist_guard_their_use() {
    let (c, a, t) = setup("Belch");
    assert!(a51_attack(&c, &a, &t, "Belch").is_err(), "no berry eaten");
    let round = c.battle.as_ref().unwrap().round;
    let mut stale = c.clone();
    a51_item_event(&mut stale, &a, "consume_berry", round.saturating_sub(1));
    assert!(
        round == 0 || a51_attack(&stale, &a, &t, "Belch").is_err(),
        "a berry from an earlier round"
    );
    let mut fed = c.clone();
    a51_item_event(&mut fed, &a, "consume_berry", round);
    assert!(a51_attack(&fed, &a, &t, "Belch").is_ok());

    let (mut c, a, t) = setup("Last Resort");
    assert!(a51_attack(&c, &a, &t, "Last Resort").is_err());
    let known = rules::effective_sheet(&c, p(&c, &a)).unwrap().moves;
    let others: std::collections::BTreeSet<String> = known
        .into_iter()
        .filter(|m| m != "Last Resort" && m != "Tackle")
        .collect();
    a51_completion(&mut c).performed.insert(a.clone(), others);
    assert!(
        a51_attack(&c, &a, &t, "Last Resort").is_err(),
        "Tackle has not succeeded yet"
    );
    let tackled = a51_attack(&c, &a, &t, "Tackle").unwrap();
    assert!(tackled
        .battle
        .as_ref()
        .unwrap()
        .flow
        .as_ref()
        .unwrap()
        .completion
        .performed[&a]
        .contains("Tackle"));
    assert!(a51_attack(&tackled, &a, &t, "Last Resort").is_ok());

    let (c, a, t) = setup("Poltergeist");
    assert!(
        a51_attack(&c, &a, &t, "Poltergeist").is_err(),
        "no item anywhere"
    );
    let mut used = c.clone();
    a51_item_event(&mut used, &t, "consume_berry", 0);
    assert!(
        a51_attack(&used, &a, &t, "Poltergeist").is_ok(),
        "an item used on the target's side"
    );
    let mut own = c.clone();
    a51_item_event(&mut own, &a, "consume_berry", 0);
    assert!(
        a51_attack(&own, &a, &t, "Poltergeist").is_err(),
        "the user's side does not count"
    );
}
#[test]
fn completion_a51_ruination_rolls_target_hp_once_per_target() {
    let (mut c, a, t) = setup("Ruination");
    pm(&mut c, &t).max_hp = 12;
    pm(&mut c, &t).hp = 12;
    let hit = ordinary_accuracy(&c, &a, &t, "Ruination");
    let pool = queued_damage_pool(&hit);
    assert_eq!((pool.dice, pool.defense), (12, 0));
    let mut done = roll(&hit, "gm", &damage_command(&hit), 6);
    if !done
        .battle
        .as_ref()
        .unwrap()
        .flow
        .as_ref()
        .unwrap()
        .queue
        .is_empty()
    {
        done = resolve(&done);
    }
    assert!(done
        .battle
        .as_ref()
        .unwrap()
        .flow
        .as_ref()
        .unwrap()
        .completion
        .ruined
        .contains(&t));
    pm(&mut done, &t).hp = 12;
    assert!(
        a51_attack(&done, &a, &t, "Ruination").is_err(),
        "already hit this battle"
    );
}
#[test]
fn completion_a51_round_history_adds_damage_dice() {
    let (mut c, a, t) = setup("Lash Out");
    let sid = p(&c, &a).sheet_id.clone();
    for name in ["Revenge", "Temper Flare", "Stomping Tantrum", "Tackle"] {
        c.sheets.get_mut(&sid).unwrap().moves.push(name.into());
    }
    let dice =
        |c: &Campaign, name: &str| queued_damage_pool(&ordinary_accuracy(c, &a, &t, name)).dice;
    let base = dice(&c, "Lash Out");
    let mut lowered = c.clone();
    pokeverse_core::combat::extra::change_stat(&mut lowered, &t, &a, "Dexterity", -1).unwrap();
    assert_eq!(dice(&lowered, "Lash Out"), base + 3);

    let revenge = dice(&c, "Revenge");
    let mut hurt = c.clone();
    turn(&mut hurt, &t, "Tackle");
    let hit = ordinary_accuracy(&hurt, &t, &a, "Tackle");
    let hurt = roll(&hit, "gm", &damage_command(&hit), 6);
    assert!(p(&hurt, &a).hp < 100);
    let mut hurt = hurt;
    turn(&mut hurt, &a, "Revenge");
    assert_eq!(dice(&hurt, "Revenge"), revenge + 2);

    for name in ["Temper Flare", "Stomping Tantrum"] {
        let plain = dice(&c, name);
        let mut missed = c.clone();
        turn(&mut missed, &a, "Tackle");
        let action = super::targeting_tests::attack(&a, vec![t.clone()], "Tackle");
        missed = roll(&missed, &p(&c, &a).owner_id, &action, 1);
        assert_eq!(
            missed
                .battle
                .as_ref()
                .unwrap()
                .flow
                .as_ref()
                .unwrap()
                .completion
                .last_accuracy[&a],
            false
        );
        turn(&mut missed, &a, name);
        assert_eq!(dice(&missed, name), plain + 2, "{name} after a miss");
        let ok = a51_attack(&c, &a, &t, "Tackle").unwrap();
        let mut ok = ok;
        ok.battle
            .as_mut()
            .unwrap()
            .flow
            .as_mut()
            .unwrap()
            .queue
            .clear();
        turn(&mut ok, &a, name);
        assert_eq!(dice(&ok, name), plain, "{name} after a success");
    }
}
#[test]
fn completion_a51_fell_stinger_raises_strength_only_when_it_faints_the_target() {
    let (mut c, a, t) = setup("Fell Stinger");
    pm(&mut c, &t).hp = 1;
    let hit = ordinary_accuracy(&c, &a, &t, "Fell Stinger");
    let damaged = roll(&hit, "gm", &damage_command(&hit), 6);
    assert_eq!(p(&damaged, &t).hp, 0);
    let done = resolve(&damaged);
    assert_eq!(stat(&done, &a, "Strength"), 2);

    let (c, a, t) = setup("Fell Stinger");
    let done = resolve(&pending(&c, &a, &t, "Fell Stinger"));
    assert!(p(&done, &t).hp > 0);
    assert_eq!(stat(&done, &a, "Strength"), 0);

    let (mut old, a, t) = setup("Fell Stinger");
    old.battle
        .as_mut()
        .unwrap()
        .flow
        .as_mut()
        .unwrap()
        .completion
        .blocks
        .remove("MOVE-A51");
    let c = pending(&old, &a, &t, "Fell Stinger");
    assert!(a48_effect(&c, vec![]).is_err());
}
#[test]
fn completion_a51_chilly_reception_rolls_missing_cool_and_activates_snow() {
    use pokeverse_core::combat::field;
    let (mut c, a, _t) = setup("Chilly Reception");
    c.battle
        .as_mut()
        .unwrap()
        .flow
        .as_mut()
        .unwrap()
        .tactics
        .enabled = true;
    let _incoming = reserve(&mut c, &a);
    a48_stats(&mut c, &a, &[("Cool", 2)]);
    let action = super::targeting_tests::attack(&a, vec![], "Chilly Reception");
    let base = rules::dice_count(&c, &action, &catalog()).unwrap();
    a48_stats(&mut c, &a, &[("Cool", 4)]);
    assert_eq!(
        rules::dice_count(&c, &action, &catalog()).unwrap(),
        base - 2,
        "Accuracy counts Cool points given up below 5"
    );
    let c = support_cast(&c, &a, vec![], "Chilly Reception");
    assert_eq!(field::weather(&c, None), Some(field::Weather::Snow));
}

fn a52_flow(c: &Campaign) -> &pokeverse_core::combat::TurnFlow {
    c.battle.as_ref().unwrap().flow.as_ref().unwrap()
}
fn a52_tactics(c: &mut Campaign) {
    c.battle
        .as_mut()
        .unwrap()
        .flow
        .as_mut()
        .unwrap()
        .tactics
        .enabled = true;
}
fn a52_special(c: &Campaign, actor: &str, command: special::SpecialCommand) -> Result<Campaign> {
    let action = Action::SpecialMove {
        command,
        reason: "Owner decision".into(),
    };
    let n = rules::dice_count(c, &action, &catalog())?;
    battle::transition(c, actor, &action, vec![6; n as usize], &catalog()).map(|v| v.0)
}
fn a52_react(c: &Campaign, id: &str, name: &str, targets: Vec<String>) -> Result<Campaign> {
    let action = Action::Tactics {
        command: pokeverse_core::combat::tactics::TacticsCommand::Reaction {
            combatant_id: id.into(),
            move_name: name.into(),
            target_ids: targets,
        },
        reason: "Reaction move".into(),
    };
    let n = rules::dice_count(c, &action, &catalog())?;
    battle::transition(c, "gm", &action, vec![6; n as usize], &catalog()).map(|v| v.0)
}
fn a52_evade(c: &Campaign, id: &str) -> Result<u32> {
    rules::dice_count(
        c,
        &Action::React {
            combatant_id: id.into(),
            kind: "evade".into(),
            move_name: "Evasion".into(),
            reason: "Evade".into(),
        },
        &catalog(),
    )
}

#[test]
fn completion_a52_after_you_and_quash_reorder_initiative_for_the_scene() {
    use pokeverse_core::combat::initiative_ops;
    let (mut c, a, t) = setup("After You");
    let ally = a49_second(&mut c, &a);
    let c = support_cast(&c, &a, vec![ally.clone()], "After You");
    let mut c = c;
    turn(&mut c, &a, "Quash");
    let c = support_cast(&c, &a, vec![t.clone()], "Quash");
    assert_eq!(initiative_ops::rank(&c, &ally), 0);
    assert_eq!(initiative_ops::rank(&c, &t), 2);
    assert_eq!(initiative_ops::rank(&c, &a), 1);
    let b = c.battle.as_ref().unwrap();
    let mut order: Vec<&Combatant> = [&t, &a, &ally]
        .iter()
        .map(|id| b.combatants.iter().find(|p| p.id == **id).unwrap())
        .collect();
    initiative_ops::order(&c, &mut order);
    assert_eq!(
        order.iter().map(|p| p.id.clone()).collect::<Vec<_>>(),
        vec![ally.clone(), a.clone(), t.clone()]
    );
    // After You ends when its target leaves; Quash persists across switching.
    let mut gone = c.clone();
    pm(&mut gone, &ally).hp = 0;
    pm(&mut gone, &t).deployed = false;
    let gone = round_end(&gone);
    assert_eq!(initiative_ops::rank(&gone, &ally), 1);
    assert_eq!(initiative_ops::rank(&gone, &t), 2);
}
#[test]
fn completion_a52_ambush_grants_one_surprise_action_the_target_cannot_answer() {
    use pokeverse_core::combat::initiative_ops;
    let (mut c, a, t) = setup("Ambush");
    a52_tactics(&mut c);
    {
        let f = c.battle.as_mut().unwrap().flow.as_mut().unwrap();
        f.started = false;
        f.turn = 0;
        f.order.clear();
    }
    let pending = a48_pending(&c, &a, vec![t.clone()], "Ambush");
    let resist = rules::dice_count(&pending, &cmd(&pending), &catalog()).unwrap();
    let sheet = rules::effective_sheet(&pending, p(&pending, &t)).unwrap();
    let expected = sheet.stats["Insight"] + sheet.skills.get("Alert").copied().unwrap_or(0);
    assert_eq!(resist as i32, expected, "Insight + Alert");
    assert!(
        q(&pending).successes <= resist as i32,
        "the fixture lets the target resist"
    );
    let resisted = a48_effect(&pending, vec![6; resist as usize]).unwrap();
    assert!(a52_flow(&resisted).completion.ambush.is_empty());
    let ambushed = a48_effect(&pending, vec![1; resist as usize]).unwrap();
    assert_eq!(a52_flow(&ambushed).completion.ambush[&a].target, t);
    let declare = |c: &Campaign, id: &str, target: &str| {
        let action = super::targeting_tests::attack(id, vec![target.into()], "Tackle");
        let n = rules::dice_count(c, &action, &catalog())?;
        battle::transition(
            c,
            &p(c, id).owner_id,
            &action,
            vec![6; n as usize],
            &catalog(),
        )
        .map(|v| v.0)
    };
    let surprise = declare(&ambushed, &a, &t).unwrap();
    assert!(a52_flow(&surprise).completion.ambush[&a].used);
    assert!(
        a52_evade(&surprise, &t).is_err(),
        "the target cannot Evade the surprise action"
    );
    assert!(
        declare(&ambushed, &t, &a).is_err(),
        "only the ambusher acts early"
    );
    let mut twice = surprise.clone();
    twice
        .battle
        .as_mut()
        .unwrap()
        .flow
        .as_mut()
        .unwrap()
        .queue
        .clear();
    assert!(declare(&twice, &a, &t).is_err(), "one surprise action");
    let mut started = surprise.clone();
    started
        .battle
        .as_mut()
        .unwrap()
        .flow
        .as_mut()
        .unwrap()
        .queue
        .clear();
    initiative_ops::start_turns(&mut started).unwrap();
    assert_eq!(
        p(&started, &a).actions,
        0,
        "pre-initiative actions are refunded"
    );
    assert!(a52_flow(&started).completion.ambush.is_empty());
}
#[test]
fn completion_a52_encore_repeats_the_previous_round_and_cannot_be_used_twice_in_a_row() {
    let (mut c, a, t) = setup("Encore");
    let sid = p(&c, &t).sheet_id.clone();
    c.sheets.get_mut(&sid).unwrap().moves.push("Tackle".into());
    let mut c = a51_attack(&c, &t, &a, "Tackle").unwrap();
    c.battle
        .as_mut()
        .unwrap()
        .flow
        .as_mut()
        .unwrap()
        .queue
        .clear();
    let mut c = round_end(&c);
    turn(&mut c, &a, "Encore");
    let c = support_cast(&c, &a, vec![t.clone()], "Encore");
    let now = c.battle.as_ref().unwrap().round;
    assert_eq!(a52_flow(&c).completion.encored[&t], now);
    assert!(
        a51_attack(&c, &t, &a, "Protect").is_err(),
        "only the repeated move is allowed"
    );
    let first = a51_attack(&c, &t, &a, "Tackle").unwrap();
    let mut again = first.clone();
    again
        .battle
        .as_mut()
        .unwrap()
        .flow
        .as_mut()
        .unwrap()
        .queue
        .clear();
    assert!(
        a51_attack(&again, &t, &a, "Tackle").is_err(),
        "the sequence is depleted"
    );
    let mut next = round_end(&again);
    turn(&mut next, &a, "Encore");
    let encore = super::targeting_tests::attack(&a, vec![t.clone()], "Encore");
    assert!(
        rules::dice_count(&next, &encore, &catalog()).is_err(),
        "not in consecutive rounds"
    );
}
#[test]
fn completion_a52_sucker_punch_and_thunderclap_only_react_to_damaging_moves() {
    for name in ["Sucker Punch", "Thunderclap"] {
        let (mut c, a, t) = setup(name);
        a52_tactics(&mut c);
        let sid = p(&c, &t).sheet_id.clone();
        c.sheets
            .get_mut(&sid)
            .unwrap()
            .moves
            .extend([name.to_string(), "Growl".into()]);
        assert!(
            a51_attack(&c, &a, &t, name).is_err(),
            "{name} is not an ordinary action"
        );
        let tackle = detection_attack(&c, &a, &t, "Tackle");
        assert!(
            a52_react(&tackle, &t, name, vec![a.clone()]).is_ok(),
            "{name}"
        );
        let growl = detection_attack(&c, &a, &t, "Growl");
        if a52_flow(&growl).window {
            assert!(
                a52_react(&growl, &t, name, vec![a.clone()]).is_err(),
                "{name} vs Support"
            );
        }
        let late = a52_special(
            &c,
            &p(&c, &t).owner_id,
            special::SpecialCommand::ReactionTiming {
                combatant_id: t.clone(),
                move_name: name.into(),
                late: true,
            },
        )
        .unwrap();
        let m = pokeverse_core::combat::field::move_data(
            &late,
            p(&late, &t),
            &catalog().find("moves", "Name", name).unwrap(),
        );
        assert_eq!(m["Attributes"]["LateReaction"], "1");
        assert!(m["Attributes"]["Reaction"].is_null());
        let m = pokeverse_core::combat::field::move_data(
            &c,
            p(&c, &t),
            &catalog().find("moves", "Name", name).unwrap(),
        );
        assert_eq!(m["Attributes"]["Reaction"], "6");
    }
}
#[test]
fn completion_a52_grapple_blocks_the_target_until_the_user_releases() {
    let (mut c, a, t) = setup("Grapple");
    a48_stats(&mut c, &t, &[("Strength", 3), ("Dexterity", 10)]);
    let pending = a48_pending(&c, &a, vec![t.clone()], "Grapple");
    let n = rules::dice_count(&pending, &cmd(&pending), &catalog()).unwrap();
    assert_eq!(n, 10, "the target's better of Strength and Dexterity");
    let resisted = a48_effect(&pending, vec![6; n as usize]).unwrap();
    assert!(!completion::blocked(&resisted, &t));
    let held = a48_effect(&pending, vec![1; n as usize]).unwrap();
    assert!(completion::blocked(&held, &t));
    assert!(
        a51_attack(&held, &a, &t, "Tackle").is_err(),
        "the user cannot act while Grappling"
    );
    assert!(a52_special(
        &held,
        "intruder",
        special::SpecialCommand::ReleaseGrapple {
            combatant_id: a.clone()
        }
    )
    .is_err());
    let released = a52_special(
        &held,
        &p(&c, &a).owner_id,
        special::SpecialCommand::ReleaseGrapple {
            combatant_id: a.clone(),
        },
    )
    .unwrap();
    assert!(!completion::blocked(&released, &t));
    assert!(a51_attack(&released, &a, &t, "Tackle").is_ok());
}
#[test]
fn completion_a52_double_team_minimize_and_chip_away_control_extra_evasions() {
    let (c, a, t) = setup("Double Team");
    let c = support_cast(&c, &a, vec![a.clone()], "Double Team");
    let incoming = detection_attack(&c, &t, &a, "Tackle");
    let mut spent = incoming.clone();
    spent
        .battle
        .as_mut()
        .unwrap()
        .flow
        .as_mut()
        .unwrap()
        .reacted
        .insert(a.clone());
    assert!(
        a52_evade(&spent, &a).is_ok(),
        "the once-per-turn slot no longer limits Evasion"
    );
    let round = c.battle.as_ref().unwrap().round;
    spent
        .battle
        .as_mut()
        .unwrap()
        .flow
        .as_mut()
        .unwrap()
        .completion
        .evasions
        .insert(a.clone(), (round, 5));
    assert!(a52_evade(&spent, &a).is_err(), "five per round");
    let (plain, a2, t2) = setup("Double Team");
    let mut plain = detection_attack(&plain, &t2, &a2, "Tackle");
    plain
        .battle
        .as_mut()
        .unwrap()
        .flow
        .as_mut()
        .unwrap()
        .reacted
        .insert(a2.clone());
    assert!(
        a52_evade(&plain, &a2).is_err(),
        "ordinary users keep one Evasion per turn"
    );

    let (c, a, t) = setup("Minimize");
    let before = completion::weight(&c, p(&c, &a), 10.0);
    let c = support_cast(&c, &a, vec![a.clone()], "Minimize");
    assert_eq!(completion::weight(&c, p(&c, &a), 10.0), before / 2.0);
    assert!(
        pokeverse_core::combat::compound::minimized(&c, &a, "Stomp")
            || !pokeverse_core::combat::compound::enabled(&c)
    );

    let (mut c, a, t2) = setup("Chip Away");
    turn(&mut c, &t2, "Double Team");
    let c = support_cast(&c, &t2, vec![t2.clone()], "Double Team");
    let marked = |c: &Campaign| {
        a52_flow(c)
            .special
            .effects
            .iter()
            .any(|e| e.target == t2 && e.slot == "evasion-actions")
    };
    assert!(marked(&c));
    let mut c = c;
    turn(&mut c, &a, "Chip Away");
    let done = resolve(&roll(
        &ordinary_accuracy(&c, &a, &t2, "Chip Away"),
        "gm",
        &damage_command(&ordinary_accuracy(&c, &a, &t2, "Chip Away")),
        6,
    ));
    assert!(!marked(&done));
    let _ = t;
}

fn a53_accuracy_dice(c: &Campaign, a: &str, t: &str, name: &str) -> u32 {
    let mut c = c.clone();
    turn(&mut c, a, name);
    rules::dice_count(
        &c,
        &super::targeting_tests::attack(a, vec![t.into()], name),
        &catalog(),
    )
    .unwrap()
}
fn a53_special(
    c: &Campaign,
    actor: &str,
    command: special::SpecialCommand,
    face: u8,
) -> Result<Campaign> {
    let action = Action::SpecialMove {
        command,
        reason: "Allied contribution".into(),
    };
    let n = rules::dice_count(c, &action, &catalog())?;
    battle::transition(c, actor, &action, vec![face; n as usize], &catalog()).map(|v| v.0)
}

#[test]
fn completion_a53_helping_hand_adds_two_accuracy_and_two_damage_dice_once() {
    let (mut c, a, t) = setup("Helping Hand");
    let ally = a49_second(&mut c, &a);
    let sid = p(&c, &ally).sheet_id.clone();
    c.sheets.get_mut(&sid).unwrap().moves.push("Tackle".into());
    let plain_accuracy = a53_accuracy_dice(&c, &ally, &t, "Tackle");
    let plain_damage = queued_damage_pool(&ordinary_accuracy(
        &{
            let mut c = c.clone();
            turn(&mut c, &ally, "Tackle");
            c
        },
        &ally,
        &t,
        "Tackle",
    ))
    .dice;
    let mut helped = support_cast(&c, &a, vec![ally.clone()], "Helping Hand");
    turn(&mut helped, &a, "Helping Hand");
    let helped = support_cast(&helped, &a, vec![ally.clone()], "Helping Hand");
    assert_eq!(
        a53_accuracy_dice(&helped, &ally, &t, "Tackle"),
        plain_accuracy + 2,
        "no stacking"
    );
    let mut attack = helped.clone();
    turn(&mut attack, &ally, "Tackle");
    let hit = ordinary_accuracy(&attack, &ally, &t, "Tackle");
    assert_eq!(queued_damage_pool(&hit).dice, plain_damage + 2);
    assert_eq!(
        a53_accuracy_dice(&hit, &ally, &t, "Tackle"),
        plain_accuracy,
        "Accuracy bonus spent"
    );
    let done = roll(&hit, "gm", &damage_command(&hit), 6);
    let mut again = done.clone();
    again
        .battle
        .as_mut()
        .unwrap()
        .flow
        .as_mut()
        .unwrap()
        .queue
        .clear();
    turn(&mut again, &ally, "Tackle");
    let hit = ordinary_accuracy(&again, &ally, &t, "Tackle");
    assert_eq!(
        queued_damage_pool(&hit).dice,
        plain_damage,
        "damage bonus spent"
    );
}
#[test]
fn completion_a53_help_another_adds_one_die_per_six_up_to_six_dice_and_three_helpers() {
    let (mut c, a, t) = setup("Tackle");
    let ally = a49_second(&mut c, &a);
    let sid = p(&c, &ally).sheet_id.clone();
    c.sheets.get_mut(&sid).unwrap().moves.push("Tackle".into());
    let plain = a53_accuracy_dice(&c, &ally, &t, "Tackle");
    let help = |c: &Campaign, helper: &str, face: u8| {
        a53_special(
            c,
            &p(c, helper).owner_id,
            special::SpecialCommand::HelpAnother {
                combatant_id: helper.into(),
                ally_id: ally.clone(),
                move_name: "Tackle".into(),
            },
            face,
        )
    };
    let missed = help(&c, &a, 5).unwrap();
    assert_eq!(
        a53_accuracy_dice(&missed, &ally, &t, "Tackle"),
        plain,
        "only sixes count"
    );
    assert_eq!(
        p(&missed, &a).actions,
        p(&c, &a).actions + 1,
        "helping costs an action"
    );
    let once = help(&c, &a, 6).unwrap();
    let pool = rules::dice_count(
        &c,
        &Action::SpecialMove {
            command: special::SpecialCommand::HelpAnother {
                combatant_id: a.clone(),
                ally_id: ally.clone(),
                move_name: "Tackle".into(),
            },
            reason: "x".into(),
        },
        &catalog(),
    )
    .unwrap();
    let gained = pool.min(6);
    assert_eq!(
        a53_accuracy_dice(&once, &ally, &t, "Tackle"),
        plain + gained
    );
    let twice = help(&once, &a, 6).unwrap();
    assert_eq!(
        a53_accuracy_dice(&twice, &ally, &t, "Tackle"),
        plain + 6,
        "at most six dice"
    );
    let thrice = help(&help(&missed, &a, 5).unwrap(), &a, 5).unwrap();
    assert!(help(&thrice, &a, 6).is_err(), "at most three helpers");
    assert!(help(&c, &t, 6).is_err(), "foes cannot help");
    assert!(
        a51_attack(&c, &a, &ally, "Help Another").is_err(),
        "not an ordinary cast"
    );
}
#[test]
fn completion_a53_beat_up_and_round_add_dice_for_joining_allies() {
    let (mut c, a, t) = setup("Beat Up");
    let ally = a49_second(&mut c, &a);
    let hit = ordinary_accuracy(&c, &a, &t, "Beat Up");
    let base = queued_damage_pool(&hit).dice;
    let join = |c: &Campaign, id: &str| {
        a53_special(
            c,
            &p(c, id).owner_id,
            special::SpecialCommand::JoinMove {
                combatant_id: id.into(),
                sequence: q(c).sequence,
            },
            6,
        )
    };
    let joined = join(&hit, &ally).unwrap();
    assert_eq!(queued_damage_pool(&joined).dice, base + 2);
    assert_eq!(p(&joined, &ally).actions, p(&hit, &ally).actions + 1);
    assert!(join(&joined, &ally).is_err(), "each ally joins once");
    assert!(join(&hit, &t).is_err(), "foes cannot join");

    let (mut c, a, t) = setup("Round");
    let ally = a49_second(&mut c, &a);
    let sid = p(&c, &ally).sheet_id.clone();
    c.sheets
        .get_mut(&sid)
        .unwrap()
        .moves
        .retain(|m| m != "Round");
    let hit = ordinary_accuracy(&c, &a, &t, "Round");
    let base = queued_damage_pool(&hit).dice;
    assert!(join(&hit, &ally).is_err(), "the ally must know Round");
    let mut hit = hit;
    hit.sheets.get_mut(&sid).unwrap().moves.push("Round".into());
    let joined = join(&hit, &ally).unwrap();
    assert_eq!(queued_damage_pool(&joined).dice, base + 3);
    let round = joined.battle.as_ref().unwrap().round;
    assert_eq!(
        a52_flow(&joined).completion.round_chorus[&ally],
        round,
        "the ally's Round also gains 3"
    );

    let (mut old, a, _t) = setup("Helping Hand");
    let ally = a49_second(&mut old, &a);
    old.battle
        .as_mut()
        .unwrap()
        .flow
        .as_mut()
        .unwrap()
        .completion
        .blocks
        .remove("MOVE-A53");
    let c = a48_pending(&old, &a, vec![ally], "Helping Hand");
    assert!(a48_effect(&c, vec![]).is_err());
}

fn a54_hit(c: &Campaign, a: &str, t: &str, name: &str) -> Campaign {
    let mut c = c.clone();
    turn(&mut c, a, name);
    let hit = ordinary_accuracy(&c, a, t, name);
    let done = roll(&hit, "gm", &damage_command(&hit), 6);
    if done
        .battle
        .as_ref()
        .unwrap()
        .flow
        .as_ref()
        .unwrap()
        .queue
        .is_empty()
    {
        done
    } else {
        resolve(&done)
    }
}

#[test]
fn completion_a54_future_sight_and_doom_desire_hit_when_next_round_starts() {
    for name in ["Future Sight", "Doom Desire"] {
        let (c, a, t) = setup(name);
        let cast = a54_hit(&c, &a, &t, name);
        assert_eq!(p(&cast, &t).hp, 100, "{name} deals nothing now");
        let pending = a52_flow(&cast).completion.delayed.clone();
        assert_eq!(pending.len(), 1);
        let amount = pending[0].damage;
        assert!(amount > 0);
        let mut next = round_end(&cast);
        pokeverse_core::combat::delayed_ops::start_turns(&mut next).unwrap();
        assert_eq!(p(&next, &t).hp, 100 - amount, "{name}");
        assert!(a52_flow(&next).completion.delayed.is_empty());
    }
    // A departed target's replacement takes the hit.
    let (mut c, a, t) = setup("Future Sight");
    let incoming = reserve(&mut c, &t);
    let cast = a54_hit(&c, &a, &t, "Future Sight");
    let amount = a52_flow(&cast).completion.delayed[0].damage;
    let swapped = spider_switch(&cast, &t, &incoming, false);
    let mut next = round_end(&swapped);
    pokeverse_core::combat::delayed_ops::start_turns(&mut next).unwrap();
    assert_eq!(p(&next, &t).hp, 100);
    assert_eq!(p(&next, &incoming).hp, 100 - amount);
}
#[test]
fn completion_a54_rage_and_destiny_bond_answer_damage_this_round() {
    let (c, a, t) = setup("Rage");
    let raged = a54_hit(&c, &a, &t, "Rage");
    let once = a54_hit(&raged, &t, &a, "Tackle");
    assert_eq!(stat(&once, &a, "Strength"), 1);
    let twice = a54_hit(&once, &t, &a, "Tackle");
    assert_eq!(stat(&twice, &a, "Strength"), 2);
    let later = round_end(&twice);
    let after = a54_hit(&later, &t, &a, "Tackle");
    assert_eq!(
        stat(&after, &a, "Strength"),
        2,
        "Rage lasts only for its round"
    );

    let (c, a, t) = setup("Destiny Bond");
    let mut bonded = support_cast(&c, &a, vec![a.clone()], "Destiny Bond");
    pm(&mut bonded, &a).hp = 1;
    let fainted = a54_hit(&bonded, &t, &a, "Tackle");
    assert_eq!(p(&fainted, &a).hp, 0);
    assert_eq!(p(&fainted, &t).hp, 0, "the attacker loses its remaining HP");
    let mut next = round_end(&bonded);
    turn(&mut next, &a, "Destiny Bond");
    let again = super::targeting_tests::attack(&a, vec![a.clone()], "Destiny Bond");
    assert!(
        rules::dice_count(&next, &again, &catalog()).is_err(),
        "not in consecutive rounds"
    );
}
#[test]
fn completion_a54_pursuit_and_glaive_rush_mark_their_targets() {
    let (mut c, a, t) = setup("Pursuit");
    let incoming = reserve(&mut c, &t);
    let hit = a54_hit(&c, &a, &t, "Pursuit");
    let hp = p(&hit, &t).hp;
    assert!(a52_flow(&hit).completion.pursued.contains_key(&t));
    let gone = spider_switch(&hit, &t, &incoming, false);
    assert_eq!(p(&gone, &t).hp, hp - 2, "recalled while pursued");
    assert!(!a52_flow(&gone).completion.pursued.contains_key(&t));

    let (c, a, t) = setup("Glaive Rush");
    let rushed = a54_hit(&c, &a, &t, "Glaive Rush");
    assert!(special::vulnerable(&rushed, &a, "Tackle"));
    let hit = a54_hit(&rushed, &t, &a, "Tackle");
    assert!(
        !special::vulnerable(&hit, &a, "Tackle"),
        "spent by the next damaging hit"
    );

    let (mut old, a, t) = setup("Rage");
    old.battle
        .as_mut()
        .unwrap()
        .flow
        .as_mut()
        .unwrap()
        .completion
        .blocks
        .remove("MOVE-A54");
    let c = pending(&old, &a, &t, "Rage");
    assert!(a48_effect(&c, vec![]).is_err());
}

#[test]
fn completion_a55_shell_trap_answers_only_a_landed_non_ranged_physical_hit() {
    let (mut c, a, t) = setup("Shell Trap");
    a52_tactics(&mut c);
    let sid = p(&c, &t).sheet_id.clone();
    c.sheets
        .get_mut(&sid)
        .unwrap()
        .moves
        .extend(["Water Gun".to_string(), "Tackle".into()]);
    assert!(
        a51_attack(&c, &a, &t, "Shell Trap").is_err(),
        "not an ordinary action"
    );
    let special = detection_attack(&c, &t, &a, "Water Gun");
    assert!(
        a52_react(&special, &a, "Shell Trap", vec![t.clone()]).is_err(),
        "Special attacks do not trigger it"
    );
    let tackle = detection_attack(&c, &t, &a, "Tackle");
    let trapped = a52_react(&tackle, &a, "Shell Trap", vec![t.clone()]).unwrap();
    let shell = a52_flow(&trapped)
        .queue
        .iter()
        .find(|q| q.move_name == "Shell Trap")
        .unwrap()
        .clone();
    assert!(shell.response_to.is_some());
    let mut c = trapped;
    let mut guard = 0;
    while a52_flow(&c)
        .queue
        .first()
        .is_some_and(|q| q.move_name != "Shell Trap")
    {
        if a52_flow(&c).window {
            c = pass(&c);
        } else if !q(&c).damage_done {
            c = roll(&c, "gm", &damage_command(&c), 6);
        } else {
            c = resolve(&c);
        }
        guard += 1;
        assert!(guard < 10);
    }
    while a52_flow(&c).window {
        c = pass(&c);
    }
    assert!(p(&c, &a).hp < 100, "Tackle hit the Shell Trap user");
    let before = p(&c, &t).hp;
    let c = roll(&c, "gm", &damage_command(&c), 6);
    assert!(p(&c, &t).hp < before, "the trap's damage is rolled");
}
#[test]
fn completion_a55_powder_charges_the_next_fire_move_its_power() {
    let (c, a, t) = setup("Powder");
    let c = support_cast(&c, &a, vec![t.clone()], "Powder");
    assert!(a52_flow(&c).completion.powdered.contains(&t));
    let sid = p(&c, &t).sheet_id.clone();
    let mut c = c;
    c.sheets.get_mut(&sid).unwrap().moves.push("Ember".into());
    let declared = a51_attack(&c, &t, &a, "Ember").unwrap();
    let power = catalog().find("moves", "Name", "Ember").unwrap()["Power"]
        .as_i64()
        .unwrap() as u32;
    assert_eq!(a52_flow(&declared).completion.powder_due[&t], power);
    assert!(
        !a52_flow(&declared).completion.powdered.contains(&t),
        "only the next Fire move"
    );
    let hp = p(&declared, &t).hp;
    let paid = a52_special(
        &declared,
        &p(&declared, &t).owner_id,
        special::SpecialCommand::ResolvePowder {
            combatant_id: t.clone(),
        },
    )
    .unwrap();
    assert_eq!(p(&paid, &t).hp, hp - power as i32);
    assert!(a52_flow(&paid).completion.powder_due.is_empty());
}
#[test]
fn completion_a55_curse_costs_half_hp_dice_and_removes_a_success() {
    let (c, a, t) = setup("Curse");
    let damage_to_a = |c: &Campaign| {
        let mut c = c.clone();
        let sid = p(&c, &t).sheet_id.clone();
        c.sheets.get_mut(&sid).unwrap().moves.push("Tackle".into());
        let hit = a50_hit(&c, &t, &a, "Tackle");
        let before = p(&hit, &a).hp;
        before - p(&roll(&hit, "gm", &damage_command(&hit), 6), &a).hp
    };
    let plain = damage_to_a(&c);
    let pending = a48_pending(&c, &a, vec![t.clone()], "Curse");
    assert_eq!(
        rules::dice_count(&pending, &cmd(&pending), &catalog()).unwrap(),
        50
    );
    let cursed = a48_effect(&pending, vec![6; 50]).unwrap();
    assert_eq!(p(&cursed, &a).hp, 50);
    assert_eq!(completion::accuracy_loss(&cursed, &t), 1);
    let mut later = round_end(&cursed);
    pm(&mut later, &a).hp = 100;
    assert_eq!(completion::accuracy_loss(&later, &t), 1, "the Curse lasts");
    assert_eq!(damage_to_a(&later), plain - 1, "one fewer damage success");
}
#[test]
fn completion_a55_flame_burst_splashes_up_to_two_other_foes() {
    let (mut c, a, t) = setup("Flame Burst");
    let other = a49_second(&mut c, &t);
    let hit = ordinary_accuracy(&c, &a, &t, "Flame Burst");
    let hit = roll(&hit, "gm", &damage_command(&hit), 6);
    let open = a52_flow(&hit).completion.open_options[&q(&hit).sequence].clone();
    assert_eq!(open, vec!["none".to_string(), other.clone()]);
    assert_eq!(
        rules::dice_count(&hit, &cmd(&hit), &catalog()).unwrap(),
        0,
        "no splash by default"
    );
    let chosen = a48_option(&hit, &p(&c, &a).owner_id, &other).unwrap();
    assert_eq!(
        rules::dice_count(&chosen, &cmd(&chosen), &catalog()).unwrap(),
        1
    );
    let done = a48_effect(&chosen, vec![6]).unwrap();
    assert_eq!(p(&done, &other).hp, 99);
    let missed = a48_effect(&chosen, vec![1]).unwrap();
    assert_eq!(p(&missed, &other).hp, 100);

    let (mut old, a, t) = setup("Powder");
    old.battle
        .as_mut()
        .unwrap()
        .flow
        .as_mut()
        .unwrap()
        .completion
        .blocks
        .remove("MOVE-A55");
    let c = a48_pending(&old, &a, vec![t], "Powder");
    assert!(a48_effect(&c, vec![]).is_err());
}

fn a56_rules(c: &Campaign, kind: &str) -> Vec<String> {
    a52_flow(c)
        .battlefield
        .rules
        .iter()
        .filter(|r| r.kind == kind)
        .map(|r| r.scope.clone())
        .collect()
}

#[test]
fn completion_a56_fire_and_water_pledge_affect_the_whole_battlefield() {
    let (c, a, t) = setup("Fire Pledge");
    let c = resolve(&pending(&c, &a, &t, "Fire Pledge"));
    assert_eq!(a56_rules(&c, "Fire Pledge"), vec!["all".to_string()]);
    let burns: Vec<_> = a52_flow(&c)
        .special
        .effects
        .iter()
        .filter(|e| e.name == "ongoing:Fire Pledge")
        .cloned()
        .collect();
    assert_eq!(burns.len(), 2, "both grounded combatants burn");
    let mine = burns.iter().find(|e| e.target == a).unwrap().clone();
    assert_eq!(completion::tick_dice(&c, &mine), Some(2));
    let mut burned = c.clone();
    completion::tick(&mut burned, &mine, &[6, 6], &catalog()).unwrap();
    assert_eq!(
        p(&burned, &a).hp,
        p(&c, &a).hp - 2,
        "Fire against Normal, defenses ignored"
    );

    let (c, a, t) = setup("Water Pledge");
    let ember = |c: &Campaign| {
        let mut c = c.clone();
        let sid = p(&c, &a).sheet_id.clone();
        c.sheets.get_mut(&sid).unwrap().moves.push("Ember".into());
        turn(&mut c, &a, "Ember");
        let hit = ordinary_accuracy(&c, &a, &t, "Ember");
        let hit = roll(&hit, "gm", &damage_command(&hit), 6);
        rules::dice_count(&hit, &cmd(&hit), &catalog()).unwrap()
    };
    let plain = ember(&c);
    let pledged = resolve(&pending(&c, &a, &t, "Water Pledge"));
    assert_eq!(ember(&pledged), plain + 2);
}
#[test]
fn completion_a56_grass_pledge_slows_targets_and_entrants() {
    let (mut c, a, t) = setup("Grass Pledge");
    c.battle
        .as_mut()
        .unwrap()
        .flow
        .as_mut()
        .unwrap()
        .entry_hazards = true;
    let incoming = reserve(&mut c, &t);
    let c = resolve(&pending(&c, &a, &t, "Grass Pledge"));
    assert_eq!(stat(&c, &t, "Dexterity"), -1);
    let side = p(&c, &a).side.clone();
    assert_eq!(
        a56_rules(&c, "Grass Pledge"),
        vec![format!("opponents-of:{side}")]
    );
    let entered = spider_switch(&c, &t, &incoming, false);
    assert_eq!(stat(&entered, &incoming, "Dexterity"), -1, "entry hazard");
}
#[test]
fn completion_a56_mist_and_lucky_chant_protect_the_users_side() {
    let (c, a, t) = setup("Mist");
    let mut misted = support_cast(&c, &a, vec![a.clone()], "Mist");
    pokeverse_core::combat::extra::change_stat(&mut misted, &t, &a, "Strength", -1).unwrap();
    assert_eq!(stat(&misted, &a, "Strength"), 0, "foes cannot lower it");
    pokeverse_core::combat::extra::change_stat(&mut misted, &a, &t, "Strength", -1).unwrap();
    assert_eq!(
        stat(&misted, &t, "Strength"),
        -1,
        "the other side is unprotected"
    );

    let (c, a, t) = setup("Lucky Chant");
    let plain = a53_accuracy_dice(&c, &a, &t, "Tackle");
    let chanted = support_cast(&c, &a, vec![a.clone()], "Lucky Chant");
    assert!(pokeverse_core::combat::field_ops::reroll(
        &chanted,
        p(&chanted, &a)
    ));
    assert!(!pokeverse_core::combat::field_ops::reroll(
        &chanted,
        p(&chanted, &t)
    ));
    assert_eq!(
        a53_accuracy_dice(&chanted, &a, &t, "Tackle"),
        plain + 1,
        "one reroll die"
    );
    let critical_pool = |c: &Campaign| {
        let mut hit = a50_hit(c, &t, &a, "Tackle");
        hit.battle.as_mut().unwrap().flow.as_mut().unwrap().queue[0].critical = true;
        queued_damage_pool(&hit).critical
    };
    assert!(critical_pool(&c) > 0);
    assert_eq!(
        critical_pool(&chanted),
        0,
        "no critical bonus dice against Lucky Chant targets"
    );
}
#[test]
fn completion_a56_lucky_chant_rerolls_one_failed_damage_die() {
    let (c, a, t) = setup("Lucky Chant");
    let chanted = support_cast(&c, &a, vec![a.clone()], "Lucky Chant");
    let plain = a50_hit(&c, &a, &t, "Tackle");
    let pending = a50_hit(&chanted, &a, &t, "Tackle");
    let action = damage_command(&pending);
    let base = rules::dice_count(&plain, &damage_command(&plain), &catalog()).unwrap();
    assert!(base >= 2);
    assert_eq!(
        rules::dice_count(&pending, &action, &catalog()).unwrap(),
        base + 1
    );
    let apply = |campaign: &Campaign, command: &Action, dice: Vec<u8>| {
        let target = p(campaign, &t).hp;
        let (after, _) = battle::transition(campaign, "gm", command, dice, &catalog()).unwrap();
        target - p(&after, &t).hp
    };
    let mut dice = vec![1; base as usize];
    dice[0] = 6;
    let normal_damage = apply(&plain, &damage_command(&plain), dice.clone());
    dice.push(6);
    assert_eq!(apply(&pending, &action, dice), normal_damage + 1);
    let successes = vec![6; base as usize];
    let mut all_successes = successes.clone();
    all_successes.push(6);
    assert_eq!(
        apply(&pending, &action, all_successes),
        apply(&plain, &damage_command(&plain), successes)
    );
}
#[test]
fn completion_a56_lucky_chant_uses_six_as_the_chance_die_threshold() {
    let (c, a, t) = setup("Lucky Chant");
    let c = support_cast(&c, &a, vec![a.clone()], "Lucky Chant");
    let pending = a50_hit(&c, &a, &t, "Thunder Shock");
    let pending = roll(&pending, "gm", &damage_command(&pending), 1);
    let action = cmd(&pending);
    let count = rules::dice_count(&pending, &action, &catalog()).unwrap();
    assert_eq!(count, 2);
    let resolve = |reroll| {
        let (after, _) =
            battle::transition(&pending, "gm", &action, vec![5, reroll], &catalog()).unwrap();
        p(&after, &t)
            .runtime
            .statuses
            .iter()
            .any(|status| status.kind == "Paralysis")
    };
    assert!(!resolve(5));
    assert!(resolve(6));
}
#[test]
fn completion_a56_court_change_swaps_side_effects_and_hazards() {
    let (mut c, a, t) = setup("Court Change");
    let (mine, theirs) = (p(&c, &a).side.clone(), p(&c, &t).side.clone());
    saved_field_rule(
        &mut c,
        "Reflect",
        &format!("field-user:{a}"),
        &format!("side:{mine}"),
        Some(3),
        1,
    );
    saved_field_rule(
        &mut c,
        "Spikes",
        &format!("hazard:{t}"),
        &format!("opponents-of:{theirs}"),
        None,
        0,
    );
    saved_field_rule(
        &mut c,
        "Gravity",
        &format!("field-user:{t}"),
        "all",
        Some(2),
        0,
    );
    let c = support_cast(&c, &a, vec![], "Court Change");
    assert_eq!(a56_rules(&c, "Reflect"), vec![format!("side:{theirs}")]);
    assert_eq!(
        a56_rules(&c, "Spikes"),
        vec![format!("opponents-of:{mine}")]
    );
    assert_eq!(a56_rules(&c, "Gravity"), vec!["all".to_string()]);

    let (mut old, a, t) = setup("Mist");
    old.battle
        .as_mut()
        .unwrap()
        .flow
        .as_mut()
        .unwrap()
        .completion
        .blocks
        .remove("MOVE-A56");
    let _ = t;
    let c = a48_pending(&old, &a, vec![a.clone()], "Mist");
    assert!(a48_effect(&c, vec![]).is_err());
}

/// Equip `items` (combatant, item) and initialize battle item units once.
fn a57_items(c: &mut Campaign, items: &[(&str, &str)]) {
    for (id, name) in items {
        let sid = p(c, id).sheet_id.clone();
        c.sheets
            .get_mut(&sid)
            .unwrap()
            .inventory
            .insert((*name).into(), 1);
        let equipped = pokeverse_core::combat::items::equip(
            &c.sheets[&sid],
            name,
            &format!("unit-{id}-{name}"),
            &catalog(),
        )
        .unwrap();
        c.sheets.insert(sid, equipped);
    }
    c.battle
        .as_mut()
        .unwrap()
        .flow
        .as_mut()
        .unwrap()
        .items
        .enabled = true;
    pokeverse_core::combat::items::initialize(c, &catalog()).unwrap();
}
fn a57_held(c: &Campaign, id: &str) -> Vec<String> {
    pokeverse_core::combat::items::held(c, id)
        .into_iter()
        .map(|u| u.name)
        .collect()
}

#[test]
fn completion_a57_thief_trick_and_bestow_move_held_items() {
    let (mut c, a, t) = setup("Thief");
    a57_items(&mut c, &[(&t, "Leftovers")]);
    let done = a54_hit(&c, &a, &t, "Thief");
    assert_eq!(a57_held(&done, &a), vec!["Leftovers"]);
    assert!(a57_held(&done, &t).is_empty());
    let mut sticky = c.clone();
    pm(&mut sticky, &t).selected_ability = "Sticky Hold".into();
    let kept = a54_hit(&sticky, &a, &t, "Thief");
    assert_eq!(a57_held(&kept, &t), vec!["Leftovers"], "Sticky Hold");

    let (mut c, a, t) = setup("Covet");
    a57_items(&mut c, &[(&a, "Life Orb"), (&t, "Leftovers")]);
    let done = a54_hit(&c, &a, &t, "Covet");
    assert_eq!(
        a57_held(&done, &t),
        vec!["Leftovers"],
        "a full hand cannot steal"
    );

    for name in ["Trick", "Switcheroo"] {
        let (mut c, a, t) = setup(name);
        a57_items(&mut c, &[(&a, "Life Orb"), (&t, "Leftovers")]);
        let done = support_cast(&c, &a, vec![t.clone()], name);
        assert_eq!(a57_held(&done, &a), vec!["Leftovers"], "{name}");
        assert_eq!(a57_held(&done, &t), vec!["Life Orb"], "{name}");
    }
    let (mut c, a, t) = setup("Bestow");
    assert!(a51_attack(&c, &a, &t, "Bestow").is_err(), "nothing to give");
    a57_items(&mut c, &[(&a, "Life Orb")]);
    let done = support_cast(&c, &a, vec![t.clone()], "Bestow");
    assert_eq!(a57_held(&done, &t), vec!["Life Orb"]);
    assert!(a57_held(&done, &a).is_empty());
}
#[test]
fn completion_a57_knock_off_incinerate_corrosive_gas_and_embargo_remove_items() {
    let (mut c, a, t) = setup("Knock Off");
    let plain = queued_damage_pool(&ordinary_accuracy(&c, &a, &t, "Knock Off")).dice;
    a57_items(&mut c, &[(&t, "Leftovers")]);
    assert_eq!(
        queued_damage_pool(&ordinary_accuracy(&c, &a, &t, "Knock Off")).dice,
        plain + 2
    );
    let done = a54_hit(&c, &a, &t, "Knock Off");
    assert!(a57_held(&done, &t).is_empty());
    let unit = pokeverse_core::combat::items::state(&done)
        .units
        .values()
        .find(|u| u.unit.name == "Leftovers")
        .unwrap()
        .state
        .clone();
    assert_eq!(unit, "ground", "recoverable after battle");

    let (mut c, a, t) = setup("Incinerate");
    a57_items(&mut c, &[(&t, "Leftovers")]);
    let done = a54_hit(&c, &a, &t, "Incinerate");
    let unit = pokeverse_core::combat::items::state(&done)
        .units
        .values()
        .find(|u| u.unit.name == "Leftovers")
        .unwrap()
        .state
        .clone();
    assert_eq!(unit, "consumed", "destroyed");

    for name in ["Corrosive Gas", "Embargo"] {
        let (mut c, a, t) = setup(name);
        a57_items(&mut c, &[(&t, "Leftovers")]);
        let done = support_cast(&c, &a, vec![t.clone()], name);
        assert!(a57_held(&done, &t).is_empty(), "{name}");
        assert_eq!(
            pokeverse_core::combat::item_ops::embargoed(&done, &t),
            name == "Embargo"
        );
    }
}
#[test]
fn completion_a57_berry_moves_eat_share_or_waste_berries() {
    for name in ["Bug Bite", "Pluck"] {
        let (mut c, a, t) = setup(name);
        let plain = queued_damage_pool(&ordinary_accuracy(&c, &a, &t, name)).dice;
        a57_items(&mut c, &[(&t, "Oran Berry")]);
        let bonus = queued_damage_pool(&ordinary_accuracy(&c, &a, &t, name)).dice - plain;
        assert_eq!(bonus, u32::from(name == "Pluck"), "{name}");
        pm(&mut c, &a).hp = 50;
        let done = a54_hit(&c, &a, &t, name);
        assert!(a57_held(&done, &t).is_empty(), "{name}");
        assert_eq!(p(&done, &a).hp, 51, "{name}: the user gains the Oran Berry");
    }
    let (mut c, a, _t) = setup("Stuff Cheeks");
    a57_items(&mut c, &[(&a, "Oran Berry")]);
    pm(&mut c, &a).hp = 50;
    let done = support_cast(&c, &a, vec![a.clone()], "Stuff Cheeks");
    assert_eq!(p(&done, &a).hp, 51);
    assert_eq!(
        a57_held(&done, &a),
        vec!["Oran Berry"],
        "the berry can still be used"
    );
    assert_eq!(stat(&done, &a, "Defense"), 2);

    let (mut c, a, t) = setup("Teatime");
    a57_items(&mut c, &[(&t, "Oran Berry")]);
    let target_sheet = p(&c, &t).sheet_id.clone();
    let mut trainer = c.sheets[&target_sheet].clone();
    trainer.id = "teatime-trainer".into();
    trainer.kind = "trainer".into();
    trainer.held_items = None;
    trainer.inventory = [("Oran Berry".into(), 3), ("Potion".into(), 2)].into();
    c.sheets.get_mut(&target_sheet).unwrap().trainer_id = Some(trainer.id.clone());
    c.sheets.insert(trainer.id.clone(), trainer);
    pm(&mut c, &t).hp = 50;
    let done = support_cast(&c, &a, vec![t.clone()], "Teatime");
    assert!(a57_held(&done, &t).is_empty());
    assert_eq!(p(&done, &t).hp, 50, "eaten without effect");
    assert_eq!(
        done.sheets["teatime-trainer"].inventory,
        [("Potion".into(), 2)].into()
    );

    let (mut old, a, t) = setup("Thief");
    old.battle
        .as_mut()
        .unwrap()
        .flow
        .as_mut()
        .unwrap()
        .completion
        .blocks
        .remove("MOVE-A57");
    let c = pending(&old, &a, &t, "Thief");
    assert!(a48_effect(&c, vec![]).is_err());
}

fn a58_environment(c: &Campaign, sources: &[&str]) -> Campaign {
    let action = Action::CompoundMove {
        command: pokeverse_core::combat::compound::CompoundCommand::Environment {
            sources: sources.iter().map(|s| s.to_string()).collect(),
        },
        reason: "GM records the surroundings".into(),
    };
    battle::transition(c, "gm", &action, vec![], &catalog())
        .unwrap()
        .0
}
fn a58_trainer(c: &mut Campaign, pokemon: &str, rank: &str) -> String {
    let sid = p(c, pokemon).sheet_id.clone();
    let mut trainer = c.sheets[&sid].clone();
    trainer.id = id();
    trainer.kind = "trainer".into();
    trainer.rank = rank.into();
    trainer.name = format!("Trainer of {pokemon}");
    let tid = trainer.id.clone();
    c.sheets.insert(tid.clone(), trainer);
    c.sheets.get_mut(&sid).unwrap().trainer_id = Some(tid.clone());
    tid
}

#[test]
fn completion_a58_memento_faints_the_user_and_its_reductions_survive_switching() {
    let (mut c, a, t) = setup("Memento");
    let incoming = reserve(&mut c, &t);
    let c = support_cast(&c, &a, vec![t.clone()], "Memento");
    assert_eq!(p(&c, &a).hp, 0);
    for key in [
        "Strength",
        "Dexterity",
        "Special",
        "Defense",
        "SpecialDefense",
    ] {
        assert_eq!(stat(&c, &t, key), -2, "{key}");
    }
    let away = spider_switch(&c, &t, &incoming, false);
    let back = spider_switch(&away, &incoming, &t, false);
    assert_eq!(stat(&back, &t, "Strength"), -2, "persists across switching");
    assert_eq!(a48_sheet(&back, &t, "Strength"), 2);

    let (c, a, t) = setup("Memento");
    let action = super::targeting_tests::attack(&a, vec![t.clone()], "Memento");
    let missed = roll(&c, &p(&c, &a).owner_id, &action, 1);
    assert_eq!(p(&missed, &a).hp, 0, "the user faints even on a miss");
}
#[test]
fn completion_a58_springtide_storm_and_synchronoise_use_saved_choices() {
    let (c, a, t) = setup("Springtide Storm");
    let hit = roll(
        &ordinary_accuracy(&c, &a, &t, "Springtide Storm"),
        "gm",
        &damage_command(&ordinary_accuracy(&c, &a, &t, "Springtide Storm")),
        6,
    );
    assert_eq!(rules::dice_count(&hit, &cmd(&hit), &catalog()).unwrap(), 3);
    assert!(
        a48_effect(&hit, vec![6, 1, 1]).is_err(),
        "a choice is required"
    );
    let owner = p(&c, &a).owner_id.clone();
    let raise = a48_effect(
        &a48_option(&hit, &owner, "Raise the user").unwrap(),
        vec![6, 1, 1],
    )
    .unwrap();
    assert_eq!(stat(&raise, &a, "Dexterity"), 1);
    assert_eq!(stat(&raise, &t, "Defense"), 0);
    let lower = a48_effect(
        &a48_option(&hit, &owner, "Lower the targets").unwrap(),
        vec![6, 1, 1],
    )
    .unwrap();
    assert_eq!(stat(&lower, &t, "Defense"), -2);
    assert_eq!(stat(&lower, &t, "SpecialDefense"), -2);
    let nothing = a48_effect(
        &a48_option(&hit, &owner, "Raise the user").unwrap(),
        vec![5, 5, 5],
    )
    .unwrap();
    assert_eq!(stat(&nothing, &a, "Dexterity"), 0, "needs a six");

    let (c, a, t) = setup("Synchronoise");
    let hit = ordinary_accuracy(&c, &a, &t, "Synchronoise");
    assert!(a50_pool(&hit).is_err(), "the type must be chosen");
    let owner = p(&c, &a).owner_id.clone();
    assert!(
        !a50_pool(&a48_option(&hit, &owner, "Bug").unwrap())
            .unwrap()
            .immune,
        "Shuckle is Bug"
    );
    assert!(
        a50_pool(&a48_option(&hit, &owner, "Fire").unwrap())
            .unwrap()
            .immune
    );
}
#[test]
fn completion_a58_nature_power_and_camouflage_follow_the_surroundings() {
    let (mut c, a, t) = setup("Nature Power");
    c.battle
        .as_mut()
        .unwrap()
        .flow
        .as_mut()
        .unwrap()
        .compound
        .enabled = true;
    let hit = ordinary_accuracy(&c, &a, &t, "Nature Power");
    assert!(a50_pool(&hit).is_err(), "surroundings must be recorded");
    let lake = a58_environment(&c, &["Lake/River/Sea"]);
    let hit = ordinary_accuracy(&lake, &a, &t, "Nature Power");
    assert!(a50_pool(&hit).is_ok());
    let m = pokeverse_core::combat::field::move_data(
        &hit,
        p(&hit, &a),
        &catalog().find("moves", "Name", "Nature Power").unwrap(),
    );
    assert_eq!(m["Type"], "Water");
    let city = a58_environment(&c, &["City/Building"]);
    let hit = ordinary_accuracy(&city, &a, &t, "Nature Power");
    assert!(a50_pool(&hit).is_err(), "Electric or Steel must be chosen");
    let steel = a48_option(&hit, &p(&c, &a).owner_id, "Steel").unwrap();
    let m = pokeverse_core::combat::field::move_data(
        &steel,
        p(&steel, &a),
        &catalog().find("moves", "Name", "Nature Power").unwrap(),
    );
    assert_eq!(m["Type"], "Steel");

    let (mut c, a, _t) = setup("Camouflage");
    c.battle
        .as_mut()
        .unwrap()
        .flow
        .as_mut()
        .unwrap()
        .compound
        .enabled = true;
    let pending_cast = a48_pending(&c, &a, vec![a.clone()], "Camouflage");
    assert!(
        a48_effect(&pending_cast, vec![]).is_err(),
        "no surroundings"
    );
    let forest = a58_environment(&c, &["Forest/Jungle"]);
    let pending_cast = a48_pending(&forest, &a, vec![a.clone()], "Camouflage");
    let chosen = a48_option(&pending_cast, &p(&c, &a).owner_id, "Poison").unwrap();
    let done = a48_effect(&chosen, vec![]).unwrap();
    assert_eq!(a49_types(&done, &a), vec!["Poison"]);
}
#[test]
fn completion_a58_pay_day_and_make_it_rain_report_money_at_battle_end() {
    let (mut c, a, t) = setup("Pay Day");
    let mine = a58_trainer(&mut c, &a, "Advanced");
    let theirs = a58_trainer(&mut c, &t, "Rookie");
    let paid = a54_hit(&c, &a, &t, "Pay Day");
    let money = &a52_flow(&paid).completion.money;
    assert_eq!(money.len(), 1);
    assert_eq!(
        (money[0].trainer_sheet.as_str(), money[0].amount),
        (mine.as_str(), 500)
    );
    let mut rain = paid.clone();
    let sid = p(&rain, &a).sheet_id.clone();
    rain.sheets
        .get_mut(&sid)
        .unwrap()
        .moves
        .push("Make It Rain".into());
    let rain = a54_hit(&rain, &a, &t, "Make It Rain");
    let money = &a52_flow(&rain).completion.money;
    assert!(money
        .iter()
        .any(|m| m.trainer_sheet == theirs && m.amount == 100));
    assert_eq!(stat(&rain, &a, "Special"), -2);
    let mut ended = rain.clone();
    ended
        .battle
        .as_mut()
        .unwrap()
        .flow
        .as_mut()
        .unwrap()
        .queue
        .clear();
    let (_, log) =
        battle::transition(&ended, "gm", &Action::EndBattle, vec![], &catalog()).unwrap();
    assert!(log.contains("Money from Pay Day/Make It Rain"), "{log}");
    assert!(
        log.contains("1000"),
        "500 from Pay Day plus 500 from Make It Rain: {log}"
    );

    let (mut old, a, t) = setup("Memento");
    old.battle
        .as_mut()
        .unwrap()
        .flow
        .as_mut()
        .unwrap()
        .completion
        .blocks
        .remove("MOVE-A58");
    let c = a48_pending(&old, &a, vec![t], "Memento");
    assert!(a48_effect(&c, vec![]).is_err());
}
#[test]
fn completion_a58_ending_a_battle_with_stat_changes_does_not_crash() {
    let (mut c, a, _t) = setup("Tackle");
    pokeverse_core::combat::extra::change_stat(&mut c, &a, &a, "Special", -2).unwrap();
    assert!(battle::transition(&c, "gm", &Action::EndBattle, vec![], &catalog()).is_ok());
}

fn a59_copy(
    c: &Campaign,
    a: &str,
    origin: &str,
    source: &str,
    template: &str,
    targets: Vec<String>,
) -> Result<Campaign> {
    let action = Action::SpecialMove {
        command: special::SpecialCommand::CastCopy {
            combatant_id: a.into(),
            origin: origin.into(),
            source_id: source.into(),
            template: template.into(),
            target_ids: targets,
        },
        reason: "Copy move".into(),
    };
    let n = rules::dice_count(c, &action, &catalog())?;
    battle::transition(
        c,
        &p(c, a).owner_id,
        &action,
        vec![6; n as usize],
        &catalog(),
    )
    .map(|v| v.0)
}
/// `t` performs Tackle on `a`, then it is `a`'s turn with `origin` learned.
fn a59_after_tackle(name: &str) -> (Campaign, String, String) {
    a59_after(name, "Tackle")
}
/// `t` performs `used` on `a`, then it is `a`'s turn with `name` learned.
fn a59_after(name: &str, used: &str) -> (Campaign, String, String) {
    let (c, a, t) = setup(name);
    let mut c = a51_attack(&c, &t, &a, used).unwrap();
    c.battle
        .as_mut()
        .unwrap()
        .flow
        .as_mut()
        .unwrap()
        .queue
        .clear();
    turn(&mut c, &a, name);
    let sid = p(&c, &a).sheet_id.clone();
    let mut seen = std::collections::BTreeSet::new();
    c.sheets
        .get_mut(&sid)
        .unwrap()
        .moves
        .retain(|m| seen.insert(m.clone()));
    (c, a, t)
}

#[test]
fn completion_a59_copycat_mirror_move_and_instruct_cast_the_targets_last_move() {
    for origin in ["Copycat", "Mirror Move", "Instruct"] {
        let (c, a, t) = a59_after_tackle(origin);
        assert!(
            a51_attack(&c, &a, &t, origin).is_err(),
            "{origin} uses the copy control"
        );
        assert!(
            a59_copy(&c, &a, origin, &t, "Growl", vec![t.clone()]).is_err(),
            "only the last move"
        );
        let copied = a59_copy(&c, &a, origin, &t, "Tackle", vec![t.clone()]).unwrap();
        let q = q(&copied);
        assert_eq!(
            (q.actor_id.as_str(), q.move_name.as_str()),
            (a.as_str(), "Tackle"),
            "{origin}"
        );
        assert_eq!(
            p(&copied, &a).used_moves.last().map(String::as_str),
            Some(origin)
        );
    }
}
#[test]
fn completion_a59_assist_copies_an_allys_move_and_refuses_unique_moves() {
    let (mut c, a, t) = setup("Assist");
    let ally = a49_second(&mut c, &a);
    let sid = p(&c, &ally).sheet_id.clone();
    c.sheets
        .get_mut(&sid)
        .unwrap()
        .moves
        .extend(["Ember".to_string(), "Judgment".into()]);
    turn(&mut c, &a, "Assist");
    let copied = a59_copy(&c, &a, "Assist", &ally, "Ember", vec![t.clone()]).unwrap();
    assert_eq!(q(&copied).move_name, "Ember");
    assert!(
        a59_copy(&c, &a, "Assist", &ally, "Judgment", vec![t.clone()]).is_err(),
        "Unique"
    );
    assert!(
        a59_copy(&c, &a, "Assist", &ally, "Hyper Beam", vec![t.clone()]).is_err(),
        "unknown to the party"
    );
}
#[test]
fn completion_a59_me_first_copies_the_incoming_damaging_move_as_a_reaction() {
    let (mut c, a, t) = setup("Me First");
    a52_tactics(&mut c);
    let sid = p(&c, &t).sheet_id.clone();
    c.sheets.get_mut(&sid).unwrap().moves.push("Growl".into());
    let incoming = detection_attack(&c, &t, &a, "Tackle");
    let copied = a59_copy(&incoming, &a, "Me First", &t, "Tackle", vec![t.clone()]).unwrap();
    assert_eq!(q(&copied).move_name, "Tackle");
    assert_eq!(q(&copied).actor_id, a, "the reaction resolves first");
    let support = detection_attack(&c, &t, &a, "Growl");
    if a52_flow(&support).window {
        assert!(a59_copy(&support, &a, "Me First", &t, "Growl", vec![t.clone()]).is_err());
    }
}
#[test]
fn completion_a59_mimic_and_sketch_replace_themselves() {
    let (c, a, t) = a59_after("Mimic", "Ember");
    let mimicked = support_cast(&c, &a, vec![t.clone()], "Mimic");
    let moves = rules::effective_sheet(&mimicked, p(&mimicked, &a))
        .unwrap()
        .moves;
    assert!(moves.contains(&"Ember".to_string()) && !moves.contains(&"Mimic".to_string()));
    assert!(
        mimicked.sheets[&p(&mimicked, &a).sheet_id]
            .moves
            .contains(&"Mimic".to_string()),
        "the sheet is unchanged"
    );

    let (c, a, t) = a59_after("Sketch", "Ember");
    let sketched = support_cast(&c, &a, vec![t.clone()], "Sketch");
    let sheet = &sketched.sheets[&p(&sketched, &a).sheet_id];
    assert!(
        sheet.moves.contains(&"Ember".to_string()) && !sheet.moves.contains(&"Sketch".to_string()),
        "permanent"
    );

    let (mut old, a, t) = a59_after_tackle("Mimic");
    old.battle
        .as_mut()
        .unwrap()
        .flow
        .as_mut()
        .unwrap()
        .completion
        .blocks
        .remove("MOVE-A59");
    let c = a48_pending(&old, &a, vec![t], "Mimic");
    assert!(a48_effect(&c, vec![]).is_err());
}
