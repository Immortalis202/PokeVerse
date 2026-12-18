import { describe, expect, it } from "vitest";
import type { Campaign } from "./bindings/Campaign";
import type { Tabletop } from "./bindings/Tabletop";
import type { Token } from "./bindings/Token";
import type { TokenSettings } from "./bindings/TokenSettings";
import { newSheet } from "./sheets";
import {
  boardScene,
  canMove,
  DRAG_TIMEOUT,
  emptyTable,
  fitWithin,
  PING_LIFETIME,
  reduceTable,
  snapToGrid,
  tokenOwners,
  tokenPicture,
  tokenPosition,
} from "./tabletopState";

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
  return { id, x, y, settings: settings(changes) };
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

describe("table state", () => {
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
