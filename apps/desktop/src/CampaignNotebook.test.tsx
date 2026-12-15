import { describe, expect, it } from "vitest";
import { renderToStaticMarkup } from "react-dom/server";
import CampaignNotebook from "./CampaignNotebook";

describe("campaign journal", () => {
  it("shows both journal tabs and starts on handouts", () => {
    const html = renderToStaticMarkup(
      <CampaignNotebook
        campaignId="campaign"
        playerId="player"
        connected={false}
        mode="journal"
        isGm={false}
      />,
    );
    expect(html).toContain("GM Handouts");
    expect(html).toContain("Player Journal");
    expect(html).toContain('aria-pressed="true">GM Handouts');
    expect(html).not.toContain("Draft handout");
  });
  it("offers handout drafting only to the GM", () => {
    const html = renderToStaticMarkup(
      <CampaignNotebook
        campaignId="campaign"
        playerId="gm"
        connected={false}
        mode="journal"
        isGm
      />,
    );
    expect(html).toContain("Draft handout");
  });
});
