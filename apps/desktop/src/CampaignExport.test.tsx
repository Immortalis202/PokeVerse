import { describe, it, expect } from "vitest";
import { renderToStaticMarkup } from "react-dom/server";
import CampaignExport, { exportFileName, hostedHere } from "./CampaignExport";
import type { Campaign } from "./bindings/Campaign";

const campaign = (id: string, host_id: string, gm_id = host_id) =>
  ({ id, name: `Campaign ${id}`, host_id, gm_id, revision: 3 }) as Campaign;

describe("moving desktop-hosted campaigns to a server", () => {
  it("offers only campaigns this install hosted", () => {
    const campaigns = [
      campaign("a", "me"),
      campaign("b", "server", "me"),
      campaign("c", "", "me"),
    ];
    // A server campaign where this install is GM is not its to export;
    // an old campaign without host_id was hosted by its GM.
    expect(hostedHere(campaigns, "me").map((c) => c.id)).toEqual(["a", "c"]);
    const html = renderToStaticMarkup(
      <CampaignExport
        campaigns={campaigns}
        localPlayerId="me"
        busy={false}
        onExport={() => {}}
      />,
    );
    expect(html).toContain("Campaign a");
    expect(html).not.toContain("Campaign b");
    expect(html).toContain("import-campaign");
    expect(html).toContain("private details");
  });
  it("stays hidden without hosted campaigns", () => {
    expect(
      renderToStaticMarkup(
        <CampaignExport
          campaigns={[campaign("b", "server", "me")]}
          localPlayerId="me"
          busy={false}
          onExport={() => {}}
        />,
      ),
    ).toBe("");
  });
  it("names the file after the campaign", () => {
    expect(exportFileName("The Kanto expedition!")).toBe(
      "the-kanto-expedition.pokeverse-campaign.json",
    );
    expect(exportFileName("???")).toBe("campaign.pokeverse-campaign.json");
  });
});
