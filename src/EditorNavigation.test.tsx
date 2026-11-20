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

  it("allows a local draft while creation waits for rules validation", () => {
    const markup = renderToStaticMarkup(
      <SheetEditor
        initial={newSheet("player", "pokemon")}
        trainers={[]}
        catalog={catalog}
        saved={async () => {}}
        close={() => {}}
      />,
    );
    expect(markup).toContain('role="status">Checking current edits');
    expect(markup).toMatch(/<button[^>]*>Save draft<\/button>/);
    expect(markup).toMatch(
      /<button[^>]*disabled[^>]*>Create Pokémon<\/button>/,
    );
  });
});
