import { LASER_TRAIL, type Point } from "./tabletopState";

export type LaserSample = Point & { at: number };
export type LaserSegment = {
  from: Point;
  to: Point;
  width: number;
  opacity: number;
};

/** Smooth samples into a tapered, time-fading trail. Width is in screen pixels. */
export function laserSegments(
  samples: readonly LaserSample[],
  now: number,
): LaserSegment[] {
  if (samples.length < 2) return [];
  const result: LaserSegment[] = [];
  for (let i = 0; i < samples.length - 1; i++) {
    const a = samples[Math.max(0, i - 1)],
      b = samples[i],
      c = samples[i + 1],
      d = samples[Math.min(samples.length - 1, i + 2)];
    if (b.x === c.x && b.y === c.y) continue;
    const interpolate = (t: number): Point => {
      const axis = (p0: number, p1: number, p2: number, p3: number) =>
        0.5 *
        (2 * p1 +
          (-p0 + p2) * t +
          (2 * p0 - 5 * p1 + 4 * p2 - p3) * t * t +
          (-p0 + 3 * p1 - 3 * p2 + p3) * t * t * t);
      return { x: axis(a.x, b.x, c.x, d.x), y: axis(a.y, b.y, c.y, d.y) };
    };
    let from = interpolate(0);
    for (let part = 1; part <= 4; part++) {
      const t = part / 4,
        to = interpolate(t);
      const age = Math.max(0, now - (b.at + (c.at - b.at) * t));
      const freshness = Math.max(0, Math.min(1, 1 - age / LASER_TRAIL));
      const taper = (i + t) / (samples.length - 1);
      if (freshness > 0 && Math.hypot(to.x - from.x, to.y - from.y) > 0.01)
        result.push({
          from,
          to,
          width: 8 * freshness * taper,
          opacity: freshness * taper,
        });
      from = to;
    }
  }
  return result;
}
