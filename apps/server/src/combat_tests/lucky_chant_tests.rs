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
