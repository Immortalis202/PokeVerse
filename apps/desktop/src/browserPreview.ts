import { attributes, type Catalog, type Species } from "./catalog";
import { api } from "./api";
import type { Sheet } from "./bindings/Sheet";
type PreviewLibrary = { player_id: string; sheets: Sheet[]; history: [] };
import { newBuild, newSheet } from "./sheets";

export function browserPreviewLibrary(catalog: Catalog): PreviewLibrary {
  const playerId = "browser-preview";
  const trainer = {
    ...newSheet(playerId, "trainer"),
    id: "browser-preview-ria",
    name: "Ria",
    trainer_bio: {
      middle_name: "June",
      surname: "Vale",
      nickname: "Ri",
      age: "17",
      birthday: "12 April",
      pronouns: "She / her",
      height: "165 cm",
      weight: "55 kg",
      hair: "Silver lilac",
      eyes: "Blue",
      appearance:
        "Long twin braids tied with violet ribbons. A faded trail patch is sewn onto her jacket.",
      hometown: "Twinleaf Town",
      region: "Sinnoh",
      occupation: "Field researcher",
      affiliation: "Sandgem Research Lab",
      backstory:
        "Ria met Starly while mapping the paths around Lake Verity. Now they follow the flocks north every spring.",
      personality: "Curious, quick to laugh, always sketching.",
      goals: "Map the migration routes across Sinnoh.",
      bonds: "Starly and the research team in Sandgem.",
      flaws: "Loses track of time when following a lead.",
    },
    rank: "Standard",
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
    inventory: {
      Potion: 3,
      Pokeball: 5,
      Antidote: 2,
      "Oran Berry": 4,
      Leftovers: 1,
      "Quick Claw": 1,
    },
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
        revision: 1,
        xp: 30,
        workflow: {
          ...newBuild(),
          status: "strict",
          training_points: 30,
          will: 3,
          max_will: 4,
        },
        ...(name === "Vulpix"
          ? {
              nature: "Timid",
              gender: "female" as const,
              held_items: [
                {
                  id: "preview-charcoal",
                  item_id:
                    catalog.items.find((i) => i.Name === "Charcoal")?.AppId ??
                    "charcoal",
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

// Start the interactive sample at the same species baselines as the editor.
export async function loadBrowserPreview(catalog: Catalog) {
  const library = browserPreviewLibrary(catalog);
  await Promise.all(
    library.sheets.map(async (sheet) => {
      if (!sheet.species_id || !sheet.workflow) return;
      const species = await api.catalogEntry<Species>(
        "species",
        sheet.species_id,
      );
      if (!species) return;
      for (const name of attributes)
        sheet.stats[name] = Number(species[name] ?? 0);
      const hpKey =
        Number(species.MaxInsight) > Number(species.MaxVitality)
          ? "Insight"
          : "Vitality";
      sheet.workflow.hp_attribute = hpKey;
      const lost = sheet.max_hp - sheet.hp;
      sheet.max_hp = species.BaseHP + (sheet.stats[hpKey] ?? 0);
      sheet.hp = Math.max(0, sheet.max_hp - lost);
      sheet.workflow.max_will = (sheet.stats.Insight ?? 0) + 3;
      sheet.workflow.will = sheet.workflow.max_will - 1;
    }),
  );
  return library;
}
