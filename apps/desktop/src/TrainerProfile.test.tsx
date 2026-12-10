import { describe, expect, it } from "vitest";
import { renderToStaticMarkup } from "react-dom/server";
import TrainerProfile from "./TrainerProfile";
import { newSheet } from "./sheets";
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
function render(trainer = newSheet("player", "trainer")) {
  return renderToStaticMarkup(
    <TrainerProfile
      trainer={trainer}
      pokemon={[]}
      catalog={catalog}
      onEdit={() => {}}
      onPokemon={() => {}}
      training={<div>Existing transfer workflow</div>}
    >
      <div>Existing squad controls</div>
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
    expect(html).toContain("No trained skills recorded.");
    expect(html).toContain("No items recorded.");
    expect(html).toContain("No character notes yet.");
    expect(html).not.toContain("NaN");
  });
});
