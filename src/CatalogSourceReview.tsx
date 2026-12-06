function equal(a: unknown, b: unknown): boolean {
  if (a === b) return true;
  if (!a || !b || typeof a !== "object" || typeof b !== "object") return false;
  if (Array.isArray(a) !== Array.isArray(b)) return false;
  const left = Object.entries(a),
    right = Object.entries(b);
  return (
    left.length === right.length &&
    left.every(
      ([key, value]) =>
        Object.hasOwn(b, key) &&
        equal(value, (b as Record<string, unknown>)[key]),
    )
  );
}
export default function CatalogSourceReview({
  entry,
}: {
  entry: Record<string, unknown>;
}) {
  const review = entry.JsonReview as
    { fields?: Record<string, unknown> } | undefined;
  if (!review?.fields) return null;
  const fields = Object.keys(review.fields);
  const matched = fields.filter((key) =>
    equal(entry[key], review.fields![key]),
  );
  const changed = fields.filter((key) => !matched.includes(key));
  return (
    <details className="catalog-supporting-details">
      <summary>
        Source comparison · {matched.length} / {fields.length} fields match
        supplied JSON
      </summary>
      <p>
        Compared with the supplied Pokerole 3.0 JSON. This comparison does not
        certify a manual PDF review or battle automation.
      </p>
      <p>Matching fields: {matched.join(", ") || "None"}.</p>
      {!!changed.length && (
        <p>
          Application values differing from supplied JSON: {changed.join(", ")}.
          See the recorded corrections and review notes.
        </p>
      )}
    </details>
  );
}
