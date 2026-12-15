import { describe, expect, it } from "vitest";
import { prepareLaunch, unitsFor } from "./PreparedEncounters";
import { newSheet } from "./sheets";
import { newEncounterField } from "./BattlefieldSetup";
import type { Campaign } from "./bindings/Campaign";
import type { WorkspaceRecord } from "./campaignApi";

function fixture() {
  const player = newSheet("player", "pokemon", "partner");
  const trainer = newSheet("gm", "trainer");
  const opponent = newSheet("gm", "pokemon", trainer.id);
  const reserve = newSheet("gm", "pokemon", trainer.id);
  for (const s of [trainer, opponent, reserve]) {
    s.workflow!.status = "strict";
    s.notes = "hidden story";
    s.name = "Enemy";
  }
  const campaign = { sheets: { [player.id]: player } } as Campaign;
  const record: WorkspaceRecord = {
    id: "mara",
    title: "Secret identity",
    revision: 1,
    body: JSON.stringify({
      sheets: [trainer, opponent, reserve],
      description: "plot twist",
    }),
    kind: "npc",
    archived: false,
    author_id: "gm",
  };
  const units = unitsFor(campaign, [record]);
  const scene = {
    instructions: "ambush at dusk",
    slots: 1,
    field: newEncounterField(),
    choices: Object.fromEntries(
      units.map((u, i) => [
        u.key,
        {
          side: i === 0 ? ("Players" as const) : ("Opponents" as const),
          active: i < 2,
        },
      ]),
    ),
    rewards: "100",
    revisions: {},
  };
  return { campaign, record, scene, units, player, trainer, opponent };
}
describe("Campaign preparation", () => {
  it("copies private opponents into independent runs without copying notes or replacing player IDs", () => {
    const { units, scene, player, trainer } = fixture();
    const a = prepareLaunch(scene, units),
      b = prepareLaunch(scene, units);
    expect(a.sheet_ids[0]).toBe(player.id);
    expect(a.opponents).toHaveLength(3);
    expect(a.opponents[0].id).not.toBe(trainer.id);
    expect(a.opponents[1].trainer_id).toBe(a.opponents[0].id);
    expect(a.opponents[2].trainer_id).toBe(a.opponents[0].id);
    expect(b.opponents[1].id).not.toBe(a.opponents[1].id);
    expect(a.active_sheet_ids).toEqual([player.id, a.opponents[1].id]);
    expect(JSON.stringify(a)).not.toMatch(
      /hidden story|Secret identity|plot twist|ambush at dusk/,
    );
  });
  it("refuses archived opponents and incomplete or invalid starting teams", () => {
    const { units, scene, campaign, record } = fixture();
    expect(() =>
      prepareLaunch(scene, unitsFor(campaign, [{ ...record, archived: true }])),
    ).toThrow(/missing/);
    scene.choices[units[2].key].active = true;
    expect(() => prepareLaunch(scene, units)).toThrow(/starters/);
    units[1].sheet.workflow!.status = "draft";
    expect(() => prepareLaunch(scene, units)).toThrow(/Finish/);
  });
});

it("deploys one-off wild opponents without an enemy record or a trainer", () => {
  const { campaign, scene, opponent, player } = fixture();
  const wild = { ...opponent, trainer_id: null };
  const units = unitsFor(campaign, [], [wild]);
  const choices: typeof scene.choices = {
    [player.id]: { side: "Players", active: true },
    [units[1].key]: { side: "Opponents", active: true },
  };
  const action = prepareLaunch({ ...scene, choices }, units);
  expect(action.source_keys).toEqual([player.id, "@wild/" + wild.id]);
  expect(action.opponents).toHaveLength(1);
  expect(action.opponents[0].trainer_id).toBeNull();
  expect(action.opponents[0].id).not.toBe(wild.id);
  expect(JSON.stringify(action)).not.toContain("hidden story");
});
