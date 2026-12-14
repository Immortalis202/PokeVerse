/** When a saved campaign view was last updated, for offline notices. */
export function lastUpdated(seconds: number | undefined): string {
  return seconds
    ? `last updated ${new Date(seconds * 1000).toLocaleString()}`
    : "last update unknown";
}

/** The notice for a saved campaign opened without connecting. */
export function offlineNotice(updated: number | undefined): string {
  return `Offline: read-only, ${lastUpdated(updated)}. Reconnect to make changes.`;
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
