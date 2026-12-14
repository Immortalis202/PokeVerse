import type { SendCharacterAction } from "./characterSession";
import { api, desktop } from "./api";
import type { Sheet } from "./bindings/Sheet";
import type { Catalog, CatalogEntry } from "./catalog";
import type { PointTransferResult } from "./bindings/PointTransferResult";

export function bagContents(trainer: Sheet) {
  const counts = new Map<string, number>();
  for (const [name, n] of Object.entries(trainer.inventory))
    if (n && n > 0) counts.set(name, n);
  for (const unit of trainer.stored_items ?? [])
    counts.set(unit.name, (counts.get(unit.name) ?? 0) + 1);
  return [...counts].sort(([a], [b]) => a.localeCompare(b));
}

export async function changeHeldItem(
  trainer: Sheet,
  pokemon: Sheet,
  catalog: Catalog,
  give: string | null,
  take: string | null,
  send?: SendCharacterAction,
): Promise<PointTransferResult> {
  const id = crypto.randomUUID();
  const previous = pokemon.held_items?.find((unit) => unit.id === take);
  if (!give && !previous) throw Error("Choose an item.");
  if (
    trainer.archived ||
    pokemon.archived ||
    pokemon.trainer_id !== trainer.id ||
    pokemon.owner_id !== trainer.owner_id
  )
    throw Error("Select an active companion owned by this trainer.");
  const item = catalog.items.find((entry) => entry.Name === give);
  if (give && !item) throw Error("This item has no matching catalog entry.");
  if (desktop) {
    if (!send) throw Error("Reconnect to change held items.");
    const result = await send({
      type: "transfer_item",
      request: {
        operation_id: id,
        kind: "item_transfer",
        trainer_id: trainer.id,
        pokemon_id: pokemon.id,
        trainer_revision: trainer.revision,
        pokemon_revision: pokemon.revision,
        catalog_hash: catalog.hash,
        amount: 1,
        reason: [
          previous && "Return " + previous.name + " to the bag",
          give && "Give " + give + " to " + pokemon.name,
        ]
          .filter(Boolean)
          .join(" · "),
      },
      give,
      take,
    });
    return {
      trainer: result.sheets[trainer.id]!,
      pokemon: result.sheets[pokemon.id]!,
    };
  }
  const bag = structuredClone(trainer),
    partner = structuredClone(pokemon);
  const held = (partner.held_items ?? []).filter((unit) => unit.id !== take);
  const stored = bag.stored_items ?? [];
  if (item) {
    const index = stored.findIndex((unit) => unit.name === item.Name);
    if (index >= 0) held.push(stored.splice(index, 1)[0]);
    else {
      const count = bag.inventory[item.Name] ?? 0;
      if (count < 1) throw Error("This item is no longer in the bag.");
      if (count === 1) delete bag.inventory[item.Name];
      else bag.inventory[item.Name] = count - 1;
      held.push({
        name: item.Name,
        id,
        item_id: item.AppId,
        origin_sheet_id: trainer.id,
        uses: 0,
      });
    }
  }
  if (previous) stored.push(previous);
  if (stored.length > 100) throw Error("The bag is full.");
  if (held.length > 1) {
    if (partner.ability !== "Gluttony" || held.length > 3)
      throw Error("Choose an item to replace.");
    const effects = await Promise.all(
      held.map(async (unit) => {
        const entry = await api.catalogEntry<CatalogEntry>(
          "items",
          unit.item_id,
        );
        if (entry?.Category !== "Berry") return null;
        return Number(entry.HealthRestored) > 0
          ? "heal-hp"
          : String(entry.Cures ?? "").toLowerCase();
      }),
    );
    if (effects.some((e) => !e) || new Set(effects).size !== held.length)
      throw Error("Gluttony requires berries with different effects.");
  }
  if (stored.length) bag.stored_items = stored;
  else delete bag.stored_items;
  if (held.length) partner.held_items = held;
  else delete partner.held_items;
  bag.revision++;
  partner.revision++;
  return { trainer: bag, pokemon: partner };
}
