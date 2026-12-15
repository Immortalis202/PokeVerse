use super::*;
use pokeverse_core::points;
fn funded(owner: &str) -> Sheet {
    let mut t = trainer("Rookie");
    t.owner_id = owner.into();
    t.xp = 77;
    let mut req = request(&t, "award", None);
    req.amount = 100;
    rules::apply(Some(&t), None, &req, &catalog(), Some(("campaign", "gm"))).unwrap()
}
fn transfer(t: &Sheet, p: &Sheet, amount: i32) -> PointTransferRequest {
    PointTransferRequest {
        kind: "point_transfer".into(),
        operation_id: id(),
        trainer_id: t.id.clone(),
        pokemon_id: p.id.clone(),
        trainer_revision: t.revision,
        pokemon_revision: p.revision,
        catalog_hash: catalog().hash,
        amount,
        reason: "Player distribution".into(),
    }
}
#[test]
fn pool_distribution_conserves_points_and_preserves_legacy_resources() {
    let cat = catalog();
    let t = funded("player");
    let mut p = pokemon(&t, "Pikachu");
    p.hp = 0;
    p.workflow.as_mut().unwrap().will = 0;
    let q = pokemon(&t, "Charmander");
    let a = points::apply(&t, &p, &transfer(&t, &p, 40), &cat).unwrap();
    let b = points::apply(&a.trainer, &q, &transfer(&a.trainer, &q, 30), &cat).unwrap();
    assert_eq!(b.trainer.workflow.as_ref().unwrap().training_points, 30);
    assert_eq!(a.pokemon.workflow.as_ref().unwrap().training_points, 40);
    assert_eq!(b.pokemon.workflow.as_ref().unwrap().training_points, 30);
    assert_eq!(b.trainer.xp, 77);
    assert_eq!(a.pokemon.hp, 0);
    assert_eq!(a.pokemon.workflow.as_ref().unwrap().will, 0);
    assert_eq!(a.pokemon.stats, p.stats);
    assert_eq!(a.pokemon.moves, p.moves);
    for amount in [-1, 0, 101, 100001] {
        assert!(points::apply(&t, &p, &transfer(&t, &p, amount), &cat).is_err());
    }
    let mut wrong = p.clone();
    wrong.owner_id = "other".into();
    assert!(points::apply(&t, &wrong, &transfer(&t, &wrong, 1), &cat).is_err());
    wrong = p.clone();
    wrong.trainer_id = Some(id());
    assert!(points::apply(&t, &wrong, &transfer(&t, &wrong, 1), &cat).is_err());
    let mut stale = transfer(&t, &p, 1);
    stale.trainer_revision += 1;
    assert_eq!(
        points::apply(&t, &p, &stale, &cat).unwrap_err().code,
        "stale"
    );
    let mut stale = transfer(&t, &p, 1);
    stale.pokemon_revision += 1;
    assert_eq!(
        points::apply(&t, &p, &stale, &cat).unwrap_err().code,
        "stale"
    );
    let mut stale = transfer(&t, &p, 1);
    stale.catalog_hash = "old".into();
    assert!(points::apply(&t, &p, &stale, &cat).is_err());
}

#[test]
fn bag_transfer_conserves_units_on_campaign_sheets() {
    let cat = catalog();
    let mut t = funded("player");
    t.inventory.insert("Charcoal".into(), 1);
    t.inventory.insert("Leftovers".into(), 2);
    let p = pokemon(&t, "Pikachu");
    let order = |a: &Sheet, b: &Sheet| PointTransferRequest {
        kind: "item_transfer".into(),
        reason: "Change held item".into(),
        ..transfer(a, b, 1)
    };
    let change = |give: Option<&str>, take: Option<&str>| points::ItemChange {
        give: give.map(String::from),
        take: take.map(String::from),
    };
    let req = order(&t, &p);
    let charcoal = change(Some("Charcoal"), None);
    let first = apply_item(&t, &p, req.clone(), charcoal.clone(), &cat).unwrap();
    assert!(!first.trainer.inventory.contains_key("Charcoal"));
    assert_eq!(
        first.pokemon.held_items.as_ref().unwrap()[0].origin_sheet_id,
        t.id
    );
    let swap = order(&first.trainer, &first.pokemon);
    assert!(apply_item(&first.trainer, &first.pokemon, swap.clone(), charcoal, &cat).is_err());
    assert!(apply_item(
        &first.trainer,
        &first.pokemon,
        swap.clone(),
        change(Some("Leftovers"), None),
        &cat
    )
    .is_err());
    assert_eq!(first.trainer.inventory["Leftovers"], 2);
    let second = apply_item(
        &first.trainer,
        &first.pokemon,
        swap.clone(),
        change(Some("Leftovers"), Some(&req.operation_id)),
        &cat,
    )
    .unwrap();
    assert_eq!(second.trainer.inventory["Leftovers"], 1);
    assert_eq!(
        second.trainer.stored_items.as_ref().unwrap()[0].id,
        req.operation_id
    );
    let back = apply_item(
        &second.trainer,
        &second.pokemon,
        order(&second.trainer, &second.pokemon),
        change(None, Some(&swap.operation_id)),
        &cat,
    )
    .unwrap();
    assert!(back.pokemon.held_items.is_none());
    let last = apply_item(
        &back.trainer,
        &back.pokemon,
        order(&back.trainer, &back.pokemon),
        change(Some("Leftovers"), None),
        &cat,
    )
    .unwrap();
    assert_eq!(
        last.pokemon.held_items.as_ref().unwrap()[0].id,
        swap.operation_id
    );
    assert_eq!(last.trainer.inventory["Leftovers"], 1);
}

fn apply_item(
    trainer: &Sheet,
    pokemon: &Sheet,
    request: PointTransferRequest,
    change: points::ItemChange,
    catalog: &Catalog,
) -> Result<PointTransferResult> {
    let mut campaign = Campaign::new("Bag transfer".into(), "gm".into(), catalog.hash.clone());
    campaign.sheets = [trainer.clone(), pokemon.clone()]
        .into_iter()
        .map(|s| (s.id.clone(), s))
        .collect();
    let next = act(
        &campaign,
        &trainer.owner_id,
        Action::TransferItem {
            request,
            give: change.give,
            take: change.take,
        },
    )?;
    Ok(PointTransferResult {
        trainer: next.sheets[&trainer.id].clone(),
        pokemon: next.sheets[&pokemon.id].clone(),
    })
}
