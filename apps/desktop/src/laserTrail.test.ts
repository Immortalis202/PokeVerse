import { describe, expect, it } from "vitest";
import { laserSegments } from "./laserTrail";
import { LASER_TRAIL } from "./tabletopState";

describe("laser trail", () => {
  it("smooths and tapers samples, then fades as time passes", () => {
    const samples = [
      { x: 0, y: 0, at: 0 },
      { x: 20, y: 10, at: 100 },
      { x: 40, y: 0, at: 200 },
    ];
    const segments = laserSegments(samples, 200);
    expect(segments.length).toBe(8);
    expect(segments[0].width).toBeLessThan(segments[7].width);
    expect(segments[7].width).toBe(8);
    expect(laserSegments(samples, 200 + LASER_TRAIL)).toEqual([]);
  });
  it("does not leave a trail for a stationary pointer", () => {
    expect(
      laserSegments(
        [
          { x: 1, y: 2, at: 0 },
          { x: 1, y: 2, at: 100 },
        ],
        100,
      ),
    ).toEqual([]);
  });
  it("does not overshoot a stationary final sample", () => {
    const segments = laserSegments(
      [
        { x: 0, y: 0, at: 0 },
        { x: 10, y: 0, at: 100 },
        { x: 10, y: 0, at: 200 },
      ],
      200,
    );
    expect(segments).toHaveLength(4);
    expect(segments.every((segment) => segment.to.x <= 10)).toBe(true);
  });
});
