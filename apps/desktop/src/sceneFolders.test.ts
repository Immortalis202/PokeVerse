import { describe, expect, it } from "vitest";
import {
  cleanSceneFolders,
  folderNameAvailable,
  moveSceneToFolder,
  parseSceneFolders,
  readSceneFolders,
  removeSceneFolder,
  sceneFoldersKey,
} from "./sceneFolders";

describe("local scene folders", () => {
  const state = {
    folders: [
      { id: "f1", name: "City", collapsed: false },
      { id: "f2", name: "Forest", collapsed: true },
    ],
    assignments: { s1: "f1", s2: "f2" },
  };
  it("moves and unfiles scenes and deleting a folder preserves other assignments", () => {
    expect(moveSceneToFolder(state, "s1", "f2").assignments.s1).toBe("f2");
    expect(moveSceneToFolder(state, "s1", "").assignments).toEqual({
      s2: "f2",
    });
    expect(removeSceneFolder(state, "f1")).toEqual({
      folders: [state.folders[1]],
      assignments: { s2: "f2" },
    });
    expect(cleanSceneFolders(state, new Set(["s1"])).assignments).toEqual({
      s1: "f1",
    });
  });
  it("isolates storage by campaign and GM and handles unavailable or corrupt storage", () => {
    expect(sceneFoldersKey("one", "gm")).not.toBe(sceneFoldersKey("two", "gm"));
    expect(sceneFoldersKey("one", "gm")).not.toBe(
      sceneFoldersKey("one", "other"),
    );
    expect(
      readSceneFolders(
        {
          getItem: () => {
            throw new Error("denied");
          },
        },
        "key",
      ),
    ).toEqual({ folders: [], assignments: {} });
    expect(parseSceneFolders("{broken")).toEqual({
      folders: [],
      assignments: {},
    });
    expect(
      parseSceneFolders(
        JSON.stringify({
          folders: state.folders,
          assignments: { s1: "f1", s2: "missing" },
        }),
      ).assignments,
    ).toEqual({ s1: "f1" });
  });
  it("reserves unique names and retains folders beyond 100 when loading", () => {
    expect(folderNameAvailable(" CITY ", state.folders)).toBe(false);
    expect(folderNameAvailable("unfiled", state.folders)).toBe(false);
    expect(folderNameAvailable("city", state.folders, "f1")).toBe(true);
    const folders = Array.from({ length: 105 }, (_, i) => ({
      id: String(i),
      name: "City",
      collapsed: false,
    }));
    const result = parseSceneFolders(
      JSON.stringify({ folders, assignments: { s1: "104" } }),
    );
    expect(result.folders).toHaveLength(105);
    expect(new Set(result.folders.map((folder) => folder.name)).size).toBe(105);
    expect(result.assignments.s1).toBe("104");
  });
});
