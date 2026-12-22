import { api } from "./api";

const MAX_MAPS = 3;
const MAX_BYTES = 160 * 1024 * 1024;
const MAX_PENDING = 4;
type Entry = {
  promise: Promise<HTMLImageElement>;
  bytes: number;
  pending: boolean;
  image?: HTMLImageElement;
};
const maps = new Map<string, Entry>();
let generation = 0;

/** Decoded maps only. Blob URLs are released as soon as the image has decoded. */
export function preloadTableMap(
  hash: string,
  priority = false,
): Promise<HTMLImageElement> {
  const found = maps.get(hash);
  if (found) {
    maps.delete(hash);
    maps.set(hash, found);
    return found.promise;
  }
  const pending = [...maps.values()].filter((entry) => entry.pending);
  if (pending.length >= MAX_PENDING) {
    if (!priority) return Promise.reject(new Error("Too many maps loading"));
    const started = generation;
    return Promise.race(
      pending.map((entry) => entry.promise.catch(() => null)),
    ).then(() => {
      if (started !== generation) throw new Error("Map loading cancelled");
      return preloadTableMap(hash, true);
    });
  }
  const entry: Entry = {
    bytes: 0,
    pending: true,
    promise: Promise.resolve(null as unknown as HTMLImageElement),
  };
  entry.promise = (async () => {
    const url = await api.tableImage(hash);
    try {
      const image = new Image();
      await new Promise<void>((resolve, reject) => {
        image.onload = () => resolve();
        image.onerror = () =>
          reject(new Error("Map image could not be decoded"));
        image.src = url;
      });
      if (image.decode) await image.decode();
      entry.bytes = image.naturalWidth * image.naturalHeight * 4;
      entry.pending = false;
      entry.image = image;
      if (maps.get(hash) === entry) {
        let total = [...maps.values()].reduce(
          (sum, item) => sum + item.bytes,
          0,
        );
        for (const [key, item] of maps) {
          if (maps.size <= MAX_MAPS && total <= MAX_BYTES) break;
          if (item.pending || key === hash) continue;
          maps.delete(key);
          total -= item.bytes;
        }
      }
      return image;
    } finally {
      URL.revokeObjectURL(url);
    }
  })().catch((error) => {
    if (maps.get(hash) === entry) maps.delete(hash);
    throw error;
  });
  maps.set(hash, entry);
  return entry.promise;
}
/** A decoded map is immediately usable for a scene switch. */
export function cachedTableMap(hash: string): HTMLImageElement | undefined {
  return maps.get(hash)?.image;
}
export function clearTableMaps() {
  generation++;
  maps.clear();
}
