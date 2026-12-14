import { describe, it, expect } from "vitest";
import { lastUpdated, offlineNotice } from "./offline";

describe("offline notices", () => {
  it("say when the saved view was last updated", () => {
    expect(lastUpdated(0)).toBe("last update unknown");
    expect(lastUpdated(undefined)).toBe("last update unknown");
    const when = new Date(1_765_000_000 * 1000).toLocaleString();
    expect(lastUpdated(1_765_000_000)).toBe(`last updated ${when}`);
  });

  it("are read-only for a saved campaign opened offline", () => {
    expect(offlineNotice(0)).toBe(
      "Offline: read-only, last update unknown. Reconnect to make changes.",
    );
  });
});
