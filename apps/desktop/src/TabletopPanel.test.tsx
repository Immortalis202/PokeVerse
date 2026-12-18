import { describe, expect, it } from "vitest";
import { renderToStaticMarkup } from "react-dom/server";
import TabletopPanel, { type PanelProps } from "./TabletopPanel";
import type { Campaign } from "./bindings/Campaign";
import type { Tabletop } from "./bindings/Tabletop";
import { newSheet } from "./sheets";

const grid = { cell: 70, offset_x: 0, offset_y: 0, shown: true };
const fog = { enabled: false, shapes: [] };
const view: Tabletop = {
  revision: 3,
  active_scene: "s1",
  scenes: [
    {
      id: "s1",
      settings: {
        name: "Route 1",
        map: { hash: "a".repeat(64), width: 1600, height: 1200 },
        grid,
      },
      tokens: [
        {
          id: "t1",
          x: 100,
          y: 100,
          settings: {
            label: "Sparky",
            size: 1,
            image: { type: "sheet" },
            sheet_id: "pika",
            owner_id: "ash",
            hidden: false,
          },
        },
      ],
      fog,
    },
    {
      id: "s2",
      settings: { name: "Secret lair", map: null, grid },
      tokens: [],
      fog,
    },
  ],
};
const trainer = newSheet("ash", "trainer");
trainer.id = "ash-sheet";
trainer.name = "Ash";
const campaign = {
  id: "c",
  name: "Official",
  gm_id: "gm",
  sheets: { "ash-sheet": trainer },
} as unknown as Campaign;

function render(changes: Partial<PanelProps> = {}) {
  const props: PanelProps = {
    campaign,
    playerId: "gm",
    species: [],
    view,
    scene: view.scenes[0]!,
    chooseScene: () => undefined,
    token: null,
    selectToken: () => undefined,
    send: () => undefined,
    uploadImage: async () => {
      throw new Error("not in tests");
    },
    snap: true,
    setSnap: () => undefined,
    disabled: false,
    ...changes,
  };
  return renderToStaticMarkup(<TabletopPanel {...props} />);
}

describe("tabletop panel", () => {
  it("gives the GM scenes, grid, map and token controls", () => {
    const html = render();
    expect(html).toContain("Route 1");
    expect(html).toContain("Secret lair");
    expect(html).toContain("Shown");
    expect(html).toContain("Stop showing to players");
    expect(html).toContain("Cell size (map pixels)");
    expect(html).toContain("1600 × 1200 pixels.");
    expect(html).toContain("Upload original");
    expect(html).toContain("Add a token");
    // Players to give tokens to are named after their trainers.
    expect(html).toContain(">Ash</option>");
    expect(html).not.toContain("Save token");
  });

  it("offers to show a scene that players do not see yet", () => {
    expect(render({ scene: view.scenes[1]! })).toContain("Show to players");
  });

  it("edits the selected token", () => {
    const html = render({ token: view.scenes[0]!.tokens[0]! });
    expect(html).toContain("Token: Sparky");
    expect(html).toContain("Save token");
    expect(html).toContain("Remove");
  });

  it("disables changes while disconnected", () => {
    const html = render({ disabled: true });
    expect(html).toMatch(/<button class="primary" disabled="">Stop showing/);
  });

  it("gives players only the board's hint and snapping", () => {
    const html = render({ playerId: "ash" });
    expect(html).toContain("Drag your own tokens");
    expect(html).toContain("Snap tokens to the grid");
    expect(html).not.toContain("Scenes");
    expect(html).not.toContain("Add a token");
    expect(html).not.toContain("Secret lair");
  });
});
