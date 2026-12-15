import type { Sheet } from "./bindings/Sheet";
export function copyPreparedSheets(sheets: Sheet[], owner: string): Sheet[] {
  const ids = new Map(sheets.map((s) => [s.id, crypto.randomUUID()]));
  return sheets.map((s) => {
    const id = ids.get(s.id)!;
    const copyItems = (items: Sheet["held_items"]) =>
      items?.map((item) => ({
        ...item,
        id: crypto.randomUUID(),
        origin_sheet_id: id,
      }));
    return {
      ...s,
      id,
      owner_id: owner,
      revision: 0,
      notes: "",
      trainer_bio: undefined,
      xp: 0,
      workflow: s.workflow
        ? { ...s.workflow, training_points: 0, legacy_xp: 0, ledger: [] }
        : null,
      trainer_id: s.trainer_id ? (ids.get(s.trainer_id) ?? null) : null,
      held_items: copyItems(s.held_items),
      stored_items: copyItems(s.stored_items),
    };
  });
}
