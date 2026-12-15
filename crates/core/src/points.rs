//! Conserved trainer point and equipment transfers on campaign characters.
use crate::{catalog::Catalog, creation, model::*};

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ItemChange {
    pub give: Option<String>,
    pub take: Option<String>,
}

// Flatten the existing metadata so old point receipts and ledger inputs remain readable.
#[derive(Clone, PartialEq, serde::Serialize, serde::Deserialize)]
struct Transfer {
    #[serde(flatten)]
    meta: PointTransferRequest,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    item: Option<ItemChange>,
}
fn move_item(
    next: &mut PointTransferResult,
    change: &ItemChange,
    operation: &str,
    cat: &Catalog,
) -> Result<()> {
    use crate::combat::items::{validate_equipment, HeldItem};
    let trainer = &mut next.trainer;
    let pokemon = &mut next.pokemon;
    if change.give.is_none() && change.take.is_none() {
        return Err(AppError::new("validation", "Choose an item"));
    }
    // Draw the new unit first. An item being returned cannot fund its own swap.
    let incoming = if let Some(name) = &change.give {
        if let Some(index) = trainer
            .stored_items
            .iter()
            .flatten()
            .position(|unit| &unit.name == name)
        {
            let stored = trainer.stored_items.as_mut().unwrap();
            let unit = stored.remove(index);
            if stored.is_empty() {
                trainer.stored_items = None;
            }
            Some(unit)
        } else {
            let count = trainer
                .inventory
                .get_mut(name)
                .filter(|n| **n > 0)
                .ok_or_else(|| {
                    AppError::new("inventory", "That item is no longer in the trainer's bag")
                })?;
            let entry = cat
                .find("items", "Name", name)
                .ok_or_else(|| AppError::new("item", "Unknown catalog item"))?;
            *count -= 1;
            if *count == 0 {
                trainer.inventory.remove(name);
            }
            Some(HeldItem {
                id: operation.into(),
                item_id: entry["AppId"]
                    .as_str()
                    .ok_or_else(|| AppError::new("item", "Missing catalog ID"))?
                    .into(),
                name: name.clone(),
                origin_sheet_id: trainer.id.clone(),
                uses: 0,
                flavor: None,
            })
        }
    } else {
        None
    };
    if let Some(id) = &change.take {
        let held = pokemon.held_items.get_or_insert_default();
        let index = held
            .iter()
            .position(|u| &u.id == id)
            .ok_or_else(|| AppError::new("item", "Select a currently held item"))?;
        let unit = held.remove(index);
        if held.is_empty() {
            pokemon.held_items = None;
        }
        trainer.stored_items.get_or_insert_default().push(unit);
    }
    if let Some(unit) = incoming {
        pokemon.held_items.get_or_insert_default().push(unit);
    }
    validate_equipment(trainer, cat)?;
    validate_equipment(pokemon, cat)
}
pub fn apply(
    trainer: &Sheet,
    pokemon: &Sheet,
    req: &PointTransferRequest,
    catalog: &Catalog,
) -> Result<PointTransferResult> {
    apply_transfer(
        trainer,
        pokemon,
        &Transfer {
            meta: req.clone(),
            item: None,
        },
        catalog,
    )
}
pub(crate) fn apply_item(
    trainer: &Sheet,
    pokemon: &Sheet,
    req: &PointTransferRequest,
    item: ItemChange,
    catalog: &Catalog,
) -> Result<PointTransferResult> {
    apply_transfer(
        trainer,
        pokemon,
        &Transfer {
            meta: req.clone(),
            item: Some(item),
        },
        catalog,
    )
}
fn apply_transfer(
    trainer: &Sheet,
    pokemon: &Sheet,
    transfer: &Transfer,
    catalog: &Catalog,
) -> Result<PointTransferResult> {
    let req = &transfer.meta;
    if !matches!(
        (req.kind.as_str(), &transfer.item),
        ("point_transfer", None) | ("item_transfer", Some(_))
    ) || (transfer.item.is_some() && req.amount != 1)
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
                "Review both sheets before transferring resources; reconcile full ledgers",
            ));
        }
    }
    let mut next = PointTransferResult {
        trainer: trainer.clone(),
        pokemon: pokemon.clone(),
    };
    if let Some(change) = &transfer.item {
        move_item(&mut next, change, &req.operation_id, catalog)?;
    } else {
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
            .ok_or_else(|| {
                AppError::new("limit", "Pokemon Training Point balance exceeds limit")
            })?;
        next.trainer.workflow.as_mut().unwrap().training_points = balance - req.amount;
        next.pokemon.workflow.as_mut().unwrap().training_points = received;
        next.pokemon.xp = received; // Trainer XP remains legacy data.
    }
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
                input_json: serde_json::to_string(transfer)?,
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
