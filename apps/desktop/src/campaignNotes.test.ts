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
  it("round trips private links and place while rejecting invalid links", () => {
    const note = {
      text: "**secret**",
      pinned: false,
      tags: "",
      session: "",
      place: "Pass",
      links: [{ kind: "npc", id: "1", label: "Mara" }],
    };
    expect(readNote(writeNote(note))).toEqual(note);
    expect(
      readNote(
        JSON.stringify({
          version: 1,
          text: "x",
          links: [{ kind: "external", id: "1", label: "bad" }],
        }),
      ).links,
    ).toEqual([]);
  });
});
