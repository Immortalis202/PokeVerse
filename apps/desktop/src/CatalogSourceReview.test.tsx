import { expect, it } from "vitest";
import { renderToStaticMarkup } from "react-dom/server";
import CatalogSourceReview from "./CatalogSourceReview";

it("distinguishes JSON agreement, overrides and PDF certification", () => {
  const html = renderToStaticMarkup(
    <CatalogSourceReview
      entry={{
        BaseHP: 0,
        Ability2: "",
        Moves: [{ Learned: "Starter", Name: "Leer" }],
        JsonReview: {
          fields: {
            BaseHP: 0,
            Ability2: "",
            Moves: [{ Name: "Leer", Learned: "Starter" }],
            Strength: 2,
          },
        },
      }}
    />,
  );
  expect(html).toContain("3 / 4 fields match supplied JSON");
  expect(html).toContain(
    "does not certify a manual PDF review or battle automation",
  );
  expect(html).toContain(
    "Application values differing from supplied JSON: Strength",
  );
});

it("does not claim source agreement for older records without comparison evidence", () => {
  expect(
    renderToStaticMarkup(
      <CatalogSourceReview entry={{ Name: "Old record" }} />,
    ),
  ).toBe("");
});
