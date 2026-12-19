import { describe, expect, it } from "vitest";
import { rollLocalDice } from "./tabletopDice";

describe("local tabletop dice", () => {
  it("rejects out-of-range bytes and maps valid bytes to D6", () => {
    const samples = [252, 255, 0, 5, 251];
    expect(rollLocalDice(3, () => samples.shift()!)).toEqual([1, 6, 6]);
  });
  it("rejects invalid counts", () => {
    for (const count of [0, 101, 1.5, NaN])
      expect(() => rollLocalDice(count)).toThrow(RangeError);
  });
});
