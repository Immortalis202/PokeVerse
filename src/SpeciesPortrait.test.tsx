import { expect, it } from "vitest";
import { renderToStaticMarkup } from "react-dom/server";
import SpeciesPortrait, { speciesBackground } from "./SpeciesPortrait";

it("chooses the displayed form's primary type even when Ice is secondary", () => {
  const html = renderToStaticMarkup(
    <SpeciesPortrait
      entry={{ Name: "Abomasnow", Type1: "Grass", Type2: "Ice" }}
    />,
  );
  expect(html).toContain("/compendium/types/grass.png");
  expect(html).not.toContain("snowfield");
  expect(speciesBackground("Ice")).toBe("/compendium/snowfield.png");
});

it("supports each catalog type and handles missing or unrecognized values", () => {
  for (const type of [
    "Normal",
    "Fire",
    "Water",
    "Electric",
    "Grass",
    "Ice",
    "Fighting",
    "Poison",
    "Ground",
    "Flying",
    "Psychic",
    "Bug",
    "Rock",
    "Ghost",
    "Dragon",
    "Dark",
    "Steel",
    "Fairy",
  ])
    expect(speciesBackground(type)).toMatch(/\.png$/);
  expect(speciesBackground(" Fight ")).toBe(speciesBackground("Fighting"));
  expect(speciesBackground(undefined)).toBeUndefined();
  expect(speciesBackground("Unknown")).toBeUndefined();
});
