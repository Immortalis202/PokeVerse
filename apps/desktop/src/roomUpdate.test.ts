import { expect, it } from "vitest";
import type { Campaign } from "./bindings/Campaign";
import { roomUpdate } from "./roomUpdate";

it("accepts a rollback snapshot and resets dice, but rejects a stale result", () => {
  const current = { id: "room", revision: 12 } as Campaign;
  const rollback = { id: "room", revision: 5 } as Campaign;
  expect(roomUpdate(current, rollback, true)).toEqual({
    accept: true,
    resetDice: true,
  });
  expect(roomUpdate(current, rollback, false)).toEqual({
    accept: false,
    resetDice: false,
  });
  expect(roomUpdate(rollback, { ...rollback, revision: 6 }, false)).toEqual({
    accept: true,
    resetDice: false,
  });
});
