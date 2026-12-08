import { useEffect, useRef, useState } from "react";
import { ImagePlus, UserRound, X } from "lucide-react";
import "./TrainerPortrait.css";

type Portrait = { image: Blob; crop: boolean; x: number; y: number };
function accessPortrait<T>(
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
function useImageUrl(blob?: Blob) {
  const [url, setUrl] = useState("");
  useEffect(() => {
    const next = blob ? URL.createObjectURL(blob) : "";
    setUrl(next);
    return () => {
      if (next) URL.revokeObjectURL(next);
    };
  }, [blob]);
  return url;
}

export default function TrainerPortrait({
  trainerId,
  name,
}: {
  trainerId: string;
  name: string;
}) {
  const [saved, setSaved] = useState<Portrait>();
  const [draft, setDraft] = useState<Portrait>();
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const [loading, setLoading] = useState(true);
  const dialog = useRef<HTMLDialogElement>(null);
  const fileInput = useRef<HTMLInputElement>(null);
  const savedUrl = useImageUrl(saved?.image);
  const draftUrl = useImageUrl(draft?.image);
  useEffect(() => {
    let active = true;
    accessPortrait("readonly", (s) => s.get(trainerId))
      .then((value) => {
        if (active) setSaved(value);
      })
      .catch(() => {
        if (active) setError("Could not load the portrait on this device.");
      })
      .finally(() => {
        if (active) setLoading(false);
      });
    return () => {
      active = false;
    };
  }, [trainerId]);
  function picture(value: Portrait | undefined, url: string) {
    return value && url ? (
      <img
        src={url}
        alt={name + "’s portrait"}
        style={{
          objectFit: value.crop ? "cover" : "contain",
          objectPosition: value.x + "% " + value.y + "%",
        }}
      />
    ) : (
      <UserRound aria-hidden="true" size={40} />
    );
  }
  async function choose(file?: File) {
    if (!file) return;
    if (!["image/jpeg", "image/png", "image/webp"].includes(file.type)) {
      setError("Choose a JPEG, PNG or WebP image.");
      return;
    }
    setBusy(true);
    setError("");
    const url = URL.createObjectURL(file);
    try {
      const image = new Image();
      image.src = url;
      await image.decode();
      setDraft({ image: file, crop: false, x: 50, y: 50 });
    } catch {
      setError("This image could not be opened.");
    } finally {
      URL.revokeObjectURL(url);
      setBusy(false);
    }
  }
  async function save() {
    setBusy(true);
    try {
      if (draft)
        await accessPortrait("readwrite", (s) => s.put(draft, trainerId));
      else await accessPortrait("readwrite", (s) => s.delete(trainerId));
      setSaved(draft);
      dialog.current?.close();
    } catch {
      setError(
        "Could not save this portrait. Check available storage or try a smaller image.",
      );
    } finally {
      setBusy(false);
    }
  }
  return (
    <div className="trainer-portrait-control">
      <button
        className="trainer-portrait-card"
        disabled={loading}
        onClick={() => {
          setDraft(saved);
          dialog.current?.showModal();
        }}
      >
        {picture(saved, savedUrl)}
        <span>
          <ImagePlus size={14} />
          {saved ? "Change portrait" : "Add portrait"}
        </span>
      </button>
      <dialog
        ref={dialog}
        className="trainer-portrait-dialog"
        aria-label="Trainer portrait"
        onCancel={(e) => {
          if (busy) e.preventDefault();
        }}
        onClose={() => {
          setDraft(undefined);
          setError("");
        }}
      >
        <header>
          <h2>Trainer portrait</h2>
          <button
            disabled={busy}
            aria-label="Close portrait editor"
            onClick={() => dialog.current?.close()}
          >
            <X size={16} />
          </button>
        </header>
        <div className="trainer-portrait-preview">
          {picture(draft, draftUrl)}
        </div>
        <p>Saved on this device for {name}.</p>
        <input
          hidden
          ref={fileInput}
          type="file"
          accept="image/jpeg,image/png,image/webp"
          onChange={(e) => {
            const file = e.target.files?.[0];
            e.target.value = "";
            void choose(file);
          }}
        />
        <div className="trainer-portrait-actions">
          <button disabled={busy} onClick={() => fileInput.current?.click()}>
            Choose image
          </button>
          {draft && (
            <button disabled={busy} onClick={() => setDraft(undefined)}>
              Remove
            </button>
          )}
        </div>
        {draft && (
          <>
            <label>
              Framing
              <select
                value={draft.crop ? "crop" : "fit"}
                onChange={(e) =>
                  setDraft({
                    ...draft,
                    crop: e.target.value === "crop",
                    x: 50,
                    y: 50,
                  })
                }
              >
                <option value="fit">Fit whole image</option>
                <option value="crop">Crop to frame</option>
              </select>
            </label>
            {draft.crop &&
              (["x", "y"] as const).map((axis) => (
                <label key={axis}>
                  {axis === "x" ? "Horizontal position" : "Vertical position"}
                  <input
                    type="range"
                    min="0"
                    max="100"
                    value={draft[axis]}
                    onChange={(e) =>
                      setDraft({ ...draft, [axis]: Number(e.target.value) })
                    }
                  />
                </label>
              ))}
          </>
        )}
        {error && <p role="alert">{error}</p>}
        <button
          className="primary"
          disabled={busy || (!draft && !saved)}
          onClick={() => void save()}
        >
          Save portrait
        </button>
      </dialog>
    </div>
  );
}
