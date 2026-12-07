import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import DiceResults from "./DiceResults";

describe("dice recap", () => {
  it("keeps repeated faces individually listed and sums face values", () => {
    const html = renderToStaticMarkup(<DiceResults dice={[1, 4, 5, 6, 6]} />);
    expect(html.match(/<li /g)).toHaveLength(5);
    expect(html).toContain('aria-label="Die 5 rolled 6"');
    expect(html).toContain("<strong>22</strong>");
    for (const face of [4, 5, 6]) expect(html).toContain(`data-face="${face}"`);
  });
  it("includes every result and the full sum for a pool larger than the animation limit", () => {
    const dice = Array.from({ length: 525 }, (_, i) => (i % 6) + 1);
    const html = renderToStaticMarkup(<DiceResults dice={dice} />);
    expect(html.match(/<li /g)).toHaveLength(525);
    expect(html).toContain(
      `<strong>${dice.reduce((sum, face) => sum + face, 0)}</strong>`,
    );
  });
});
