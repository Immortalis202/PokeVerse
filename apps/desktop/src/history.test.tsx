import { describe, it, expect } from "vitest";
import { renderToStaticMarkup } from "react-dom/server";
import CharacterHistory from "./CharacterHistory";
import { followWindow, prependPage, summarizeChange } from "./history";
import { newSheet } from "./sheets";
import type { Campaign } from "./bindings/Campaign";
import type { Event } from "./bindings/Event";
import type { Catalog } from "./catalog";

const event = (sequence: number): Event => ({
  sequence,
  command_id: `c${sequence}`,
  actor_id: "gm",
  description: `Step ${sequence}`,
  dice: [],
});
const range = (from: number, to: number) =>
  Array.from({ length: to - from + 1 }, (_, i) => event(from + i));

describe("older history pages", () => {
  it("joins events leaving the recent window to the older pages", () => {
    const older = { start: 50, events: range(51, 150) };
    const previous = { start: 150, events: range(151, 250) };
    const next = { start: 151, events: range(152, 251) };
    const joined = followWindow(older, previous, next)!;
    expect(joined.start).toBe(50);
    expect(joined.events.length).toBe(101);
    expect(joined.events.at(-1)!.sequence).toBe(151);
    // A gap (a long reconnect) drops them; they can be read again.
    expect(followWindow(older, previous, { start: 400, events: [] })).toBe(
      null,
    );
    expect(followWindow(null, previous, next)).toBe(null);
  });

  it("puts each page read in front of what is known", () => {
    const first = prependPage(null, 150, {
      events: range(51, 150),
      first_position: 50,
    });
    expect([first.start, first.events.length]).toEqual([50, 100]);
    const second = prependPage(first, 150, {
      events: range(1, 50),
      first_position: 0,
    });
    expect([second.start, second.events[0].sequence]).toEqual([0, 1]);
    expect(second.events.length).toBe(150);
  });
});

describe("character history", () => {
  it("summarizes what an entry changed", () => {
    const before = newSheet("player", "pokemon");
    before.workflow!.training_points = 20;
    before.moves = ["Tackle"];
    before.inventory = { Potion: 2 };
    const after = structuredClone(before);
    after.name = "Sparky";
    after.stats = { Strength: 3 };
    after.moves = ["Thunderbolt"];
    after.workflow!.training_points = 5;
    after.inventory = { Potion: 1, Antidote: 1 };
    after.conditions = ["Burn"];
    expect(summarizeChange(before, after)).toEqual([
      `Name: ${before.name} → Sparky`,
      "Strength 0 → 3",
      "Learned Thunderbolt",
      "Forgot Tackle",
      "−15 TP",
      "Now Burn",
      "Potion −1",
      "Antidote +1",
    ]);
    expect(summarizeChange(before, before)).toEqual([
      "Created or joined the campaign",
    ]);
    const ledger = structuredClone(before);
    ledger.revision += 1;
    expect(summarizeChange(before, ledger)).toEqual(["No visible change"]);
  });

  const catalog: Catalog = {
    edition: "3.0",
    hash: "catalog",
    species: [],
    moves: [],
    abilities: [],
    natures: [],
    items: [],
    warnings: [],
  };
  const mine = { ...newSheet("player", "trainer"), id: "mine", name: "Maya" };
  const theirs = { ...newSheet("other", "trainer"), id: "theirs", name: "Rin" };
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
    sheets: { mine, theirs },
    battle: null,
    finished_battles: [],
    events: [],
    battle_undo: [],
    rules_profile: { version: 1, defenses: "split", hp: "vitality" },
    proposals: [],
    battle_revision: 0,
    rollback: null,
    history_start: 0,
    moves: [],
    training_encounters: [],
  };
  const render = (playerId: string, connected: boolean) =>
    renderToStaticMarkup(
      <CharacterHistory
        campaign={campaign}
        playerId={playerId}
        catalog={catalog}
        connected={connected}
        load={async () => ({ entries: [], more: false })}
      />,
    );

  it("lists your characters, or every character for the GM", () => {
    const player = render("player", true);
    expect(player).toContain("Maya");
    expect(player).not.toContain("Rin");
    const gm = render("gm", true);
    expect(gm).toContain("Maya");
    expect(gm).toContain("Rin");
  });

  it("needs a connection", () => {
    expect(render("player", false)).toContain(
      "Reconnect to the campaign to read its history",
    );
  });
});
