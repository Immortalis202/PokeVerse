import { describe, expect, it } from "vitest";
import { readDirectedNote, writeDirectedNote } from "./directedNote";

describe("directed note body", () => {
  it("round trips the recipient and text in the versioned format", () => {
    const note = {
      version: 1 as const,
      recipient_id: "player-1",
      text: "A private clue",
    };
    expect(JSON.parse(writeDirectedNote(note))).toEqual(note);
    expect(readDirectedNote(writeDirectedNote(note))).toEqual(note);
  });
  it("does not interpret malformed or unsupported data as a valid recipient", () => {
    expect(
      readDirectedNote(
        '{"version":2,"recipient_id":"player-1","text":"secret"}',
      ).recipient_id,
    ).toBe("");
    expect(readDirectedNote("not json").text).toBe("");
  });
});
