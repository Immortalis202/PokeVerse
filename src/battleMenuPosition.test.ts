import { describe, expect, it } from "vitest";
import { battleMenuPosition } from "./battleMenuPosition";

describe("Battle menu placement", () => {
  const viewport = { width: 960, height: 650 };
  const menu = { width: 230, height: 140 };

  it("places a compact panel just below its trigger", () => {
    const trigger = { left: 50, right: 155, top: 72, bottom: 100 };
    expect(battleMenuPosition(trigger, menu, viewport)).toEqual({
      left: 50,
      top: 106,
      bottom: undefined,
      maxHeight: 390,
    });
  });

  it("aligns with the right edge of the trigger when there is no room on its right", () => {
    const trigger = { left: 800, right: 905, top: 72, bottom: 100 };
    expect(battleMenuPosition(trigger, menu, viewport).left).toBe(675);
  });

  it("clamps a long panel to the viewport gutters on a narrow window", () => {
    const trigger = { left: 95, right: 200, top: 72, bottom: 100 };
    const resized = { width: 300, height: 390 };
    expect(
      battleMenuPosition(trigger, { ...menu, width: 280 }, resized).left,
    ).toBe(10);
  });

  it("flips a tall panel and caps it to available space above", () => {
    const trigger = { left: 50, right: 155, top: 330, bottom: 358 };
    expect(
      battleMenuPosition(trigger, { ...menu, height: 2_000 }, viewport),
    ).toEqual({
      left: 50,
      top: undefined,
      bottom: 326,
      maxHeight: 314,
    });
    expect(battleMenuPosition(trigger, menu, viewport).top).toBe(364);
  });

  it("anchors battle island panels above their trigger even when they fit below", () => {
    const trigger = { left: 415, right: 510, top: 330, bottom: 358 };
    expect(battleMenuPosition(trigger, menu, viewport, true)).toEqual({
      left: 415,
      top: undefined,
      bottom: 326,
      maxHeight: 314,
    });
  });
});
