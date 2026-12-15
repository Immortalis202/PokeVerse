import { describe, expect, it } from "vitest";
import { renderToStaticMarkup } from "react-dom/server";
import TrainerProfile from "./TrainerProfile";
import { newSheet } from "./sheets";
import type { Sheet } from "./bindings/Sheet";
import type { Catalog } from "./catalog";

const catalog: Catalog = {
  edition: "3.0",
  hash: "test",
  species: [],
  moves: [],
  abilities: [],
  items: [],
  natures: [],
  warnings: [],
};
function render(
  trainer = newSheet("player", "trainer"),
  pokemon: Sheet[] = [],
) {
  return renderToStaticMarkup(
    <TrainerProfile
      trainer={trainer}
      pokemon={pokemon}
      catalog={catalog}
      diceAppearanceId="install"
      onEdit={() => {}}
      onPokemon={() => {}}
      onSheetSaved={async () => {}}
      training={<div>Existing transfer workflow</div>}
    >
      {() => <div>Existing squad controls</div>}
    </TrainerProfile>,
  );
}
describe("trainer profile", () => {
  it("renders saved resources, inventory, notes and conditions without sample data", () => {
    const trainer = newSheet("player", "trainer");
    trainer.name = "Maya";
    trainer.hp = 2;
    trainer.max_hp = 7;
    trainer.conditions = ["Poisoned"];
    trainer.inventory = { Potion: 3, Antidote: 0 };
    trainer.notes = "Find the old observatory.";
    trainer.workflow!.training_points = 19;
    const html = render(trainer);
    expect(html).toContain("Maya");
    expect(html).toContain('aria-label="Health" value="2" max="7"');
    expect(html).toContain("Poisoned");
    expect(html).not.toContain("No active conditions");
    expect(html).toContain("Potion");
    expect(html).not.toContain("Antidote");
    expect(html).toContain("Find the old observatory.");
    expect(html).toContain("Edit sheet");
    expect(html).toContain("Age group");
    expect(html).toContain("Nickname");
    expect(html).toContain("Height");
    expect(html).toContain("Weight");
    expect(html).toContain("19");
    expect(html).not.toContain("Alex Rowan");
    expect(html).toContain("Existing transfer workflow");
    expect(html).toContain("Existing squad controls");
  });
  it("handles legacy sheets and empty character data", () => {
    const trainer = newSheet("player", "trainer");
    trainer.workflow = null;
    const html = render(trainer);
    expect(html).toContain("Will unavailable for this legacy sheet.");
    expect(html).toContain("Socials unavailable for this legacy sheet.");
    expect(html).toContain("<h3>Skills</h3>");
    expect(html).toContain("Brawl");
    expect(html).toContain("Alert");
    expect(html).toContain("No items recorded.");
    expect(html).toContain("No character notes yet.");
    expect(html).not.toContain("NaN");
  });
  it("previews six active companions in squad order without changing the roster", () => {
    const trainer = newSheet("player", "trainer");
    const pokemon = Array.from({ length: 8 }, (_, i) => ({
      ...newSheet("player", "pokemon"),
      id: `pokemon-${i}`,
      name: `Companion ${i}`,
      trainer_id: trainer.id,
      squad_order: 8 - i,
    }));
    const archived = {
      ...pokemon[0],
      id: "archived",
      name: "Archived companion",
      archived: true,
    };
    const other = {
      ...pokemon[0],
      id: "other",
      name: "Other companion",
      trainer_id: "someone-else",
    };
    const html = render(trainer, [...pokemon, archived, other]);
    expect(html).toContain("Companion 7");
    expect(html.indexOf("Companion 7")).toBeLessThan(
      html.indexOf("Companion 6"),
    );
    expect(html).not.toContain("Companion 0");
    expect(html).not.toContain("Archived companion");
    expect(html).not.toContain("Other companion");
    expect(html.match(/profile-companion-health/g)).toHaveLength(6);
    expect(html).not.toContain("profile-empty-slot");
    expect(pokemon[0].name).toBe("Companion 0");
    expect(
      render(trainer, [pokemon[0]]).match(/profile-empty-slot/g),
    ).toHaveLength(5);
  });
});
