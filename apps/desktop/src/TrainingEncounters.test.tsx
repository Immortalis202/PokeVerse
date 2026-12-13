import { describe, it, expect } from "vitest";
import { renderToStaticMarkup } from "react-dom/server";
import TrainingEncounters, {
  validEncounterSettings,
} from "./TrainingEncounters";
import { newSheet } from "./sheets";
import type { Campaign } from "./bindings/Campaign";
import type { Catalog } from "./catalog";

const trainer = {
  ...newSheet("player", "trainer"),
  id: "trainer",
  name: "Maya",
};
const catalog: Catalog = {
  edition: "3.0",
  hash: "catalog",
  species: [
    {
      AppId: "0025:pikachu",
      DexID: "0025",
      Name: "Pikachu",
      Type1: "Electric",
      Type2: "",
      Ability1: "Static",
      Ability2: "",
      Image: "pikachu.png",
    },
  ],
  moves: [],
  abilities: [],
  natures: [],
  items: [],
  warnings: [],
};
const campaign: Campaign = {
  form_memory: {},
  ability_inheritance: { minutes: 0, copies: {}, selected: {}, history: [] },
  id: "campaign",
  name: "Training",
  gm_id: "gm",
  host_id: "host",
  revision: 4,
  catalog_hash: "catalog",
  engine: "0.2.0-core",
  sheets: { trainer },
  battle: null,
  finished_battles: [],
  events: [],
  battle_undo: [],
  rules_profile: { version: 1, defenses: "split", hp: "vitality" },
  proposals: [],
  battle_revision: 0,
  rollback: null,
  history_start: 0,
  moves: [],
  training_encounters: [
    {
      id: "encounter",
      campaign_id: "campaign",
      trainer_id: "trainer",
      habitat_id: "forest",
      catalog_hash: "catalog",
      generator_version: 1,
      seed: "seed",
      individuals: [
        {
          id: "wild",
          species_id: "0025:pikachu",
          rank: "Rookie",
          ability: "Static",
          seed: "seed:0",
          conditions: "near streams",
        },
      ],
      status: "published",
      revision: 1,
      captured: {},
      rewards: {},
      reason: "",
    },
  ],
};
function render(playerId: string, c: Campaign | null = campaign) {
  return renderToStaticMarkup(
    <TrainingEncounters
      campaign={c}
      playerId={playerId}
      catalog={catalog}
      execute={async () => true}
      connected={false}
      busy={false}
    />,
  );
}
describe("training encounter visibility", () => {
  it("offers active trainer pools without offering Pokémon or archived trainers for rewards", () => {
    const pokemon = {
      ...newSheet("player", "pokemon", trainer.id),
      id: "partner",
      name: "Sparky",
    };
    const archived = {
      ...trainer,
      id: "archived",
      name: "Retired",
      archived: true,
    };
    const html = render("gm", {
      ...campaign,
      sheets: { trainer, pokemon, archived },
    });
    expect(html).toContain("Training Point pool");
    expect(html).toContain("distribute them to their Pokémon in Library");
    expect(html).toContain('aria-label="Training Points for Maya"');
    expect(html).not.toContain('aria-label="Training Points for Sparky"');
    expect(html).not.toContain('aria-label="Training Points for Retired"');
    expect(html).not.toContain("Choose existing participating Pokémon");
  });
  it("players see revealed species and conditions without preparation or capture controls", () => {
    const html = render("player");
    expect(html).toContain("Pikachu");
    expect(html).toContain("/sprites/pikachu.png");
    expect(html).toContain("Rookie");
    expect(html).toContain("near streams");
    expect(html).not.toContain("Generate private roster");
    expect(html).not.toContain("Capture for");
    expect(html).not.toContain("Training Point rewards</h3>");
    expect(html).not.toContain("Static");
  });
  it("the appointed GM has offline preparation and manual resolution, while the host has player visibility", () => {
    const setup = render("gm", { ...campaign, training_encounters: [] });
    expect(setup).toContain("Generate private roster");
    expect(setup).not.toContain('class="panel training-roster"');
    expect(setup).not.toContain("Reveal to room</button>");
    expect(render("gm")).not.toContain("Generate private roster");
    expect(render("gm")).toContain("Back to setup");
    expect(render("gm")).toContain("Capture for");
    expect(render("gm")).toContain("Review outcome");
    expect(render("host")).not.toContain("Generate private roster");
    expect(render("gm", null)).toContain("Select a campaign");
  });
  it("keeps individual rerolls outside editing disclosures and reveal explicit", () => {
    const html = render("gm");
    expect(html).toMatch(
      /Reroll individual<\/button><details class="training-edit">/,
    );
    expect(html).toContain("Revealed to room");
    expect(html).not.toContain('class="panel training-preparation"');
  });
  it("shows every selected biome to players while retaining old single-biome encounters", () => {
    const html = render("player", {
      ...campaign,
      training_encounters: [
        {
          ...campaign.training_encounters[0],
          habitat_ids: ["forest", "coast"],
        },
      ],
    });
    expect(html).toContain("coast + forest");
    expect(html).not.toContain("Capture for");
    expect(render("player")).toContain("forest");
  });
  it("never exposes a private campaign draft to players", () => {
    const html = render("player", {
      ...campaign,
      training_encounters: [
        { ...campaign.training_encounters[0], status: "draft" },
      ],
    });
    expect(html).toContain("Waiting for a revealed horde");
    expect(html).not.toContain("Pikachu");
    expect(html).not.toContain("Prepare privately");
    expect(html).not.toContain("Generate private roster");
  });
  it("offers one generation action and keeps seed controls under Advanced", () => {
    const html = render("gm", { ...campaign, training_encounters: [] });
    expect(html.match(/Generate private roster/g)).toHaveLength(1);
    expect(html).toContain('aria-label="Search habitats"');
    expect(html).toContain('aria-busy="true"');
    expect(html).toContain("Loading habitats");
    expect(html).toContain('aria-label="Decrease group size"');
    expect(html).toContain('aria-label="Increase group size"');
    expect(html).toContain('for="training-size">Group size</label>');
    expect(html).toMatch(
      /<details class="training-advanced">.*Generation seed.*New seed<\/button><\/details>/,
    );
    expect(html).toContain('class="training-generate" disabled=""');
    expect(html).toContain('aria-current="step"><span>1</span>Setup');
    expect(html).not.toContain(">Reveal</button>");
  });
});

describe("encounter generation settings", () => {
  const settings: {
    trainerId: string;
    habitatId: string;
    habitatIds?: string[];
    rank: string;
    size: number;
    seed: string;
  } = {
    trainerId: "trainer",
    habitatId: "forest",
    rank: "Rookie",
    size: 5,
    seed: "fixed-seed",
  };
  const habitats = [{ habitat_id: "forest" }];
  const valid = (patch: Partial<typeof settings> = {}) =>
    validEncounterSettings({ ...settings, ...patch }, [trainer], habitats);
  it("accepts native limits and a reproducible seed", () => {
    expect(valid()).toBe(true);
    expect(valid({ size: 1 })).toBe(true);
    expect(valid({ size: 200, seed: "x".repeat(100) })).toBe(true);
  });
  it("validates every selected biome and rejects an explicitly empty selection", () => {
    expect(valid({ habitatIds: [] })).toBe(false);
    expect(valid({ habitatIds: ["forest", "removed"] })).toBe(false);
    expect(valid({ habitatIds: ["forest"] })).toBe(true);
    expect(
      validEncounterSettings(
        { ...settings, habitatIds: ["coast", "forest"] },
        [trainer],
        [...habitats, { habitat_id: "coast" }],
      ),
    ).toBe(true);
  });
  it("rejects unknown trainer, habitat and rank", () => {
    expect(valid({ trainerId: "removed" })).toBe(false);
    expect(valid({ habitatId: "removed" })).toBe(false);
    expect(valid({ rank: "invented" })).toBe(false);
  });
  it("rejects fractional, empty and out of range size and invalid seed", () => {
    for (const size of [0, 201, 2.5, NaN, Infinity])
      expect(valid({ size })).toBe(false);
    for (const seed of ["", "  ", "x".repeat(101)])
      expect(valid({ seed })).toBe(false);
  });
});
