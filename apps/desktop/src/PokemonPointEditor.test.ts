import { describe, expect, it, vi, afterEach } from "vitest";
import { pointErrors, pointRequest, pointWarnings } from "./PokemonPointEditor";
import { previewPoints } from "./previewPoints";
import { newSheet } from "./sheets";
import type { Catalog, Species } from "./catalog";
import { api } from "./api";

const catalog: Catalog = {
  hash: "test",
  edition: "3.0",
  species: [],
  moves: [],
  items: [],
  natures: [],
  abilities: [],
  warnings: [],
};
function fixture() {
  const trainer = {
    ...newSheet("player", "trainer"),
    rank: "Standard",
    revision: 5,
  };
  const sheet = newSheet("player", "pokemon", trainer.id);
  sheet.workflow!.training_points = 30;
  sheet.revision = 4;
  sheet.skills.Alert = 2;
  vi.spyOn(api, "catalogEntry").mockResolvedValue({
    AppId: "test",
    Name: "Vulpix",
    DexID: "0037",
    Type1: "Fire",
    Type2: "",
    Image: "",
    Ability1: "Flash Fire",
    Ability2: "",
    HiddenAbility: "",
    RecommendedRank: "Rookie",
    DexDescription: "",
    Moves: [],
    Evolutions: [],
    BaseHP: 3,
    Strength: 1,
    MaxStrength: 3,
    Vitality: 1,
    MaxVitality: 3,
    Insight: 1,
    MaxInsight: 4,
  } satisfies Species);
  return { trainer, sheet };
}
afterEach(() => {
  vi.restoreAllMocks();
});
describe("Pokémon point editor", () => {
  it.each([
    ["Your trainer must reach Standard first.", "Need 15 TP. Available 0 TP."],
    [
      "Cannot train a Pokemon above its trainer's rank",
      "Need 15 Training Points; available 0",
    ],
  ])("places rank and TP errors beside their fields for %s", (rank, tp) => {
    expect(pointErrors([tp, "Trainer revision changed", rank])).toEqual({
      rank,
      tp,
      other: ["Trainer revision changed"],
    });
  });
  it("promotes and allocates together, retaining the original revision and showing excess as warnings", async () => {
    const { sheet, trainer } = fixture();
    const draft = structuredClone(sheet);
    draft.workflow!.allocations.Strength = 6;
    draft.workflow!.socials.Cute = 7;
    draft.skills.Alert = 18;
    const request = pointRequest(sheet, trainer, catalog, draft, true);
    expect(request).toMatchObject({
      kind: "rank_up_allocate",
      method: "overcap",
      trainer_revision: 5,
      expected_revision: 4,
    });
    expect(request.reason.trim()).toBeTruthy();
    const result = await previewPoints(request, sheet, trainer);
    expect(result.errors).toEqual([]);
    expect(result.sheet.rank).toBe("Standard");
    expect(result.sheet.workflow?.training_points).toBe(15);
    expect(result.sheet.stats.Strength).toBe(7);
    expect(result.remaining).toEqual({
      Attributes: -2,
      Socials: -3,
      Skills: -4,
    });
    expect(pointWarnings(result.warnings)).toHaveLength(6);
    expect(sheet.workflow?.training_points).toBe(30);
    expect(sheet.rank).toBe("Rookie");
  });
  it("charges for redistribution and leaves new allocations free", async () => {
    const { sheet, trainer } = fixture();
    const draft = structuredClone(sheet);
    draft.skills.Alert = 1;
    const req = pointRequest(sheet, trainer, catalog, draft);
    expect(req.kind).toBe("retrain");
    expect((await previewPoints(req, sheet, trainer)).cost).toBe(10);
    draft.skills.Alert = 3;
    const allocate = pointRequest(sheet, trainer, catalog, draft);
    expect(allocate.kind).toBe("allocate");
    expect((await previewPoints(allocate, sheet, trainer)).cost).toBe(0);
  });
  it("keeps trainer rank, TP balance and reductions blocking for promotion", async () => {
    const { sheet, trainer } = fixture();
    trainer.rank = "Rookie";
    sheet.workflow!.training_points = 0;
    const draft = structuredClone(sheet);
    draft.skills.Alert = 0;
    const result = await previewPoints(
      pointRequest(sheet, trainer, catalog, draft, true),
      sheet,
      trainer,
    );
    expect(result.errors).toHaveLength(3);
  });
});
