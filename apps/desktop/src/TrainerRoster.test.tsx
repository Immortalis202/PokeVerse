import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it, vi } from "vitest";
import TrainerRoster from "./TrainerRoster";
import { newSheet } from "./sheets";
import { browserPreviewLibrary } from "./browserPreview";
import type { Catalog } from "./catalog";

const names = [
  "Starly",
  "Vulpix",
  "Pidgey",
  "Pikachu",
  "Bulbasaur",
  "Squirtle",
  "Abra",
  "Eevee",
  "Gastly",
  "Growlithe",
  "Oddish",
  "Psyduck",
];
const catalog: Catalog = {
  edition: "3.0",
  hash: "test",
  moves: [],
  items: [],
  abilities: [],
  natures: [],
  warnings: [],
  species: names.map((Name, i) => ({
    Name,
    AppId: String(i),
    DexID: String(i),
    Type1: "Normal",
    Type2: "Flying",
    Image: "",
    Ability1: "",
    Ability2: "",
  })),
};
const [trainer, ...pokemon] = browserPreviewLibrary(catalog).sheets;
function render(busy = false) {
  const archived = {
    ...newSheet("player", "pokemon", trainer.id),
    name: "Former partner",
    archived: true,
  };
  return renderToStaticMarkup(
    <TrainerRoster
      trainer={trainer}
      pokemon={[archived, ...pokemon]}
      catalog={catalog}
      busy={busy}
      onSwap={vi.fn()}
      onAdd={vi.fn()}
      onCopy={vi.fn()}
      onPokemon={vi.fn()}
    />,
  );
}
describe("trainer roster", () => {
  it("keeps all six active slots when showing archived companions", () => {
    const html = render();
    const [active, reserve, archived] = html.split("</section>");
    expect(active.match(/data-pokemon-id=/g)).toHaveLength(6);
    expect(active).toContain("Squirtle");
    expect(reserve.match(/data-pokemon-id=/g)).toHaveLength(6);
    expect(reserve).toContain("Abra");
    expect(archived).toContain("Former partner");
    expect(archived).not.toContain('draggable="true"');
  });
  it("prevents dragging while a change is saving", () => {
    expect(render(true)).not.toContain('draggable="true"');
  });
});
