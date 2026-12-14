import type { Sheet } from "./bindings/Sheet";

// Use the full trainer roster in squad order, never the filtered view.
export function swapSquad(
  roster: readonly Sheet[],
  first: string,
  second: string,
) {
  const ordered = roster.filter((sheet) => !sheet.archived);
  const a = ordered.findIndex((sheet) => sheet.id === first);
  const b = ordered.findIndex((sheet) => sheet.id === second);
  if (a < 0 || b < 0 || a === b) return null;
  [ordered[a], ordered[b]] = [ordered[b], ordered[a]];
  return ordered;
}
