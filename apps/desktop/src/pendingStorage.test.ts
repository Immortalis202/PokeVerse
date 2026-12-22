import { describe, expect, it, vi } from "vitest";
import { readPending, writePending } from "./pendingStorage";
import type { Command } from "./bindings/Command";

function storage(): Storage {
  const data = new Map<string, string>();
  return {
    get length() {
      return data.size;
    },
    clear: () => data.clear(),
    getItem: (key) => data.get(key) ?? null,
    key: (index) => Array.from(data.keys())[index] ?? null,
    removeItem: (key) => {
      data.delete(key);
    },
    setItem: (key, value) => {
      data.set(key, value);
    },
  };
}
const command = {
  id: "original",
  expected_revision: 4,
  action: { type: "end_battle" },
} as Command;

describe("retained actions", () => {
  it("retains the original command and clears it after acknowledgement", () => {
    const store = storage();
    writePending(store, "room", command);
    expect(readPending(store, "room")).toEqual(command);
    writePending(store, "room", null);
    expect(readPending(store, "room")).toBeNull();
  });
  it("rejects malformed or corrupt records rather than silently dropping them", () => {
    const store = storage();
    for (const raw of [
      "{",
      "null",
      "{}",
      '{"id":"x","expected_revision":-1,"action":{"type":"x"}}',
    ]) {
      store.setItem("pending:room", raw);
      expect(() => readPending(store, "room")).toThrow();
      expect(store.getItem("pending:room")).toBe(raw);
    }
  });
  it("propagates denied or full storage errors", () => {
    const store = storage();
    vi.spyOn(store, "getItem").mockImplementation(() => {
      throw new Error("denied");
    });
    expect(() => readPending(store, "room")).toThrow("denied");
    vi.spyOn(store, "setItem").mockImplementation(() => {
      throw new Error("full");
    });
    expect(() => writePending(store, "room", command)).toThrow("full");
    vi.spyOn(store, "removeItem").mockImplementation(() => {
      throw new Error("denied");
    });
    expect(() => writePending(store, "room", null)).toThrow("denied");
  });
  it("does not persist prepared battles and removes old records", () => {
    const store = storage();
    const prepared = {
      ...command,
      action: { type: "start_prepared_battle" },
    } as Command;
    store.setItem("pending:room", JSON.stringify(prepared));
    expect(readPending(store, "room")).toBeNull();
    expect(store.getItem("pending:room")).toBeNull();
    writePending(store, "room", prepared);
    expect(store.getItem("pending:room")).toBeNull();
  });
});
