/** When a saved campaign view was last updated, for offline notices. */
export function lastUpdated(seconds: number | undefined): string {
  return seconds
    ? `last updated ${new Date(seconds * 1000).toLocaleString()}`
    : "last update unknown";
}

/** The notice for a campaign shown without a connection: always
 * read-only, opened on purpose or after losing the server. */
export function offlineNotice(
  offlineView: boolean,
  updated: number | undefined,
  lost: string,
): string {
  return offlineView
    ? `Offline: read-only, ${lastUpdated(updated)}. Reconnect to make changes.`
    : `${lost} Read-only until reconnected; ${lastUpdated(updated)}.`;
}

/** Drops retained commands (`pending:<campaign>`) of campaigns no longer
 * saved on this computer: their access ended or their copy was deleted. */
export function prunePending(storage: Storage, keep: Set<string>) {
  for (let i = storage.length - 1; i >= 0; i--) {
    const key = storage.key(i);
    if (key?.startsWith("pending:") && !keep.has(key.slice("pending:".length)))
      storage.removeItem(key);
  }
}
