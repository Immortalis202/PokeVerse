import { afterEach, describe, expect, it, vi } from "vitest";
import {
  diceForeground,
  readDiceAppearance,
  saveDiceAppearance,
  validDiceAppearance,
} from "./diceAppearance";
afterEach(() => vi.unstubAllGlobals());
describe("dice appearance preferences", () => {
  it("persists independently by player and supports restoring automatic color", () => {
    const values = new Map<string, string>();
    vi.stubGlobal("localStorage", {
      getItem: (key: string) => values.get(key) ?? null,
      setItem: (key: string, value: string) => values.set(key, value),
      removeItem: (key: string) => values.delete(key),
    });
    saveDiceAppearance("a", { color: "#112233", design: "classic" });
    saveDiceAppearance("b", { color: "#ff00aa", design: "classic" });
    expect(readDiceAppearance("a")).toEqual({
      color: "#112233",
      design: "classic",
    });
    expect(readDiceAppearance("b")?.color).toBe("#ff00aa");
    expect(values.get("pokeverse:dice-appearance:a")).toContain("#112233");
    saveDiceAppearance("a", null);
    expect(readDiceAppearance("a")).toBeNull();
    expect(values.has("pokeverse:dice-appearance:a")).toBe(false);
  });
  it("rejects malformed or unknown future designs and corrupt saved JSON", () => {
    expect(validDiceAppearance({ color: "red", design: "classic" })).toBe(
      false,
    );
    expect(validDiceAppearance({ color: "#123456", design: "unknown" })).toBe(
      false,
    );
    vi.stubGlobal("localStorage", { getItem: () => "broken" });
    expect(readDiceAppearance("corrupt")).toBeNull();
  });
});

it("keeps face numerals legible on dark and light custom colors", () => {
  expect(diceForeground("#ffffff")).toBe("#111111");
  expect(diceForeground("#000000")).toBe("#ffffff");
});

describe("local trainer rolls", () => {
  it("use this install's appearance even for an account's trainer", async () => {
    const values = new Map<string, string>();
    vi.stubGlobal("localStorage", {
      getItem: (key: string) => values.get(key) ?? null,
      setItem: (key: string, value: string) => values.set(key, value),
      removeItem: (key: string) => values.delete(key),
    });
    const { localRollColor } = await import("./TrainerDice");
    // Saved from Settings, under the install's own ID; the paired
    // account's ID has nothing saved.
    saveDiceAppearance("install-local", {
      color: "#123456",
      design: "classic",
    });
    expect(localRollColor("install-local")).toBe("#123456");
    expect(localRollColor("account-id")).toBe("#9184d9");
  });
});
