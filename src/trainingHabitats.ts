/** Canonical ordering makes a biome union independent of checkbox click order. */
export function canonicalHabitatIds(ids: readonly string[]): string[] {
  return [...new Set(ids.filter(Boolean))].sort();
}

/** Old encounters have only habitat_id; an empty legacy extension also falls back. */
export function encounterHabitatIds(encounter: {
  habitat_id: string;
  habitat_ids?: readonly string[] | null;
}): string[] {
  return canonicalHabitatIds(
    encounter.habitat_ids?.length
      ? encounter.habitat_ids
      : [encounter.habitat_id],
  );
}

export function toggleHabitatId(ids: readonly string[], id: string): string[] {
  return canonicalHabitatIds(
    ids.includes(id) ? ids.filter((entry) => entry !== id) : [...ids, id],
  );
}
