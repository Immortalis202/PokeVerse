import { describe, expect, it, vi } from "vitest";
import {
  createHabitatPageCache,
  HABITAT_PAGE_SIZE,
  habitatVirtualWindow,
  type HabitatPokemonPage,
} from "./habitatPokemonPages";
const page: HabitatPokemonPage = {
  entries: [{ AppId: "pikachu", Name: "Pikachu", Image: "pikachu.png" }],
  total: 240,
};
describe("habitat sprite browser pages", () => {
  it("coalesces requests and reuses a loaded page on reopening", async () => {
    const fetch = vi.fn(async () => page);
    const cache = createHabitatPageCache(fetch);
    const first = cache.get("catalog", "forest", 0);
    const second = cache.get("catalog", "forest", 0);
    expect(first).toBe(second);
    await first;
    await cache.get("catalog", "forest", 0);
    expect(fetch).toHaveBeenCalledTimes(1);
    expect(fetch).toHaveBeenCalledWith("forest", 0, 32, "");
    await cache.get("catalog", "forest", 0, "abra");
    await cache.get("catalog", "forest", 0, "abra");
    expect(fetch).toHaveBeenLastCalledWith("forest", 0, 32, "abra");
    expect(fetch).toHaveBeenCalledTimes(2);
  });
  it("keeps independent habitats and pages and evicts least recently used pages", async () => {
    const fetch = vi.fn(async () => page);
    const cache = createHabitatPageCache(fetch, 2);
    await cache.get("a", "forest", 0);
    await cache.get("a", "coast", 0);
    await cache.get("a", "forest", 0);
    await cache.get("a", "forest", HABITAT_PAGE_SIZE);
    await cache.get("a", "coast", 0);
    expect(fetch).toHaveBeenCalledTimes(4);
  });
  it("does not cache failed requests so Retry can fetch again", async () => {
    const fetch = vi
      .fn()
      .mockRejectedValueOnce(Error("offline"))
      .mockResolvedValue(page);
    const cache = createHabitatPageCache(fetch);
    await expect(cache.get("a", "forest", 0)).rejects.toThrow("offline");
    await expect(cache.get("a", "forest", 0)).resolves.toEqual(page);
    expect(fetch).toHaveBeenCalledTimes(2);
  });
  it("invalidates a changed catalog without stale in-flight pages overwriting it", async () => {
    let resolveOld!: (page: HabitatPokemonPage) => void;
    const old = new Promise<HabitatPokemonPage>((resolve) => {
      resolveOld = resolve;
    });
    const newer = { ...page, total: 12 };
    const fetch = vi.fn().mockReturnValueOnce(old).mockResolvedValue(newer);
    const cache = createHabitatPageCache(fetch);
    const pending = cache.get("old", "forest", 0);
    await cache.get("new", "forest", 0);
    resolveOld(page);
    await pending;
    expect(await cache.get("new", "forest", 0)).toEqual(newer);
    expect(fetch).toHaveBeenCalledTimes(2);
  });
});
describe("habitat sprite virtualization", () => {
  it("renders a bounded overscan window even for a very large habitat", () => {
    const window = habitatVirtualWindow(13600, 544, 6, 100000);
    expect(window.start).toBe(588);
    expect(window.end).toBe(636);
    expect(window.end - window.start).toBe(48);
    expect(window.height).toBe(Math.ceil(100000 / 6) * 136);
  });
  it("caps the last row and handles an empty pool", () => {
    expect(habitatVirtualWindow(0, 400, 4, 3).end).toBe(3);
    expect(habitatVirtualWindow(0, 400, 4, 0)).toMatchObject({
      start: 0,
      end: 0,
      height: 0,
    });
  });
});
