use super::*;
use pokeverse_core::combat::forms::{self, FormBuild, FormCommand};
fn pm<'a>(c: &'a mut Campaign, id: &str) -> &'a mut Combatant {
    c.battle
        .as_mut()
        .unwrap()
        .combatants
        .iter_mut()
        .find(|p| p.id == id)
        .unwrap()
}
fn p<'a>(c: &'a Campaign, id: &str) -> &'a Combatant {
    c.battle
        .as_ref()
        .unwrap()
        .combatants
        .iter()
        .find(|p| p.id == id)
        .unwrap()
}
fn setup(species: &str, ability: &str) -> (Campaign, String, String) {
    let (mut c, a, t) = super::special_tests::setup("Tackle");
    let cat = catalog();
    let sp = cat.find("species", "Name", species).unwrap();
    let sid = p(&c, &a).sheet_id.clone();
    let s = c.sheets.get_mut(&sid).unwrap();
    s.species_id = Some(sp["AppId"].as_str().unwrap().into());
    if s.workflow.is_none() {
        s.workflow = Some(pokeverse_core::creation::build(s, &cat));
    }
    if let Some(b) = s.workflow.as_mut() {
        b.allocations.clear();
    }
    s.ability = ability.into();
    s.moves.push("Transform".into());
    pm(&mut c, &a).selected_ability = ability.into();
    c.battle
        .as_mut()
        .unwrap()
        .flow
        .as_mut()
        .unwrap()
        .forms
        .enabled = true;
    forms::initialize(&mut c, &cat).unwrap();
    (c, a, t)
}
fn act(command: FormCommand) -> Action {
    Action::Form {
        command,
        reason: "Reviewed form fixture".into(),
    }
}
fn refresh(c: &Campaign) -> Campaign {
    let mut n = c.clone();
    forms::lifecycle(c, &mut n, &Action::StartTurns, &catalog()).unwrap();
    n
}
fn choose(c: &Campaign, id: &str, kind: &str) -> Campaign {
    let event = c
        .battle
        .as_ref()
        .unwrap()
        .flow
        .as_ref()
        .unwrap()
        .ability_events
        .iter()
        .find(|e| e.kind == kind && e.combatant_id == id)
        .unwrap()
        .clone();
    let mut n = c.clone();
    forms::resolve(&mut n, &event, &event.choices[0], &catalog()).unwrap();
    n.battle
        .as_mut()
        .unwrap()
        .flow
        .as_mut()
        .unwrap()
        .ability_events
        .retain(|e| e.id != event.id);
    n
}
#[test]
fn forms_registry_all_mega_stones_have_exact_distinct_base_and_form_records() {
    let cat = catalog();
    let r = forms::registry();
    let mega = r["mega"].as_object().unwrap();
    assert_eq!(mega.len(), 47);
    for (name, m) in mega {
        assert_ne!(m["base"], m["form"]);
        assert!(cat.find("items", "Name", name).is_some());
        for id in [m["base"].as_str().unwrap(), m["form"].as_str().unwrap()] {
            assert!(cat.find("species", "AppId", id).is_some());
            assert!(!r["species"][id].is_null());
        }
    }
    assert_eq!(r["species"]["0681:aegislash"]["stats"]["Vitality"], 4);
    assert_eq!(
        r["species"]["0681F1:aegislash-blade-form"]["stats"]["Vitality"],
        2
    );
}

#[test]
fn s01_exact_form_builds_use_each_target_json_and_preserve_unmapped_guards() {
    let cat = catalog();
    let review: serde_json::Value = serde_json::from_str(include_str!(
        "../../../../rules/species-fidelity-review.json"
    ))
    .unwrap();
    let mut mapped = 0;
    let mut unmapped = 0;
    let reviewed = review["json_form_stat_review"]["entries"]
        .as_array()
        .unwrap();
    for form in reviewed {
        let id = form["id"].as_str().unwrap();
        let name = form["name"].as_str().unwrap();
        // Start from another exact form so using the source's stats would fail.
        let source = reviewed
            .iter()
            .find(|s| s["number"] == form["number"] && s["id"] != form["id"])
            .unwrap();
        let species = cat
            .find("species", "AppId", source["id"].as_str().unwrap())
            .unwrap();
        let (c, a, _) = setup(
            source["name"].as_str().unwrap(),
            species["Ability1"].as_str().unwrap(),
        );
        let command = act(FormCommand::Prepare {
            combatant_id: a.clone(),
            species_id: id.into(),
            build: FormBuild::default(),
        });
        if forms::registry()["species"][id].is_null() {
            let error = battle::transition(&c, "player", &command, vec![], &cat).unwrap_err();
            assert_eq!(error.code, "manual_rule", "{name}");
            unmapped += 1;
            continue;
        }
        mapped += 1;
        let mut n = decision(&c, "player", command);
        let sheets = serde_json::to_value(&n.sheets).unwrap();
        // Exercise the form-event resolver directly for each reviewed target;
        // natural triggers and owner/GM checks have separate regression coverage.
        let event = pokeverse_core::combat::abilities::AbilityEvent {
            id: "json-form-stat-fixture".into(),
            combatant_id: a.clone(),
            target_id: String::new(),
            ability: p(&n, &a).selected_ability.clone(),
            kind: "form-stat-fixture".into(),
            move_name: String::new(),
            choices: vec![id.into()],
        };
        forms::resolve(&mut n, &event, id, &cat).unwrap();
        let live = rules::base_sheet(&n, p(&n, &a)).unwrap();
        assert_eq!(live.species_id.as_deref(), Some(id));
        for attribute in pokeverse_core::creation::ATTRS {
            assert_eq!(
                live.stats[attribute],
                form["stats"][attribute].as_i64().unwrap() as i32,
                "{name} {attribute}"
            );
            let cap = form["stats"][format!("Max{attribute}")].as_i64().unwrap() as i32;
            let mut attributes = BTreeMap::new();
            attributes.insert(attribute.into(), cap - live.stats[attribute] + 1);
            let invalid = act(FormCommand::Prepare {
                combatant_id: a.clone(),
                species_id: id.into(),
                build: FormBuild {
                    attributes,
                    ..Default::default()
                },
            });
            assert!(
                battle::transition(&c, "player", &invalid, vec![], &cat).is_err(),
                "{name} {attribute} limit"
            );
        }
        assert_eq!(serde_json::to_value(&n.sheets).unwrap(), sheets);
        forms::before_end(&mut n).unwrap();
        assert_eq!(serde_json::to_value(&n.sheets).unwrap(), sheets);
        assert_eq!(
            n.sheets[&p(&n, &a).sheet_id].species_id.as_deref(),
            source["id"].as_str()
        );
        assert_eq!(p(&n, &a).max_hp, p(&c, &a).max_hp);
        assert_eq!(p(&n, &a).selected_ability, p(&c, &a).selected_ability);
    }
    assert_eq!(mapped, 13);
    assert_eq!(unmapped, 21);
}
#[test]
fn forms_multitype_is_owned_exact_species_reversible_and_sheet_preserving() {
    let (c, a, t) = setup("Arceus", "Multitype");
    let sheets = serde_json::to_value(&c.sheets).unwrap();
    let command = act(FormCommand::Type {
        combatant_id: a.clone(),
        type_name: "Fire".into(),
    });
    assert!(battle::transition(&c, "other", &command, vec![], &catalog()).is_err());
    let n = decision(&c, "player", command);
    assert_eq!(
        pokeverse_core::combat::field::live_types(&n, p(&n, &a), &catalog()).unwrap(),
        vec!["Fire"]
    );
    assert_eq!(serde_json::to_value(&n.sheets).unwrap(), sheets);
    let undo = decision(
        &n,
        "gm",
        Action::RollbackBattle {
            event_sequence: n.battle_undo.last().unwrap().event_sequence,
            reason: "Restore type".into(),
        },
    );
    assert!(forms::types(&undo, &a).is_none());
    assert!(battle::transition(
        &c,
        "gm",
        &act(FormCommand::Type {
            combatant_id: t,
            type_name: "Fire".into()
        }),
        vec![],
        &catalog()
    )
    .is_err());
}
#[test]
fn forms_prepared_builds_enforce_budgets_limits_and_preserve_permanent_sheets() {
    let (c, a, _) = setup("Aegislash", "Stance Change");
    let target = "0681F1:aegislash-blade-form".to_string();
    let build = FormBuild {
        attributes: pokeverse_core::creation::ATTRS
            .into_iter()
            .map(|key| (key.into(), i32::MAX))
            .collect(),
        ..Default::default()
    };
    assert!(battle::transition(
        &c,
        "player",
        &act(FormCommand::Prepare {
            combatant_id: a.clone(),
            species_id: target.clone(),
            build
        }),
        vec![],
        &catalog()
    )
    .is_err());
    let n = decision(
        &c,
        "player",
        act(FormCommand::Prepare {
            combatant_id: a.clone(),
            species_id: target,
            build: FormBuild::default(),
        }),
    );
    assert_eq!(
        serde_json::to_value(&n.sheets).unwrap(),
        serde_json::to_value(&c.sheets).unwrap()
    );
}
#[test]
fn forms_imposter_copies_moves_and_attributes_without_copying_hp_or_equipment() {
    let (mut c, a, t) = setup("Ditto", "Imposter");
    let sid = p(&c, &t).sheet_id.clone();
    c.sheets
        .get_mut(&sid)
        .unwrap()
        .stats
        .insert("Strength".into(), 6);
    pm(&mut c, &t).selected_ability = "Levitate".into();
    let hp = p(&c, &a).hp;
    let max = p(&c, &a).max_hp;
    let mut before = c.clone();
    before.battle = None;
    forms::lifecycle(&before, &mut c, &Action::StartTurns, &catalog()).unwrap();
    let n = choose(&c, &a, "form-imposter");
    let s = rules::base_sheet(&n, p(&n, &a)).unwrap();
    assert_eq!(s.stats["Strength"], 6);
    assert!(s.moves.iter().any(|m| m == "Transform"));
    assert_eq!(p(&n, &a).selected_ability, "Levitate");
    assert_eq!((p(&n, &a).hp, p(&n, &a).max_hp), (hp, max));
}
#[test]
fn forms_threshold_core_heals_once_and_persists_without_replacing_library_species() {
    let (mut c, a, _) = setup("Minior", "Shields Down");
    pm(&mut c, &a).hp = 1;
    pm(&mut c, &a).runtime.will = 3;
    let c = refresh(&c);
    let n = choose(&c, &a, "form-core");
    assert_eq!(p(&n, &a).hp, p(&n, &a).max_hp);
    assert!(forms::status_immune(&n, p(&n, &a)));
    assert_eq!(p(&n, &a).runtime.will, 3);
    assert_eq!(n.form_memory[&p(&n, &a).sheet_id], "0774F1:minior-core");
    assert_eq!(
        n.sheets[&p(&n, &a).sheet_id].species_id.as_deref(),
        Some("0774:minior")
    );
    assert!(!refresh(&n)
        .battle
        .unwrap()
        .flow
        .unwrap()
        .ability_events
        .iter()
        .any(|e| e.kind == "form-core"));
}
#[test]
fn forms_ice_face_absorbs_two_damage_and_then_changes_form() {
    let (mut c, a, _) = setup("Eiscue", "Ice Face");
    assert_eq!(forms::damage_guard(&mut c, &a, 1).unwrap(), 0);
    assert_eq!(forms::damage_guard(&mut c, &a, 4).unwrap(), 3);
    let n = choose(&c, &a, "form-ice");
    assert_eq!(forms::types(&n, &a).unwrap(), vec!["Ice"]);
    assert_eq!(forms::damage_guard(&mut n.clone(), &a, 2).unwrap(), 2);
}
#[test]
fn forms_school_arrival_requires_gm_and_is_prevented_by_healing_or_recall() {
    let (mut c, a, _) = setup("Wishiwashi", "Schooling");
    pm(&mut c, &a).hp = 1;
    pm(&mut c, &a).runtime.will = 3;
    let c = refresh(&c);
    let command = act(FormCommand::SchoolArrives {
        combatant_id: a.clone(),
    });
    assert!(battle::transition(&c, "player", &command, vec![], &catalog()).is_err());
    let n = decision(&c, "gm", command.clone());
    assert_eq!(rules::base_sheet(&n, p(&n, &a)).unwrap().rank, "Expert");
    assert_eq!(p(&n, &a).hp, p(&n, &a).max_hp);
    assert_eq!(p(&n, &a).runtime.will, 3);
    let mut healed = c.clone();
    pm(&mut healed, &a).hp = pm(&mut healed, &a).max_hp;
    assert!(battle::transition(&healed, "gm", &command, vec![], &catalog()).is_err());
    let mut recalled = c;
    pm(&mut recalled, &a).deployed = false;
    assert!(battle::transition(&recalled, "gm", &command, vec![], &catalog()).is_err());
}
#[test]
fn forms_tera_shell_is_species_and_full_health_scoped() {
    let (mut c, a, _) = setup("Terapagos (Terastal Form)", "Tera Shell");
    let m = catalog().find("moves", "Name", "Tackle").unwrap();
    pm(&mut c, &a).hp = pm(&mut c, &a).max_hp;
    assert!(forms::tera_shell(&c, p(&c, &a), &m));
    pm(&mut c, &a).hp -= 1;
    assert!(!forms::tera_shell(&c, p(&c, &a), &m));
}
#[test]
fn forms_private_projections_redact_saved_original_equipment() {
    let (c, a, _) = setup("Arceus", "Multitype");
    let mut c = decision(
        &c,
        "player",
        act(FormCommand::Type {
            combatant_id: a.clone(),
            type_name: "Normal".into(),
        }),
    );
    let sid = p(&c, &a).sheet_id.clone();
    c.sheets
        .get_mut(&sid)
        .unwrap()
        .inventory
        .insert("Secret stock".into(), 3);
    c.battle
        .as_mut()
        .unwrap()
        .flow
        .as_mut()
        .unwrap()
        .forms
        .originals
        .get_mut(&a)
        .unwrap()
        .sheet
        .inventory
        .insert("Secret stock".into(), 3);
    c.battle
        .as_mut()
        .unwrap()
        .flow
        .as_mut()
        .unwrap()
        .items
        .enabled = true;
    assert!(
        !serde_json::to_string(&pokeverse_core::privacy::for_player(&c, "other"))
            .unwrap()
            .contains("Secret stock")
    );
    assert!(
        serde_json::to_string(&pokeverse_core::privacy::for_player(&c, "gm"))
            .unwrap()
            .contains("Secret stock")
    );
}
fn mega_fixture(name: &str, stone: &str) -> (Campaign, String, String) {
    let (mut c, a, t) = setup(name, "");
    let sid = p(&c, &a).sheet_id.clone();
    let mut trainer = c.sheets[&sid].clone();
    trainer.id = "mega-trainer".into();
    trainer.kind = "trainer".into();
    trainer.ability.clear();
    c.sheets.insert(trainer.id.clone(), trainer);
    let mut s = c.sheets[&sid].clone();
    s.trainer_id = Some("mega-trainer".into());
    s.inventory.insert(stone.into(), 1);
    let s = pokeverse_core::combat::items::equip(&s, stone, "mega-stone", &catalog()).unwrap();
    c.sheets.insert(sid, s);
    c.battle
        .as_mut()
        .unwrap()
        .flow
        .as_mut()
        .unwrap()
        .items
        .enabled = true;
    pokeverse_core::combat::items::initialize(&mut c, &catalog()).unwrap();
    pm(&mut c, &a).runtime.will = 5;
    c = decision(
        &c,
        "gm",
        act(FormCommand::KeyStone {
            trainer_id: "mega-trainer".into(),
            present: true,
        }),
    );
    (c, a, t)
}
#[test]
fn forms_all_47_mega_stones_activate_exact_forms_and_restore_original_resources() {
    for (stone, mapping) in forms::registry()["mega"].as_object().unwrap() {
        let name = forms::registry()["species"][mapping["base"].as_str().unwrap()]["name"]
            .as_str()
            .unwrap();
        let (mut c, a, _) = mega_fixture(name, stone);
        pm(&mut c, &a).hp = 2;
        pm(&mut c, &a)
            .runtime
            .statuses
            .push(pokeverse_core::combat::Status {
                kind: "Poison".into(),
                detail: "original body".into(),
                rounds: None,
                progress: 0,
                elapsed_rounds: 0,
            });
        let n = decision(
            &c,
            "player",
            act(FormCommand::Mega {
                combatant_id: a.clone(),
                stone: stone.clone(),
            }),
        );
        assert_eq!(
            rules::base_sheet(&n, p(&n, &a))
                .unwrap()
                .species_id
                .as_deref(),
            mapping["form"].as_str(),
            "{stone}"
        );
        assert_eq!(p(&n, &a).hp, p(&n, &a).max_hp);
        assert!(p(&n, &a).runtime.statuses.is_empty());
        assert!(battle::transition(
            &n,
            "player",
            &act(FormCommand::Mega {
                combatant_id: a.clone(),
                stone: stone.clone()
            }),
            vec![],
            &catalog()
        )
        .is_err());
        let mut restored = n.clone();
        forms::before_end(&mut restored).unwrap();
        assert_eq!(p(&restored, &a).hp, 2, "{stone}");
        assert_eq!(p(&restored, &a).runtime.will, 4);
        assert_eq!(p(&restored, &a).runtime.statuses[0].kind, "Poison");
        assert_eq!(
            n.sheets[&p(&n, &a).sheet_id].species_id,
            c.sheets[&p(&c, &a).sheet_id].species_id
        );
    }
}
#[test]
fn forms_mega_klutz_exception_stone_lock_and_fainted_end_rollback() {
    let (mut c, a, _) = mega_fixture("Charizard", "Charizardite X");
    pm(&mut c, &a).selected_ability = "Klutz".into();
    let command = Action::HeldItem {
        command: pokeverse_core::combat::items::ItemCommand::Lose {
            combatant_id: a.clone(),
            unit_id: "mega-stone".into(),
            override_sticky_hold: true,
        },
        reason: "Attempt forbidden removal".into(),
    };
    assert!(battle::transition(&c, "gm", &command, vec![], &catalog()).is_err());
    let mut n = decision(
        &c,
        "player",
        act(FormCommand::Mega {
            combatant_id: a.clone(),
            stone: "Charizardite X".into(),
        }),
    );
    pm(&mut n, &a).hp = 0;
    let ended = decision(&n, "gm", Action::EndBattle);
    assert_eq!(ended.sheets[&p(&ended, &a).sheet_id].hp, 0);
    let undone = decision(
        &ended,
        "gm",
        Action::RollbackBattle {
            event_sequence: ended.battle_undo.last().unwrap().event_sequence,
            reason: "Restore fainted Mega encounter".into(),
        },
    );
    assert_eq!(
        rules::base_sheet(&undone, p(&undone, &a))
            .unwrap()
            .species_id
            .as_deref(),
        Some("0006M2:charizard-mega-x-form")
    );
    assert_eq!(p(&undone, &a).hp, 0);
}
#[test]
fn forms_round_and_switch_triggers_use_printed_conditions() {
    for (name, ability, kind) in [
        ("Darmanitan", "Zen Mode", "form-round"),
        ("Zygarde 10%", "Power Construct", "form-round"),
        ("Morpeko", "Hunger Switch", ""),
    ] {
        let (mut c, a, _) = setup(name, ability);
        pm(&mut c, &a).hp = 1;
        let mut n = c.clone();
        n.battle.as_mut().unwrap().round += 1;
        forms::lifecycle(&c, &mut n, &Action::NextRound, &catalog()).unwrap();
        if kind.is_empty() {
            assert_eq!(
                n.battle
                    .as_ref()
                    .unwrap()
                    .flow
                    .as_ref()
                    .unwrap()
                    .forms
                    .choices[&format!("hunger:{a}")],
                "Hangry"
            );
        } else {
            let n = choose(&n, &a, kind);
            assert_ne!(
                rules::base_sheet(&n, p(&n, &a)).unwrap().species_id,
                c.sheets[&p(&c, &a).sheet_id].species_id
            );
            if ability == "Power Construct" {
                assert_eq!(p(&n, &a).hp, p(&n, &a).max_hp);
            }
        }
    }
    let (c, a, _) = setup("Palafin (Zero Form)", "Zero to Hero");
    let mut n = c.clone();
    pm(&mut n, &a).deployed = false;
    forms::lifecycle(&c, &mut n, &Action::NextRound, &catalog()).unwrap();
    let n = choose(&n, &a, "form-hero");
    assert_eq!(
        n.battle
            .as_ref()
            .unwrap()
            .flow
            .as_ref()
            .unwrap()
            .forms
            .current[&a]
            .sheet
            .species_id
            .as_deref(),
        Some("0964F2:palafin-hero-form")
    );
    assert!(!p(&n, &a).deployed);
}
#[test]
fn forms_stance_categories_and_tera_shift_restore_printed_resources() {
    let (mut c, a, _) = setup("Aegislash", "Stance Change");
    let mut before = c.clone();
    before.battle = None;
    forms::lifecycle(&before, &mut c, &Action::StartTurns, &catalog()).unwrap();
    let n = choose(&c, &a, "form-stance");
    let m = catalog().find("moves", "Name", "Protect").unwrap();
    let blade = n
        .battle
        .as_ref()
        .unwrap()
        .flow
        .as_ref()
        .unwrap()
        .forms
        .current[&a]
        .sheet
        .species_id
        .as_deref()
        == Some("0681F1:aegislash-blade-form");
    assert_eq!(forms::guard_move(&n, &a, &m).is_err(), blade);
    let (mut c, a, _) = setup("Terapagos (Normal Form)", "Tera Shift");
    pm(&mut c, &a).hp = 1;
    pm(&mut c, &a).runtime.will = 0;
    let mut before = c.clone();
    before.battle = None;
    forms::lifecycle(&before, &mut c, &Action::StartTurns, &catalog()).unwrap();
    // The species option precedes decline lexically only in some presentations; select the explicit form.
    let e = c
        .battle
        .as_ref()
        .unwrap()
        .flow
        .as_ref()
        .unwrap()
        .ability_events
        .iter()
        .find(|e| e.kind == "form-tera")
        .unwrap()
        .clone();
    let mut n = c.clone();
    forms::resolve(&mut n, &e, "1024F2:terapagos-terastal-form", &catalog()).unwrap();
    assert_eq!(p(&n, &a).selected_ability, "Tera Shell");
    assert_eq!(p(&n, &a).hp, p(&n, &a).max_hp);
    assert!(p(&n, &a).runtime.will > 0);
}
#[test]
fn forms_as_one_combines_moves_two_passive_channels_and_restores_components() {
    let (mut c, a, t) = setup("Calyrex", "As One");
    let sid = p(&c, &a).sheet_id.clone();
    c.sheets
        .get_mut(&sid)
        .unwrap()
        .workflow
        .as_mut()
        .unwrap()
        .available_abilities
        .push("Adaptability".into());
    pm(&mut c, &t).side = p(&c, &a).side.clone();
    pm(&mut c, &t).selected_ability = "Technician".into();
    let command = act(FormCommand::Union {
        combatant_id: a.clone(),
        partner_id: t.clone(),
        species_id: "0898F1:calyrex-ice-rider-form".into(),
        first_ability: "Adaptability".into(),
        second_ability: "Technician".into(),
    });
    assert!(battle::transition(&c, "player", &command, vec![], &catalog()).is_err());
    let n = decision(&c, "gm", command);
    assert!(p(&n, &a).has_ability("Adaptability") && p(&n, &a).has_ability("Technician"));
    assert!(!p(&n, &t).deployed);
    let m = catalog().find("moves", "Name", "Tackle").unwrap();
    assert_eq!(
        pokeverse_core::combat::abilities::damage_bonus(&n, p(&n, &a), &m, true, &BTreeMap::new()),
        2
    );
    let mut ended = n.clone();
    forms::before_end(&mut ended).unwrap();
    assert!(p(&ended, &t).deployed);
    assert!(!p(&ended, &a).has_ability("Technician"));
}
#[test]
fn forms_commander_redirects_damage_and_blocks_the_allied_dondozo() {
    let (mut c, a, t) = setup("Tatsugiri (Curly Form)", "Commander");
    pm(&mut c, &t).side = p(&c, &a).side.clone();
    let sid = p(&c, &t).sheet_id.clone();
    c.sheets.get_mut(&sid).unwrap().species_id = Some(
        catalog().find("species", "Name", "Dondozo").unwrap()["AppId"]
            .as_str()
            .unwrap()
            .into(),
    );
    let mut before = c.clone();
    before.battle = None;
    forms::lifecycle(&before, &mut c, &Action::StartTurns, &catalog()).unwrap();
    let c = choose(&c, &a, "form-commander");
    assert!(forms::blocks_recall(&c, &t));
    assert_eq!(forms::stat_bonus(&c, p(&c, &t), "Defense"), 2);
    let mut n = c.clone();
    pm(&mut n, &a).hp -= 3;
    forms::redirect_losses(&c, &mut n).unwrap();
    assert_eq!(p(&n, &a).hp, p(&c, &a).hp);
    assert_eq!(p(&n, &t).hp, p(&c, &t).hp - 3);
}
#[test]
fn forms_illusion_breaks_on_damage_and_disguise_remains_once_per_scene() {
    let (mut c, a, t) = setup("Zoroark", "Illusion");
    pm(&mut c, &t).side = p(&c, &a).side.clone();
    pm(&mut c, &t).owner_id = p(&c, &a).owner_id.clone();
    let mut before = c.clone();
    before.battle = None;
    forms::lifecycle(&before, &mut c, &Action::StartTurns, &catalog()).unwrap();
    let c = choose(&c, &a, "form-illusion");
    let mut n = c.clone();
    pm(&mut n, &a).hp -= 1;
    forms::lifecycle(&c, &mut n, &Action::StartTurns, &catalog()).unwrap();
    assert!(!n
        .battle
        .as_ref()
        .unwrap()
        .flow
        .as_ref()
        .unwrap()
        .forms
        .choices
        .contains_key(&format!("illusion:{a}")));
    let (mut c, a, _) = setup("Mimikyu", "Disguise");
    assert_eq!(
        pokeverse_core::combat::extra::disguise(&mut c, &a, 5).unwrap(),
        0
    );
    assert_eq!(
        pokeverse_core::combat::extra::disguise(&mut c, &a, 5).unwrap(),
        5
    );
}
#[test]
fn forms_rks_and_masks_require_gm_evidence_without_inventing_stock() {
    for (species, ability, kind, value) in [
        ("Silvally", "RKS System", "disc", "Electric"),
        ("Ogerpon (Teal Mask Form)", "Embody Aspect", "mask", "Teal"),
    ] {
        let (c, a, _) = setup(species, ability);
        let command = act(FormCommand::Equipment {
            combatant_id: a.clone(),
            kind: kind.into(),
            value: value.into(),
        });
        assert!(battle::transition(&c, "player", &command, vec![], &catalog()).is_err());
        let n = decision(&c, "gm", command);
        assert_eq!(n.sheets, c.sheets);
        if kind == "disc" {
            assert_eq!(forms::types(&n, &a).unwrap(), vec!["Electric"]);
        } else {
            assert_eq!(forms::stat_bonus(&n, p(&n, &a), "Dexterity"), 2);
        }
    }
}
#[tokio::test]
async fn forms_room_owner_receipts_stale_reconnect_persistence_privacy_and_rollback() {
    use crate::room;
    use pokeverse_core::store::Store;
    use std::{
        sync::{Arc, Mutex},
        time::Duration,
    };
    async fn send(remote: &room::Remote, command: Command) -> Result<Campaign> {
        let (tx, rx) = tokio::sync::oneshot::channel();
        remote.sender.send((command, tx)).await.unwrap();
        tokio::time::timeout(Duration::from_secs(5), rx)
            .await
            .unwrap()
            .unwrap()
    }
    let dirs: Vec<_> = (0..4).map(|_| tempfile::tempdir().unwrap()).collect();
    let stores: Vec<_> = dirs
        .iter()
        .map(|d| Arc::new(Mutex::new(Store::open(d.path()).unwrap())))
        .collect();
    let ids: Vec<_> = stores
        .iter()
        .map(|s| s.lock().unwrap().player_id.clone())
        .collect();
    let (mut c, a, _) = setup("Arceus", "Multitype");
    c.host_id = ids[0].clone();
    c.gm_id = ids[2].clone();
    pm(&mut c, &a).owner_id = ids[1].clone();
    let sid = p(&c, &a).sheet_id.clone();
    c.sheets.get_mut(&sid).unwrap().owner_id = ids[1].clone();
    c.sheets
        .get_mut(&sid)
        .unwrap()
        .inventory
        .insert("Owner stock".into(), 1);
    c.battle
        .as_mut()
        .unwrap()
        .flow
        .as_mut()
        .unwrap()
        .items
        .enabled = true;
    c.battle
        .as_mut()
        .unwrap()
        .flow
        .as_mut()
        .unwrap()
        .forms
        .originals
        .clear();
    forms::initialize(&mut c, &catalog()).unwrap();
    stores[0].lock().unwrap().put_campaign(&c).unwrap();
    let cat = Arc::new(catalog());
    let mut hosted = room::start(
        stores[0].clone(),
        cat.clone(),
        c.id.clone(),
        0,
        Arc::new(|_, _| {}),
    )
    .await
    .unwrap();
    let request = JoinRequest {
        address: hosted.info.address.replace("<host-ip>", "127.0.0.1"),
        token: hosted.info.token.clone(),
    };
    let (owner, _) = room::join(
        stores[1].clone(),
        cat.clone(),
        request.clone(),
        Arc::new(|_, _| {}),
    )
    .await
    .unwrap();
    let (gm, _) = room::join(
        stores[2].clone(),
        cat.clone(),
        request.clone(),
        Arc::new(|_, _| {}),
    )
    .await
    .unwrap();
    let (observer, welcome) = room::join(
        stores[3].clone(),
        cat.clone(),
        request.clone(),
        Arc::new(|_, _| {}),
    )
    .await
    .unwrap();
    assert!(!serde_json::to_string(&welcome)
        .unwrap()
        .contains("Owner stock"));
    let command = Command {
        id: "form-fire".into(),
        expected_revision: c.revision,
        action: act(FormCommand::Type {
            combatant_id: a.clone(),
            type_name: "Fire".into(),
        }),
    };
    let changed = send(&owner, command.clone()).await.unwrap();
    assert_eq!(forms::types(&changed, &a).unwrap(), vec!["Fire"]);
    assert_eq!(
        send(&owner, command.clone()).await.unwrap().revision,
        changed.revision
    );
    let mut foreign = command.clone();
    foreign.id = "foreign-form".into();
    foreign.expected_revision = changed.revision;
    assert_eq!(
        send(&observer, foreign).await.unwrap_err().code,
        "permission"
    );
    let mut stale = command.clone();
    stale.id = "stale-form".into();
    assert_eq!(send(&owner, stale).await.unwrap_err().code, "stale");
    owner.task.abort();
    let _ = owner.task.await;
    let (owner, reconnected) = room::join(stores[1].clone(), cat, request, Arc::new(|_, _| {}))
        .await
        .unwrap();
    assert_eq!(forms::types(&reconnected, &a).unwrap(), vec!["Fire"]);
    let persisted = stores[0].lock().unwrap().campaigns().unwrap().remove(0);
    assert_eq!(forms::types(&persisted, &a).unwrap(), vec!["Fire"]);
    assert_eq!(persisted.sheets[&sid].species_id, c.sheets[&sid].species_id);
    let rolled = send(
        &gm,
        Command {
            id: "undo-form".into(),
            expected_revision: changed.revision,
            action: Action::RollbackBattle {
                event_sequence: changed.battle_undo.last().unwrap().event_sequence,
                reason: "Restore the former battle typing".into(),
            },
        },
    )
    .await
    .unwrap();
    assert!(forms::types(&rolled, &a).is_none());
    let _ = hosted.host.shutdown.send(true);
    owner.task.abort();
    gm.task.abort();
    observer.task.abort();
    let _ = owner.task.await;
    let _ = gm.task.await;
    let _ = observer.task.await;
    if let Some(stop) = hosted.stop.take() {
        let _ = stop.send(());
    }
    drop(hosted);
    tokio::time::timeout(Duration::from_secs(5), async {
        while stores.iter().any(|s| Arc::strong_count(s) > 1) {
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap();
}
#[test]
fn forms_new_battle_gates_preserve_item_and_event_engines_and_missing_state() {
    let (c, a, t) = setup("Arceus", "Multitype");
    let sheet_ids = vec![p(&c, &a).sheet_id.clone(), p(&c, &t).sheet_id.clone()];
    let ended = decision(&c, "gm", Action::EndBattle);
    for engine in [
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
    ] {
        let mut c = ended.clone();
        c.engine = engine.into();
        let n = decision(
            &c,
            "gm",
            Action::StartBattle {
                environment: None,
                sheet_ids: sheet_ids.clone(),
                sides: BTreeMap::new(),
            },
        );
        let flow = n.battle.as_ref().unwrap().flow.as_ref().unwrap();
        assert_eq!(
            flow.entry_hazards,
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
                ENTRY_HAZARDS_ENGINE
            ]
            .contains(&engine)
        );
        assert_eq!(
            flow.completion.blocks.contains("MOVE-A59"),
            engine == ENGINE
        );
        assert_eq!(
            flow.completion.blocks.contains("MOVE-A58"),
            [ENGINE, SCENE_OPS_ENGINE].contains(&engine)
        );
        assert_eq!(
            flow.completion.blocks.contains("MOVE-A57"),
            [ENGINE, SCENE_OPS_ENGINE, ITEM_OPS_ENGINE].contains(&engine)
        );
        assert_eq!(
            flow.completion.blocks.contains("MOVE-A56"),
            [ENGINE, SCENE_OPS_ENGINE, ITEM_OPS_ENGINE, FIELD_OPS_ENGINE].contains(&engine)
        );
        assert_eq!(
            flow.completion.blocks.contains("MOVE-A55"),
            [
                ENGINE,
                SCENE_OPS_ENGINE,
                ITEM_OPS_ENGINE,
                FIELD_OPS_ENGINE,
                TRIGGER_OPS_ENGINE
            ]
            .contains(&engine)
        );
        assert_eq!(
            flow.completion.blocks.contains("MOVE-A54"),
            [
                ENGINE,
                SCENE_OPS_ENGINE,
                ITEM_OPS_ENGINE,
                FIELD_OPS_ENGINE,
                TRIGGER_OPS_ENGINE,
                DELAYED_OPS_ENGINE
            ]
            .contains(&engine)
        );
        assert_eq!(
            flow.completion.blocks.contains("MOVE-A53"),
            [
                ENGINE,
                SCENE_OPS_ENGINE,
                ITEM_OPS_ENGINE,
                FIELD_OPS_ENGINE,
                TRIGGER_OPS_ENGINE,
                DELAYED_OPS_ENGINE,
                ALLIED_OPS_ENGINE
            ]
            .contains(&engine)
        );
        assert_eq!(
            flow.completion.blocks.contains("MOVE-A52"),
            [
                ENGINE,
                SCENE_OPS_ENGINE,
                ITEM_OPS_ENGINE,
                FIELD_OPS_ENGINE,
                TRIGGER_OPS_ENGINE,
                DELAYED_OPS_ENGINE,
                ALLIED_OPS_ENGINE,
                INITIATIVE_OPS_ENGINE
            ]
            .contains(&engine)
        );
        assert_eq!(
            flow.completion.blocks.contains("MOVE-A51"),
            [
                ENGINE,
                SCENE_OPS_ENGINE,
                ITEM_OPS_ENGINE,
                FIELD_OPS_ENGINE,
                TRIGGER_OPS_ENGINE,
                DELAYED_OPS_ENGINE,
                ALLIED_OPS_ENGINE,
                INITIATIVE_OPS_ENGINE,
                CONDITION_OPS_ENGINE
            ]
            .contains(&engine)
        );
        assert_eq!(
            flow.completion.blocks.contains("MOVE-A50"),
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
                DAMAGE_OPS_ENGINE
            ]
            .contains(&engine)
        );
        assert_eq!(
            flow.completion.blocks.contains("MOVE-A49"),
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
                TYPE_OPS_ENGINE
            ]
            .contains(&engine)
        );
        assert_eq!(
            flow.completion.blocks.contains("MOVE-A48"),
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
                STAT_OPS_ENGINE
            ]
            .contains(&engine)
        );
        assert_eq!(
            flow.completion.blocks.contains("MOVE-A47"),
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
                JUDGMENT_ENGINE
            ]
            .contains(&engine)
        );
        assert_eq!(
            flow.completion.blocks.contains("MOVE-A46"),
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
                METRONOME_ENGINE
            ]
            .contains(&engine)
        );
        assert_eq!(
            flow.completion.blocks.contains("MOVE-A45"),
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
                HOLD_HANDS_ENGINE
            ]
            .contains(&engine)
        );
        assert_eq!(
            flow.completion.blocks.contains("MOVE-A44"),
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
                ORDER_UP_ENGINE
            ]
            .contains(&engine)
        );
        assert_eq!(
            flow.completion.blocks.contains("MOVE-A43"),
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
                CRASH_MOVES_ENGINE
            ]
            .contains(&engine)
        );
        assert_eq!(
            flow.completion.blocks.contains("MOVE-A42"),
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
                ELECTRIFY_ENGINE
            ]
            .contains(&engine)
        );
        assert_eq!(
            flow.completion.blocks.contains("MOVE-A41"),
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
                NORMAL_ELECTRIC_ENGINE
            ]
            .contains(&engine)
        );
        assert_eq!(
            flow.completion.blocks.contains("MOVE-A40"),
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
                MAGNET_RISE_ENGINE
            ]
            .contains(&engine)
        );
        assert_eq!(
            flow.completion.blocks.contains("MOVE-A39"),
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
                MAGIC_POWDER_ENGINE
            ]
            .contains(&engine)
        );
        assert_eq!(
            flow.completion.blocks.contains("MOVE-A38"),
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
                EXPLOSION_MOVES_ENGINE
            ]
            .contains(&engine)
        );
        assert_eq!(
            flow.completion.blocks.contains("MOVE-A37"),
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
                FALSE_SWIPE_ENGINE
            ]
            .contains(&engine)
        );
        assert_eq!(
            flow.completion.blocks.contains("MOVE-A36"),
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
                FICKLE_BEAM_ENGINE
            ]
            .contains(&engine)
        );
        assert_eq!(
            flow.completion.blocks.contains("MOVE-A35"),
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
                TELEKINESIS_MOVES_ENGINE
            ]
            .contains(&engine)
        );
        assert_eq!(
            flow.completion.blocks.contains("MOVE-A34"),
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
                DETECTION_MOVES_ENGINE
            ]
            .contains(&engine)
        );
        assert_eq!(
            flow.completion.blocks.contains("MOVE-A33"),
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
                STAT_RESET_MOVES_ENGINE
            ]
            .contains(&engine)
        );
        assert_eq!(
            flow.completion.blocks.contains("MOVE-A32"),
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
                SHELTER_ENGINE
            ]
            .contains(&engine)
        );
        assert_eq!(
            flow.completion.blocks.contains("MOVE-A31"),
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
                DRAGON_CHEER_ENGINE
            ]
            .contains(&engine)
        );
        assert_eq!(
            flow.completion.blocks.contains("MOVE-A30"),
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
                LASER_FOCUS_ENGINE
            ]
            .contains(&engine)
        );
        assert_eq!(
            flow.completion.blocks.contains("MOVE-A29"),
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
                CHARGE_MOVE_ENGINE
            ]
            .contains(&engine)
        );
        assert_eq!(
            flow.completion.blocks.contains("MOVE-A28"),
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
                SELF_AUXILIARY_MOVES_ENGINE
            ]
            .contains(&engine)
        );
        assert_eq!(
            flow.completion.blocks.contains("MOVE-A27"),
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
                TAR_SHOT_ENGINE
            ]
            .contains(&engine)
        );
        assert_eq!(
            flow.completion.blocks.contains("MOVE-A26"),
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
                SPORT_FIELDS_ENGINE
            ]
            .contains(&engine)
        );
        assert_eq!(
            flow.completion.blocks.contains("MOVE-A25"),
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
                AURA_WHEEL_ENGINE
            ]
            .contains(&engine)
        );
        assert_eq!(
            flow.completion.blocks.contains("MOVE-A24"),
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
                FIRST_IMPRESSION_ENGINE
            ]
            .contains(&engine)
        );
        assert_eq!(
            flow.completion.blocks.contains("MOVE-A23"),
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
                TERRAIN_REACTION_ENGINE
            ]
            .contains(&engine)
        );
        assert_eq!(
            flow.completion.blocks.contains("MOVE-A22"),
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
                SPIDER_WEB_ENGINE
            ]
            .contains(&engine)
        );
        assert_eq!(
            flow.completion.blocks.contains("MOVE-A21"),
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
                BATTLEFIELD_SUPPORT_ENGINE
            ]
            .contains(&engine)
        );
        assert_eq!(
            flow.completion.blocks.contains("MOVE-A20"),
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
                PARTNER_MOVES_ENGINE
            ]
            .contains(&engine)
        );
        assert_eq!(
            flow.completion.blocks.contains("MOVE-A19"),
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
                EXISTING_MOVE_COMPLETION_ENGINE
            ]
            .contains(&engine)
        );
        assert_eq!(
            flow.completion.blocks.contains("MOVE-A18"),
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
                RANGE_IMMUNITY_MOVES_ENGINE
            ]
            .contains(&engine)
        );
        assert_eq!(
            flow.completion.blocks.contains("MOVE-A17"),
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
                BYPASS_ATTACKS_ENGINE
            ]
            .contains(&engine)
        );
        assert_eq!(
            flow.completion.blocks.contains("MOVE-A16"),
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
                MOVE_HISTORY_ENGINE
            ]
            .contains(&engine)
        );
        assert_eq!(
            flow.completion.blocks.contains("MOVE-A15"),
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
                MOVE_RESTRICTIONS_ENGINE
            ]
            .contains(&engine)
        );
        assert_eq!(
            flow.completion.blocks.contains("MOVE-A14"),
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
                COST_STAT_MOVES_ENGINE
            ]
            .contains(&engine)
        );
        assert_eq!(
            flow.completion.blocks.contains("MOVE-A13"),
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
                CONTEXT_DAMAGE_MOVES_ENGINE
            ]
            .contains(&engine)
        );
        assert_eq!(
            flow.completion.blocks.contains("MOVE-A12"),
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
                FIELD_CLEANSE_MOVES_ENGINE
            ]
            .contains(&engine)
        );
        assert_eq!(
            flow.completion.blocks.contains("MOVE-A11"),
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
                STACK_STAT_MOVES_ENGINE
            ]
            .contains(&engine)
        );
        assert_eq!(
            flow.completion.blocks.contains("MOVE-A10"),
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
                ACCURACY_LOSS_MOVES_ENGINE
            ]
            .contains(&engine)
        );
        assert_eq!(
            flow.completion.blocks.contains("MOVE-A09"),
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
                DAMAGE_RULE_ATTACKS_ENGINE
            ]
            .contains(&engine)
        );
        assert_eq!(
            flow.completion.blocks.contains("MOVE-A08"),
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
                SUPPORT_STAT_MOVES_ENGINE
            ]
            .contains(&engine)
        );
        assert_eq!(
            flow.completion.blocks.contains("MOVE-A07"),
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
                REMAINING_STAT_ATTACKS_ENGINE
            ]
            .contains(&engine)
        );
        assert_eq!(
            flow.completion.blocks.contains("MOVE-A06"),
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
                ORDINARY_ATTACKS_ENGINE
            ]
            .contains(&engine)
        );
        assert_eq!(
            flow.completion.blocks.contains("MOVE-A05"),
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
                ONGOING_EXCEPTIONS_ENGINE
            ]
            .contains(&engine)
        );
        assert_eq!(
            flow.completion.blocks.contains("MOVE-A04"),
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
                ONGOING_MOVES_ENGINE
            ]
            .contains(&engine)
        );
        assert_eq!(
            flow.completion.blocks.contains("MOVE-A03"),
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
                BASIC_BLOCK_ENGINE
            ]
            .contains(&engine)
        );
        assert_eq!(
            flow.damaging_stats.enabled,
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
                DAMAGING_STATS_ENGINE
            ]
            .contains(&engine)
        );
        assert_eq!(
            flow.battlefield_review,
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
                BATTLEFIELD_REVIEW_ENGINE
            ]
            .contains(&engine)
        );
        assert_eq!(
            flow.direct_status,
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
                CURE_PROTECTION_ENGINE,
                RECURRING_STATUS_ENGINE,
                COMPOUND_STATUS_ENGINE,
                CHANCE_STATUS_ENGINE,
                DIRECT_STATUS_ENGINE
            ]
            .contains(&engine)
        );
        assert_eq!(
            flow.chance_status,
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
                CURE_PROTECTION_ENGINE,
                RECURRING_STATUS_ENGINE,
                COMPOUND_STATUS_ENGINE,
                CHANCE_STATUS_ENGINE
            ]
            .contains(&engine)
        );
        assert_eq!(
            flow.compound.enabled,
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
                CURE_PROTECTION_ENGINE,
                RECURRING_STATUS_ENGINE,
                COMPOUND_STATUS_ENGINE
            ]
            .contains(&engine)
        );
        assert_eq!(
            flow.recurring.enabled,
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
                CURE_PROTECTION_ENGINE,
                RECURRING_STATUS_ENGINE
            ]
            .contains(&engine)
        );
        assert_eq!(
            flow.battlefield_review,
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
                BATTLEFIELD_REVIEW_ENGINE
            ]
            .contains(&engine)
        );
        assert_eq!(
            flow.cure_protection,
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
                CURE_PROTECTION_ENGINE
            ]
            .contains(&engine)
        );
        assert_eq!(
            flow.spite,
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
                CURE_PROTECTION_ENGINE,
                RECURRING_STATUS_ENGINE,
                COMPOUND_STATUS_ENGINE,
                CHANCE_STATUS_ENGINE,
                DIRECT_STATUS_ENGINE,
                WILL_ENGINE,
                SPITE_ENGINE
            ]
            .contains(&engine)
        );
        assert_eq!(
            flow.will_drains,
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
                CURE_PROTECTION_ENGINE,
                RECURRING_STATUS_ENGINE,
                COMPOUND_STATUS_ENGINE,
                CHANCE_STATUS_ENGINE,
                DIRECT_STATUS_ENGINE,
                WILL_ENGINE
            ]
            .contains(&engine)
        );
        assert_eq!(
            flow.status_escalation,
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
                CURE_PROTECTION_ENGINE,
                RECURRING_STATUS_ENGINE,
                COMPOUND_STATUS_ENGINE,
                CHANCE_STATUS_ENGINE,
                DIRECT_STATUS_ENGINE,
                WILL_ENGINE,
                SPITE_ENGINE,
                STATUS_ENGINE
            ]
            .contains(&engine)
        );
        assert_eq!(
            flow.identity_moves,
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
                CURE_PROTECTION_ENGINE,
                RECURRING_STATUS_ENGINE,
                COMPOUND_STATUS_ENGINE,
                CHANCE_STATUS_ENGINE,
                DIRECT_STATUS_ENGINE,
                WILL_ENGINE,
                SPITE_ENGINE,
                STATUS_ENGINE,
                IDENTITY_ENGINE
            ]
            .contains(&engine)
        );
        assert_eq!(
            flow.interaction_rules,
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
                INTERACTION_ENGINE
            ]
            .contains(&engine)
        );
        assert_eq!(
            flow.items.completion.enabled,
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
                ITEM_COMPLETION_ENGINE
            ]
            .contains(&engine)
        );
        assert_eq!(
            flow.house_rules,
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
                GROUP_RULES_ENGINE
            ]
            .contains(&engine)
        );
        assert_eq!(
            flow.forms.enabled,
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
                FORM_ENGINE
            ]
            .contains(&engine)
        );
        assert_eq!(
            flow.information.enabled,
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
                INFORMATION_ENGINE
            ]
            .contains(&engine)
        );
        assert_eq!(
            flow.standalone.enabled,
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
                STANDALONE_ENGINE
            ]
            .contains(&engine)
        );
        assert_eq!(flow.items.enabled, engine != EVENT_ENGINE);
        assert!(flow.events.enabled);
        let mut data = serde_json::to_value(&n).unwrap();
        data["battle"]["flow"]
            .as_object_mut()
            .unwrap()
            .remove("forms");
        data["battle"]["flow"]
            .as_object_mut()
            .unwrap()
            .remove("interaction_rules");
        data.as_object_mut().unwrap().remove("form_memory");
        let old: Campaign = serde_json::from_value(data).unwrap();
        assert!(!forms::enabled(&old));
        assert!(!pokeverse_core::combat::interactions::enabled(&old));
        assert!(old.form_memory.is_empty());
    }
}
#[test]
fn forms_transform_uses_the_move_pipeline_and_preserves_user_skills_rank_and_resources() {
    use super::targeting_tests::roll;
    let (mut c, a, t) = setup("Ditto", "");
    let sid = p(&c, &t).sheet_id.clone();
    c.sheets
        .get_mut(&sid)
        .unwrap()
        .stats
        .insert("Strength".into(), 6);
    c.sheets.get_mut(&sid).unwrap().rank = "Master".into();
    let original = rules::base_sheet(&c, p(&c, &a)).unwrap();
    let hp = p(&c, &a).hp;
    let c = decision(
        &c,
        "player",
        act(FormCommand::Choose {
            combatant_id: a.clone(),
            target_id: t,
        }),
    );
    let c = roll(
        &c,
        "player",
        &Action::Accuracy {
            combatant_id: a.clone(),
            target_id: Some(a.clone()),
            move_name: "Transform".into(),
            pool_modifier: 0,
            success_modifier: 0,
            reason: "Transform into the chosen visible model".into(),
        },
        4,
    );
    let sequence = c.battle.as_ref().unwrap().flow.as_ref().unwrap().queue[0].sequence;
    let n = roll(
        &c,
        "player",
        &Action::ResolveEffect {
            sequence,
            reason: "Copy the frozen model attributes and moves".into(),
        },
        4,
    );
    let s = rules::base_sheet(&n, p(&n, &a)).unwrap();
    assert_eq!(s.stats["Strength"], 6);
    assert_eq!(s.skills, original.skills);
    assert_eq!(s.rank, original.rank);
    assert_eq!(p(&n, &a).hp, hp);
}
#[test]
fn forms_gulp_missile_tracks_form_and_gm_recorded_retaliation_once() {
    let (mut c, a, t) = setup("Cramorant", "Gulp Missile");
    let mut q = pokeverse_core::combat::QueuedAction {
        response_to: None,
        actor_id: a.clone(),
        target_id: t.clone(),
        move_name: "Surf".into(),
        sequence: 1,
        successes: 1,
        critical: false,
        timing: "normal".into(),
        priority: 0,
        cancelled: false,
        damage_done: true,
        damage: 1,
        raw_damage_successes: 1,
        ice: false,
        targets: vec![],
        field_scope: None,
        shared_dice: vec![],
        damage_modifiers: None,
        defense_key: String::new(),
        damage_context: None,
        special_index: 0,
        sequencing_penalty: false,
        sheer_force: false,
    };
    let before = p(&c, &t).hp;
    pm(&mut c, &t).hp -= 1;
    let m = catalog().find("moves", "Name", "Surf").unwrap();
    forms::hit(&mut c, &q, &m, &catalog(), before).unwrap();
    assert_eq!(
        rules::base_sheet(&c, p(&c, &a))
            .unwrap()
            .species_id
            .as_deref(),
        Some("0845F1:cramorant-gulping-form")
    );
    q.actor_id = t.clone();
    q.target_id = a.clone();
    c.battle.as_mut().unwrap().flow.as_mut().unwrap().queue = vec![q];
    let mut damaged = c.clone();
    pm(&mut damaged, &a).hp -= 1;
    forms::lifecycle(
        &c,
        &mut damaged,
        &Action::Damage {
            combatant_id: t.clone(),
            sequence: 1,
            pool_modifier: 0,
            success_modifier: 0,
            damage_modifier: 0,
            reason: "Hit the loaded Cramorant".into(),
        },
        &catalog(),
    )
    .unwrap();
    let command = act(FormCommand::Missile {
        combatant_id: a.clone(),
        target_id: t.clone(),
        status: None,
    });
    let n = battle::transition(&damaged, "gm", &command, vec![4, 4], &catalog())
        .unwrap()
        .0;
    assert_eq!(p(&n, &t).hp, p(&damaged, &t).hp - 2);
    assert_eq!(
        rules::base_sheet(&n, p(&n, &a))
            .unwrap()
            .species_id
            .as_deref(),
        Some("0845:cramorant")
    );
    assert!(battle::transition(&n, "gm", &command, vec![4, 4], &catalog()).is_err());
}
#[test]
fn forms_teraform_zero_removes_field_effects_and_negates_ordinary_abilities() {
    use pokeverse_core::combat::{ability_changes, field};
    let (mut c, a, t) = setup("Terapagos (Stellar Form)", "Teraform Zero");
    pm(&mut c, &t).selected_ability = "Levitate".into();
    let flow = c.battle.as_mut().unwrap().flow.as_mut().unwrap();
    flow.ability_changes.enabled = true;
    flow.battlefield.natural = Some(field::Weather::Sunny);
    let before = c.clone();
    ability_changes::lifecycle(&before, &mut c, &catalog()).unwrap();
    forms::lifecycle(&before, &mut c, &Action::StartTurns, &catalog()).unwrap();
    assert!(p(&c, &t).selected_ability.is_empty());
    assert_eq!(p(&c, &a).selected_ability, "Teraform Zero");
    assert_eq!(field::weather(&c, None), None);
    pm(&mut c, &a).deployed = false;
    let before = c.clone();
    ability_changes::lifecycle(&before, &mut c, &catalog()).unwrap();
    assert_eq!(p(&c, &t).selected_ability, "Levitate");
    assert_eq!(field::weather(&c, None), None);
}
