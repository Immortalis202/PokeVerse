import { describe, it, expect } from "vitest";
import { recapDraft, readyFor, snapshot, differences } from "./encounterReview";
import { newSheet } from "./sheets";
import type { WorkspaceRecord } from "./campaignApi";

describe("session review", () => {
  it("uses the rules values across a round trip, including HP rules", () => {
    const sheet = newSheet("gm", "pokemon");
    sheet.workflow!.status = "strict";
    const rules = structuredClone(sheet.workflow!.profile);
    expect(readyFor(sheet, rules)).toBe(true);
    expect(readyFor(sheet, { ...rules, hp: "highest_limit" })).toBe(false);
  });
  it("detects changed HP, moves and conditions without storing notes", () => {
    const sheet = newSheet("player", "pokemon");
    sheet.notes = "private";
    const before = snapshot(sheet);
    expect(JSON.stringify(before)).not.toContain("private");
    sheet.hp += 1;
    sheet.conditions = ["Poison"];
    sheet.moves = ["Growl"];
    expect(differences(before, sheet)).toHaveLength(3);
  });
  it("only seeds a private draft from public data and gives retries the same ID", () => {
    const run: WorkspaceRecord = {
      kind: "run",
      id: "run",
      author_id: "gm",
      archived: false,
      revision: 1,
      title: "secret",
      body: JSON.stringify({
        publicTitle: "River crossing",
        source: "hidden",
        finished: true,
        finishedRevision: 9,
        rounds: 3,
        awards: { secret: 3 },
      }),
    };
    const recap = recapDraft(run);
    expect(recap.archived).toBe(true);
    expect(recap.title).toBe("River crossing");
    expect(recap.id).toBe(recapDraft(run).id);
    expect(JSON.stringify(recap)).not.toMatch(/hidden|secret/);
    expect(() => recapDraft({ ...run, body: '{"finished":false}' })).toThrow(
      /Finish/,
    );
  });
});
