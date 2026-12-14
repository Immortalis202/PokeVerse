import { describe, expect, it } from "vitest";
import { newSheet, applySpecies } from "./sheets";
import type { Species } from "./catalog";
describe("new sheets", () => {
  it("starts species HP at base HP plus Vitality, as in corebook p.26", () => {
    const species: Species = {
      AppId: "0025:pikachu",
      DexID: "0025",
      Name: "Pikachu",
      Type1: "Electric",
      Type2: "",
      Ability2: "",
      HiddenAbility: "",
      Image: "pikachu.png",
      DexDescription: "",
      Moves: [],
      Evolutions: [],
      BaseHP: 4,
      Strength: 2,
      Dexterity: 2,
      Vitality: 1,
      Special: 2,
      Insight: 2,
      Ability1: "Static",
      RecommendedRank: "Rookie",
    };
    const p = applySpecies(newSheet("owner", "pokemon", "trainer"), species);
    expect(p.hp).toBe(5);
    expect(p.name).toBe("Pikachu");
    expect(p.stats.Strength).toBe(2);
    expect(p.moves).toEqual([]);
  });
});
