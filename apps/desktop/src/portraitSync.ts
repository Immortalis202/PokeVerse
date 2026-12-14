import { call } from "./api";
import type { PortraitRef } from "./bindings/PortraitRef";
import type { Action } from "./bindings/Action";
export type Portrait = { image: Blob; crop: boolean; x: number; y: number };
export function accessPortrait<T>(
  mode: IDBTransactionMode,
  action: (store: IDBObjectStore) => IDBRequest<T>,
): Promise<T> {
  return new Promise((resolve, reject) => {
    const opening = indexedDB.open("pokeverse-trainer-portraits", 1);
    opening.onupgradeneeded = () =>
      opening.result.createObjectStore("portraits");
    opening.onerror = () => reject(opening.error);
    opening.onsuccess = () => {
      const db = opening.result;
      const transaction = db.transaction("portraits", mode);
      const request = action(transaction.objectStore("portraits"));
      transaction.oncomplete = () => {
        db.close();
        resolve(request.result);
      };
      transaction.onabort = () => {
        db.close();
        reject(transaction.error);
      };
    };
  });
}

export function localPortrait(id: string) {
  return accessPortrait<Portrait | undefined>("readonly", (s) => s.get(id));
}

// Send only downsampled RGBA pixels. The server validates exact byte length,
// and never has to parse user-provided files or distribute image metadata.
export async function uploadPortrait(
  trainer_id: string,
  previous_version: number,
  value?: Portrait,
): Promise<Action> {
  const action = {
    type: "set_portrait" as const,
    trainer_id,
    previous_version,
    width: 0,
    height: 0,
    crop: false,
    x: 50,
    y: 50,
    rgba: "",
  };
  if (!value) return action;
  const bitmap = await createImageBitmap(value.image);
  try {
    const scale = Math.min(
      1,
      1024 / Math.max(bitmap.width, bitmap.height),
      Math.sqrt(80000 / (bitmap.width * bitmap.height)),
    );
    const canvas = document.createElement("canvas");
    const width = (canvas.width = Math.max(
      1,
      Math.floor(bitmap.width * scale),
    ));
    const height = (canvas.height = Math.max(
      1,
      Math.floor(bitmap.height * scale),
    ));
    const ctx = canvas.getContext("2d")!;
    ctx.drawImage(bitmap, 0, 0, width, height);
    const data = ctx.getImageData(0, 0, width, height).data;
    let binary = "";
    for (let i = 0; i < data.length; i += 8192)
      binary += String.fromCharCode(...data.subarray(i, i + 8192));
    return {
      ...action,
      width,
      height,
      crop: value.crop,
      x: value.x,
      y: value.y,
      rgba: btoa(binary),
    };
  } finally {
    bitmap.close();
  }
}
export async function remotePortrait(
  trainerId: string,
  ref?: PortraitRef,
): Promise<Portrait | undefined> {
  if (!ref?.width) return undefined;
  const bytes = atob(
    await call<string>("trainer_portrait", { trainerId, version: ref.version }),
  );
  if (bytes.length !== ref.width * ref.height * 4 || bytes.length > 320000)
    throw Error("Invalid portrait");
  const canvas = document.createElement("canvas");
  canvas.width = ref.width;
  canvas.height = ref.height;
  const ctx = canvas.getContext("2d")!;
  const data = ctx.createImageData(ref.width, ref.height);
  for (let i = 0; i < bytes.length; i++) data.data[i] = bytes.charCodeAt(i);
  ctx.putImageData(data, 0, 0);
  const image = await new Promise<Blob>((resolve, reject) =>
    canvas.toBlob((b) => (b ? resolve(b) : reject(Error("Image unavailable")))),
  );
  return { image, crop: ref.crop, x: ref.x, y: ref.y };
}
