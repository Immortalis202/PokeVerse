import { describe, expect, it } from "vitest";
import {
  canonicalHabitatIds,
  encounterHabitatIds,
  toggleHabitatId,
} from "./trainingHabitats";

describe("encounter biome selection compatibility", () => {
  it("normalizes click order and duplicates without mutating the source", () => {
    const ids = ["forest", "coast", "forest"];
    expect(canonicalHabitatIds(ids)).toEqual(["coast", "forest"]);
    expect(ids).toEqual(["forest", "coast", "forest"]);
  });
  it("opens old records and empty legacy extensions as one biome", () => {
    expect(encounterHabitatIds({ habitat_id: "forest" })).toEqual(["forest"]);
    expect(
      encounterHabitatIds({ habitat_id: "forest", habitat_ids: [] }),
    ).toEqual(["forest"]);
    expect(
      encounterHabitatIds({ habitat_id: "forest", habitat_ids: null }),
    ).toEqual(["forest"]);
  });
  it("uses the complete saved selection rather than adding the legacy primary twice", () => {
    expect(
      encounterHabitatIds({
        habitat_id: "forest",
        habitat_ids: ["forest", "coast", "forest"],
      }),
    ).toEqual(["coast", "forest"]);
  });
  it("allows removal of the final biome and restores a canonical union", () => {
    expect(toggleHabitatId(["forest"], "forest")).toEqual([]);
    expect(toggleHabitatId(["forest"], "coast")).toEqual(["coast", "forest"]);
    expect(toggleHabitatId(["coast", "forest"], "coast")).toEqual(["forest"]);
  });
});
