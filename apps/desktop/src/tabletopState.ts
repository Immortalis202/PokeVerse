// The tabletop page's state, kept pure so it can be tested without a canvas
// (docs/VIRTUAL-TABLETOP.md, step 5). The server's views are the truth;
// this adds what the interface shows in between: this install's moves until
// the server answers, other players' drags in progress, and pings.
import type { Campaign } from "./bindings/Campaign";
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
/** Longest side of a prepared image; matches the server's limit. */
export const MAX_IMAGE_SIDE = 6144;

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
  error: string | null;
};
export type TableEvent =
  | { type: "view"; view: Tabletop }
  | { type: "live"; op: LiveOp; at: number }
  | { type: "moved"; tokenId: string; requestId: string; x: number; y: number }
  /** A drop recorded under a local ID got the server's request ID. */
  | { type: "rekey"; from: string; to: string }
  | { type: "accepted"; requestId: string }
  | { type: "failed"; requestId: string; message: string }
  | { type: "expire"; now: number }
  | { type: "dismiss" };

export const emptyTable: TableState = {
  view: null,
  moved: {},
  drags: {},
  pings: [],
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
      return { ...state, view: event.view, moved };
    }
    case "live": {
      const op = event.op;
      if (op.type === "drag")
        return {
          ...state,
          drags: {
            ...state.drags,
            [op.token_id]: { x: op.x, y: op.y, at: event.at },
          },
        };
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
      return { ...state, moved: without(state.moved, event.requestId) };
    case "failed":
      return {
        ...state,
        moved: without(state.moved, event.requestId),
        error: event.message,
      };
    case "expire": {
      const drags = Object.fromEntries(
        Object.entries(state.drags).filter(
          ([, d]) => event.now - d.at < DRAG_TIMEOUT,
        ),
      );
      const pings = state.pings.filter((p) => event.now - p.at < PING_LIFETIME);
      if (
        pings.length === state.pings.length &&
        Object.keys(drags).length === Object.keys(state.drags).length
      )
        return state;
      return { ...state, drags, pings };
    }
    case "dismiss":
      return { ...state, error: null };
  }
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
  // Trainer portraits stay on their owner's computer: initials for everyone.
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
