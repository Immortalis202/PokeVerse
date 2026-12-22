import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import {
  cachedTableMap,
  clearTableMaps,
  preloadTableMap,
} from "./tabletopMaps";
import { api } from "./api";

vi.mock("./api", () => ({ api: { tableImage: vi.fn() } }));

class TestImage {
  onload: (() => void) | null = null;
  onerror: (() => void) | null = null;
  naturalWidth = 100;
  naturalHeight = 100;
  set src(_value: string) {
    queueMicrotask(() => this.onload?.());
  }
  decode() {
    return Promise.resolve();
  }
}
beforeEach(() => {
  vi.stubGlobal("Image", TestImage);
  vi.stubGlobal("URL", { revokeObjectURL: vi.fn() });
  vi.mocked(api.tableImage).mockReset().mockResolvedValue("blob:test");
});
afterEach(() => {
  clearTableMaps();
  vi.unstubAllGlobals();
});

describe("decoded map cache", () => {
  it("deduplicates downloads, reuses decoded images and revokes URLs", async () => {
    const [a, b] = await Promise.all([
      preloadTableMap("a"),
      preloadTableMap("a"),
    ]);
    expect(a).toBe(b);
    expect(cachedTableMap("a")).toBe(a);
    expect(cachedTableMap("missing")).toBeUndefined();
    expect(await preloadTableMap("a")).toBe(a);
    expect(api.tableImage).toHaveBeenCalledTimes(1);
    expect(URL.revokeObjectURL).toHaveBeenCalledWith("blob:test");
  });
  it("retries a failure and evicts old decoded maps", async () => {
    vi.mocked(api.tableImage).mockRejectedValueOnce(new Error("offline"));
    await expect(preloadTableMap("a")).rejects.toThrow("offline");
    for (const hash of ["a", "b", "c", "d"]) await preloadTableMap(hash);
    await preloadTableMap("a");
    expect(api.tableImage).toHaveBeenCalledTimes(6);
  });
  it("does not put an in-flight download back into a cleared cache", async () => {
    let finish!: (url: string) => void;
    vi.mocked(api.tableImage).mockImplementationOnce(
      () =>
        new Promise((resolve) => {
          finish = resolve;
        }),
    );
    const pending = preloadTableMap("a");
    clearTableMaps();
    finish("blob:old");
    await pending;
    await preloadTableMap("a");
    expect(api.tableImage).toHaveBeenCalledTimes(2);
    expect(URL.revokeObjectURL).toHaveBeenCalledWith("blob:old");
  });
  it("waits for a preload slot when the active map has priority", async () => {
    const finish: ((url: string) => void)[] = [];
    vi.mocked(api.tableImage).mockImplementation(
      () => new Promise((resolve) => finish.push(resolve)),
    );
    const pending = ["a", "b", "c", "d"].map((hash) => preloadTableMap(hash));
    const active = preloadTableMap("active", true);
    expect(api.tableImage).toHaveBeenCalledTimes(4);
    finish[0]("blob:a");
    await pending[0];
    await vi.waitFor(() => expect(api.tableImage).toHaveBeenCalledTimes(5));
    for (const resolve of finish.slice(1)) resolve("blob:rest");
    await Promise.all([...pending, active]);
  });
});
