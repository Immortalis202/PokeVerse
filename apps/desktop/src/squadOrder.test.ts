import { describe, expect, it } from "vitest";
import { newSheet } from "./sheets";
import { swapSquad } from "./squadOrder";

describe("trainer squad order", () => {
  const roster = Array.from({ length: 9 }, (_, i) => ({
    ...newSheet("player", "pokemon", "trainer"),
    id: String(i),
    archived: i === 2,
    squad_order: 0,
  }));
  it("swaps across the team boundary without disturbing tied or hidden rows", () => {
    const result = swapSquad(roster, "1", "8");
    expect(result?.map((s) => s.id)).toEqual([
      "0",
      "8",
      "3",
      "4",
      "5",
      "6",
      "7",
      "1",
    ]);
    expect(roster[1].id).toBe("1");
    expect(roster[8].id).toBe("8");
  });
  it("ignores archived, missing and identical targets", () => {
    for (const id of ["2", "unknown", "1"]) {
      expect(swapSquad(roster, "1", id)).toBeNull();
    }
  });
});
