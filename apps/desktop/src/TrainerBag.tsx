import { useCharacterSession } from "./characterSession";
import { useEffect, useRef, useState } from "react";
import { Backpack, ChevronRight, Search, X } from "lucide-react";
import { api, errorOf } from "./api";
import type { Sheet } from "./bindings/Sheet";
import type { Catalog, CatalogEntry } from "./catalog";
import { bagContents, changeHeldItem } from "./bag";
import ItemSprite from "./ItemSprite";
import CatalogEntryCard from "./CatalogEntryCard";
import "./TrainerBag.css";

type BagProps = { trainer: Sheet; catalog: Catalog };
function BagList({
  trainer,
  catalog,
  onChoose,
  disabled,
}: { onChoose?: (name: string) => void; disabled?: boolean } & BagProps) {
  const [query, setQuery] = useState("");
  const [selected, setSelected] = useState("");
  const contents = bagContents(trainer);
  const visible = contents.filter(([name]) =>
    name.toLowerCase().includes(query.trim().toLowerCase()),
  );
  const name = visible.find(([n]) => n === selected)?.[0] ?? visible[0]?.[0];
  const item = catalog.items.find((entry) => entry.Name === name);
  const [detail, setDetail] = useState<{
    id: string;
    data: CatalogEntry | null;
    error?: string;
  }>();
  useEffect(() => {
    if (!item) return;
    let current = true;
    api
      .catalogEntry<CatalogEntry>("items", item.AppId)
      .then((data) => {
        if (current) setDetail({ id: item.AppId, data });
      })
      .catch((e) => {
        if (current)
          setDetail({ id: item.AppId, data: null, error: errorOf(e).message });
      });
    return () => {
      current = false;
    };
  }, [item]);
  if (!contents.length) return <p className="muted">No items recorded.</p>;
  return (
    <div className="bag-layout">
      <div className="bag-pouch">
        <label className="bag-search">
          <Search size={16} />
          <input
            aria-label="Search bag"
            type="search"
            placeholder="Search bag…"
            value={query}
            onChange={(e) => setQuery(e.target.value)}
          />
        </label>
        <div className="bag-list">
          {visible.map(([key, count]) => (
            <button
              type="button"
              className="bag-row"
              key={key}
              aria-pressed={name === key}
              onClick={() => setSelected(key)}
            >
              <ItemSprite name={key} />
              <strong>{key}</strong>
              <span>× {count}</span>
              <ChevronRight size={15} />
            </button>
          ))}
          {!visible.length && <p className="muted">No matching items.</p>}
        </div>
      </div>
      {name && (
        <div className="bag-detail" aria-live="polite">
          {onChoose && (
            <button
              className="primary bag-give"
              disabled={disabled || !item}
              onClick={() => onChoose(name)}
            >
              Give {name}
            </button>
          )}
          {!item ? (
            <p>No catalog details available for {name}.</p>
          ) : detail?.id !== item.AppId ? (
            <p>Loading {name}…</p>
          ) : detail.data ? (
            <CatalogEntryCard kind="items" entry={detail.data} />
          ) : (
            <p>{detail.error ?? "Item details unavailable."}</p>
          )}
        </div>
      )}
    </div>
  );
}

export default function TrainerBag({
  trainer,
  catalog,
  onEdit,
}: BagProps & { onEdit: () => void }) {
  return (
    <section className="panel trainer-bag">
      <div className="section-head">
        <h3>Bag</h3>
        <button onClick={onEdit}>Manage inventory</button>
      </div>
      <BagList trainer={trainer} catalog={catalog} />
    </section>
  );
}

export function HeldItemPicker({
  trainer,
  catalog,
  sheet,
  onSaved,
}: BagProps & {
  sheet: Sheet;
  onSaved: (sheet: Sheet, trainer: Sheet) => Promise<void>;
}) {
  const dialog = useRef<HTMLDialogElement>(null);
  const { send, readOnly } = useCharacterSession();
  const [open, setOpen] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const held = sheet.held_items ?? [];
  const canAdd = held.length < (sheet.ability === "Gluttony" ? 3 : 1);
  const [slot, setSlot] = useState("");
  const take = held.find((unit) => unit.id === slot);
  async function transfer(give: string | null, remove: string | null) {
    if (busy || readOnly) return;
    setBusy(true);
    setError("");
    try {
      const result = await changeHeldItem(
        trainer,
        sheet,
        catalog,
        give,
        remove,
        send,
      );
      await onSaved(result.pokemon, result.trainer);
      dialog.current?.close();
    } catch (e) {
      setError(errorOf(e).message);
    } finally {
      setBusy(false);
    }
  }
  return (
    <>
      <button
        className="held-trigger"
        disabled={readOnly || trainer.archived || sheet.archived}
        aria-haspopup="dialog"
        aria-label="Manage held items"
        onClick={() => {
          setSlot(canAdd ? "" : held[0].id);
          setError("");
          setOpen(true);
          dialog.current?.showModal();
        }}
      >
        {held.length ? (
          <>
            {held.map((unit) => (
              <ItemSprite key={unit.id} name={unit.name} />
            ))}
            {held.map((unit) => unit.name).join(", ")}
          </>
        ) : (
          <>
            <Backpack size={16} />
            Give item
          </>
        )}
        <ChevronRight size={14} />
      </button>
      <dialog
        className="bag-dialog"
        ref={dialog}
        aria-label="Manage held items"
        onClose={() => setOpen(false)}
        onCancel={(e) => {
          if (busy) e.preventDefault();
        }}
      >
        {open && (
          <>
            <div className="section-head">
              <h2>Give an item to {sheet.name}</h2>
              <button
                disabled={busy || readOnly}
                aria-label="Close bag"
                onClick={() => dialog.current?.close()}
              >
                <X size={17} />
              </button>
            </div>
            {held.map((unit) => (
              <div className="bag-held" key={unit.id}>
                <ItemSprite name={unit.name} />
                <span>
                  Holding <strong>{unit.name}</strong>
                </span>
                <button
                  disabled={busy || readOnly}
                  onClick={() => transfer(null, unit.id)}
                >
                  Return to bag
                </button>
              </div>
            ))}
            {held.length > 0 && sheet.ability === "Gluttony" && (
              <label>
                Item slot
                <select
                  value={slot}
                  onChange={(e) => setSlot(e.target.value)}
                  disabled={busy || readOnly}
                >
                  {canAdd && <option value="">Add another berry</option>}
                  {held.map((u) => (
                    <option key={u.id} value={u.id}>
                      Replace {u.name}
                    </option>
                  ))}
                </select>
              </label>
            )}
            {take && (
              <p className="muted">
                Giving a new item returns {take.name} to {trainer.name}’s bag.
              </p>
            )}
            {error && <p role="alert">{error}</p>}
            <BagList
              trainer={trainer}
              catalog={catalog}
              disabled={busy || readOnly}
              onChoose={(name) => transfer(name, take?.id ?? null)}
            />
          </>
        )}
      </dialog>
    </>
  );
}
