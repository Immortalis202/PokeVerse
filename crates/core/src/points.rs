//! Accepted trainer pools and one-way conserved transfers.
use crate::{catalog::Catalog, creation, model::*};

pub fn apply(
    trainer: &Sheet,
    pokemon: &Sheet,
    req: &PointTransferRequest,
    catalog: &Catalog,
) -> Result<PointTransferResult> {
    if req.kind != "point_transfer"
        || req.operation_id.trim().is_empty()
        || req.operation_id.len() > 200
        || req.reason.trim().is_empty()
        || req.reason.len() > 1000
        || req.catalog_hash != catalog.hash
    {
        return Err(AppError::new(
            "validation",
            "Transfer needs an operation ID, reason and current catalog",
        ));
    }
    if trainer.id != req.trainer_id
        || pokemon.id != req.pokemon_id
        || trainer.kind != "trainer"
        || pokemon.kind != "pokemon"
        || pokemon.trainer_id.as_ref() != Some(&trainer.id)
        || trainer.owner_id != pokemon.owner_id
        || trainer.archived
        || pokemon.archived
    {
        return Err(AppError::new(
            "ownership",
            "Select an active trainer and its own Pokemon",
        ));
    }
    if trainer.revision != req.trainer_revision || pokemon.revision != req.pokemon_revision {
        return Err(AppError::new(
            "stale",
            "Trainer or Pokemon revision changed; preview again",
        ));
    }
    if req.amount <= 0 || req.amount > 100_000 {
        return Err(AppError::new(
            "validation",
            "Transfer 1–100000 whole Training Points",
        ));
    }
    for s in [trainer, pokemon] {
        if s.workflow.as_ref().is_none_or(|b| {
            !["strict", "exception"].contains(&b.status.as_str())
                || b.version != creation::VERSION
                || b.ledger.len() >= 200
        }) {
            return Err(AppError::new(
                "review_required",
                "Review both sheets before distributing points; reconcile full ledgers",
            ));
        }
    }
    let mut next = PointTransferResult {
        trainer: trainer.clone(),
        pokemon: pokemon.clone(),
    };
    let balance = trainer.workflow.as_ref().unwrap().training_points;
    if balance < req.amount {
        return Err(AppError::new(
            "insufficient_points",
            "Trainer pool has insufficient Training Points",
        ));
    }
    let received = pokemon
        .workflow
        .as_ref()
        .unwrap()
        .training_points
        .checked_add(req.amount)
        .filter(|n| *n <= 1_000_000)
        .ok_or_else(|| AppError::new("limit", "Pokemon Training Point balance exceeds limit"))?;
    next.trainer.workflow.as_mut().unwrap().training_points = balance - req.amount;
    next.pokemon.workflow.as_mut().unwrap().training_points = received;
    next.pokemon.xp = received; // Trainer XP remains legacy data.
    for (before, after) in [(trainer, &mut next.trainer), (pokemon, &mut next.pokemon)] {
        if before
            .workflow
            .as_ref()
            .unwrap()
            .ledger
            .iter()
            .any(|r| r.id == req.operation_id)
        {
            return Err(AppError::new(
                "duplicate",
                "Transfer operation already exists",
            ));
        }
        after.revision = before
            .revision
            .checked_add(1)
            .ok_or_else(|| AppError::new("limit", "Revision exhausted"))?;
        after
            .workflow
            .as_mut()
            .unwrap()
            .ledger
            .push(WorkflowRecord {
                id: req.operation_id.clone(),
                before_fingerprint: creation::fingerprint(before)?,
                input_json: serde_json::to_string(req)?,
                cost: 0,
                trainer_fingerprint: if before.kind == "pokemon" {
                    Some(creation::fingerprint(trainer)?)
                } else {
                    None
                },
                campaign_id: None,
                approved_by: None,
                adjudications: vec![],
                approval_reason: None,
            });
        catalog.validate(after)?;
    }
    Ok(next)
}
