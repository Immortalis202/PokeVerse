import { useEffect, useState } from "react";
import { api, errorOf } from "./api";
import type { ImageUsage } from "./bindings/ImageUsage";

function bytes(n: number) {
  if (n < 1024) return n + " B";
  if (n < 1048576) return (n / 1024).toFixed(1) + " KiB";
  return (n / 1048576).toFixed(1) + " MiB";
}

// Fetch only the requested preview. Unused maps may be large.
function Preview({ hash }: { hash: string }) {
  const [url, setUrl] = useState("");
  useEffect(() => {
    let active = true;
    let blob = "";
    api.tableImage(hash).then(
      (src) => {
        if (!active) return URL.revokeObjectURL(src);
        blob = src;
        setUrl(src);
      },
      () => active && setUrl("error"),
    );
    return () => {
      active = false;
      if (blob) URL.revokeObjectURL(blob);
    };
  }, [hash]);
  if (!url || url === "error")
    return <p>{url ? "Preview unavailable" : "Loading…"}</p>;
  return <img src={url} alt="Unused upload" />;
}

export default function TableImageStorage({
  campaignId,
  disabled,
}: {
  campaignId: string;
  disabled: boolean;
}) {
  const [open, setOpen] = useState(false);
  return (
    <details
      className="tabletop-disclosure"
      onToggle={(e) => setOpen(e.currentTarget.open)}
    >
      <summary>Image storage</summary>
      {open &&
        (disabled ? (
          <p>Reconnect to manage images.</p>
        ) : (
          <Storage key={campaignId} campaignId={campaignId} />
        ))}
    </details>
  );
}

function Storage({ campaignId }: { campaignId: string }) {
  const [usage, setUsage] = useState<ImageUsage>();
  const [selected, setSelected] = useState<string[]>([]);
  const [preview, setPreview] = useState("");
  const [confirm, setConfirm] = useState(false);
  const [busy, setBusy] = useState(true);
  const [notice, setNotice] = useState("");
  const [error, setError] = useState("");
  const [refresh, setRefresh] = useState(0);
  useEffect(() => {
    let active = true;
    api
      .tableImageUsage()
      .then(
        (data) => {
          if (active) setUsage(data);
        },
        (e) => active && setError(errorOf(e).message),
      )
      .finally(() => {
        if (active) setBusy(false);
      });
    return () => {
      active = false;
    };
  }, [refresh]);

  function reload() {
    setBusy(true);
    setUsage(undefined);
    setPreview("");
    setSelected([]);
    setConfirm(false);
    setError("");
    setRefresh((n) => n + 1);
  }
  async function remove() {
    setBusy(true);
    try {
      const result = await api.tableCleanupImages(campaignId, selected);
      const skipped = selected.length - result.removed.length;
      setNotice(
        `Removed ${result.removed.length}. Freed ${bytes(result.reclaimed_bytes)} of campaign space.` +
          (skipped ? ` Skipped ${skipped} no longer eligible.` : ""),
      );
      reload();
    } catch (e) {
      setError(errorOf(e).message);
      setConfirm(false);
      setBusy(false);
    }
  }
  const unused = usage?.unused ?? [];
  const chosen = new Set(selected);
  const total = unused.reduce(
    (sum, i) => sum + (chosen.has(i.hash) ? i.size : 0),
    0,
  );
  return (
    <div className="table-storage" aria-busy={busy}>
      {notice && <p role="status">{notice}</p>}
      {error && <p role="alert">{error}</p>}
      {usage && (
        <>
          <strong>
            {bytes(usage.used_bytes)} of {bytes(usage.limit_bytes)} used
          </strong>
          <progress
            aria-label="Campaign image storage"
            value={usage.used_bytes}
            max={usage.limit_bytes || 1}
          />
          <span>
            {unused.length} unused · {bytes(usage.reclaimable_bytes)} available
            to free
          </span>
          <p className="tabletop-hint">
            Images in scenes or token undo history are protected. New uploads
            are protected for 60 seconds.
          </p>
          {unused.length > 0 && (
            <>
              <div className="table-storage-list">
                {unused.map((i) => (
                  <div key={i.hash}>
                    <div className="table-storage-row">
                      <label className="tabletop-check" title={i.hash}>
                        <input
                          type="checkbox"
                          disabled={busy || confirm}
                          checked={chosen.has(i.hash)}
                          onChange={(e) =>
                            setSelected(
                              e.target.checked
                                ? [...selected, i.hash]
                                : selected.filter((h) => h !== i.hash),
                            )
                          }
                        />
                        <span>
                          {i.width} × {i.height} ·{" "}
                          {i.format.slice(6).toUpperCase()}
                          <br />
                          {bytes(i.size)} · {i.hash.slice(0, 8)}
                        </span>
                      </label>
                      <button
                        aria-expanded={preview === i.hash}
                        onClick={() =>
                          setPreview(preview === i.hash ? "" : i.hash)
                        }
                      >
                        {preview === i.hash ? "Hide" : "Preview"}
                      </button>
                    </div>
                    {preview === i.hash && <Preview hash={i.hash} />}
                  </div>
                ))}
              </div>
              {confirm ? (
                <>
                  <strong>
                    Remove {selected.length} from this campaign ({bytes(total)}
                    )? This cannot be undone.
                  </strong>
                  <button disabled={busy} onClick={remove}>
                    Confirm removal
                  </button>
                  <button disabled={busy} onClick={() => setConfirm(false)}>
                    Cancel
                  </button>
                </>
              ) : (
                <>
                  <button
                    disabled={busy}
                    onClick={() =>
                      setSelected(
                        selected.length === unused.length
                          ? []
                          : unused.map((i) => i.hash),
                      )
                    }
                  >
                    {selected.length === unused.length
                      ? "Clear selection"
                      : "Select all unused"}
                  </button>
                  <button
                    disabled={busy || !selected.length}
                    onClick={() => setConfirm(true)}
                  >
                    Remove selected ({bytes(total)})
                  </button>
                </>
              )}
            </>
          )}
        </>
      )}
      {!confirm && (
        <button
          disabled={busy}
          onClick={() => {
            setNotice("");
            reload();
          }}
        >
          {busy ? "Checking storage…" : "Refresh storage"}
        </button>
      )}
    </div>
  );
}
