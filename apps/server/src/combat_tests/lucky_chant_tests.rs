//! Gap 5B regressions for behavior already supported before the 5C fixes.
//! Missing-path expected outcomes are recorded in docs/LUCKY-CHANT-5B-REGRESSIONS.json.
use super::*;

#[test]
fn completion_a56_lucky_chant_damage_failure_matrix_through_public_actions() {
    let (c, a, t) = setup("Lucky Chant");
    let protected = support_cast(&c, &a, vec![a.clone()], "Lucky Chant");
    let plain = a50_hit(&c, &a, &t, "Tackle");
    let protected = a50_hit(&protected, &a, &t, "Tackle");
    let action = damage_command(&protected);
    let n = rules::dice_count(&plain, &damage_command(&plain), &catalog()).unwrap() as usize;
    assert!(n >= 3);
    assert_eq!(
        rules::dice_count(&protected, &action, &catalog()).unwrap(),
        n as u32 + 1
    );
    assert_eq!(
        pokeverse_core::combat::preview(&protected, &action, &catalog())
            .unwrap()
            .dice,
        n as u32 + 1
    );
    let loss = |campaign: &Campaign, faces: Vec<u8>| {
        let after =
            battle::transition(campaign, "gm", &damage_command(campaign), faces, &catalog())
                .unwrap()
                .0;
        p(campaign, &t).hp - p(&after, &t).hp
    };
    for (label, failures, replacement, expected_gain) in [
        ("all successes discard even a failed replacement", 0, 1, 0),
        ("one failure replaced", 1, 6, 1),
        ("several failures recover only one", 2, 6, 1),
        ("failed replacement recovers none", 1, 2, 0),
        ("five succeeds in ordinary damage", 1, 5, 1),
    ] {
        let mut faces = vec![4; n];
        faces[..failures].fill(1);
        let control = loss(&plain, faces.clone());
        faces.push(replacement);
        assert_eq!(loss(&protected, faces), control + expected_gain, "{label}");
    }
    let enemy_plain = a50_hit(&c, &t, &a, "Tackle");
    let enemy_protected = a50_hit(
        &support_cast(&c, &a, vec![a.clone()], "Lucky Chant"),
        &t,
        &a,
        "Tackle",
    );
    assert_eq!(
        rules::dice_count(&enemy_plain, &damage_command(&enemy_plain), &catalog()).unwrap(),
        rules::dice_count(
            &enemy_protected,
            &damage_command(&enemy_protected),
            &catalog()
        )
        .unwrap(),
        "protecting the defender does not reroll the attacker's damage"
    );
}

#[test]
fn completion_a56_lucky_chant_chance_failure_matrix_through_public_actions() {
    let (c, a, t) = setup("Lucky Chant");
    let protected = support_cast(&c, &a, vec![a.clone()], "Lucky Chant");
    let prepare = |input: &Campaign| {
        let pending = a50_hit(input, &a, &t, "Spark");
        roll(&pending, "gm", &damage_command(&pending), 1)
    };
    let plain = prepare(&c);
    let protected = prepare(&protected);
    let n = rules::dice_count(&plain, &cmd(&plain), &catalog()).unwrap() as usize;
    assert_eq!(n, 3);
    assert_eq!(
        rules::dice_count(&protected, &cmd(&protected), &catalog()).unwrap(),
        4
    );
    let paralyzed = |input: &Campaign, faces: Vec<u8>| {
        let after = battle::transition(input, "gm", &cmd(input), faces, &catalog())
            .unwrap()
            .0;
        p(&after, &t)
            .runtime
            .statuses
            .iter()
            .any(|s| s.kind == "Paralysis")
    };
    for (faces, replacement, expected) in [
        ([6, 6, 6], 1, true),
        ([5, 6, 6], 6, true),
        ([5, 5, 5], 6, true),
        ([5, 5, 5], 5, false),
        ([1, 2, 3], 1, false),
    ] {
        assert_eq!(
            paralyzed(&plain, faces.to_vec()),
            faces.contains(&6),
            "unprotected control"
        );
        let mut physical = faces.to_vec();
        physical.push(replacement);
        assert_eq!(
            paralyzed(&protected, physical),
            expected,
            "faces {faces:?}, replacement {replacement}"
        );
    }
}

#[test]
fn completion_a56_lucky_chant_and_spent_chance_reserve_one_accuracy_replacement() {
    let (c, a, t) = setup("Lucky Chant");
    let base = a53_accuracy_dice(&c, &a, &t, "Tackle");
    let mut protected = support_cast(&c, &a, vec![a.clone()], "Lucky Chant");
    let round = protected.battle.as_ref().unwrap().round;
    pm(&mut protected, &a).runtime.chance_round = round;
    pm(&mut protected, &a).runtime.chance_cancelled = false;
    assert_eq!(
        a53_accuracy_dice(&protected, &a, &t, "Tackle"),
        base + 1,
        "Chance and Lucky Chant share one replacement"
    );
    let mut chance_only = c.clone();
    pm(&mut chance_only, &a).runtime.chance_round = round;
    pm(&mut chance_only, &a).runtime.chance_cancelled = false;
    assert_eq!(a53_accuracy_dice(&chance_only, &a, &t, "Tackle"), base + 1);
}

#[test]
fn completion_a56_lucky_chant_zero_effect_dice_do_not_create_a_roll() {
    let (c, a, _) = setup("Lucky Chant");
    let mut protected = support_cast(&c, &a, vec![a.clone()], "Lucky Chant");
    turn(&mut protected, &a, "Splash");
    let pending = a48_pending(&protected, &a, vec![a.clone()], "Splash");
    assert_eq!(
        rules::dice_count(&pending, &cmd(&pending), &catalog()).unwrap(),
        0
    );
    assert!(battle::transition(&pending, "gm", &cmd(&pending), vec![], &catalog()).is_ok());
    assert!(
        battle::transition(&pending, "gm", &cmd(&pending), vec![6], &catalog()).is_err(),
        "no nonexistent failed face can consume a replacement"
    );
}

fn chant(c: &Campaign, id: &str) -> Campaign {
    let mut c = c.clone();
    turn(&mut c, id, "Lucky Chant");
    support_cast(&c, id, vec![id.into()], "Lucky Chant")
}
fn flow_mut_test(c: &mut Campaign) -> &mut pokeverse_core::combat::TurnFlow {
    c.battle.as_mut().unwrap().flow.as_mut().unwrap()
}

#[test]
fn completion_a56_all_rolls_help_another_checks_the_helper_not_the_ally() {
    let (mut c, a, t) = setup("Lucky Chant");
    let ally = a49_second(&mut c, &a);
    let sid = p(&c, &ally).sheet_id.clone();
    c.sheets.get_mut(&sid).unwrap().moves.push("Tackle".into());
    let action = Action::SpecialMove {
        command: special::SpecialCommand::HelpAnother {
            combatant_id: a.clone(),
            ally_id: ally.clone(),
            move_name: "Tackle".into(),
        },
        reason: "Independent helper Chance roll".into(),
    };
    let base = rules::dice_count(&c, &action, &catalog()).unwrap();
    let mut protected = chant(&c, &a);
    turn(&mut protected, &a, "Tackle");
    assert_eq!(
        rules::dice_count(&protected, &action, &catalog()).unwrap(),
        base + 1
    );
    let mut faces = vec![5; base as usize];
    faces.push(6);
    let (done, log) = battle::transition(&protected, "gm", &action, faces, &catalog()).unwrap();
    assert_eq!(
        a53_accuracy_dice(&done, &ally, &t, "Tackle"),
        a53_accuracy_dice(&c, &ally, &t, "Tackle") + 1
    );
    assert!(log.contains("effective dice"));
    let mut ally_only = chant(&c, &ally);
    turn(&mut ally_only, &a, "Tackle");
    assert_eq!(
        rules::dice_count(&ally_only, &action, &catalog()).unwrap(),
        base
    );
}

#[test]
fn completion_a56_all_rolls_compound_and_completion_chance_pools_are_independent() {
    let (mut c, a, t) = setup("Lucky Chant");
    flow_mut_test(&mut c).compound.enabled = true;
    let protected = chant(&c, &a);
    for (name, replacements) in [
        ("Tri Attack", 3),
        ("Leaf Tornado", 1),
        ("Luster Purge", 1),
        ("Matcha Gotcha", 1),
        ("Ember", 1),
    ] {
        let prepare = |input: &Campaign| {
            let hit = a50_hit(input, &a, &t, name);
            roll(&hit, "gm", &damage_command(&hit), 1)
        };
        let plain = prepare(&c);
        let hit = prepare(&protected);
        let base = rules::dice_count(&plain, &cmd(&plain), &catalog()).unwrap();
        assert_eq!(
            rules::dice_count(&hit, &cmd(&hit), &catalog()).unwrap(),
            base + replacements,
            "{name}"
        );
        let mut faces = vec![5; base as usize];
        faces.extend(vec![6; replacements as usize]);
        let (done, log) = battle::transition(&hit, "gm", &cmd(&hit), faces, &catalog()).unwrap();
        assert!(log.contains("effective dice"), "{name}");
        if name == "Tri Attack" {
            for kind in ["Burn", "Frozen Solid", "Paralysis"] {
                assert!(
                    p(&done, &t).runtime.statuses.iter().any(|s| s.kind == kind),
                    "{kind}"
                );
            }
            // Exactly one replacement per lane; only the first recipient pool triggers.
            let mut faces = vec![5; base as usize];
            faces.extend([6, 5, 5]);
            let done = battle::transition(&hit, "gm", &cmd(&hit), faces, &catalog())
                .unwrap()
                .0;
            assert!(p(&done, &t)
                .runtime
                .statuses
                .iter()
                .any(|s| s.kind == "Burn"));
            assert!(!p(&done, &t)
                .runtime
                .statuses
                .iter()
                .any(|s| ["Frozen Solid", "Paralysis"].contains(&s.kind.as_str())));
        }
    }
}

#[test]
fn completion_a56_all_rolls_hold_hands_and_target_resistance_use_target_protection() {
    let (mut c, a, t, sequence) = hold_prepare();
    // Install the same fixed recipient scope a successful cast produces; the
    // pending decision intentionally prevents casting another move here.
    saved_field_rule(
        &mut c,
        "Lucky Chant",
        &format!("field-user:{t}"),
        &format!("combatant:{t}"),
        None,
        0,
    );
    let d = flow_mut_test(&mut c)
        .completion
        .hold_hands
        .get_mut(&sequence)
        .unwrap();
    d.will_dice = 2;
    d.accuracy = 2;
    let action = hold_decision(special::SpecialCommand::ResistHoldHands {
        sequence,
        resist: true,
    });
    assert_eq!(rules::dice_count(&c, &action, &catalog()).unwrap(), 3);
    let done = battle::transition(&c, "gm", &action, vec![4, 1, 4], &catalog())
        .unwrap()
        .0;
    assert_eq!(
        a52_flow(&done).completion.hold_hands[&sequence].resisted,
        Some(true)
    );
    assert!(battle::transition(&done, "gm", &action, vec![4, 1, 4], &catalog()).is_err());
    let mut caster_only = c.clone();
    flow_mut_test(&mut caster_only)
        .battlefield
        .rules
        .retain(|r| r.kind != "Lucky Chant");
    saved_field_rule(
        &mut caster_only,
        "Lucky Chant",
        &format!("field-user:{a}"),
        &format!("combatant:{a}"),
        None,
        0,
    );
    assert_eq!(
        rules::dice_count(&caster_only, &action, &catalog()).unwrap(),
        2
    );
    for name in ["Grapple", "Ambush"] {
        let (c, a, t) = setup("Lucky Chant");
        let protected = chant(&c, &t);
        let mut hit = detection_attack(&protected, &a, &t, name);
        while a52_flow(&hit).window {
            hit = pass(&hit);
        }
        let base = pokeverse_core::combat::initiative_ops::effect_dice(&hit, &q(&hit))
            .unwrap()
            .unwrap();
        assert_eq!(
            rules::dice_count(&hit, &cmd(&hit), &catalog()).unwrap(),
            base + u32::from(base > 0),
            "{name}"
        );
        let mut faces = vec![4; base as usize];
        if base > 0 {
            faces[0] = 1;
            faces.push(4);
        }
        assert!(
            battle::transition(&hit, "gm", &cmd(&hit), faces, &catalog()).is_ok(),
            "{name}"
        );
    }
}

#[test]
fn completion_a56_all_rolls_field_survival_and_contests_keep_lanes_separate() {
    use pokeverse_core::combat::field::{FieldCommand, FieldEvent, Weather, WeatherSource};
    let (c, a, t) = setup("Lucky Chant");
    let mut c = chant(&c, &a);
    for kind in ["check", "drown"] {
        let mut input = c.clone();
        flow_mut_test(&mut input).battlefield.events = vec![FieldEvent {
            id: "survival".into(),
            target: a.clone(),
            kind: kind.into(),
            dice: 2,
            difficulty: 2,
            amount: 2,
            damage_type: "Neutral".into(),
            contenders: vec![],
            terrains: vec![],
        }];
        let action = Action::Battlefield {
            command: FieldCommand::Resolve {
                event_id: "survival".into(),
                accept: true,
            },
            reason: "Target survival roll".into(),
        };
        assert_eq!(rules::dice_count(&input, &action, &catalog()).unwrap(), 3);
        let done = battle::transition(&input, "gm", &action, vec![4, 1, 4], &catalog())
            .unwrap()
            .0;
        assert_eq!(p(&done, &a).hp, p(&input, &a).hp, "{kind}");
    }
    for id in [&a, &t] {
        super::super::sequencing_tests::loyal(&mut c, id, 3);
        let sid = p(&c, id).sheet_id.clone();
        c.sheets
            .get_mut(&sid)
            .unwrap()
            .workflow
            .as_mut()
            .unwrap()
            .max_will = 2;
    }
    flow_mut_test(&mut c).battlefield.events = vec![FieldEvent {
        id: "contest".into(),
        target: "".into(),
        kind: "weather-contest".into(),
        dice: 4,
        difficulty: 0,
        amount: 0,
        damage_type: "Neutral".into(),
        contenders: vec![
            WeatherSource {
                weather: Weather::Rain,
                source: format!("ability:{a}"),
                rounds: None,
            },
            WeatherSource {
                weather: Weather::Sunny,
                source: format!("ability:{t}"),
                rounds: None,
            },
        ],
        terrains: vec![],
    }];
    let action = Action::Battlefield {
        command: FieldCommand::Resolve {
            event_id: "contest".into(),
            accept: true,
        },
        reason: "Independent contestant pools".into(),
    };
    assert_eq!(rules::dice_count(&c, &action, &catalog()).unwrap(), 5);
    let done = battle::transition(&c, "gm", &action, vec![4, 1, 4, 1, 4], &catalog())
        .unwrap()
        .0;
    assert_eq!(
        a52_flow(&done)
            .battlefield
            .weather
            .as_ref()
            .unwrap()
            .weather,
        Weather::Rain
    );
}

#[test]
fn completion_a56_all_rolls_ability_trigger_does_not_reroll_selection_face() {
    use pokeverse_core::combat::abilities::AbilityEvent;
    let (c, a, t) = setup("Lucky Chant");
    let mut c = chant(&c, &a);
    let event = AbilityEvent {
        id: "spore".into(),
        combatant_id: a.clone(),
        target_id: t.clone(),
        ability: "Effect Spore".into(),
        kind: "contact".into(),
        move_name: "Tackle".into(),
        choices: vec!["roll".into()],
    };
    flow_mut_test(&mut c).ability_events = vec![event];
    let action = Action::ResolveAbility {
        event_id: "spore".into(),
        choice: "roll".into(),
        reason: "Trigger prefix plus selection suffix".into(),
    };
    assert_eq!(rules::dice_count(&c, &action, &catalog()).unwrap(), 5);
    let done = battle::transition(&c, "gm", &action, vec![5, 5, 5, 2, 6], &catalog())
        .unwrap()
        .0;
    assert!(p(&done, &t)
        .runtime
        .statuses
        .iter()
        .any(|s| s.kind == "Poison"));
    assert!(!p(&done, &t)
        .runtime
        .statuses
        .iter()
        .any(|s| s.kind == "Sleep"));
}

#[test]
fn completion_a56_all_rolls_fixed_recipients_court_change_and_legacy_serialization() {
    let (mut c, a, t) = setup("Lucky Chant");
    let newcomer = reserve(&mut c, &a);
    pm(&mut c, &a).field_slot = Some(0);
    pm(&mut c, &t).field_slot = Some(0);
    let protected = chant(&c, &a);
    assert_eq!(
        a56_rules(&protected, "Lucky Chant"),
        vec![format!("combatant:{a}")]
    );
    let entered = spider_switch(&protected, &a, &newcomer, false);
    assert!(
        !pokeverse_core::combat::field_ops::lucky(&entered, p(&entered, &newcomer)),
        "new entrant receives no mark"
    );
    let mut swapped = protected.clone();
    turn(&mut swapped, &t, "Court Change");
    let swapped = support_cast(&swapped, &t, vec![], "Court Change");
    assert!(pokeverse_core::combat::field_ops::lucky(
        &swapped,
        p(&swapped, &t)
    ));
    assert!(!pokeverse_core::combat::field_ops::lucky(
        &swapped,
        p(&swapped, &a)
    ));
    let saved: Campaign = serde_json::from_str(&serde_json::to_string(&swapped).unwrap()).unwrap();
    assert!(pokeverse_core::combat::lucky_rolls::enabled(&saved));
    assert!(pokeverse_core::combat::field_ops::lucky(
        &saved,
        p(&saved, &t)
    ));
    let mut value = serde_json::to_value(&protected).unwrap();
    value["battle"]["flow"]["completion"]
        .as_object_mut()
        .unwrap()
        .remove("lucky_all_rolls");
    let old: Campaign = serde_json::from_value(value).unwrap();
    assert!(
        !pokeverse_core::combat::lucky_rolls::enabled(&old),
        "absent saved adoption does not reinterpret historical rolls"
    );
    assert!(!completion::initial(FIELD_OPS_ENGINE).lucky_all_rolls);
}

#[test]
fn completion_a56_all_rolls_grudge_malignant_and_zero_status_checks() {
    use pokeverse_core::combat::{recurring, will};
    let (c, a, t) = setup("Lucky Chant");
    let mut c = chant(&c, &t);
    super::super::sequencing_tests::loyal(&mut c, &t, 3);
    c.battle.as_mut().unwrap().round = 2;
    {
        let f = flow_mut_test(&mut c);
        f.queue.clear();
        f.order.clear();
        f.battlefield.end_round = 2;
        f.will_drains = true;
        f.special.grudges.insert(
            t.clone(),
            will::Grudge {
                source: a.clone(),
                difficulty: 3,
                checked_round: 1,
            },
        );
    }
    let grudge = Action::SpecialMove {
        command: special::SpecialCommand::GrudgeCheck {
            target_id: t.clone(),
        },
        reason: "Target Loyalty".into(),
    };
    assert_eq!(rules::dice_count(&c, &grudge, &catalog()).unwrap(), 4);
    let done = battle::transition(&c, "gm", &grudge, vec![4, 4, 1, 4], &catalog())
        .unwrap()
        .0;
    assert!(p(&done, &t).hp > 0);
    let mut malignant = c.clone();
    flow_mut_test(&mut malignant).special.grudges.clear();
    {
        let f = flow_mut_test(&mut malignant);
        f.recurring.enabled = true;
        f.recurring.malignant.insert(
            t.clone(),
            recurring::Chain {
                source: a.clone(),
                original_side: p(&c, &t).side.clone(),
                allied_side: p(&c, &a).side.clone(),
                cast_round: 1,
                activates: None,
                active: false,
            },
        );
    }
    pm(&mut malignant, &t)
        .runtime
        .statuses
        .push(pokeverse_core::combat::Status {
            kind: "Badly Poisoned".into(),
            detail: "Malignant Chain".into(),
            rounds: None,
            progress: 0,
            elapsed_rounds: 0,
        });
    let action = Action::RecurringMove {
        command: recurring::RecurringCommand::Loyalty {
            combatant_id: t.clone(),
        },
        reason: "Round-end Loyalty".into(),
    };
    assert_eq!(
        rules::dice_count(&malignant, &action, &catalog()).unwrap(),
        4
    );
    let done = battle::transition(&malignant, "gm", &action, vec![4, 4, 1, 4], &catalog())
        .unwrap()
        .0;
    assert!(!a52_flow(&done).recurring.malignant.contains_key(&t));
    let (c, a, _) = setup("Lucky Chant");
    let mut zero = chant(&c, &a);
    flow_mut_test(&mut zero).extra.enabled = false;
    let sid = p(&zero, &a).sheet_id.clone();
    zero.sheets
        .get_mut(&sid)
        .unwrap()
        .stats
        .insert("Insight".into(), 0);
    pm(&mut zero, &a)
        .runtime
        .statuses
        .push(pokeverse_core::combat::Status {
            kind: "Confusion".into(),
            detail: "".into(),
            rounds: None,
            progress: 0,
            elapsed_rounds: 0,
        });
    let action = Action::StatusCheck {
        combatant_id: a.clone(),
        kind: "confusion".into(),
        reason: "Zero Insight check".into(),
    };
    assert_eq!(rules::dice_count(&zero, &action, &catalog()).unwrap(), 0);
    assert!(battle::transition(&zero, "gm", &action, vec![], &catalog()).is_ok());
}

#[test]
fn completion_a56_all_rolls_loyalty_precheck_and_accuracy_have_separate_replacements() {
    let (c, a, t) = setup("Lucky Chant");
    let mut c = chant(&c, &a);
    turn(&mut c, &a, "Tackle");
    pm(&mut c, &a).selected_ability = "Defeatist".into();
    pm(&mut c, &a).hp = 40;
    super::super::sequencing_tests::loyal(&mut c, &a, 2);
    flow_mut_test(&mut c).sequencing.enabled = true;
    let action = super::super::targeting_tests::attack(&a, vec![t.clone()], "Tackle");
    let n = rules::dice_count(&c, &action, &catalog()).unwrap() as usize;
    let mut faces = vec![4; n];
    faces[1] = 1;
    faces[n - 2] = 1;
    faces[n - 1] = 4;
    let (done, log) = battle::transition(&c, "gm", &action, faces, &catalog()).unwrap();
    assert!(log.contains("passed"));
    assert!(!a52_flow(&done).sequencing.penalties.contains(&a));
    assert!(log.contains("Lucky Chant"));
}

#[test]
fn completion_a56_all_rolls_harmful_costs_are_skipped_and_native_chance_still_rerolls() {
    let (c, a, t) = setup("Lucky Chant");
    let protected = chant(&c, &a);
    for name in ["Curse", "Belly Drum", "Fillet Away"] {
        let mut plain = c.clone();
        turn(&mut plain, &a, name);
        let mut boosted = protected.clone();
        turn(&mut boosted, &a, name);
        let plain = a48_pending(
            &plain,
            &a,
            vec![if name == "Curse" {
                t.clone()
            } else {
                a.clone()
            }],
            name,
        );
        let boosted = a48_pending(
            &boosted,
            &a,
            vec![if name == "Curse" {
                t.clone()
            } else {
                a.clone()
            }],
            name,
        );
        let base = rules::dice_count(&plain, &cmd(&plain), &catalog()).unwrap();
        assert_eq!(
            rules::dice_count(&boosted, &cmd(&boosted), &catalog()).unwrap(),
            base,
            "{name}: harmful dice unchanged"
        );
    }
    let hit = a50_hit(&protected, &a, &t, "Flare Blitz");
    let hit = roll(&hit, "gm", &damage_command(&hit), 4);
    let raw = q(&hit).raw_damage_successes as usize;
    let n = rules::dice_count(&hit, &cmd(&hit), &catalog()).unwrap() as usize;
    assert_eq!(
        n,
        raw + 2,
        "one native Chance and its replacement, no recoil replacement"
    );
    let mut faces = vec![1; raw];
    faces.extend([5, 6]);
    let before = p(&hit, &a).hp;
    let done = battle::transition(&hit, "gm", &cmd(&hit), faces, &catalog())
        .unwrap()
        .0;
    assert_eq!(
        p(&done, &a).hp,
        before,
        "failed recoil is never rerolled into damage"
    );
    assert!(p(&done, &t)
        .runtime
        .statuses
        .iter()
        .any(|s| s.kind.starts_with("Burn")));
}

#[test]
fn completion_a56_all_rolls_ticks_retaliation_and_ownerless_hazards_use_provenance() {
    use pokeverse_core::combat::{
        abilities::AbilityEvent,
        field::{FieldCommand, FieldEvent},
    };
    let (c, a, t) = setup("Lucky Chant");
    let mut c = chant(&c, &a);
    c.battle.as_mut().unwrap().round = 2;
    {
        let f = flow_mut_test(&mut c);
        f.queue.clear();
        f.order.clear();
        f.battlefield.end_round = 2;
        f.special.effects.push(special::TimedEffect {
            name: "Leech Seed".into(),
            source: a.clone(),
            target: t.clone(),
            rounds: None,
            amount: 2,
            started: 1,
            slot: "".into(),
        });
    }
    let index = a52_flow(&c).special.effects.len() as u32 - 1;
    let tick = Action::SpecialMove {
        command: special::SpecialCommand::Tick { index },
        reason: "Responsible source tick".into(),
    };
    assert_eq!(rules::dice_count(&c, &tick, &catalog()).unwrap(), 3);
    let before = p(&c, &t).hp;
    let done = battle::transition(&c, "gm", &tick, vec![4, 1, 4], &catalog())
        .unwrap()
        .0;
    assert_eq!(p(&done, &t).hp, before - 2);
    let mut ooze = c.clone();
    pm(&mut ooze, &t).selected_ability = "Liquid Ooze".into();
    assert_eq!(
        rules::dice_count(&ooze, &tick, &catalog()).unwrap(),
        2,
        "harmful drain reversal skipped"
    );
    let mut immune_source = ooze.clone();
    pm(&mut immune_source, &a).selected_ability = "Magic Guard".into();
    assert_eq!(
        rules::dice_count(&immune_source, &tick, &catalog()).unwrap(),
        3,
        "Liquid Ooze is not harmful when the source's actual indirect-damage immunity prevents it"
    );
    let source_hp = p(&immune_source, &a).hp;
    let resolved = battle::transition(&immune_source, "gm", &tick, vec![4, 1, 4], &catalog())
        .unwrap()
        .0;
    assert_eq!(p(&resolved, &a).hp, source_hp);
    let mut retaliate = c.clone();
    flow_mut_test(&mut retaliate).special.effects.clear();
    flow_mut_test(&mut retaliate).ability_events = vec![AbilityEvent {
        id: "retaliate".into(),
        combatant_id: a.clone(),
        target_id: t.clone(),
        ability: "Aftermath".into(),
        kind: "retaliate".into(),
        move_name: "Tackle".into(),
        choices: vec!["roll".into()],
    }];
    let action = Action::ResolveAbility {
        event_id: "retaliate".into(),
        choice: "roll".into(),
        reason: "Responsible retaliation".into(),
    };
    assert_eq!(
        rules::dice_count(&retaliate, &action, &catalog()).unwrap(),
        3
    );
    let before = p(&retaliate, &t).hp;
    let done = battle::transition(&retaliate, "gm", &action, vec![4, 1, 4], &catalog())
        .unwrap()
        .0;
    assert_eq!(p(&done, &t).hp, before - 2);
    let mut ownerless = c.clone();
    flow_mut_test(&mut ownerless).special.effects.clear();
    flow_mut_test(&mut ownerless).battlefield.events = vec![FieldEvent {
        id: "hazard".into(),
        target: a.clone(),
        kind: "Poison".into(),
        dice: 3,
        difficulty: 0,
        amount: 0,
        damage_type: "Neutral".into(),
        contenders: vec![],
        terrains: vec![],
    }];
    let action = Action::Battlefield {
        command: FieldCommand::Resolve {
            event_id: "hazard".into(),
            accept: true,
        },
        reason: "Ownerless hazard".into(),
    };
    assert_eq!(
        rules::dice_count(&ownerless, &action, &catalog()).unwrap(),
        3
    );
}

#[test]
fn completion_a56_all_rolls_shared_damage_defers_unused_replacement_to_suffix_once() {
    let (mut c, a, t) = setup("Lucky Chant");
    let high = a49_second(&mut c, &t);
    let sid = p(&c, &high).sheet_id.clone();
    c.sheets
        .get_mut(&sid)
        .unwrap()
        .stats
        .insert("Vitality".into(), 6);
    c.sheets
        .get_mut(&sid)
        .unwrap()
        .stats
        .insert("Insight".into(), 6);
    let mut c = chant(&c, &a);
    turn(&mut c, &a, "Swift");
    let mut hit = roll(
        &c,
        "gm",
        &super::super::targeting_tests::attack(&a, vec![t.clone(), high.clone()], "Swift"),
        4,
    );
    while a52_flow(&hit).window {
        hit = pass(&hit);
    }
    let first = rules::dice_count(&hit, &damage_command(&hit), &catalog()).unwrap() as usize;
    assert!(first > 1);
    let mut all_success = vec![4; first];
    all_success[first - 1] = 1; // reserve discarded, never saved as a future outcome
    let first_done = battle::transition(&hit, "gm", &damage_command(&hit), all_success, &catalog())
        .unwrap()
        .0;
    assert!(a52_flow(&first_done)
        .completion
        .lucky_shared_spent
        .is_empty());
    let suffix =
        rules::dice_count(&first_done, &damage_command(&first_done), &catalog()).unwrap() as usize;
    assert!(
        suffix > 1,
        "lower defense needs additional dice and one reserve"
    );
    let mut extra = vec![1; suffix];
    extra[suffix - 1] = 4;
    let target = q(&first_done).target_id.clone();
    let before = p(&first_done, &target).hp;
    let (done, log) = battle::transition(
        &first_done,
        "gm",
        &damage_command(&first_done),
        extra,
        &catalog(),
    )
    .unwrap();
    assert!(log.contains("replacement 4, used"));
    assert!(p(&done, &target).hp < before);
    assert_eq!(a52_flow(&done).completion.lucky_shared_spent.len(), 1);
    let mut initial_failure = vec![4; first];
    initial_failure[0] = 1;
    let spent = battle::transition(
        &hit,
        "gm",
        &damage_command(&hit),
        initial_failure,
        &catalog(),
    )
    .unwrap()
    .0;
    assert_eq!(a52_flow(&spent).completion.lucky_shared_spent.len(), 1);
    assert_eq!(
        rules::dice_count(&spent, &damage_command(&spent), &catalog()).unwrap() as usize,
        suffix - 1,
        "one total replacement, never a second for later extra dice"
    );
}

#[test]
fn completion_a56_all_rolls_server_consumes_exact_dice_persists_retries_and_rolls_back() {
    use std::sync::{Arc, Mutex};
    let (c, a, t) = setup("Lucky Chant");
    let c = chant(&c, &a);
    let hit = a50_hit(&c, &a, &t, "Tackle");
    let action = damage_command(&hit);
    let n = rules::dice_count(&hit, &action, &catalog()).unwrap() as usize;
    let mut faces = vec![4; n];
    faces[0] = 1;
    faces[n - 1] = 4;
    let dir = tempfile::tempdir().unwrap();
    let mut store = Store::open(dir.path()).unwrap();
    store.put_campaign(&hit).unwrap();
    let shared = Arc::new(Mutex::new(store));
    let host = crate::room::open_host(
        shared.clone(),
        Arc::new(catalog()),
        hit.id.clone(),
        Arc::new(|_, _| {}),
        false,
    )
    .unwrap();
    let command = Command {
        id: "lucky-damage-retry".into(),
        expected_revision: hit.revision,
        action,
    };
    *host.test_roll.lock().unwrap() = Some((command.id.clone(), faces.clone()));
    let done = host.apply("gm", &command).unwrap();
    assert_eq!(done.events.last().unwrap().dice, faces);
    assert!(done
        .events
        .last()
        .unwrap()
        .description
        .contains("effective dice"));
    assert!(host.test_roll.lock().unwrap().is_none());
    let retry = host.apply("gm", &command).unwrap();
    assert_eq!(retry.revision, done.revision);
    assert_eq!(retry.events.last().unwrap().dice, faces);
    let persisted = Store::open(dir.path())
        .unwrap()
        .campaign(&hit.id)
        .unwrap()
        .unwrap();
    assert_eq!(
        serde_json::to_value(&persisted.battle).unwrap(),
        serde_json::to_value(&done.battle).unwrap()
    );
    let sequence = done.battle_undo.last().unwrap().event_sequence;
    let undo = Command {
        id: "lucky-undo".into(),
        expected_revision: done.revision,
        action: Action::RollbackBattle {
            event_sequence: sequence,
            reason: "Restore protected roll".into(),
        },
    };
    let restored = host.apply("gm", &undo).unwrap();
    assert_eq!(
        serde_json::to_value(&restored.battle).unwrap(),
        serde_json::to_value(&hit.battle).unwrap()
    );
    let retried_after_undo = host.apply("gm", &command).unwrap();
    assert_eq!(
        retried_after_undo.revision, restored.revision,
        "receipt survives rollback"
    );
}

#[test]
fn completion_a56_all_rolls_item_chance_and_flame_burst_splash_are_separate_checks() {
    use pokeverse_core::combat::items;
    let (mut c, a, t) = setup("Lucky Chant");
    let sid = p(&c, &a).sheet_id.clone();
    let mut sheet = c.sheets[&sid].clone();
    sheet.inventory.insert("King's Rock".into(), 1);
    c.sheets.insert(
        sid,
        items::equip(&sheet, "King's Rock", "lucky-item", &catalog()).unwrap(),
    );
    flow_mut_test(&mut c).items.enabled = true;
    items::initialize(&mut c, &catalog()).unwrap();
    let protected = chant(&c, &a);
    let hit = a50_hit(&protected, &a, &t, "Thunderbolt");
    let hit = roll(&hit, "gm", &damage_command(&hit), 1);
    assert_eq!(
        rules::dice_count(&hit, &cmd(&hit), &catalog()).unwrap(),
        4,
        "item flinch and native Paralysis: each reserves one"
    );
    let done = battle::transition(&hit, "gm", &cmd(&hit), vec![5, 5, 6, 6], &catalog())
        .unwrap()
        .0;
    for kind in ["Flinch", "Paralysis"] {
        assert!(
            p(&done, &t).runtime.statuses.iter().any(|s| s.kind == kind),
            "{kind}"
        );
    }
    let (mut c, a, t) = setup("Lucky Chant");
    let other = a49_second(&mut c, &t);
    let third = a49_second(&mut c, &t);
    pm(&mut c, &third).field_slot = Some(2);
    c.battle.as_mut().unwrap().slots_per_side = 3;
    let c = chant(&c, &a);
    let hit = a50_hit(&c, &a, &t, "Flame Burst");
    let mut hit = roll(&hit, "gm", &damage_command(&hit), 1);
    // The existing owner-choice route records adjacent splash recipients.
    let sequence = q(&hit).sequence;
    flow_mut_test(&mut hit)
        .completion
        .move_options
        .insert(sequence, format!("{other}+{third}"));
    assert_eq!(rules::dice_count(&hit, &cmd(&hit), &catalog()).unwrap(), 4);
    let before = [p(&hit, &other).hp, p(&hit, &third).hp];
    let done = battle::transition(&hit, "gm", &cmd(&hit), vec![1, 1, 4, 4], &catalog())
        .unwrap()
        .0;
    assert_eq!(
        [p(&done, &other).hp, p(&done, &third).hp],
        [before[0] - 1, before[1] - 1]
    );
}

#[test]
fn completion_a56_all_rolls_quick_draw_and_gulp_missile_use_ability_owner() {
    use pokeverse_core::combat::{abilities::AbilityEvent, forms::FormCommand};
    let (c, a, t) = setup("Lucky Chant");
    let mut c = chant(&c, &a);
    flow_mut_test(&mut c).ability_events = vec![AbilityEvent {
        id: "quick".into(),
        combatant_id: a.clone(),
        target_id: a.clone(),
        ability: "Quick Draw".into(),
        kind: "extra-quickdraw".into(),
        move_name: "".into(),
        choices: vec!["roll".into()],
    }];
    let action = Action::ResolveAbility {
        event_id: "quick".into(),
        choice: "roll".into(),
        reason: "Owner Quick Draw".into(),
    };
    assert_eq!(rules::dice_count(&c, &action, &catalog()).unwrap(), 4);
    let done = battle::transition(&c, "gm", &action, vec![5, 5, 5, 6], &catalog())
        .unwrap()
        .0;
    assert_eq!(
        p(&done, &a)
            .runtime
            .ability
            .counters
            .get("Quick Draw round"),
        Some(&(c.battle.as_ref().unwrap().round as i32))
    );
    let mut missile = c.clone();
    flow_mut_test(&mut missile).forms.enabled = true;
    let sid = p(&missile, &a).sheet_id.clone();
    missile.sheets.get_mut(&sid).unwrap().species_id = Some("0845F1:cramorant-gulping-form".into());
    pm(&mut missile, &a).selected_ability = "Gulp Missile".into();
    flow_mut_test(&mut missile).ability_events = vec![AbilityEvent {
        id: "missile".into(),
        combatant_id: a.clone(),
        target_id: t.clone(),
        ability: "Gulp Missile".into(),
        kind: "form-missile".into(),
        move_name: "".into(),
        choices: vec![t.clone()],
    }];
    let action = Action::Form {
        command: FormCommand::Missile {
            combatant_id: a.clone(),
            target_id: t.clone(),
            status: None,
        },
        reason: "Owner Gulp Missile".into(),
    };
    assert_eq!(rules::dice_count(&missile, &action, &catalog()).unwrap(), 3);
    let before = p(&missile, &t).hp;
    let done = battle::transition(&missile, "gm", &action, vec![4, 1, 4], &catalog())
        .unwrap()
        .0;
    assert_eq!(p(&done, &t).hp, before - 2);
    assert!(a52_flow(&done).forms.enabled);
}

#[test]
fn completion_a56_all_rolls_real_start_adopts_feature_and_range_is_frozen_at_cast() {
    let (mut c, _, _) = setup("Lucky Chant");
    c.battle = None;
    c.battle_undo.clear();
    for sheet in c.sheets.values_mut() {
        let mut build = pokeverse_core::creation::build(sheet, &catalog());
        build.status = "exception".into();
        sheet.workflow = Some(build);
    }
    let sheet_ids = c
        .sheets
        .values()
        .filter(|s| s.kind == "pokemon")
        .map(|s| s.id.clone())
        .collect();
    let action = Action::StartBattle {
        environment: None,
        sheet_ids,
        sides: BTreeMap::new(),
    };
    let started = battle::transition(&c, "gm", &action, vec![], &catalog())
        .unwrap()
        .0;
    assert!(pokeverse_core::combat::lucky_rolls::enabled(&started));
    assert!(a56_rules(&started, "Lucky Chant").is_empty());
    let (mut c, a, _) = setup("Lucky Chant");
    let ally = a49_second(&mut c, &a);
    flow_mut_test(&mut c).ranges.insert(a.clone(), vec![]);
    let invalid =
        super::super::targeting_tests::attack(&a, vec![a.clone(), ally.clone()], "Lucky Chant");
    assert!(
        rules::dice_count(&c, &invalid, &catalog()).is_err(),
        "explicitly out-of-range ally rejected"
    );
    let c = chant(&c, &a);
    assert!(!pokeverse_core::combat::field_ops::lucky(&c, p(&c, &ally)));
    let mut changed = c.clone();
    flow_mut_test(&mut changed)
        .ranges
        .insert(a.clone(), vec![ally.clone()]);
    assert!(
        !pokeverse_core::combat::field_ops::lucky(&changed, p(&changed, &ally)),
        "moving in range after cast grants no protection"
    );
}

#[test]
fn completion_a56_all_rolls_parental_lanes_and_successive_checks_keep_reserves_separate() {
    let (c, a, t) = setup("Lucky Chant");
    let protected = chant(&c, &a);
    let prepare = |input: &Campaign| {
        let mut input = input.clone();
        pm(&mut input, &a).selected_ability = "Parental Bond".into();
        flow_mut_test(&mut input).sequencing.enabled = true;
        a50_hit(&input, &a, &t, "Tackle")
    };
    let plain = prepare(&c);
    let protected = prepare(&protected);
    let base = rules::dice_count(&plain, &damage_command(&plain), &catalog()).unwrap() as usize;
    assert!(base >= 4 && base % 2 == 0);
    let lane = base / 2;
    let mut faces = vec![4; base];
    faces[0] = 1;
    faces[lane] = 1;
    let control = battle::transition(
        &plain,
        "gm",
        &damage_command(&plain),
        faces.clone(),
        &catalog(),
    )
    .unwrap()
    .0;
    faces.extend([4, 1]);
    assert_eq!(
        rules::dice_count(&protected, &damage_command(&protected), &catalog()).unwrap() as usize,
        base + 2
    );
    let (done, log) = battle::transition(
        &protected,
        "gm",
        &damage_command(&protected),
        faces,
        &catalog(),
    )
    .unwrap();
    assert_eq!(
        p(&done, &t).hp,
        p(&control, &t).hp - 1,
        "one successful lane replacement is not reused by the other"
    );
    assert!(log.contains("Parental Bond"));
    let mut successive = chant(&c, &a);
    turn(&mut successive, &a, "Double Kick");
    pm(&mut successive, &a).selected_ability = "Defeatist".into();
    pm(&mut successive, &a).hp = 40;
    super::super::sequencing_tests::loyal(&mut successive, &a, 2);
    flow_mut_test(&mut successive).sequencing.enabled = true;
    let action = Action::SpecialMove {
        command: special::SpecialCommand::Successive {
            combatant_id: a.clone(),
            target_id: t.clone(),
            move_name: "Double Kick".into(),
            attempts: 2,
            reaction: false,
        },
        reason: "Independent successive Loyalty checks".into(),
    };
    let n = rules::dice_count(&successive, &action, &catalog()).unwrap() as usize;
    assert!(n > 6);
    let done = battle::transition(&successive, "gm", &action, vec![4; n], &catalog())
        .unwrap()
        .0;
    assert!(!a52_flow(&done).sequencing.penalties.contains(&a));
}

#[test]
fn completion_a56_all_rolls_powder_source_and_selection_exclusions_are_explicit() {
    let (c, a, t) = setup("Lucky Chant");
    let mut c = chant(&c, &a);
    turn(&mut c, &a, "Powder");
    let c = support_cast(&c, &a, vec![t.clone()], "Powder");
    let declared = a51_attack(&c, &t, &a, "Ember").unwrap();
    let action = Action::SpecialMove {
        command: special::SpecialCommand::ResolvePowder {
            combatant_id: t.clone(),
        },
        reason: "Stored Powder caster owns explosion".into(),
    };
    let base = a52_flow(&declared).completion.powder_due[&t];
    assert_eq!(
        rules::dice_count(&declared, &action, &catalog()).unwrap(),
        base + 1
    );
    let mut faces = vec![1; base as usize];
    faces.push(4);
    let before = p(&declared, &t).hp;
    let done = battle::transition(&declared, "gm", &action, faces, &catalog())
        .unwrap()
        .0;
    assert_eq!(p(&done, &t).hp, before - 1);
    let random = a50_hit(&c, &a, &t, "Magnitude");
    let action = Action::SpecialMove {
        command: special::SpecialCommand::Randomize {
            sequence: q(&random).sequence,
        },
        reason: "Valid outcome selection is not a failed-face pool".into(),
    };
    assert_eq!(rules::dice_count(&random, &action, &catalog()).unwrap(), 1);
}

#[test]
fn completion_a56_all_rolls_ice_is_separate_and_scene_marks_expire_with_battle() {
    let (c, a, _) = setup("Lucky Chant");
    let protected = chant(&c, &a);
    let prepare = |input: &Campaign| {
        let mut c = input.clone();
        flow_mut_test(&mut c).order.clear();
        flow_mut_test(&mut c).queue.clear();
        pm(&mut c, &a).actions = 0;
        pm(&mut c, &a)
            .runtime
            .statuses
            .push(pokeverse_core::combat::Status {
                kind: "Frozen Solid".into(),
                detail: "".into(),
                rounds: None,
                progress: 0,
                elapsed_rounds: 0,
            });
        let action = Action::BreakIce {
            combatant_id: a.clone(),
            target_id: a.clone(),
            move_name: "Tackle".into(),
            reason: "Attack ice as a separate target".into(),
        };
        roll(&c, "gm", &action, 6)
    };
    let plain = prepare(&c);
    let protected = prepare(&protected);
    assert!(q(&plain).ice && q(&plain).critical && q(&protected).critical);
    assert_eq!(
        rules::dice_count(&protected, &damage_command(&protected), &catalog()).unwrap(),
        rules::dice_count(&plain, &damage_command(&plain), &catalog()).unwrap() + 1,
        "same critical bonus against ice plus attacker's one replacement"
    );
    let before = p(&protected, &a).hp;
    let done = roll(&protected, "gm", &damage_command(&protected), 4);
    assert_eq!(
        p(&done, &a).hp,
        before,
        "damage goes to ice, not protected subject"
    );
    let mut scene = chant(&c, &a);
    flow_mut_test(&mut scene).order.clear();
    let next = roll(&scene, "gm", &Action::NextRound, 1);
    assert!(
        pokeverse_core::combat::field_ops::lucky(&next, p(&next, &a)),
        "whole scene survives a round boundary"
    );
    let ended = roll(&next, "gm", &Action::EndBattle, 1);
    assert!(
        !pokeverse_core::combat::lucky_rolls::enabled(&ended),
        "inactive battle cannot supply protection"
    );
}

#[test]
fn completion_a56_all_rolls_undefined_court_slots_remain_manual_and_old_side_marks_stay_old() {
    let (mut c, a, t) = setup("Lucky Chant");
    pm(&mut c, &a).field_slot = Some(0);
    pm(&mut c, &t).field_slot = None;
    let mut protected = chant(&c, &a);
    turn(&mut protected, &t, "Court Change");
    let pending = a48_pending(&protected, &t, vec![], "Court Change");
    assert_eq!(
        battle::transition(&pending, "gm", &cmd(&pending), vec![], &catalog())
            .unwrap_err()
            .code,
        "manual_rule"
    );
    let (mut old, a, t) = setup("Lucky Chant");
    flow_mut_test(&mut old).completion.lucky_all_rolls = false;
    let newcomer = reserve(&mut old, &a);
    let old = chant(&old, &a);
    assert_eq!(
        a56_rules(&old, "Lucky Chant"),
        vec![format!("side:{}", p(&old, &a).side)]
    );
    let entered = spider_switch(&old, &a, &newcomer, false);
    assert!(
        pokeverse_core::combat::field_ops::lucky(&entered, p(&entered, &newcomer)),
        "historical encounters retain their recorded side-wide behavior"
    );
    let _ = t;
}

#[test]
fn completion_a56_all_rolls_lunar_dance_uses_caster_and_harmful_crash_is_not_rerolled() {
    let (mut c, a, _) = setup("Lucky Chant");
    let recipient = reserve(&mut c, &a);
    pm(&mut c, &recipient).hp = 1;
    let mut c = chant(&c, &a);
    turn(&mut c, &a, "Lunar Dance");
    let pending = a48_pending(&c, &a, vec![a.clone()], "Lunar Dance");
    let select = Action::SpecialMove {
        command: special::SpecialCommand::Select {
            sequence: q(&pending).sequence,
            recipient_id: recipient.clone(),
            secondary_id: "".into(),
        },
        reason: "Choose Lunar Dance beneficiary".into(),
    };
    let pending = battle::transition(&pending, "gm", &select, vec![], &catalog())
        .unwrap()
        .0;
    let base = p(&pending, &a).hp as usize;
    assert_eq!(
        rules::dice_count(&pending, &cmd(&pending), &catalog()).unwrap() as usize,
        base + 1
    );
    let mut faces = vec![1; base];
    faces[0] = 4;
    faces[1] = 4;
    faces.push(4);
    let done = battle::transition(&pending, "gm", &cmd(&pending), faces, &catalog())
        .unwrap()
        .0;
    assert_eq!(
        p(&done, &recipient).hp,
        4,
        "three effective healing successes belong to protected caster"
    );
    assert!(
        !pokeverse_core::combat::field_ops::lucky(&done, p(&done, &recipient)),
        "replacement entrant is not a cast recipient"
    );
    let (c, a, _) = setup("Lucky Chant");
    let mut c = chant(&c, &a);
    {
        let f = flow_mut_test(&mut c);
        f.compound.enabled = true;
        f.compound.crashes = vec![a.clone()];
        f.compound.crash_pools.insert(a.clone(), 4);
    }
    let action = Action::CompoundMove {
        command: pokeverse_core::combat::compound::CompoundCommand::Crash {
            combatant_id: a.clone(),
        },
        reason: "Automatically skip harmful crash reroll".into(),
    };
    assert_eq!(rules::dice_count(&c, &action, &catalog()).unwrap(), 4);
    let hp = p(&c, &a).hp;
    let done = battle::transition(&c, "gm", &action, vec![1; 4], &catalog())
        .unwrap()
        .0;
    assert_eq!(p(&done, &a).hp, hp);
}

#[test]
fn completion_a56_all_rolls_damage_rerolls_skip_possible_self_harm_unless_immune() {
    use pokeverse_core::combat::items;
    for (name, ability, harmful) in [
        ("Giga Drain", "", true),
        ("Giga Drain", "Magic Guard", false),
        ("Flare Blitz", "", true),
        ("Flare Blitz", "Rock Head", false),
    ] {
        let (mut c, a, t) = setup("Lucky Chant");
        pm(&mut c, &a).selected_ability = ability.into();
        if name == "Giga Drain" {
            pm(&mut c, &t).selected_ability = "Liquid Ooze".into();
        }
        let protected = chant(&c, &a);
        let plain = a50_hit(&c, &a, &t, name);
        let hit = a50_hit(&protected, &a, &t, name);
        let base = rules::dice_count(&plain, &damage_command(&plain), &catalog()).unwrap();
        assert_eq!(
            rules::dice_count(&hit, &damage_command(&hit), &catalog()).unwrap(),
            base + u32::from(!harmful),
            "{name} / {ability}"
        );
    }
    for (ability, harmful) in [("", true), ("Rock Head", false)] {
        let (mut c, a, t) = setup("Lucky Chant");
        pm(&mut c, &a).selected_ability = ability.into();
        let sid = p(&c, &a).sheet_id.clone();
        let mut sheet = c.sheets[&sid].clone();
        sheet.inventory.insert("Life Orb".into(), 1);
        c.sheets.insert(
            sid,
            items::equip(&sheet, "Life Orb", "lucky-orb", &catalog()).unwrap(),
        );
        flow_mut_test(&mut c).items.enabled = true;
        items::initialize(&mut c, &catalog()).unwrap();
        let protected = chant(&c, &a);
        let plain = a50_hit(&c, &a, &t, "Tackle");
        let hit = a50_hit(&protected, &a, &t, "Tackle");
        let base = rules::dice_count(&plain, &damage_command(&plain), &catalog()).unwrap();
        assert_eq!(
            rules::dice_count(&hit, &damage_command(&hit), &catalog()).unwrap(),
            base + u32::from(!harmful),
            "Life Orb / {ability}"
        );
    }
}

#[test]
fn completion_a56_5d_status_hooks_reroll_positive_burn_sleep_confusion_and_love_checks() {
    for (kind, status, successes) in [
        ("burn", "Burn 3", 1),
        ("sleep", "Sleep", 1),
        ("confusion", "Confusion", 2),
        ("love", "In Love", 2),
    ] {
        let (c, a, t) = setup("Lucky Chant");
        let protected = chant(&c, &a);
        let prepare = |input: &Campaign| {
            let mut input = input.clone();
            turn(&mut input, &a, "Tackle");
            pm(&mut input, &a)
                .runtime
                .statuses
                .push(pokeverse_core::combat::Status {
                    kind: status.into(),
                    detail: t.clone(),
                    rounds: None,
                    progress: 0,
                    elapsed_rounds: 0,
                });
            input
        };
        let plain = prepare(&c);
        let protected = prepare(&protected);
        let action = Action::StatusCheck {
            combatant_id: a.clone(),
            kind: kind.into(),
            reason: "5D positive status reroll verification".into(),
        };
        let base = rules::dice_count(&plain, &action, &catalog()).unwrap() as usize;
        assert!(base > successes);
        assert_eq!(
            rules::dice_count(&protected, &action, &catalog()).unwrap() as usize,
            base + 1,
            "{kind}"
        );
        let mut faces = vec![1; base];
        faces[..successes].fill(4);
        let (_, control_log) =
            battle::transition(&plain, "gm", &action, faces.clone(), &catalog()).unwrap();
        faces.push(4);
        let (done, log) = battle::transition(&protected, "gm", &action, faces, &catalog()).unwrap();
        let control = if kind == "confusion" {
            successes - 1
        } else {
            successes
        };
        assert!(
            control_log.contains(&format!("{control} successes")),
            "{kind}: {control_log}"
        );
        assert!(
            log.contains(&format!("{} successes", control + 1)),
            "{kind}: {log}"
        );
        if kind == "confusion" {
            assert_eq!(
                p(&done, &a).runtime.confusion_resisted,
                done.battle.as_ref().unwrap().round
            );
        }
        if kind == "love" {
            assert_eq!(
                p(&done, &a).runtime.love_resisted_turn,
                a52_flow(&protected).turn
            );
        }
    }
}

#[test]
fn completion_a56_5d_reaction_and_cover_hooks_consume_their_own_replacement() {
    for (kind, name) in [("evade", ""), ("clash", "Tackle"), ("move", "Protect")] {
        let (c, a, t) = setup("Lucky Chant");
        let protected = chant(&c, &t);
        let plain = detection_attack(&c, &a, &t, "Tackle");
        let protected = detection_attack(&protected, &a, &t, "Tackle");
        let action = Action::React {
            combatant_id: t.clone(),
            kind: kind.into(),
            move_name: name.into(),
            reason: "5D reaction replacement".into(),
        };
        let base = rules::dice_count(&plain, &action, &catalog()).unwrap() as usize;
        assert_eq!(
            rules::dice_count(&protected, &action, &catalog()).unwrap() as usize,
            base + 1,
            "{kind}"
        );
        let mut faces = vec![1; base];
        faces[0] = 4;
        faces.push(4);
        let (_, log) = battle::transition(&protected, "gm", &action, faces, &catalog()).unwrap();
        assert!(log.contains("2 successes"), "{kind}: {log}");
    }
    let (mut c, a, t) = setup("Lucky Chant");
    let ally = a49_second(&mut c, &t);
    super::super::sequencing_tests::loyal(&mut c, &t, 4);
    let protected = chant(&c, &t);
    let plain = detection_attack(&c, &a, &ally, "Tackle");
    let protected = detection_attack(&protected, &a, &ally, "Tackle");
    let action = Action::CoverAlly {
        combatant_id: t.clone(),
        ally_id: ally,
        reason: "5D coverer replacement".into(),
    };
    let base = rules::dice_count(&plain, &action, &catalog()).unwrap() as usize;
    assert_eq!(
        rules::dice_count(&protected, &action, &catalog()).unwrap() as usize,
        base + 1
    );
    let mut faces = vec![1; base];
    faces[0] = 4;
    faces.push(4);
    let (_, log) = battle::transition(&protected, "gm", &action, faces, &catalog()).unwrap();
    assert!(log.contains("2 successes"), "{log}");
}

#[test]
fn completion_a56_5d_terrain_and_sourced_toxic_spikes_adapters_preserve_owners() {
    use pokeverse_core::combat::field::{FieldCommand, FieldEvent, TerrainSource};
    let (c, a, t) = setup("Lucky Chant");
    let mut c = chant(&c, &a);
    for id in [&a, &t] {
        super::super::sequencing_tests::loyal(&mut c, id, 3);
        let sid = p(&c, id).sheet_id.clone();
        c.sheets
            .get_mut(&sid)
            .unwrap()
            .workflow
            .as_mut()
            .unwrap()
            .max_will = 2;
    }
    flow_mut_test(&mut c).battlefield.events = vec![FieldEvent {
        id: "terrain-proof".into(),
        target: "".into(),
        kind: "terrain-contest".into(),
        dice: 4,
        difficulty: 0,
        amount: 0,
        damage_type: "Neutral".into(),
        contenders: vec![],
        terrains: vec![
            TerrainSource {
                name: "Grassy Terrain".into(),
                source: a.clone(),
                scope: "all".into(),
            },
            TerrainSource {
                name: "Electric Terrain".into(),
                source: t.clone(),
                scope: "all".into(),
            },
        ],
    }];
    let action = Action::Battlefield {
        command: FieldCommand::Resolve {
            event_id: "terrain-proof".into(),
            accept: true,
        },
        reason: "5D independent terrain contender pools".into(),
    };
    assert_eq!(rules::dice_count(&c, &action, &catalog()).unwrap(), 5);
    let done = battle::transition(&c, "gm", &action, vec![4, 1, 4, 1, 4], &catalog())
        .unwrap()
        .0;
    assert!(a52_flow(&done)
        .battlefield
        .rules
        .iter()
        .any(|r| r.kind == "Grassy Terrain"));
    let (c, a, t) = setup("Lucky Chant");
    let mut c = chant(&c, &a);
    let side = p(&c, &t).side.clone();
    saved_field_rule(
        &mut c,
        "Toxic Spikes",
        &format!("ability:{a}"),
        &format!("side:{side}"),
        None,
        0,
    );
    flow_mut_test(&mut c).battlefield.events = vec![FieldEvent {
        id: "hazard-proof".into(),
        target: t.clone(),
        kind: "toxic-spikes".into(),
        dice: 1,
        difficulty: 0,
        amount: 0,
        damage_type: "Poison".into(),
        contenders: vec![],
        terrains: vec![],
    }];
    let action = Action::Battlefield {
        command: FieldCommand::Resolve {
            event_id: "hazard-proof".into(),
            accept: true,
        },
        reason: "5D recorded hazard owner".into(),
    };
    assert_eq!(rules::dice_count(&c, &action, &catalog()).unwrap(), 2);
    let done = battle::transition(&c, "gm", &action, vec![5, 6], &catalog())
        .unwrap()
        .0;
    assert!(p(&done, &t)
        .runtime
        .statuses
        .iter()
        .any(|s| s.kind == "Badly Poisoned"));
    let mut victim_only = c.clone();
    flow_mut_test(&mut victim_only)
        .battlefield
        .rules
        .retain(|r| r.kind != "Lucky Chant");
    saved_field_rule(
        &mut victim_only,
        "Lucky Chant",
        &format!("field-user:{t}"),
        &format!("combatant:{t}"),
        None,
        0,
    );
    assert_eq!(
        rules::dice_count(&victim_only, &action, &catalog()).unwrap(),
        1,
        "victim mark cannot improve opposing hazard severity"
    );
}

#[test]
fn completion_a56_5d_ally_healing_chance_and_fire_pledge_ticks_use_source_protection() {
    use pokeverse_core::combat::abilities::AbilityEvent;
    let (mut c, a, t) = setup("Lucky Chant");
    let ally = a49_second(&mut c, &a);
    let mut c = chant(&c, &a);
    pm(&mut c, &ally)
        .runtime
        .statuses
        .push(pokeverse_core::combat::Status {
            kind: "Poison".into(),
            detail: "".into(),
            rounds: None,
            progress: 0,
            elapsed_rounds: 0,
        });
    flow_mut_test(&mut c).ability_events = vec![AbilityEvent {
        id: "healer-proof".into(),
        combatant_id: a.clone(),
        target_id: ally.clone(),
        ability: "Healer".into(),
        kind: "extra-heal-chance".into(),
        move_name: "".into(),
        choices: vec!["roll".into()],
    }];
    let action = Action::ResolveAbility {
        event_id: "healer-proof".into(),
        choice: "roll".into(),
        reason: "5D source-owned allied Chance".into(),
    };
    assert_eq!(rules::dice_count(&c, &action, &catalog()).unwrap(), 4);
    let done = battle::transition(&c, "gm", &action, vec![5, 5, 5, 6], &catalog())
        .unwrap()
        .0;
    assert!(p(&done, &ally).runtime.statuses.is_empty());
    let mut c = done;
    c.battle.as_mut().unwrap().round = 2;
    {
        let f = flow_mut_test(&mut c);
        f.order.clear();
        f.queue.clear();
        f.battlefield.end_round = 2;
        f.special.effects.push(special::TimedEffect {
            name: "ongoing:Fire Pledge".into(),
            source: a,
            target: t.clone(),
            rounds: Some(4),
            amount: 2,
            started: 1,
            slot: "".into(),
        });
    }
    let index = a52_flow(&c).special.effects.len() as u32 - 1;
    let action = Action::SpecialMove {
        command: special::SpecialCommand::Tick { index },
        reason: "5D source-owned completion tick".into(),
    };
    assert_eq!(rules::dice_count(&c, &action, &catalog()).unwrap(), 3);
    let before = p(&c, &t).hp;
    let done = battle::transition(&c, "gm", &action, vec![4, 1, 4], &catalog())
        .unwrap()
        .0;
    assert_eq!(p(&done, &t).hp, before - 2);
}

#[test]
fn completion_a56_5d_tactical_reactions_and_stat_chance_adapters_share_eligible_pools() {
    use pokeverse_core::combat::tactics::TacticsCommand;
    let (mut c, a, t) = setup("Lucky Chant");
    let ally = a49_second(&mut c, &a);
    flow_mut_test(&mut c).tactics.enabled = true;
    pm(&mut c, &t).selected_ability = "Gale Wings".into();
    let sid = p(&c, &t).sheet_id.clone();
    c.sheets
        .get_mut(&sid)
        .unwrap()
        .moves
        .push("Air Cutter".into());
    let protected = chant(&c, &t);
    let plain = detection_attack(&c, &a, &t, "Tackle");
    let protected = detection_attack(&protected, &a, &t, "Tackle");
    let action = Action::Tactics {
        command: TacticsCommand::Reaction {
            combatant_id: t.clone(),
            move_name: "Air Cutter".into(),
            target_ids: vec![a.clone(), ally],
        },
        reason: "5D tactical reaction shared Accuracy pool".into(),
    };
    let base = rules::dice_count(&plain, &action, &catalog()).unwrap() as usize;
    assert_eq!(
        rules::dice_count(&protected, &action, &catalog()).unwrap() as usize,
        base + 1
    );
    let mut faces = vec![1; base];
    faces[0] = 4;
    faces.push(4);
    let (_, log) = battle::transition(&protected, "gm", &action, faces, &catalog()).unwrap();
    assert!(log.contains("2 successes"), "{log}");
    let (c, a, t) = setup("Lucky Chant");
    let protected = chant(&c, &a);
    for name in ["Moonblast", "Springtide Storm"] {
        let prepare = |input: &Campaign| {
            let hit = a50_hit(input, &a, &t, name);
            let hit = roll(&hit, "gm", &damage_command(&hit), 1);
            if name == "Springtide Storm" {
                a48_option(&hit, "gm", "Raise the user").unwrap()
            } else {
                hit
            }
        };
        let plain = prepare(&c);
        let hit = prepare(&protected);
        let base = rules::dice_count(&plain, &cmd(&plain), &catalog()).unwrap();
        assert_eq!(
            rules::dice_count(&hit, &cmd(&hit), &catalog()).unwrap(),
            base + 1,
            "{name}"
        );
        let mut faces = vec![5; base as usize];
        faces.push(6);
        let done = battle::transition(&hit, "gm", &cmd(&hit), faces, &catalog())
            .unwrap()
            .0;
        if name == "Moonblast" {
            assert_eq!(stat(&done, &t, "Special"), stat(&hit, &t, "Special") - 1);
        } else {
            assert_eq!(stat(&done, &a, "Strength"), stat(&hit, &a, "Strength") + 1);
        }
    }
}
