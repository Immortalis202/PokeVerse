import type { Catalog } from "./catalog";
import type { Library } from "./bindings/Library";
import { newBuild, newSheet } from "./sheets";

export function browserPreviewLibrary(catalog: Catalog): Library {
  const playerId = "browser-preview";
  const trainer = {
    ...newSheet(playerId, "trainer"),
    id: "browser-preview-ria",
    name: "Ria",
    nature: "Jolly",
    hp: 6,
    max_hp: 6,
    stats: { Strength: 2, Dexterity: 3, Vitality: 2, Special: 1, Insight: 3 },
    skills: {
      Brawl: 1,
      Evasion: 2,
      Alert: 2,
      Athletic: 2,
      Nature: 1,
      Empathy: 2,
      Throw: 2,
      Medicine: 1,
    },
    inventory: { Potion: 3, "Poké Ball": 5, Antidote: 2 },
    notes:
      "Sample trainer for the browser preview. Ria and her companions are setting out to explore the region.",
    workflow: {
      ...newBuild(),
      will: 3,
      max_will: 4,
      training_points: 12,
      socials: { Tough: 1, Cool: 2, Beauty: 1, Cute: 2, Clever: 3 },
    },
  };
  const sampleMoves: Record<string, string[]> = {
    Starly: ["Tackle", "Growl", "Quick Attack", "Wing Attack"],
    Vulpix: ["Ember", "Quick Attack", "Tail Whip", "Confuse Ray"],
    Pidgey: ["Gust", "Sand Attack"],
    Pikachu: ["Thunder Shock", "Growl", "Tail Whip"],
    Bulbasaur: ["Tackle", "Vine Whip"],
    Squirtle: ["Tackle", "Water Gun"],
    Abra: ["Teleport"],
    Eevee: ["Tackle", "Sand Attack"],
    Gastly: ["Lick", "Hypnosis"],
    Growlithe: ["Bite", "Ember"],
    Oddish: ["Absorb", "Sweet Scent"],
    Psyduck: ["Scratch", "Water Gun"],
  };
  const pokemon = [
    "Starly",
    "Vulpix",
    "Pidgey",
    "Pikachu",
    "Bulbasaur",
    "Squirtle",
    "Abra",
    "Eevee",
    "Gastly",
    "Growlithe",
    "Oddish",
    "Psyduck",
  ].flatMap((name, index) => {
    const species = catalog.species.find((entry) => entry.Name === name);
    if (!species) return [];
    return [
      {
        ...newSheet(playerId, "pokemon", trainer.id),
        id: "browser-preview-" + name.toLowerCase(),
        name,
        species_id: species.AppId,
        ability: species.Ability1,
        moves: sampleMoves[name] ?? [],
        workflow: { ...newBuild(), will: 3, max_will: 4 },
        ...(name === "Vulpix"
          ? {
              nature: "Timid",
              gender: "female" as const,
              held_items: [
                {
                  id: "preview-charcoal",
                  item_id: "charcoal",
                  name: "Charcoal",
                  origin_sheet_id: "browser-preview-vulpix",
                  uses: 0,
                },
              ],
              skills: { Alert: 2, Channel: 2, Evasion: 1 },
            }
          : {}),
        squad_order: index,
        hp: index === 1 || index === 7 ? 5 : 6,
        max_hp: 6,
        stats: {
          Strength: 2,
          Dexterity: 2,
          Vitality: 2,
          Special: 2,
          Insight: 2,
        },
      },
    ];
  });
  return { player_id: playerId, sheets: [trainer, ...pokemon], history: [] };
}
