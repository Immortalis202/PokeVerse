import { useEffect, useRef, useState } from "react";
import type { Campaign } from "./bindings/Campaign";
import type { CharacterHistoryEntry } from "./bindings/CharacterHistoryEntry";
import type { Catalog } from "./catalog";
import { errorOf } from "./api";
import { summarizeChange } from "./history";
import { sheetValues } from "./sheets";

export type HistoryPage = { entries: CharacterHistoryEntry[]; more: boolean };

/** The history of the open campaign's characters: yours, or every
 * character for the GM. Entries come page by page from the server. */
export default function CharacterHistory({
  campaign,
  playerId,
  catalog,
  connected,
  load,
  onlySheetId,
}: {
  campaign: Campaign;
  playerId: string;
  catalog: Catalog;
  connected: boolean;
  onlySheetId?: string;
  load: (sheetId: string, before: number | null) => Promise<HistoryPage>;
}) {
  const gm = campaign.gm_id === playerId;
  const characters = sheetValues(campaign.sheets)
    .filter(
      (s) =>
        (!onlySheetId || onlySheetId === s.id) &&
        s.owner_id !== "campaign:opponent" &&
        (gm || s.owner_id === playerId),
    )
    .sort((a, b) =>
      a.kind === b.kind
        ? a.name.localeCompare(b.name)
        : a.kind === "trainer"
          ? -1
          : 1,
    );
  const [sheetId, setSheetId] = useState(characters[0]?.id ?? "");
  const [entries, setEntries] = useState<CharacterHistoryEntry[]>([]);
  const [more, setMore] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  // A reply for a character no longer selected is ignored.
  const selected = useRef(sheetId);
  selected.current = sheetId;
  const page = async (before: number | null) => {
    const asked = sheetId;
    setBusy(true);
    setError("");
    try {
      const next = await load(asked, before);
      if (selected.current !== asked) return;
      setEntries((known) =>
        before === null ? next.entries : [...known, ...next.entries],
      );
      setMore(next.more);
    } catch (e) {
      setError(errorOf(e).message);
    } finally {
      setBusy(false);
    }
  };
  useEffect(() => {
    setEntries([]);
    setMore(false);
    if (sheetId && connected) void page(null);
  }, [sheetId, connected]);
  const who = (actor: string) =>
    actor === playerId
      ? "You"
      : actor === campaign.gm_id
        ? "GM"
        : "Another player";
  return (
    <div className="panel">
      {!characters.length ? (
        <p className="muted">No characters of yours in this campaign yet.</p>
      ) : (
        <label>
          Character
          <select value={sheetId} onChange={(e) => setSheetId(e.target.value)}>
            {characters.map((s) => (
              <option key={s.id} value={s.id}>
                {s.name} · {s.kind === "pokemon" ? "Pokémon" : "trainer"}
              </option>
            ))}
          </select>
        </label>
      )}
      {!connected && (
        <p className="notice">Reconnect to the campaign to read its history.</p>
      )}
      {error && (
        <p className="error" role="alert">
          {error}
        </p>
      )}
      {entries.map(({ cursor, actor_id, at, entry }) => (
        <div className="list-row" key={cursor}>
          <div>
            <strong>{entry.description}</strong>
            <ul className="history-changes">
              {summarizeChange(entry.before, entry.after, catalog).map(
                (line) => (
                  <li key={line}>{line}</li>
                ),
              )}
            </ul>
            <small>
              {who(actor_id)} · {new Date(at * 1000).toLocaleString()} ·
              revision {entry.revision}
            </small>
          </div>
          <span className="pill">{entry.after.rank}</span>
        </div>
      ))}
      {connected && sheetId && !busy && !entries.length && !error && (
        <p className="muted">Nothing recorded for this character yet.</p>
      )}
      {more && (
        <button
          disabled={busy || !connected}
          onClick={() => page(entries[entries.length - 1]?.cursor ?? null)}
        >
          Load more
        </button>
      )}
    </div>
  );
}
