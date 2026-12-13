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
