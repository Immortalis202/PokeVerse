import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it, vi } from "vitest";
import { type Catalog } from "./catalog";
import { newSheet } from "./sheets";
import PokemonDetails from "./PokemonDetails";
const catalog: Catalog = {
  edition: "3.0",
  hash: "test",
  species: [],
  moves: [
    {
      Name: "Ember",
      AppId: "ember",
      Type: "Fire",
      Category: "Special",
      LegacyNames: ["Old Ember"],
    },
  ],
  abilities: [],
  items: [],
  natures: [],
  warnings: [],
};
function render(moves: string[]) {
  const sheet = {
    ...newSheet("player", "pokemon", "trainer"),
    name: "Fox",
    moves,
    workflow: null,
  };
  return renderToStaticMarkup(
    <PokemonDetails
      trainer={newSheet("player", "trainer")}
      onPointsSaved={vi.fn()}
      sheet={sheet}
      pokemon={[sheet]}
      catalog={catalog}
      onSelect={vi.fn()}
      onBack={vi.fn()}
      onEdit={vi.fn()}
    />,
  );
}
describe("Pokémon details", () => {
  it("uses the catalog move card for saved and legacy move names", () => {
    for (const name of ["Ember", "Old Ember"]) {
      const html = render([name]);
      expect(html).toContain("Fire · Special");
      expect(html).toContain("Loading move details");
      expect(html).toContain('aria-expanded="false"');
    }
  });
  it("handles an empty or missing catalog entry on legacy sheets", () => {
    expect(render([])).toContain("No moves recorded.");
    const html = render(["Custom move"]);
    expect(html).toContain("Custom move");
    expect(html).toContain("Move details unavailable.");
    expect(html).not.toContain("NaN");
  });
});
