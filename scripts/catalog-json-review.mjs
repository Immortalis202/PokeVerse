// JSON agreement is separate from the existing manual/PDF review ledger.
// Store compared values so a later mutation cannot inherit stale agreement.
export function attachJsonReview(catalog, original) {
  for (const kind of ["species", "moves", "abilities", "items", "natures"]) {
    const sources = new Map(
      original[kind].map((entry) => [entry.AppId, entry]),
    );
    for (const entry of catalog[kind]) {
      const source = sources.get(entry.AppId);
      if (!source)
        throw new Error(`Missing JSON review identity: ${kind}/${entry.AppId}`);
      const keys = new Set([
        ...Object.keys(entry.Review?.fields ?? {}),
        ...Object.keys(source),
      ]);
      entry.JsonReview = {
        source: "supplied-v3-json",
        fields: Object.fromEntries(
          [...keys]
            .filter(
              (key) =>
                !["AppId", "_id"].includes(key) && Object.hasOwn(source, key),
            )
            .map((key) => [key, structuredClone(source[key])]),
        ),
      };
    }
  }
}
