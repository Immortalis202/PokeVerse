import { describe, expect, it } from "vitest";
import { buildBattleDeclaration, getBattleTargeting } from "./battleTargeting";
import type { Campaign } from "./bindings/Campaign";
import type { Combatant } from "./bindings/Combatant";

function pokemon(id: string, side: string, details: Partial<Combatant> = {}) {
  return {
    id,
    side,
    sheet_id: id,
    deployed: true,
    hp: 5,
    available_round: 1,
    ...details,
  } as Combatant;
}

const actor = pokemon("actor", "Players");
const ally = pokemon("ally", "Players");
const foe = pokemon("foe", "Opponents");
const otherFoe = pokemon("other-foe", "Opponents");
const newFoe = pokemon("new-foe", "Opponents", { available_round: 2 });
const reserve = pokemon("reserve", "Players", { deployed: false, hp: 0 });

function campaign(
  engine = "0.94.0-core",
  range = [ally.id, foe.id, newFoe.id],
) {
  return {
    engine,
    sheets: { [actor.id]: { rank: "Rookie" } },
    battle: {
      round: 1,
      slots_per_side: 3,
      combatants: [actor, ally, foe, otherFoe, newFoe, reserve],
      flow: {
        ranges: { [actor.id]: range },
        special: { enabled: true },
        completion: { blocks: ["MOVE-A08", "MOVE-A20", "MOVE-A49"] },
      },
    },
  } as Campaign;
}

describe("battle declarations", () => {
  it("allows an ally for a Foe move and preserves the GM’s range", () => {
    const room = campaign();
    const targeting = getBattleTargeting(room, actor, "Scratch", {
      Target: "Foe",
    });
    expect(targeting.options).toEqual([ally, foe]);
    expect(
      buildBattleDeclaration(room, actor.id, "Scratch", targeting, [ally.id]),
    ).toMatchObject({ type: "accuracy", target_id: ally.id });
    expect(
      buildBattleDeclaration(room, actor.id, "Scratch", targeting, [
        otherFoe.id,
      ]),
    ).toBeNull();
  });

  it("includes the user in All Allies but excludes the user from Coaching", () => {
    const room = campaign();
    const allies = getBattleTargeting(room, actor, "Acupressure", {
      Target: "All Allies",
    });
    expect(allies.maxTargets).toBe(2);
    expect(
      buildBattleDeclaration(room, actor.id, "Acupressure", allies, [ally.id]),
    ).toMatchObject({
      type: "accuracy_targets",
      target_ids: [actor.id, ally.id],
    });
    const coaching = getBattleTargeting(room, actor, "Coaching", {
      Target: "All Allies",
    });
    expect(coaching.options).toEqual([ally]);
    expect(
      buildBattleDeclaration(room, actor.id, "Coaching", coaching, [ally.id]),
    ).toMatchObject({ type: "accuracy_targets", target_ids: [ally.id] });
  });

  it("keeps a self move and automatic scopes free of manual selection", () => {
    const room = campaign();
    const self = getBattleTargeting(room, actor, "Protect", { Target: "Self" });
    expect(
      buildBattleDeclaration(room, actor.id, "Protect", self, []),
    ).toMatchObject({ type: "accuracy", target_id: actor.id });
    for (const [name, target] of [
      ["Earthquake", "Area"],
      ["Rain Dance", "Battlefield"],
      ["Reflect", "Ally's Battlefield"],
      ["Spikes", "Foe's Battlefield"],
    ]) {
      const scope = getBattleTargeting(room, actor, name, { Target: target });
      expect(scope.mode).toBe("automatic");
      expect(
        buildBattleDeclaration(room, actor.id, name, scope, []),
      ).toMatchObject({ type: "accuracy_targets", target_ids: [] });
    }
  });

  it("uses live move exceptions and keeps random selection under GM control", () => {
    const room = campaign();
    const revival = getBattleTargeting(room, actor, "Revival Blessing", {
      Target: "Ally",
    });
    expect(revival.options).toEqual([reserve]);
    const wish = getBattleTargeting(room, actor, "Wish", { Target: "Ally" });
    expect(wish.options).toEqual([actor, ally]);
    const sunsteel = getBattleTargeting(room, actor, "Sunsteel Strike", {
      Target: "Foe's Battlefield",
    });
    expect(sunsteel.options).toEqual([ally, foe]);
    const random = getBattleTargeting(room, actor, "Sleep Talk", {
      Target: "Random Foe",
    });
    expect(random).toMatchObject({ requiresGm: true, options: [foe] });
  });

  it("keeps a single-target accuracy path on the historical turn engine", () => {
    const room = campaign("0.3.0-core");
    const targeting = getBattleTargeting(room, actor, "Swift", {
      Target: "All Foes",
    });
    expect(targeting.mode).toBe("single");
    expect(
      buildBattleDeclaration(room, actor.id, "Swift", targeting, [foe.id]),
    ).toMatchObject({ type: "accuracy", target_id: foe.id });
  });
});
