import { describe, expect, it } from "vitest";
import { copyPreparedSheets } from "./copyPreparedSheets";
import { newSheet } from "./sheets";

describe("private preparation copies", () => {
  it("creates independent identities, remaps trainer and equipment, and clears private notes", () => {
    const trainer = { ...newSheet("old-gm", "trainer"), notes: "secret" };
    const pokemon = {
      ...newSheet("old-gm", "pokemon", trainer.id),
      notes: "private",
      held_items: [
        {
          id: "item",
          item_id: "potion",
          name: "Potion",
          origin_sheet_id: "old",
          uses: 0,
        },
      ],
    };
    trainer.workflow!.training_points = 12;
    trainer.workflow!.legacy_xp = 9;
    pokemon.xp = 7;
    pokemon.workflow!.training_points = 7;
    const [copyTrainer, copyPokemon] = copyPreparedSheets(
      [trainer, pokemon],
      "new-gm",
    );
    expect(copyTrainer.id).not.toBe(trainer.id);
    expect(copyPokemon.id).not.toBe(pokemon.id);
    expect(copyPokemon.trainer_id).toBe(copyTrainer.id);
    expect(copyPokemon.owner_id).toBe("new-gm");
    expect(copyPokemon.held_items?.[0].id).not.toBe("item");
    expect(copyPokemon.held_items?.[0].origin_sheet_id).toBe(copyPokemon.id);
    expect([copyTrainer.notes, copyPokemon.notes]).toEqual(["", ""]);
    expect(trainer.notes).toBe("secret");
    expect(copyTrainer.workflow?.training_points).toBe(0);
    expect(copyTrainer.workflow?.legacy_xp).toBe(0);
    expect(copyTrainer.workflow?.ledger).toEqual([]);
    expect(copyPokemon.xp).toBe(0);
    expect(copyPokemon.workflow?.training_points).toBe(0);
    expect(trainer.workflow?.training_points).toBe(12);
  });
  it("keeps independent wild copies trainerless", () => {
    const wild = newSheet("gm", "pokemon");
    const first = copyPreparedSheets([wild], "gm")[0];
    const second = copyPreparedSheets([wild], "gm")[0];
    expect(first.trainer_id).toBeNull();
    expect(first.id).not.toBe(second.id);
  });
});
