import type { Event } from "./bindings/Event";
import type { Sheet } from "./bindings/Sheet";
import type { Catalog } from "./catalog";

/** Events read from the server before the campaign's recent window: they
 * start at position `start` and run without gaps up to the window. */
export type OlderHistory = { start: number; events: Event[] };

const key = (e: Event) => `${e.sequence}:${e.command_id}`;

/** Keeps older pages joined to the recent window as it moves: events that
 * leave the window join the older pages. If the two no longer meet (after
 * a long reconnect, say), the older pages are dropped and can be read
 * again. */
export function followWindow(
  older: OlderHistory | null,
  previous: { start: number; events: Event[] },
  next: { start: number; events: Event[] },
): OlderHistory | null {
  if (!older) return null;
  const kept = new Set(next.events.map(key));
  const left = previous.events.filter((e) => !kept.has(key(e)));
  const joined = { start: older.start, events: [...older.events, ...left] };
  return joined.start + joined.events.length === next.start ? joined : null;
}

/** Adds an older page read from the server in front of what is known. */
export function prependPage(
  older: OlderHistory | null,
  windowStart: number,
  page: { events: Event[]; first_position: number },
): OlderHistory {
  const known = older ?? { start: windowStart, events: [] };
  return {
    start: page.first_position,
    events: [...page.events, ...known.events],
  };
}

const pairs = (
  label: string,
  before: Record<string, number | undefined>,
  after: Record<string, number | undefined>,
) =>
  [...new Set([...Object.keys(before), ...Object.keys(after)])]
    .filter((k) => (before[k] ?? 0) !== (after[k] ?? 0))
    .map(
      (k) =>
        `${label ? `${label} ` : ""}${k} ${before[k] ?? 0} → ${after[k] ?? 0}`,
    );

const signed = (n: number) => (n > 0 ? `+${n}` : `−${-n}`);

/** What one entry of a character's history changed, in a few words each. */
export function summarizeChange(
  before: Sheet,
  after: Sheet,
  catalog?: Catalog,
): string[] {
  if (JSON.stringify(before) === JSON.stringify(after))
    return ["Created or joined the campaign"];
  const species = (id: string | null) =>
    catalog?.species.find((s) => s.AppId === id)?.Name ?? id ?? "none";
  const out: string[] = [];
  if (before.name !== after.name)
    out.push(`Name: ${before.name} → ${after.name}`);
  if (before.species_id !== after.species_id)
    out.push(
      `Species: ${species(before.species_id)} → ${species(after.species_id)}`,
    );
  if (before.rank !== after.rank)
    out.push(`Rank: ${before.rank} → ${after.rank}`);
  out.push(...pairs("", before.stats, after.stats));
  out.push(...pairs("", before.skills, after.skills));
  for (const move of after.moves)
    if (!before.moves.includes(move)) out.push(`Learned ${move}`);
  for (const move of before.moves)
    if (!after.moves.includes(move)) out.push(`Forgot ${move}`);
  if (before.ability !== after.ability)
    out.push(`Ability: ${before.ability || "none"} → ${after.ability}`);
  const points = (s: Sheet) => s.workflow?.training_points ?? 0;
  if (points(before) !== points(after))
    out.push(`${signed(points(after) - points(before))} TP`);
  if (before.hp !== after.hp) out.push(`HP ${before.hp} → ${after.hp}`);
  const will = (s: Sheet) => s.workflow?.will ?? 0;
  if (will(before) !== will(after))
    out.push(`Will ${will(before)} → ${will(after)}`);
  for (const c of after.conditions)
    if (!before.conditions.includes(c)) out.push(`Now ${c}`);
  for (const c of before.conditions)
    if (!after.conditions.includes(c)) out.push(`No longer ${c}`);
  const items = new Set([
    ...Object.keys(before.inventory),
    ...Object.keys(after.inventory),
  ]);
  for (const item of items) {
    const delta = (after.inventory[item] ?? 0) - (before.inventory[item] ?? 0);
    if (delta) out.push(`${item} ${signed(delta)}`);
  }
  if (before.archived !== after.archived)
    out.push(after.archived ? "Archived" : "Restored");
  if (before.notes !== after.notes) out.push("Notes edited");
  return out.length ? out : ["No visible change"];
}
