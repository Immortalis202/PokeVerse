import { describe, it, expect } from "vitest";
import { renderToStaticMarkup } from "react-dom/server";
import TrainingPointPool from "./TrainingPointPool";
import { newSheet } from "./sheets";
describe("trainer point distribution", () => {
  it("shows a separate pool and linked recipients with a review step", () => {
    const t = newSheet("player", "trainer");
    t.name = "Maya";
    t.xp = 77;
    t.workflow!.training_points = 100;
    const p = newSheet("player", "pokemon", t.id);
    p.name = "Pikachu";
    p.workflow!.training_points = 12;
    const html = renderToStaticMarkup(
      <TrainingPointPool
        trainer={t}
        pokemon={[p]}
        catalogHash="catalog"
        onChanged={async () => {}}
        disabled={false}
        campaign={{
          offline: false,
          preview: async () => ({ trainer: t, pokemon: p }),
          commit: async () => {},
        }}
      />,
    );
    expect(html).toContain("100 TP available");
    expect(html).toContain("Pikachu · 12 TP");
    expect(html).toContain("Review distribution");
    expect(html).toContain("one-for-one");
    expect(html).not.toContain("77 TP");
    expect(html).toContain('aria-label="Points to distribute"');
  });
  it("distributes campaign points through the server, never offline", () => {
    const t = newSheet("player", "trainer");
    t.workflow!.training_points = 10;
    const p = newSheet("player", "pokemon", t.id);
    p.name = "Eevee";
    const render = (offline: boolean) =>
      renderToStaticMarkup(
        <TrainingPointPool
          trainer={t}
          pokemon={[p]}
          catalogHash="catalog"
          onChanged={async () => {}}
          disabled={false}
          campaign={{
            offline,
            preview: async () => ({ trainer: t, pokemon: p }),
            commit: async () => {},
          }}
        />,
      );
    const online = render(false);
    expect(online).toContain("Distribute accepted points to your Pokémon;");
    expect(online).not.toContain("Reconnect to the campaign");
    const offline = render(true);
    expect(offline).toContain("Reconnect to the campaign to distribute points");
    expect(offline).toMatch(
      /<button[^>]*disabled[^>]*>Review distribution<\/button>/,
    );
  });
});
