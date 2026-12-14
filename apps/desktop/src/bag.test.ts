import { describe, expect, it } from "vitest";
import { newSheet } from "./sheets";
import { bagContents, changeHeldItem } from "./bag";
import type { Catalog } from "./catalog";

const catalog: Catalog = {
  edition: "3.0",
  hash: "test",
  abilities: [],
  natures: [],
  moves: [],
  species: [],
  warnings: [],
  items: [
    { Name: "Potion", AppId: "potion" },
    { Name: "Leftovers", AppId: "leftovers" },
  ],
};
function fixture() {
  const trainer = newSheet("player", "trainer");
  trainer.inventory = { Potion: 2, Leftovers: 1, Antidote: 0 };
  const pokemon = newSheet("player", "pokemon", trainer.id);
  return { trainer, pokemon };
}
describe("trainer bag", () => {
  it("counts tracked units together with stacks and preserves usage through a swap", async () => {
    const { trainer, pokemon } = fixture();
    pokemon.held_items = [
      {
        name: "Leftovers",
        item_id: "leftovers",
        origin_sheet_id: trainer.id,
        id: "used",
        uses: 2,
      },
    ];
    const first = await changeHeldItem(
      trainer,
      pokemon,
      catalog,
      "Potion",
      "used",
    );
    expect(bagContents(first.trainer)).toEqual([
      ["Leftovers", 2],
      ["Potion", 1],
    ]);
    expect(first.pokemon.held_items?.[0].name).toBe("Potion");
    const second = await changeHeldItem(
      first.trainer,
      first.pokemon,
      catalog,
      "Leftovers",
      first.pokemon.held_items![0].id,
    );
    expect(second.pokemon.held_items).toEqual(pokemon.held_items);
    expect(bagContents(second.trainer)).toEqual(bagContents(trainer));
    expect(trainer.inventory.Potion).toBe(2);
  });
  it("removes the last unit and returns it without consuming it", async () => {
    const { trainer, pokemon } = fixture();
    const given = await changeHeldItem(
      trainer,
      pokemon,
      catalog,
      "Leftovers",
      null,
    );
    expect(bagContents(given.trainer)).toEqual([["Potion", 2]]);
    await expect(
      changeHeldItem(given.trainer, given.pokemon, catalog, "Leftovers", null),
    ).rejects.toThrow();
    const back = await changeHeldItem(
      given.trainer,
      given.pokemon,
      catalog,
      null,
      given.pokemon.held_items![0].id,
    );
    expect(back.pokemon.held_items).toBeUndefined();
    expect(bagContents(back.trainer)).toEqual(bagContents(trainer));
  });
  it("rejects foreign companions and unavailable items", async () => {
    const { trainer, pokemon } = fixture();
    await expect(
      changeHeldItem(trainer, pokemon, catalog, "Unknown", null),
    ).rejects.toThrow();
    pokemon.trainer_id = "other";
    await expect(
      changeHeldItem(trainer, pokemon, catalog, "Potion", null),
    ).rejects.toThrow();
  });
});
