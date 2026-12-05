/** Reviewed catalog replacements use a dedicated 2D asset in encounter views. */
export function encounterSprite(image?: string) {
  if (!image) return undefined;
  return image.startsWith("m4-a01-")
    ? `/encounter-sprites/${image}`
    : `/sprites/${image}`;
}
