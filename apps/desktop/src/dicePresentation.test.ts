import { describe, expect, it } from "vitest";
import {
  DiceEventCursor,
  forcedDiceNotation,
  playerDiceColor,
  rendererFacesMatch,
} from "./dicePresentation";
import type { Campaign } from "./bindings/Campaign";
import type { Event } from "./bindings/Event";
const event = (
  sequence: number,
  actor_id = "guest",
  dice = [1, 4, 6],
): Event => ({
  sequence,
  actor_id,
  dice,
  command_id: `command-${sequence}`,
  description: "Confirmed roll",
});
const campaign = (revision: number, events: Event[], id = "room"): Campaign =>
  ({
    id,
    revision,
    events,
    host_id: "host",
    gm_id: "host",
    sheets: {},
  }) as Campaign;
describe("host event presentation", () => {
  it("baselines entry, consumes all rolls in sequence and deduplicates all reply paths", () => {
    const cursor = new DiceEventCursor();
    expect(cursor.consume(campaign(3, [event(3)]), true)).toEqual([]);
    const next = campaign(6, [
      event(3),
      event(6),
      event(4),
      event(5, "guest", []),
      event(6),
    ]);
    expect(cursor.consume(next, true).map((e) => e.sequence)).toEqual([4, 6]);
    expect(cursor.consume(next, true)).toEqual([]);
    expect(cursor.consume(campaign(4, [event(4)]), true)).toEqual([]);
    expect(
      cursor
        .consume(campaign(7, [...next.events, event(7)]), true)
        .map((e) => e.sequence),
    ).toEqual([7]);
  });
  it("shows a trainer check once and skips private placeholders", () => {
    const cursor = new DiceEventCursor();
    cursor.consume(campaign(1, []), false);
    const check = {
      ...event(3),
      trainer_roll: { trainer_id: "t", secret: true },
    };
    const next = campaign(3, [event(2, "", []), check]);
    expect(cursor.consume(next, true)).toMatchObject([check]);
    expect(cursor.consume(next, true)).toEqual([]);
    cursor.reset();
    expect(cursor.consume(next, true)).toEqual([]);
  });
  it("does not replay disconnected history or a different campaign", () => {
    const cursor = new DiceEventCursor();
    cursor.consume(campaign(1, [event(1)]), false);
    expect(
      cursor.consume(campaign(2, [event(1), event(2)]), true),
    ).toHaveLength(1);
    cursor.reset();
    expect(cursor.consume(campaign(8, [event(8)]), false)).toEqual([]);
    expect(cursor.consume(campaign(8, [event(8)]), true)).toEqual([]);
    expect(cursor.consume(campaign(20, [event(20)], "other"), true)).toEqual(
      [],
    );
  });
  it("gives different viewers the same stable player colors and faces across batched arrivals", () => {
    const a = new DiceEventCursor(),
      b = new DiceEventCursor();
    const first = campaign(1, [event(1, "host")]);
    a.consume(first, true);
    b.consume(first, true);
    const second = campaign(2, [...first.events, event(2, "guest-a")]);
    const ar = a.consume(second, true);
    const third = campaign(3, [...second.events, event(3, "guest-b")]);
    const a3 = a.consume(third, true),
      br = b.consume(third, true);
    expect([...ar, ...a3]).toEqual(br);
    expect(br[0].color).not.toEqual(br[1].color);
    expect(
      new Set(Array.from({ length: 100 }, (_, i) => playerDiceColor(i))).size,
    ).toBe(100);
  });
  it("always forces recorded faces and bounds large pools without mutating results", () => {
    expect(forcedDiceNotation([6, 1, 4])).toBe("3d6@6,1,4");
    const dice = Array.from({ length: 525 }, (_, i) => (i % 6) + 1);
    expect(forcedDiceNotation(dice)).toBe(
      `24d6@${dice.slice(0, 24).join(",")}`,
    );
    expect(dice).toHaveLength(525);
    expect(() => forcedDiceNotation([0])).toThrow();
    expect(() => forcedDiceNotation([])).toThrow();
  });
  it("rejects malformed confirmed faces without creating random replacements", () => {
    const cursor = new DiceEventCursor();
    cursor.consume(campaign(0, []), true);
    expect(cursor.consume(campaign(1, [event(1, "guest", [7])]), true)).toEqual(
      [],
    );
  });
});

it("verifies visible engine faces exactly without accepting missing or mismatched output", () => {
  expect(
    rendererFacesMatch(
      { sets: [{ rolls: [{ value: 6 }, { value: 1 }] }] },
      [6, 1],
    ),
  ).toBe(true);
  expect(
    rendererFacesMatch(
      { sets: [{ rolls: [{ value: 1 }, { value: 6 }] }] },
      [6, 1],
    ),
  ).toBe(false);
  expect(rendererFacesMatch(undefined, [6, 1])).toBe(false);
});

it("two observers use each event's chosen color, including queued older choices", () => {
  const a = new DiceEventCursor(),
    b = new DiceEventCursor();
  a.consume(campaign(0, []), true);
  b.consume(campaign(0, []), true);
  const events = [
    {
      ...event(1, "alice"),
      dice_appearance: { color: "#112233", design: "classic" },
    },
    {
      ...event(2, "bob"),
      dice_appearance: { color: "#aabbcc", design: "classic" },
    },
    {
      ...event(3, "alice"),
      dice_appearance: { color: "#ff0000", design: "classic" },
    },
    event(4, "alice"),
  ];
  const first = a.consume(campaign(1, events.slice(0, 1)), true);
  const rest = a.consume(campaign(4, events), true);
  const batch = b.consume(campaign(4, events), true);
  expect([...first, ...rest]).toEqual(batch);
  expect(batch.map((roll) => roll.color)).toEqual([
    "#112233",
    "#aabbcc",
    "#ff0000",
    playerDiceColor(1),
  ]);
  expect(first[0].color).toBe("#112233");
});
