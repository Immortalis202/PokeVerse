import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import CatalogView from "./CatalogView";
import SheetEditor from "./SheetEditor";
import type { Catalog } from "./catalog";
import { newSheet } from "./sheets";

const catalog: Catalog = {
  edition: "3.0",
  hash: "catalog",
  species: [],
  moves: [],
  abilities: [],
  natures: [],
  items: [],
  warnings: [],
};

describe("workspaces before their first preview", () => {
  it("starts the Compendium on results and renders a return path from details", () => {
    const markup = renderToStaticMarkup(<CatalogView catalog={catalog} />);
    expect(markup).toContain('data-show-detail="false"');
    expect(markup).toContain('aria-label="Search compendium"');
    expect(markup).toContain('class="compendium-results-back"');
  });

  it("shows this computer's characters read-only", () => {
    const sheet = newSheet("player", "pokemon");
    sheet.revision = 2;
    const markup = renderToStaticMarkup(
      <SheetEditor
        initial={sheet}
        trainers={[]}
        catalog={catalog}
        saved={async () => {}}
        close={() => {}}
        readOnly="On this computer only. Open a campaign to move it."
      />,
    );
    expect(markup).toContain("ON THIS COMPUTER · READ-ONLY");
    expect(markup).toContain("On this computer only. Open a campaign");
    expect(markup).not.toContain("Save draft");
    expect(markup).not.toContain("Apply progression");
  });

  it("lets the GM approve changes to their own characters", () => {
    const markup = renderToStaticMarkup(
      <SheetEditor
        initial={newSheet("gm", "trainer")}
        trainers={[]}
        catalog={catalog}
        saved={async () => {}}
        close={() => {}}
        campaign={{
          offline: false,
          commit: async () => {},
          propose: async () => {},
          gmOwn: true,
        }}
      />,
    );
    expect(markup).toContain('role="status">Checking current edits');
    expect(markup).not.toContain("Ask the GM");
  });

  it("saves campaign characters on the server, without drafts", () => {
    const campaign = (offline: boolean) =>
      renderToStaticMarkup(
        <SheetEditor
          initial={newSheet("player", "trainer")}
          trainers={[]}
          catalog={catalog}
          saved={async () => {}}
          close={() => {}}
          campaign={{
            offline,
            commit: async () => {},
            propose: async () => {},
          }}
        />,
      );
    const online = campaign(false);
    expect(online).not.toContain("Save draft");
    expect(online).not.toContain("read-only");
    const offline = campaign(true);
    expect(offline).not.toContain("Save draft");
    expect(offline).toContain("Reconnect to the campaign to save changes");
    expect(offline).toMatch(
      /<button[^>]*disabled[^>]*>Create trainer<\/button>/,
    );
  });

  it("offers the GM only direct adjustments of a campaign character", () => {
    const sheet = newSheet("player", "pokemon");
    sheet.revision = 3;
    sheet.workflow!.status = "strict";
    const markup = renderToStaticMarkup(
      <SheetEditor
        initial={sheet}
        trainers={[]}
        catalog={catalog}
        saved={async () => {}}
        close={() => {}}
        campaign={{
          offline: false,
          commit: async () => {},
          propose: async () => {},
          adjust: async () => {},
        }}
      />,
    );
    expect(markup).toContain("GM ADJUSTMENT");
    const options = [...markup.matchAll(/<option value="([a-z_]+)"/g)].map(
      (m) => m[1],
    );
    expect(options).toEqual(["award", "bond", "resources", "inventory"]);
    expect(markup).toContain("Training Point award / correction");
    expect(markup).toMatch(/<button[^>]*>Apply as GM<\/button>/);
    expect(markup).not.toContain("Ask the GM");
    expect(markup).not.toContain("Save draft");
  });
});
