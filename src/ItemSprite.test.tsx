import { describe, expect, it } from "vitest";
import { renderToStaticMarkup } from "react-dom/server";
import ItemSprite from "./ItemSprite";

describe("compendium item artwork", () => {
  it("uses the requested Abomasite sprite and a fallback for unmatched supplies", () => {
    expect(renderToStaticMarkup(<ItemSprite name="Abomasite" />)).toContain(
      "/compendium/items/abomasite.png",
    );
    expect(
      renderToStaticMarkup(<ItemSprite name="Big Camping Tent" />),
    ).toContain("lucide-backpack");
    expect(
      renderToStaticMarkup(<ItemSprite name="Big Camping Tent" />),
    ).not.toContain("<img");
  });
});
