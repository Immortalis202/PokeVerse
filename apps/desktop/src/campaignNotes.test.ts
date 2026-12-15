import { describe, expect, it } from "vitest";
import { readNote, writeNote } from "./campaignNotes";
describe("private note metadata", () => {
  it("preserves plain text notes and round-trips metadata", () => {
    expect(readNote("old note")).toEqual({
      text: "old note",
      pinned: false,
      tags: "",
      session: "",
    });
    const note = {
      text: "private text",
      pinned: true,
      tags: "ranger",
      session: "1",
    };
    expect(readNote(writeNote(note))).toEqual(note);
    expect(readNote('{"text":"unrecognized"}').text).toBe(
      '{"text":"unrecognized"}',
    );
  });
});
