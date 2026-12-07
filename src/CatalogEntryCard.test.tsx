import { describe, expect, it } from "vitest";
import { renderToStaticMarkup } from "react-dom/server";
import CatalogEntryCard from "./CatalogEntryCard";

describe("catalog reference cards", () => {
  it("keeps move rules visible without raw metadata sections", () => {
    const html = renderToStaticMarkup(
      <CatalogEntryCard
        kind="moves"
        entry={{
          Name: "Acid Armor",
          Category: "Support",
          Power: 0,
          Accuracy1: "Vitality",
          Accuracy2: "Channel",
          Target: "Self",
          Effect: "Increase Defense by 2.",
          Description: "Acidic goop.",
          Attributes: { Reaction: 1 },
          AddedEffects: {
            StatChanges: [{ Stats: ["Def"], Stages: 2, Affects: "User" }],
          },
        }}
      />,
    );
    expect(html).toContain("Vitality + Channel");
    expect(html).toContain("Power</dt><dd>0");
    expect(html).toContain("Damage sources</dt><dd>Not recorded");
    expect(html).toContain("Move traits");
    expect(html).not.toContain("Recorded effect data");
    expect(html).not.toContain("Stat Changes");
    expect(html).not.toContain("Additional reference details");
    expect(html).not.toContain("Consult the battle preview");
    expect(html).not.toContain("[object Object]");
    expect(html).not.toContain("unsupported special effects");
  });

  it("gives abilities separate effect and descriptive sections and keeps group rulings accessible", () => {
    const html = renderToStaticMarkup(
      <CatalogEntryCard
        kind="abilities"
        entry={{
          Name: "Adaptability",
          Effect: "Add one damage die.",
          Description: "Travels with ease.",
          GroupRules: {
            scope: "A recorded group ruling.",
            engine: "saved-engine",
          },
          AppId: "internal-id",
          Review: { coverage: "internal-review" },
        }}
      />,
    );
    expect(html).toContain("Adaptability ability reference");
    expect(html).toContain("Effect</h3>");
    expect(html).toContain("Description</h3>");
    expect(html).toContain("Additional reference details");
    expect(html).toContain("A recorded group ruling.");
    expect(html).not.toContain("internal-id");
    expect(html).not.toContain("internal-review");
  });

  it("shows medicine use, prices, recovery and cures without assuming missing bonuses", () => {
    const html = renderToStaticMarkup(
      <CatalogEntryCard
        kind="items"
        entry={{
          Name: "Potion",
          Pocket: "Medicine",
          Category: "Healing",
          OneUse: true,
          TrainerPrice: "400",
          PMDPrice: 0,
          PMD: false,
          Source: "Core 3.0",
          Description: "Heals bruises.",
          HealthRestored: 2,
          Cures: "Poison",
        }}
      />,
    );
    expect(html).toContain("Consumed on use");
    expect(html).toContain("Trainer price</dt><dd>400");
    expect(html).toContain("PMD price</dt><dd>0");
    expect(html).toContain("PMD entry</dt><dd>No");
    expect(html).toContain("HP restored</dt><dd>2");
    expect(html).toContain("Cures</dt><dd>Poison");
    expect(html).not.toContain("Boost value");
    expect(html).not.toContain("Applies to");
  });

  it("retains held item restrictions and nonnumeric prices", () => {
    const html = renderToStaticMarkup(
      <CatalogEntryCard
        kind="items"
        entry={{
          Name: "Abomasite",
          OneUse: false,
          TrainerPrice: "Not for Sale",
          ForPokemon: "abomasnow",
          ForTypes: "Ice",
          Boost: "Damage",
          Value: 1,
        }}
      />,
    );
    expect(html).toContain("Not consumed on use");
    expect(html).toContain("Not for Sale");
    expect(html).toContain("Applies to");
    expect(html).toContain("abomasnow");
    expect(html).toContain("Boost value</dt><dd>1");
  });

  it("presents nature confidence and personality traits without adding video game stat modifiers", () => {
    const html = renderToStaticMarkup(
      <CatalogEntryCard
        kind="natures"
        entry={{
          Name: "Adamant",
          Nature: "Adamant (4)",
          Confidence: 4,
          Keywords: "Powerful, Fierce, Relentless",
          Description: "An indomitable will.",
        }}
      />,
    );
    expect(html).toContain("Confidence</dt><dd>4");
    expect(html).toContain("<li>Powerful</li>");
    expect(html).toContain("<li>Fierce</li>");
    expect(html).toContain("Personality</h3>");
    expect(html).not.toContain("Attack");
    expect(html).not.toContain("Keywords</h3>");
  });

  it("shows missing data explicitly and preserves unfamiliar reference fields", () => {
    const html = renderToStaticMarkup(
      <CatalogEntryCard
        kind="natures"
        entry={{
          Name: "Unknown",
          Confidence: 0,
          AdditionalNotes: { Choices: ["First", "Second"], Enabled: false },
        }}
      />,
    );
    expect(html).toContain("Confidence</dt><dd>0");
    expect(html).toContain("Not recorded");
    expect(html).toContain("Additional Notes");
    expect(html).toContain("<li>First</li>");
    expect(html).toContain("Enabled</dt><dd>No");
  });
});
