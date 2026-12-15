export type Handout = { text: string; image?: string };

export function readHandout(body: string): Handout {
  try {
    const value: unknown = JSON.parse(body);
    if (
      typeof value === "object" &&
      value !== null &&
      "type" in value &&
      value.type === "image-handout-v1" &&
      "text" in value &&
      typeof value.text === "string"
    ) {
      const image =
        "image" in value &&
        typeof value.image === "string" &&
        /^data:image\/jpeg;base64,[A-Za-z0-9+/=]+$/.test(value.image) &&
        value.image.length <= 160000
          ? value.image
          : undefined;
      return { text: value.text, image };
    }
  } catch {
    /* Legacy handouts are plain text. */
  }
  return { text: body };
}

export function writeHandout(value: Handout): string {
  return value.image
    ? JSON.stringify({ type: "image-handout-v1", ...value })
    : value.text;
}

export async function convertHandoutImage(file: File): Promise<string> {
  if (
    !file.type.startsWith("image/") ||
    file.type === "image/svg+xml" ||
    file.size > 10 * 1024 * 1024
  )
    throw new Error("Choose a raster image smaller than 10 MB.");
  const bitmap = await createImageBitmap(file);
  try {
    const scale = Math.min(1, 640 / Math.max(bitmap.width, bitmap.height));
    const canvas = document.createElement("canvas");
    canvas.width = Math.max(1, Math.round(bitmap.width * scale));
    canvas.height = Math.max(1, Math.round(bitmap.height * scale));
    const context = canvas.getContext("2d");
    if (!context) throw new Error("Image conversion is unavailable.");
    context.fillStyle = "white";
    context.fillRect(0, 0, canvas.width, canvas.height);
    context.drawImage(bitmap, 0, 0, canvas.width, canvas.height);
    for (const quality of [0.8, 0.6, 0.4, 0.2]) {
      const result = canvas.toDataURL("image/jpeg", quality);
      if (
        result.startsWith("data:image/jpeg;base64,") &&
        result.length <= 160000
      )
        return result;
    }
    throw new Error(
      "This image is too detailed to fit. Choose a simpler image.",
    );
  } finally {
    bitmap.close();
  }
}
