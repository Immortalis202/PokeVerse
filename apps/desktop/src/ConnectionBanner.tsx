import { useEffect, useState } from "react";
import { RefreshCw, WifiOff } from "lucide-react";
import type { RoomStatus } from "./bindings/RoomStatus";
import { lastUpdated, offlineNotice } from "./offline";
import { withdrawnNotice } from "./ServerAccess";

/** The open campaign's connection, as the client last reported it; `null`
 * when no campaign is connected (none open, or one viewed offline). */
export type Connection = RoomStatus | null;

const PARTS: Record<string, string> = {
  protocol: "protocol",
  catalog: "catalog",
  engine: "rules engine",
};

/** "a, b and c" */
function list(items: string[]) {
  return items.length < 2
    ? items.join("")
    : `${items.slice(0, -1).join(", ")} and ${items[items.length - 1]}`;
}

/** The toolbar's short connection label for an open campaign. */
export function connectionLabel(
  connection: Connection,
  offlineView: boolean,
): string {
  if (offlineView) return "Offline · read-only";
  switch (connection?.state) {
    case "connecting":
      return "Connecting…";
    case "connected":
      return "Connected";
    case "reconnecting":
      return "Reconnecting…";
    case "withdrawn":
      return connection.code === "revoked" ? "Signed out" : "Removed";
    case "incompatible":
      return "Update needed";
    default:
      return "Server unavailable";
  }
}

/** The notice for an open campaign that is not connected, or `null`
 * while it is. `now` is in Unix milliseconds. */
export function connectionNotice(
  connection: Connection,
  offlineView: boolean,
  view: { revision: number; updated: number | undefined; now: number },
): string | null {
  if (offlineView) return offlineNotice(view.updated);
  const showing = `Read-only, showing revision ${view.revision}, ${lastUpdated(view.updated)}.`;
  switch (connection?.state) {
    case "connected":
      return null;
    case "connecting":
      return "Connecting to the server…";
    case "reconnecting": {
      const wait = Math.ceil((connection.retry_at - view.now) / 1000);
      const next = wait > 0 ? `next try in ${wait} s` : "trying now…";
      return `Server unavailable; battle paused. Reconnecting (attempt ${connection.attempt}, ${next}). ${showing}`;
    }
    case "withdrawn":
      return withdrawnNotice(connection.code) ?? connection.message;
    case "incompatible": {
      const parts = connection.differs.map((d) => PARTS[d] ?? d);
      const what = parts.length
        ? `use a different ${list(parts)}`
        : "run different versions";
      return `This app and the server ${what}, so it cannot reconnect. Update PokeVerse; if you already have the latest version, the server needs updating. ${showing}`;
    }
    default:
      return `Server unavailable. ${showing}`;
  }
}

/** The connection notice above every page, with what can be done about it:
 * "Try now" while reconnecting or stopped by an incompatible server, and
 * leaving a campaign whose access ended. */
export default function ConnectionBanner({
  connection,
  offlineView,
  revision,
  updated,
  busy,
  live,
  onRetry,
  onLeave,
}: {
  connection: Connection;
  offlineView: boolean;
  revision: number;
  updated: number | undefined;
  busy: boolean;
  /** Announce changes (during battles). */
  live?: boolean;
  onRetry: () => void;
  onLeave: () => void;
}) {
  const [now, setNow] = useState(Date.now);
  const counting = !offlineView && connection?.state === "reconnecting";
  useEffect(() => {
    if (!counting) return;
    setNow(Date.now());
    const timer = setInterval(() => setNow(Date.now()), 1000);
    return () => clearInterval(timer);
  }, [counting, connection]);
  const text = connectionNotice(connection, offlineView, {
    revision,
    updated,
    now,
  });
  if (text === null) return null;
  const state = offlineView ? null : connection?.state;
  return (
    <div className="notice" role={live ? "status" : undefined}>
      <WifiOff size={16} />
      <span title={connection?.message || undefined}>{text}</span>
      {(state === "reconnecting" || state === "incompatible") && (
        <button disabled={busy} onClick={onRetry}>
          <RefreshCw size={14} /> Try now
        </button>
      )}
      {state === "withdrawn" && (
        <button disabled={busy} onClick={onLeave}>
          Leave room
        </button>
      )}
    </div>
  );
}
