import { describe, expect, it } from "vitest";
import { readHandout, writeHandout } from "./handoutImages";

describe("handout encoding", () => {
  it("preserves legacy text and round trips an image", () => {
    expect(readHandout("old handout")).toEqual({ text: "old handout" });
    const handout = { text: "map", image: "data:image/jpeg;base64,YWJj" };
    expect(readHandout(writeHandout(handout))).toEqual(handout);
    expect(writeHandout({ text: "text" })).toBe("text");
  });
  it("does not render untrusted image URLs", () => {
    expect(
      readHandout(
        JSON.stringify({
          type: "image-handout-v1",
          text: "x",
          image: "https://example.com/a",
        }),
      ).image,
    ).toBeUndefined();
  });
});
