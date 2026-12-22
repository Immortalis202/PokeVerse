// The tabletop page's state, kept pure so it can be tested without a canvas
// (docs/VIRTUAL-TABLETOP.md, step 5). The server's views are the truth;
// this adds what the interface shows in between: this install's moves until
// the server answers, other players' drags in progress, and pings.
import type { Campaign } from "./bindings/Campaign";
import type { Fog } from "./bindings/Fog";
import type { Grid } from "./bindings/Grid";
import type { LiveOp } from "./bindings/LiveOp";
import type { Scene } from "./bindings/Scene";
import type { Sheet } from "./bindings/Sheet";
import type { Tabletop } from "./bindings/Tabletop";
import type { Token } from "./bindings/Token";
import type { SpeciesSummary } from "./catalog";
import { encounterSprite } from "./encounterSprite";

/** How long a drag stays shown without news, and a ping at all (ms). */
export const DRAG_TIMEOUT = 1500;
export const PING_LIFETIME = 2000;
/** Live drags sent per second at most. */
export const DRAG_RATE = 20;
export const LASER_TIMEOUT = 1200;
export const LASER_TRAIL = 800;
/** Longest side of a prepared image; matches the server's limit. */
export const MAX_IMAGE_SIDE = 6144;
/** Fog limits; match the server's (`crates/core/src/tabletop.rs`). */
export const MAX_FOG_POINTS = 2000;
export const MAX_SHAPE_POINTS = 64;
const MAX_COORD = 100_000;

/** The board without a map: a plain area this many pixels wide and high. */
export const BLANK_AREA = { width: 2000, height: 1500 };

export type Point = { x: number; y: number };
export type TableState = {
  view: Tabletop | null;
  /** Positions this install dropped tokens at, until the server answers. */
  moved: Record<string, Point & { requestId: string }>;
  /** Other players' drags in progress, by token. */
  drags: Record<string, Point & { at: number }>;
  pings: (Point & { id: number; sceneId: string; at: number })[];
  lasers: Record<
    string,
    { sceneId: string; points: (Point & { at: number })[] }
  >;
  rolls: { id: string; actorId: string; dice: number[] }[];
  earlyAnswers: Record<string, true>;
  error: string | null;
};
export type TableEvent =
  | { type: "view"; view: Tabletop }
  | { type: "live"; op: LiveOp; at: number; actorId?: string }
  | { type: "moved"; tokenId: string; requestId: string; x: number; y: number }
  /** A drop recorded under a local ID got the server's request ID. */
  | { type: "rekey"; from: string; to: string }
  | { type: "accepted"; requestId: string }
  | { type: "failed"; requestId: string; message: string }
  | { type: "expire"; now: number }
  /**
   * The connection dropped or came back: answers to earlier drops can no
   * longer arrive (the client discards what was queued), and other
   * players' drags are stale. The next view is the truth.
   */
  | { type: "connection" }
  | { type: "dismiss" };

export const emptyTable: TableState = {
  view: null,
  moved: {},
  drags: {},
  pings: [],
  lasers: {},
  rolls: [],
  earlyAnswers: {},
  error: null,
};
let pingIds = 0;

export function reduceTable(state: TableState, event: TableEvent): TableState {
  switch (event.type) {
    case "view": {
      // Views can cross on the wire; an older one never replaces a newer.
      if (state.view && event.view.revision < state.view.revision) return state;
      // A drop the view already shows needs no more covering, even if its
      // answer was missed.
      const saved = new Map(
        event.view.scenes.flatMap((s) => s.tokens.map((t) => [t.id, t])),
      );
      const moved = Object.fromEntries(
        Object.entries(state.moved).filter(([id, m]) => {
          const token = saved.get(id);
          return token && (token.x !== m.x || token.y !== m.y);
        }),
      );
      // A saved move ends its preceding drag even if dropped back at the
      // starting point. Unrelated changes leave active drags alone.
      const before = new Map(
        (state.view?.scenes ?? []).flatMap((s) =>
          s.tokens.map((t) => [t.id, t]),
        ),
      );
      const drags = Object.fromEntries(
        Object.entries(state.drags).filter(([id]) => {
          const now = saved.get(id);
          const was = before.get(id);
          return (
            now &&
            (!was ||
              (now.move_revision === was.move_revision &&
                now.x === was.x &&
                now.y === was.y))
          );
        }),
      );
      return { ...state, view: event.view, moved, drags };
    }
    case "live": {
      const op = event.op;
      if (
        op.type === "preload_map" ||
        op.type === "preload_status" ||
        op.type === "roll_dice"
      )
        return state;
      if (op.type === "dice_result") {
        if (!event.actorId || state.rolls.some((roll) => roll.id === op.id))
          return state;
        return {
          ...state,
          rolls: [
            { id: op.id, actorId: event.actorId, dice: op.dice },
            ...state.rolls,
          ].slice(0, 20),
        };
      }
      if (op.type === "drag")
        return {
          ...state,
          drags: {
            ...state.drags,
            [op.token_id]: { x: op.x, y: op.y, at: event.at },
          },
        };
      if (op.type === "laser") {
        const actor = event.actorId ?? "local";
        const lasers = { ...state.lasers };
        if (!op.active) {
          if (lasers[actor]?.sceneId === op.scene_id) delete lasers[actor];
        } else {
          const previous = lasers[actor];
          const points =
            previous?.sceneId === op.scene_id
              ? previous.points
                  .filter((p) => event.at - p.at < LASER_TRAIL)
                  .slice(-32)
              : [];
          lasers[actor] = {
            sceneId: op.scene_id,
            points: [...points, { x: op.x, y: op.y, at: event.at }],
          };
        }
        return { ...state, lasers };
      }
      return {
        ...state,
        pings: [
          ...state.pings,
          {
            id: ++pingIds,
            sceneId: op.scene_id,
            x: op.x,
            y: op.y,
            at: event.at,
          },
        ],
      };
    }
    case "moved":
      return {
        ...state,
        moved: {
          ...state.moved,
          [event.tokenId]: {
            x: event.x,
            y: event.y,
            requestId: event.requestId,
          },
        },
      };
    case "rekey":
      if (state.earlyAnswers[event.to]) {
        const earlyAnswers = { ...state.earlyAnswers };
        delete earlyAnswers[event.to];
        return {
          ...state,
          moved: without(state.moved, event.from),
          earlyAnswers,
        };
      }
      return {
        ...state,
        moved: Object.fromEntries(
          Object.entries(state.moved).map(([id, m]) => [
            id,
            m.requestId === event.from ? { ...m, requestId: event.to } : m,
          ]),
        ),
      };
    case "accepted":
      // The new view arrived just before the answer.
      return {
        ...state,
        moved: without(state.moved, event.requestId),
        earlyAnswers: rememberEarly(state, event.requestId),
      };
    case "failed":
      return {
        ...state,
        moved: without(state.moved, event.requestId),
        earlyAnswers: rememberEarly(state, event.requestId),
        error: event.message,
      };
    case "expire": {
      const drags = Object.fromEntries(
        Object.entries(state.drags).filter(
          ([, d]) => event.now - d.at < DRAG_TIMEOUT,
        ),
      );
      const pings = state.pings.filter((p) => event.now - p.at < PING_LIFETIME);
      const lasers = Object.fromEntries(
        Object.entries(state.lasers).filter(
          ([, laser]) =>
            event.now - laser.points[laser.points.length - 1].at <
            LASER_TIMEOUT,
        ),
      );
      if (
        pings.length === state.pings.length &&
        Object.keys(drags).length === Object.keys(state.drags).length &&
        Object.keys(lasers).length === Object.keys(state.lasers).length
      )
        return state;
      return { ...state, drags, pings, lasers };
    }
    case "connection":
      return {
        ...state,
        view: null,
        moved: {},
        drags: {},
        lasers: {},
        pings: [],
        earlyAnswers: {},
      };
    case "dismiss":
      return { ...state, error: null };
  }
}
function rememberEarly(
  state: TableState,
  requestId: string,
): Record<string, true> {
  if (
    !requestId ||
    Object.values(state.moved).some((m) => m.requestId === requestId) ||
    !Object.values(state.moved).some((m) => m.requestId.startsWith("local-"))
  )
    return state.earlyAnswers;
  return Object.fromEntries(
    [...Object.keys(state.earlyAnswers), requestId]
      .slice(-100)
      .map((id) => [id, true]),
  );
}
function without(
  moved: TableState["moved"],
  requestId: string,
): TableState["moved"] {
  return Object.fromEntries(
    Object.entries(moved).filter(([, m]) => m.requestId !== requestId),
  );
}

/** Where to draw a token: this install's pending drop, another player's drag, or the saved place. */
export function tokenPosition(state: TableState, token: Token): Point {
  return state.moved[token.id] ?? state.drags[token.id] ?? token;
}

/**
 * The scene on the board: for players the one shown (their view holds no
 * other); for the GM the one they chose, else the shown one, else the first.
 */
export function boardScene(
  view: Tabletop | null,
  chosen: string | null,
): Scene | null {
  if (!view) return null;
  return (
    view.scenes.find((s) => s.id === chosen) ??
    view.scenes.find((s) => s.id === view.active_scene) ??
    view.scenes[0] ??
    null
  );
}

/** The size of a scene's board: its map's, or the blank area's. */
export function sceneArea(scene: Scene): { width: number; height: number } {
  const map = scene.settings.map;
  return map ? { width: map.width, height: map.height } : BLANK_AREA;
}

/** Whether `player` may drag `token` of `scene`; the server checks again. */
export function canMove(
  view: Tabletop,
  scene: Scene,
  token: Token,
  player: string,
  gm: string,
): boolean {
  return (
    player === gm ||
    (view.active_scene === scene.id &&
      !token.settings.hidden &&
      token.settings.owner_id === player)
  );
}

/**
 * Snaps a token's centre so its edges sit on grid lines: odd sizes land on
 * a cell's centre, even sizes on a grid intersection.
 */
export function snapToGrid(point: Point, grid: Grid, size: number): Point {
  const half = (size * grid.cell) / 2;
  const axis = (value: number, offset: number) =>
    offset + Math.round((value - half - offset) / grid.cell) * grid.cell + half;
  return { x: axis(point.x, grid.offset_x), y: axis(point.y, grid.offset_y) };
}

/** Find a nearby free grid position for a new token, or use the centre if full. */
export function newTokenPosition(
  scene: Scene,
  size: number,
  snap: boolean,
): Point {
  const area = sceneArea(scene);
  const centre = { x: area.width / 2, y: area.height / 2 };
  if (!snap) return centre;
  const grid = scene.settings.grid;
  const origin = snapToGrid(centre, grid, size);
  const half = (size * grid.cell) / 2;
  // Search near the centre with a fixed limit even on very large maps.
  for (let radius = 0; radius <= 50; radius++) {
    for (let dy = -radius; dy <= radius; dy++) {
      for (let dx = -radius; dx <= radius; dx++) {
        if (Math.max(Math.abs(dx), Math.abs(dy)) !== radius) continue;
        const point = {
          x: origin.x + dx * grid.cell,
          y: origin.y + dy * grid.cell,
        };
        if (
          point.x - half < 0 ||
          point.y - half < 0 ||
          point.x + half > area.width ||
          point.y + half > area.height
        )
          continue;
        if (
          scene.tokens.every((token) => {
            const distance = ((size + token.settings.size) * grid.cell) / 2;
            return (
              Math.abs(point.x - token.x) >= distance ||
              Math.abs(point.y - token.y) >= distance
            );
          })
        )
          return point;
      }
    }
  }
  return origin;
}

/** An image's size after shrinking to fit `max`, keeping its proportions; never enlarged. */
export function fitWithin(
  width: number,
  height: number,
  max = MAX_IMAGE_SIDE,
): { width: number; height: number } {
  const scale = Math.min(1, max / Math.max(width, height));
  return {
    width: Math.max(1, Math.round(width * scale)),
    height: Math.max(1, Math.round(height * scale)),
  };
}

/** What a token shows: a sprite or uploaded image, or initials. */
export type TokenPicture =
  | { kind: "sprite"; src: string }
  | { kind: "upload"; hash: string }
  | { kind: "initials"; text: string };
export function tokenPicture(
  token: Token,
  campaign: Pick<Campaign, "sheets">,
  species: readonly Pick<SpeciesSummary, "AppId" | "Image">[],
): TokenPicture {
  const image = token.settings.image;
  const sprite = (speciesId: string | null | undefined) => {
    const entry = species.find((s) => s.AppId === speciesId);
    const src = encounterSprite(entry?.Image);
    return src ? ({ kind: "sprite", src } as const) : null;
  };
  if (image.type === "upload") return { kind: "upload", hash: image.hash };
  if (image.type === "species")
    return sprite(image.species_id) ?? initials(token.settings.label);
  const sheet: Sheet | undefined = token.settings.sheet_id
    ? campaign.sheets[token.settings.sheet_id]
    : undefined;
  // Trainer tokens use initials; campaign portraits are not loaded by the tabletop.
  if (sheet?.kind === "pokemon")
    return (
      sprite(sheet.species_id) ?? initials(token.settings.label || sheet.name)
    );
  return initials(token.settings.label || sheet?.name || "?");
}
function initials(name: string): TokenPicture {
  const text = name
    .split(/\s+/)
    .filter(Boolean)
    .slice(0, 2)
    .map((word) => word[0]!.toUpperCase())
    .join("");
  return { kind: "initials", text: text || "?" };
}

/**
 * Players who may be given tokens: the owners of the campaign's characters
 * other than the GM, named after their trainers.
 */
export function tokenOwners(
  campaign: Pick<Campaign, "sheets" | "gm_id">,
): { id: string; name: string }[] {
  const names = new Map<string, string[]>();
  for (const sheet of Object.values(campaign.sheets)) {
    if (!sheet || sheet.archived || sheet.owner_id === campaign.gm_id) continue;
    const list = names.get(sheet.owner_id) ?? [];
    if (sheet.kind === "trainer") list.push(sheet.name);
    names.set(sheet.owner_id, list);
  }
  return [...names]
    .map(([id, trainers]) => ({
      id,
      name: trainers.length ? trainers.join(", ") : `Player ${id.slice(0, 8)}`,
    }))
    .sort((a, b) => a.name.localeCompare(b.name));
}

// ---- Fog of war (docs/VIRTUAL-TABLETOP.md, phase 2). ----

/** What dragging on the board does: move things, or draw fog. */
export type FogTool =
  { kind: "move" } | { kind: "rect" | "polygon"; reveal: boolean };
export type Corner = [number, number];

/**
 * Whether a point is under the fog, exactly as the server decides: all
 * covered, then each shape in order uncovers or covers what it contains.
 */
export function coveredAt(fog: Fog, x: number, y: number): boolean {
  if (!fog.enabled) return false;
  return fog.shapes.reduce(
    (covered, shape) => (inside(shape.points, x, y) ? !shape.reveal : covered),
    true,
  );
}
function inside(points: readonly Corner[], x: number, y: number): boolean {
  let result = false;
  for (let i = 0, j = points.length - 1; i < points.length; j = i++) {
    const [xi, yi] = points[i]!;
    const [xj, yj] = points[j]!;
    if (yi > y !== yj > y && x < ((xj - xi) * (y - yi)) / (yj - yi) + xi)
      result = !result;
  }
  return result;
}

/**
 * Whether players miss this token because of fog (the GM's board fades
 * it): it stands in fog and belongs to no player.
 */
export function fogHides(scene: Scene, token: Token, gm: string): boolean {
  const owner = token.settings.owner_id;
  return (!owner || owner === gm) && coveredAt(scene.fog, token.x, token.y);
}

/** Fog corners a scene uses, of `MAX_FOG_POINTS`. */
export function fogPointsUsed(fog: Fog): number {
  return fog.shapes.reduce((sum, shape) => sum + shape.points.length, 0);
}

/** A corner in whole map pixels, on the nearest grid intersection when snapping. */
export function snapCorner(point: Point, grid: Grid, snap: boolean): Corner {
  if (!snap) return [Math.round(point.x), Math.round(point.y)];
  const axis = (value: number, offset: number) =>
    Math.round(offset + Math.round((value - offset) / grid.cell) * grid.cell);
  return [axis(point.x, grid.offset_x), axis(point.y, grid.offset_y)];
}

/**
 * The rectangle a drag from `a` to `b` draws, whichever way it went. With
 * snapping it grows outward to grid lines, at least one cell.
 */
export function rectFromDrag(
  a: Point,
  b: Point,
  grid: Grid,
  snap: boolean,
): Corner[] {
  const span = (from: number, to: number, offset: number) => {
    let low = Math.min(from, to);
    let high = Math.max(from, to);
    if (snap) {
      low = offset + Math.floor((low - offset) / grid.cell) * grid.cell;
      high = offset + Math.ceil((high - offset) / grid.cell) * grid.cell;
      if (high === low) high += grid.cell;
    }
    return [Math.round(low), Math.round(high)] as const;
  };
  const [x0, x1] = span(a.x, b.x, grid.offset_x);
  const [y0, y1] = span(a.y, b.y, grid.offset_y);
  return [
    [x0, y0],
    [x1, y0],
    [x1, y1],
    [x0, y1],
  ];
}

/**
 * Why the server would refuse this fog shape, or null: the same checks
 * (3–64 distinct corners within the table, some area, no edge touching a
 * non-neighbouring edge).
 */
export function polygonProblem(points: readonly Corner[]): string | null {
  const n = points.length;
  if (n < 3 || n > MAX_SHAPE_POINTS)
    return `A fog shape has 3–${MAX_SHAPE_POINTS} corners`;
  if (
    points.some(([x, y]) => Math.abs(x) > MAX_COORD || Math.abs(y) > MAX_COORD)
  )
    return "Fog is outside the table";
  const seen = new Set(points.map(([x, y]) => `${x},${y}`));
  if (seen.size !== n) return "A fog shape repeats a corner";
  let twiceArea = 0;
  for (let i = 0; i < n; i++) {
    const [ax, ay] = points[i]!;
    const [bx, by] = points[(i + 1) % n]!;
    twiceArea += ax * by - bx * ay;
  }
  if (twiceArea === 0) return "A fog shape needs some area";
  for (let i = 0; i < n; i++)
    for (let j = i + 1; j < n; j++) {
      if (j === i + 1 || (i === 0 && j === n - 1)) continue;
      if (
        segmentsTouch(
          points[i]!,
          points[(i + 1) % n]!,
          points[j]!,
          points[(j + 1) % n]!,
        )
      )
        return "A fog shape must not cross itself";
    }
  return null;
}
function segmentsTouch(a: Corner, b: Corner, c: Corner, d: Corner): boolean {
  const orient = (p: Corner, q: Corner, r: Corner) =>
    Math.sign((q[0] - p[0]) * (r[1] - p[1]) - (q[1] - p[1]) * (r[0] - p[0]));
  const onSegment = (p: Corner, q: Corner, r: Corner) =>
    r[0] >= Math.min(p[0], q[0]) &&
    r[0] <= Math.max(p[0], q[0]) &&
    r[1] >= Math.min(p[1], q[1]) &&
    r[1] <= Math.max(p[1], q[1]);
  const [o1, o2, o3, o4] = [
    orient(a, b, c),
    orient(a, b, d),
    orient(c, d, a),
    orient(c, d, b),
  ];
  return (
    (o1 !== o2 && o3 !== o4) ||
    (o1 === 0 && onSegment(a, b, c)) ||
    (o2 === 0 && onSegment(a, b, d)) ||
    (o3 === 0 && onSegment(c, d, a)) ||
    (o4 === 0 && onSegment(c, d, b))
  );
}
