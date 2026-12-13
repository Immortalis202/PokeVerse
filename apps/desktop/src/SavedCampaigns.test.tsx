import { describe, it, expect } from "vitest";
import { renderToStaticMarkup } from "react-dom/server";
import SavedCampaigns from "./SavedCampaigns";
import { prunePending } from "./offline";
import type { Campaign } from "./bindings/Campaign";

const campaign = (id: string, name: string) =>
  ({ id, name }) as unknown as Campaign;

describe("saved campaigns", () => {
  it("lists where each copy came from and when, with deletion", () => {
    const html = renderToStaticMarkup(
      <SavedCampaigns
        campaigns={[
          campaign("a", "Johto"),
          campaign("b", "Kanto"),
          campaign("c", "Hosted"),
        ]}
        saved={[
          {
            campaign_id: "a",
            name: "Johto",
            revision: 4,
            cached_at: 0,
            server: "wss://pokeverse.example/room",
            player_id: "p1",
          },
          {
            campaign_id: "b",
            name: "Kanto",
            revision: 2,
            cached_at: 0,
            server: null,
            player_id: null,
          },
        ]}
        busy={false}
        onView={() => {}}
        onDelete={() => {}}
      />,
    );
    expect(html).toContain(
      "wss://pokeverse.example/room · last update unknown",
    );
    expect(html).toContain("Server unknown · last update unknown");
    expect(html).toContain("Hosted on this computer");
    // Saved copies can be deleted; hosted campaigns cannot.
    expect(html.match(/Delete saved copy/g)?.length).toBe(2);
    expect(html.match(/View offline/g)?.length).toBe(3);
  });

  it("drops retained commands of campaigns no longer saved", () => {
    const store = new Map<string, string>([
      ["pending:a", "{}"],
      ["pending:gone", "{}"],
      ["theme", "dark"],
    ]);
    const storage = {
      get length() {
        return store.size;
      },
      key: (i: number) => [...store.keys()][i] ?? null,
      removeItem: (k: string) => void store.delete(k),
    } as unknown as Storage;
    prunePending(storage, new Set(["a"]));
    expect([...store.keys()].sort()).toEqual(["pending:a", "theme"]);
  });
});
