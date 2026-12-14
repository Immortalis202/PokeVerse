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
