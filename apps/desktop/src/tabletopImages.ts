// Tabletop images in the interface: downloaded once per tabletop visit and
// kept in memory as blob: URLs, never saved to disk; and the GM's images
// shrunk and converted before upload (docs/VIRTUAL-TABLETOP.md).
import { useEffect, useState } from "react";
import { api } from "./api";
import { fitWithin } from "./tabletopState";

const cache = new Map<string, Promise<string>>();

/** A server image's blob: URL, downloading it on first use. */
export function tableImageUrl(hash: string): Promise<string> {
  let url = cache.get(hash);
  if (!url) {
    url = api.tableImage(hash);
    // A failed download is tried again next time.
    url.catch(() => cache.delete(hash));
    cache.set(hash, url);
  }
  return url;
}
/** Frees every downloaded image; the tabletop calls it when it closes. */
export function clearTableImages() {
  for (const url of cache.values())
    url.then(URL.revokeObjectURL, () => undefined);
  cache.clear();
}

/** A loaded image element for `src`, or null while loading or if it fails. */
export function useImageElement(src: string | null): HTMLImageElement | null {
  const [image, setImage] = useState<HTMLImageElement | null>(null);
  useEffect(() => {
    setImage(null);
    if (!src) return;
    let live = true;
    const element = new Image();
    element.onload = () => live && setImage(element);
    element.src = src;
    return () => {
      live = false;
    };
  }, [src]);
  return image;
}
/** The blob: URL of a server image, or null while it downloads. */
export function useTableImage(hash: string | null): string | null {
  const [url, setUrl] = useState<string | null>(null);
  useEffect(() => {
    setUrl(null);
    if (!hash) return;
    let live = true;
    tableImageUrl(hash).then(
      (value) => live && setUrl(value),
      () => undefined,
    );
    return () => {
      live = false;
    };
  }, [hash]);
  return url;
}

/** WebP quality for converted images: high enough that maps look unchanged. */
const QUALITY = 0.88;

/**
 * The bytes to upload for an image the GM picked. Unless `original` is
 * asked for, the image is shrunk to at most 6144 px per side and converted
 * to WebP, keeping transparency; the original goes instead when it is
 * already small enough and the conversion would not be smaller. The
 * server checks the result again.
 */
export async function prepareImage(
  file: File,
  original: boolean,
): Promise<Uint8Array> {
  const bytes = new Uint8Array(await file.arrayBuffer());
  if (original) return bytes;
  const bitmap = await createImageBitmap(file);
  const size = fitWithin(bitmap.width, bitmap.height);
  const shrunk = size.width !== bitmap.width || size.height !== bitmap.height;
  const canvas = document.createElement("canvas");
  canvas.width = size.width;
  canvas.height = size.height;
  canvas.getContext("2d")?.drawImage(bitmap, 0, 0, size.width, size.height);
  bitmap.close();
  const converted = await new Promise<Blob | null>((resolve) =>
    canvas.toBlob(resolve, "image/webp", QUALITY),
  );
  // Engines without a WebP encoder hand back PNG: worth it only when the
  // image had to shrink.
  const usable =
    converted && (converted.type === "image/webp" || shrunk) ? converted : null;
  if (!usable) return bytes;
  if (!shrunk && usable.size >= bytes.length) return bytes;
  return new Uint8Array(await usable.arrayBuffer());
}
