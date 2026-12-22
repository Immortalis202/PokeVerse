import { describe, expect, it } from "vitest";
import type { Campaign } from "./bindings/Campaign";
import type { FogShape } from "./bindings/FogShape";
import type { Tabletop } from "./bindings/Tabletop";
import type { Token } from "./bindings/Token";
import type { TokenSettings } from "./bindings/TokenSettings";
import { newSheet } from "./sheets";
import {
  boardScene,
  canMove,
  coveredAt,
  fogHides,
  fogPointsUsed,
  polygonProblem,
  rectFromDrag,
  snapCorner,
  DRAG_TIMEOUT,
  LASER_TIMEOUT,
  emptyTable,
  newTokenPosition,
  fitWithin,
  PING_LIFETIME,
  reduceTable,
  snapToGrid,
  tokenOwners,
  tokenPicture,
  tokenPosition,
} from "./tabletopState";

describe("shared laser", () => {
  it("does not render a map preload event as a ping", () => {
    expect(
      reduceTable(emptyTable, {
        type: "live",
        op: { type: "preload_map", hash: "map" },
        at: 0,
      }),
    ).toBe(emptyTable);
  });
  it("keeps actors independent, clears on stop and expires on disconnect", () => {
    const op = {
      type: "laser" as const,
      scene_id: "s1",
      x: 10,
      y: 20,
      active: true,
    };
    let state = reduceTable(emptyTable, {
      type: "live",
      actorId: "a",
      op,
      at: 100,
    });
    state = reduceTable(state, { type: "live", actorId: "b", op, at: 200 });
    state = reduceTable(state, {
      type: "live",
      actorId: "a",
      op: { ...op, scene_id: "s2" },
      at: 300,
    });
    state = reduceTable(state, {
      type: "live",
      actorId: "a",
      op: { ...op, active: false },
      at: 301,
    });
    expect(state.lasers.a.sceneId).toBe("s2");
    state = reduceTable(state, {
      type: "live",
      actorId: "a",
      op: { ...op, scene_id: "s2", active: false },
      at: 302,
    });
    expect(state.lasers.a).toBeUndefined();
    expect(state.lasers.b).toBeDefined();
    state = reduceTable(state, { type: "expire", now: 200 + LASER_TIMEOUT });
    expect(state.lasers).toEqual({});
    expect(state.pings).toEqual([]);
  });
});

const grid = { cell: 70, offset_x: 0, offset_y: 0, shown: true };
const fog = { enabled: false, shapes: [] };
function settings(changes: Partial<TokenSettings> = {}): TokenSettings {
  return {
    label: "Pikachu",
    size: 1,
    image: { type: "species", species_id: "0025:pikachu" },
    sheet_id: null,
    owner_id: "ash",
    hidden: false,
    ...changes,
  };
}
function token(id: string, x = 100, y = 100, changes = {}): Token {
  return { id, x, y, move_revision: 0, settings: settings(changes) };
}
function table(revision: number, tokens: Token[] = [token("t1")]): Tabletop {
  return {
    revision,
    active_scene: "s1",
    scenes: [
      { id: "s1", settings: { name: "Route 1", map: null, grid }, tokens, fog },
      {
        id: "s2",
        settings: { name: "Lair", map: null, grid },
        tokens: [],
        fog,
      },
    ],
  };
}

describe("new token placement", () => {
  it("keeps the centre when snapping is disabled", () => {
    expect(newTokenPosition(table(1).scenes[0]!, 1, false)).toEqual({
      x: 1000,
      y: 750,
    });
  });
  it("finds a free snapped cell without overlapping a large token", () => {
    const scene = table(1).scenes[0]!;
    const first = newTokenPosition({ ...scene, tokens: [] }, 1, true);
    scene.tokens = [token("occupied", first.x, first.y, { size: 2 })];
    const next = newTokenPosition(scene, 1, true);
    expect(next).not.toEqual(first);
    expect(
      Math.abs(next.x - first.x) >= 105 || Math.abs(next.y - first.y) >= 105,
    ).toBe(true);
    expect((next.x - 35) % 70).toBe(0);
    expect((next.y - 35) % 70).toBe(0);
  });
});

describe("table state", () => {
  it("accepts restored lower revisions after reconnect", () => {
    let state = reduceTable(emptyTable, { type: "view", view: table(8) });
    state = reduceTable(state, { type: "connection" });
    state = reduceTable(state, { type: "view", view: table(2) });
    expect(state.view?.revision).toBe(2);
  });

  it("retires an optimistic move if its answer precedes rekey", () => {
    for (const answer of ["accepted", "failed"] as const) {
      let state = reduceTable(emptyTable, {
        type: "moved",
        tokenId: "t1",
        requestId: "local-1",
        x: 5,
        y: 6,
      });
      state =
        answer === "accepted"
          ? reduceTable(state, { type: answer, requestId: "server-1" })
          : reduceTable(state, {
              type: answer,
              requestId: "server-1",
              message: "denied",
            });
      state = reduceTable(state, {
        type: "rekey",
        from: "local-1",
        to: "server-1",
      });
      expect(state.moved).toEqual({});
      if (answer === "failed") expect(state.error).toBe("denied");
    }
  });

  it("never lets an older view replace a newer one", () => {
    let state = reduceTable(emptyTable, { type: "view", view: table(5) });
    state = reduceTable(state, { type: "view", view: table(4, []) });
    expect(state.view?.revision).toBe(5);
    state = reduceTable(state, { type: "view", view: table(6, []) });
    expect(state.view?.scenes[0]!.tokens).toEqual([]);
  });

  it("shows a dropped token where it was dropped until the server answers", () => {
    const view = table(1);
    let state = reduceTable(emptyTable, { type: "view", view });
    state = reduceTable(state, {
      type: "moved",
      tokenId: "t1",
      requestId: "r1",
      x: 210,
      y: 140,
    });
    expect(tokenPosition(state, view.scenes[0]!.tokens[0]!)).toEqual({
      x: 210,
      y: 140,
      requestId: "r1",
    });
    const accepted = reduceTable(state, { type: "accepted", requestId: "r1" });
    expect(tokenPosition(accepted, view.scenes[0]!.tokens[0]!)).toMatchObject({
      x: 100,
      y: 100,
    });
    // A refused move goes back, with the server's reason.
    const failed = reduceTable(state, {
      type: "failed",
      requestId: "r1",
      message: "You can move only your own tokens",
    });
    expect(failed.moved).toEqual({});
    expect(failed.error).toBe("You can move only your own tokens");
    expect(reduceTable(failed, { type: "dismiss" }).error).toBeNull();
  });

  it("keys a drop by its local ID until the request has its own", () => {
    let state = reduceTable(emptyTable, { type: "view", view: table(1) });
    state = reduceTable(state, {
      type: "moved",
      tokenId: "t1",
      requestId: "local-1",
      x: 210,
      y: 140,
    });
    // A drop that could not even be sent goes back at once.
    const unsent = reduceTable(state, {
      type: "failed",
      requestId: "local-1",
      message: "Room disconnected; try again",
    });
    expect(unsent.moved).toEqual({});
    state = reduceTable(state, { type: "rekey", from: "local-1", to: "r9" });
    expect(state.moved.t1?.requestId).toBe("r9");
    expect(
      reduceTable(state, { type: "accepted", requestId: "r9" }).moved,
    ).toEqual({});
  });

  it("drops the cover once a view shows the token at its new place", () => {
    let state = reduceTable(emptyTable, { type: "view", view: table(1) });
    state = reduceTable(state, {
      type: "moved",
      tokenId: "t1",
      requestId: "r1",
      x: 210,
      y: 140,
    });
    // Another token's change keeps the cover; the drop arriving clears it.
    state = reduceTable(state, {
      type: "view",
      view: table(2, [token("t1"), token("t2")]),
    });
    expect(Object.keys(state.moved)).toEqual(["t1"]);
    state = reduceTable(state, {
      type: "view",
      view: table(3, [token("t1", 210, 140)]),
    });
    expect(state.moved).toEqual({});
  });

  it("forgets a drop lost with the connection after it was sent", () => {
    // PR #7 review: the drop got its request ID, then the connection fell
    // before the server answered; the client discarded what was queued.
    const view = table(1);
    let state = reduceTable(emptyTable, { type: "view", view });
    state = reduceTable(state, {
      type: "moved",
      tokenId: "t1",
      requestId: "local-1",
      x: 300,
      y: 300,
    });
    state = reduceTable(state, { type: "rekey", from: "local-1", to: "r1" });
    state = reduceTable(state, {
      type: "live",
      op: { type: "drag", scene_id: "s1", token_id: "t2", x: 9, y: 9 },
      at: Date.now(),
    });
    state = reduceTable(state, { type: "connection" });
    // The view asked for after reconnecting still has the token where it was.
    state = reduceTable(state, { type: "view", view: table(1) });
    state = reduceTable(state, { type: "expire", now: Date.now() + 60_000 });
    expect(tokenPosition(state, view.scenes[0]!.tokens[0]!)).toMatchObject({
      x: 100,
      y: 100,
    });
    expect(state.moved).toEqual({});
    expect(state.drags).toEqual({});
  });

  it("lets a saved position supersede the drag that led to it", () => {
    // PR #7 review: the saved drop must win over the last throttled drag,
    // while drags of tokens that did not move go on.
    let state = reduceTable(emptyTable, {
      type: "view",
      view: table(1, [token("t1"), token("t2", 0, 0)]),
    });
    const at = Date.now();
    state = reduceTable(state, {
      type: "live",
      op: { type: "drag", scene_id: "s1", token_id: "t1", x: 190, y: 190 },
      at,
    });
    state = reduceTable(state, {
      type: "live",
      op: { type: "drag", scene_id: "s1", token_id: "t2", x: 50, y: 50 },
      at,
    });
    state = reduceTable(state, {
      type: "view",
      view: table(2, [token("t1", 210, 210), token("t2", 0, 0)]),
    });
    const [t1, t2] = state.view!.scenes[0]!.tokens;
    expect(tokenPosition(state, t1!)).toEqual(t1);
    expect(tokenPosition(state, t2!)).toMatchObject({ x: 50, y: 50 });
    // A token gone from the view takes its drag with it.
    state = reduceTable(state, { type: "view", view: table(3, [token("t1")]) });
    expect(state.drags).toEqual({});
  });

  it("ends a drag dropped back at its starting point without ending unrelated drags", () => {
    const view = table(1, [token("t1"), token("t2")]);
    let state = reduceTable(emptyTable, { type: "view", view });
    for (const id of ["t1", "t2"]) {
      state = reduceTable(state, {
        type: "live",
        op: { type: "drag", scene_id: "s1", token_id: id, x: 190, y: 190 },
        at: Date.now(),
      });
    }
    // A rename or other unrelated saved change must not interrupt a drag.
    state = reduceTable(state, {
      type: "view",
      view: table(2, [token("t1"), token("t2")]),
    });
    expect(Object.keys(state.drags)).toEqual(["t1", "t2"]);
    const dropped = table(3, [
      { ...token("t1"), move_revision: 3 },
      token("t2"),
    ]);
    state = reduceTable(state, { type: "view", view: dropped });
    expect(tokenPosition(state, dropped.scenes[0]!.tokens[0]!)).toMatchObject({
      x: 100,
      y: 100,
    });
    expect(state.drags.t1).toBeUndefined();
    expect(state.drags.t2).toMatchObject({ x: 190, y: 190 });
    // An old view cannot reintroduce a completed drag or reset its marker.
    expect(reduceTable(state, { type: "view", view })).toBe(state);
  });

  it("shows other players' drags and pings until they expire", () => {
    let state = reduceTable(emptyTable, { type: "view", view: table(1) });
    state = reduceTable(state, {
      type: "live",
      op: { type: "drag", scene_id: "s1", token_id: "t1", x: 300, y: 50 },
      at: 1000,
    });
    state = reduceTable(state, {
      type: "live",
      op: { type: "ping", scene_id: "s1", x: 5, y: 6 },
      at: 1000,
    });
    expect(tokenPosition(state, token("t1"))).toMatchObject({ x: 300, y: 50 });
    expect(state.pings).toHaveLength(1);
    const later = reduceTable(state, {
      type: "expire",
      now: 1000 + Math.max(DRAG_TIMEOUT, PING_LIFETIME),
    });
    expect(later.drags).toEqual({});
    expect(later.pings).toEqual([]);
    // Nothing to expire changes nothing.
    expect(reduceTable(later, { type: "expire", now: 99999 })).toBe(later);
  });

  it("puts the chosen scene on the board, else the shown one", () => {
    const view = table(1);
    expect(boardScene(view, null)?.id).toBe("s1");
    expect(boardScene(view, "s2")?.id).toBe("s2");
    expect(boardScene(view, "gone")?.id).toBe("s1");
    expect(boardScene({ ...view, active_scene: null }, null)?.id).toBe("s1");
    expect(boardScene(null, null)).toBeNull();
  });

  it("lets players drag only their own visible tokens in the shown scene", () => {
    const view = table(1);
    const scene = view.scenes[0]!;
    expect(canMove(view, scene, token("t1"), "ash", "gm")).toBe(true);
    expect(canMove(view, scene, token("t1"), "misty", "gm")).toBe(false);
    expect(
      canMove(view, scene, token("t1", 0, 0, { hidden: true }), "ash", "gm"),
    ).toBe(false);
    expect(canMove(view, view.scenes[1]!, token("t1"), "ash", "gm")).toBe(
      false,
    );
    expect(canMove(view, view.scenes[1]!, token("t1"), "gm", "gm")).toBe(true);
  });
});

describe("table geometry", () => {
  it("snaps odd sizes to cell centres and even sizes to intersections", () => {
    expect(snapToGrid({ x: 100, y: 20 }, grid, 1)).toEqual({ x: 105, y: 35 });
    expect(snapToGrid({ x: 100, y: 20 }, grid, 2)).toEqual({ x: 70, y: 0 });
    expect(snapToGrid({ x: 100, y: 20 }, grid, 3)).toEqual({ x: 105, y: 35 });
    const shifted = { ...grid, offset_x: 10, offset_y: -20 };
    expect(snapToGrid({ x: 100, y: 20 }, shifted, 1)).toEqual({
      x: 115,
      y: 15,
    });
  });

  it("shrinks images to fit and never enlarges them", () => {
    expect(fitWithin(8000, 4000)).toEqual({ width: 6144, height: 3072 });
    expect(fitWithin(3000, 9000)).toEqual({ width: 2048, height: 6144 });
    expect(fitWithin(1200, 800)).toEqual({ width: 1200, height: 800 });
    expect(fitWithin(100, 50, 64)).toEqual({ width: 64, height: 32 });
  });
});

describe("token pictures and owners", () => {
  const species = [{ AppId: "0025:pikachu", Image: "pikachu.png" }];
  const pokemon = newSheet("ash", "pokemon");
  pokemon.id = "pika";
  pokemon.name = "Sparky";
  pokemon.species_id = "0025:pikachu";
  const trainer = newSheet("ash", "trainer");
  trainer.id = "ash-sheet";
  trainer.name = "Ash Ketchum";
  const npc = newSheet("gm", "trainer");
  npc.id = "rival";
  npc.name = "Gary";
  const campaign = {
    gm_id: "gm",
    sheets: { pika: pokemon, "ash-sheet": trainer, rival: npc },
  } as unknown as Campaign;

  it("uses sprites for species and Pokémon, initials for trainers", () => {
    expect(tokenPicture(token("t"), campaign, species)).toEqual({
      kind: "sprite",
      src: "/sprites/pikachu.png",
    });
    const linked = (sheet_id: string) =>
      token("t", 0, 0, { image: { type: "sheet" }, sheet_id, label: "" });
    expect(tokenPicture(linked("pika"), campaign, species)).toEqual({
      kind: "sprite",
      src: "/sprites/pikachu.png",
    });
    expect(tokenPicture(linked("ash-sheet"), campaign, species)).toEqual({
      kind: "initials",
      text: "AK",
    });
    expect(
      tokenPicture(
        token("t", 0, 0, { image: { type: "upload", hash: "ab" } }),
        campaign,
        species,
      ),
    ).toEqual({ kind: "upload", hash: "ab" });
    // An unknown species falls back to the label's initials.
    expect(
      tokenPicture(
        token("t", 0, 0, {
          image: { type: "species", species_id: "x" },
          label: "Wild one",
        }),
        campaign,
        species,
      ),
    ).toEqual({ kind: "initials", text: "WO" });
  });

  it("offers the players who own characters, named after their trainers", () => {
    expect(tokenOwners(campaign)).toEqual([{ id: "ash", name: "Ash Ketchum" }]);
  });
});

describe("fog", () => {
  const rect = (
    reveal: boolean,
    x0: number,
    y0: number,
    x1: number,
    y1: number,
  ) => ({
    reveal,
    points: [
      [x0, y0],
      [x1, y0],
      [x1, y1],
      [x0, y1],
    ] as [number, number][],
  });

  it("covers points exactly as the server does", () => {
    // The same cases as the server's fog_shapes_apply_in_order test.
    const shapes: FogShape[] = [];
    const fog = { enabled: true, shapes };
    expect(coveredAt(fog, 50, 50)).toBe(true);
    shapes.push(rect(true, 0, 0, 100, 100));
    expect(coveredAt(fog, 50, 50)).toBe(false);
    expect(coveredAt(fog, 150, 50)).toBe(true);
    shapes.push(rect(false, 40, 40, 60, 60));
    expect(coveredAt(fog, 50, 50)).toBe(true);
    expect(coveredAt(fog, 20, 20)).toBe(false);
    shapes.push({
      reveal: true,
      points: [
        [200, 0],
        [300, 0],
        [200, 100],
      ],
    });
    expect(coveredAt(fog, 220, 20)).toBe(false);
    expect(coveredAt(fog, 290, 90)).toBe(true);
    expect(coveredAt({ enabled: false, shapes }, 999, 999)).toBe(false);
    expect(fogPointsUsed(fog)).toBe(11);
  });

  it("fades on the GM's board only tokens that fog hides from players", () => {
    const scene = {
      ...table(1).scenes[0]!,
      fog: { enabled: true, shapes: [rect(true, 0, 0, 50, 50)] },
    };
    const wild = token("w", 100, 100, { owner_id: null });
    expect(fogHides(scene, wild, "gm")).toBe(true);
    expect(
      fogHides(scene, token("g", 100, 100, { owner_id: "gm" }), "gm"),
    ).toBe(true);
    // Party tokens stay visible; so does anything uncovered.
    expect(fogHides(scene, token("a", 100, 100), "gm")).toBe(false);
    expect(fogHides(scene, token("w", 10, 10, { owner_id: null }), "gm")).toBe(
      false,
    );
  });

  it("turns a drag into a rectangle, snapped outward to the grid", () => {
    // Dragged up and left, inside one cell: one whole cell.
    expect(
      rectFromDrag({ x: 100, y: 100 }, { x: 80, y: 75 }, grid, true),
    ).toEqual([
      [70, 70],
      [140, 70],
      [140, 140],
      [70, 140],
    ]);
    expect(
      rectFromDrag({ x: 10, y: 10 }, { x: 150, y: 20 }, grid, true),
    ).toEqual([
      [0, 0],
      [210, 0],
      [210, 70],
      [0, 70],
    ]);
    expect(
      rectFromDrag({ x: 10.4, y: 10.6 }, { x: 20.5, y: 30 }, grid, false),
    ).toEqual([
      [10, 11],
      [21, 11],
      [21, 30],
      [10, 30],
    ]);
    const shifted = { ...grid, offset_x: 5 };
    expect(
      rectFromDrag({ x: 10, y: 10 }, { x: 20, y: 20 }, shifted, true)[0],
    ).toEqual([5, 0]);
  });

  it("puts polygon corners on grid intersections when snapping", () => {
    expect(snapCorner({ x: 100, y: 30 }, grid, true)).toEqual([70, 0]);
    expect(snapCorner({ x: 100.6, y: 30.2 }, grid, false)).toEqual([101, 30]);
  });

  it("refuses the shapes the server refuses", () => {
    expect(
      polygonProblem([
        [0, 0],
        [10, 0],
      ]),
    ).toMatch(/3–64 corners/);
    // A lopsided bow tie: it has area, but its edges cross.
    expect(
      polygonProblem([
        [0, 0],
        [10, 10],
        [10, 0],
        [0, 20],
      ]),
    ).toMatch(/cross itself/);
    expect(
      polygonProblem([
        [0, 0],
        [10, 0],
        [10, 0],
        [0, 10],
      ]),
    ).toMatch(/repeats a corner/);
    expect(
      polygonProblem([
        [0, 0],
        [5, 5],
        [10, 10],
      ]),
    ).toMatch(/some area/);
    expect(
      polygonProblem([
        [0, 0],
        [10, 0],
        [10, 10],
        [5, 0],
        [0, 10],
      ]),
    ).toMatch(/cross itself/);
    expect(
      polygonProblem([
        [0, 0],
        [10, 0],
        [10, 10],
        [5, 3],
        [0, 10],
      ]),
    ).toBeNull();
  });
});

describe("shared dice", () => {
  it("keeps a bounded history and ignores duplicate results", () => {
    let state = emptyTable;
    for (let i = 0; i < 25; i++) {
      state = reduceTable(state, {
        type: "live",
        actorId: "player",
        at: i,
        op: {
          type: "dice_result",
          id: String(i),
          request_id: String(i),
          dice: [1, 6],
        },
      });
    }
    expect(state.rolls).toHaveLength(20);
    expect(state.rolls[0]).toEqual({
      id: "24",
      actorId: "player",
      dice: [1, 6],
    });
    expect(
      reduceTable(state, {
        type: "live",
        actorId: "player",
        at: 26,
        op: { type: "dice_result", id: "24", request_id: "24", dice: [1, 6] },
      }),
    ).toBe(state);
  });
});
