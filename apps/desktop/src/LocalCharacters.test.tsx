import { describe, it, expect } from "vitest";
import { renderToStaticMarkup } from "react-dom/server";
import LocalCharacters, { localPlace } from "./LocalCharacters";
import WorkflowRoom from "./WorkflowRoom";
import { newSheet } from "./sheets";
import type { Campaign } from "./bindings/Campaign";
import type { LocalCharacter } from "./bindings/LocalCharacter";
import type { Sheet } from "./bindings/Sheet";

const named = (name: string, kind: "trainer" | "pokemon", id: string) => ({
  ...newSheet("player", kind),
  id,
  name,
});
// In this campaign with local changes, in this campaign already moved in by
// the GM, waiting for the GM, in another campaign, and in no campaign.
const brought = named("Maya", "trainer", "brought");
const accepted = named("Eevee", "pokemon", "accepted");
const waiting = named("Leo", "trainer", "waiting");
const elsewhere = named("Ash", "trainer", "elsewhere");
const loose = named("Kai", "trainer", "loose");
const moved = named("Old", "trainer", "moved");
const campaign: Campaign = {
  form_memory: {},
  ability_inheritance: { minutes: 0, copies: {}, selected: {}, history: [] },
  id: "campaign",
  name: "Johto",
  gm_id: "gm",
  host_id: "gm",
  revision: 3,
  catalog_hash: "catalog",
  engine: "0.2.0-core",
  sheets: { brought, accepted },
  battle: null,
  finished_battles: [],
  events: [],
  battle_undo: [],
  rules_profile: { version: 1, defenses: "split", hp: "vitality" },
  proposals: [],
  battle_revision: 0,
  rollback: null,
  history_start: 0,
  moves: [
    {
      id: "move-1",
      actor_id: "player",
      reason: "Joining after the break",
      sheets: [waiting],
    },
  ],
  training_encounters: [],
};
const status = (
  sheet: Sheet,
  campaign_id: string | null,
  changed = false,
  moved_to: string | null = null,
): LocalCharacter => ({ sheet_id: sheet.id, campaign_id, changed, moved_to });
const local = [
  status(brought, "campaign", true),
  status(accepted, null),
  status(waiting, null),
  status(elsewhere, "kanto"),
  status(loose, null),
  status(moved, null, false, "kanto"),
];
const render = (paired: boolean) =>
  renderToStaticMarkup(
    <LocalCharacters
      campaign={campaign}
      playerId="player"
      sheets={[brought, accepted, waiting, elsewhere, loose, moved]}
      local={local}
      campaignNames={{ kanto: "Kanto" }}
      paired={paired}
      disabled={false}
      onFinish={async () => {}}
      onMove={async () => {}}
    />,
  );

describe("characters on this computer", () => {
  it("places each character for the open campaign", () => {
    const place = (sheet: Sheet, i: number) =>
      localPlace(sheet, local[i], campaign, "player");
    expect(
      [brought, accepted, waiting, elsewhere, loose, moved].map(place),
    ).toEqual(["finish", "finish", "waiting", "elsewhere", "movable", "moved"]);
  });

  it("offers finishing, moving and where the others are", () => {
    const html = render(false);
    expect(html).toContain("Already in this campaign");
    expect(html).toContain("Local changes to bring");
    expect(html).toContain("Finish moving 2 (brings 1 with local changes)");
    expect(html).toContain("Not in a campaign yet");
    expect(html).toContain("Kai");
    expect(html).toMatch(
      /<button[^>]*disabled[^>]*>Ask the GM to move into this campaign<\/button>/,
    );
    expect(html).toContain("Waiting for the GM");
    expect(html).toContain("Kanto: open it to finish moving");
    expect(html).not.toContain(">Old<");
  });

  it("keeps the campaign's version on a paired install", () => {
    const html = render(true);
    expect(html).toContain("local changes cannot be brought from here");
    expect(html).not.toContain("brings 1 with local changes");
  });

  it("shows move requests to the GM with the sheets to check", () => {
    const html = renderToStaticMarkup(
      <WorkflowRoom
        campaign={campaign}
        playerId="gm"
        disabled={false}
        execute={async () => true}
      />,
    );
    expect(html).toContain("Move request");
    expect(html).toContain("Joining after the break");
    expect(html).toContain("Leo · trainer");
    expect(html).toContain("Accept into the campaign");
    const player = renderToStaticMarkup(
      <WorkflowRoom
        campaign={campaign}
        playerId="player"
        disabled={false}
        execute={async () => true}
      />,
    );
    expect(player).toContain("Waiting for the GM");
    expect(player).not.toContain("Accept into the campaign");
    expect(player).not.toContain("Pull accepted results");
  });
});
