import { isDeepStrictEqual } from "node:util";

export function compendiumDetail(db, kind, id) {
  const row = db
    .prepare("SELECT data FROM entries WHERE kind=? AND id=?")
    .get(kind, id);
  if (!row) return null;
  const entry = JSON.parse(row.data),
    references = [],
    warnings = [];
  const resolve = (kind, name, role, requirements = {}) => {
    if (!name) return;
    const matches = db
      .prepare(
        "SELECT id,summary FROM entries WHERE kind=? AND name=? ORDER BY id",
      )
      .all(kind, name);
    references.push({
      kind,
      name,
      role,
      requirements,
      id: matches.length === 1 ? matches[0].id : null,
      summary: matches.length === 1 ? JSON.parse(matches[0].summary) : null,
      issue:
        matches.length === 1
          ? null
          : matches.length
            ? "Ambiguous catalog reference"
            : "Missing catalog reference",
    });
  };
  if (kind === "species") {
    for (const [slot, role] of [
      ["Ability1", "Ordinary"],
      ["Ability2", "Ordinary"],
      ["HiddenAbility", "Hidden"],
      ["EventAbilities", "Event"],
    ]) {
      for (const name of Array.isArray(entry[slot])
        ? entry[slot]
        : [entry[slot]])
        if (typeof name === "string") resolve("abilities", name, role);
    }
    for (const m of entry.Moves ?? [])
      resolve("moves", m.Name, m.Learned ?? "Unspecified method");
    for (const e of entry.Evolutions ?? [])
      for (const [field, role] of [
        ["From", "Pre-evolution"],
        ["To", "Evolution"],
      ])
        resolve("species", e[field], role, e);
  }
  if (kind === "abilities") {
    const rows = db
      .prepare(
        `
      WITH slots(field,role) AS (VALUES ('Ability1','Ordinary'),('Ability2','Ordinary'),('HiddenAbility','Hidden'),('EventAbilities','Event'))
      SELECT e.id,e.name,e.summary,group_concat(DISTINCT slots.role) AS roles
      FROM entries e CROSS JOIN slots JOIN json_each(e.data, '$.' || slots.field) ability
      WHERE e.kind='species' AND ability.type='text' AND ability.value=?
      GROUP BY e.id
      ORDER BY CAST(json_extract(e.summary,'$.DexID') AS INTEGER),json_extract(e.summary,'$.DexID') COLLATE NOCASE,e.id
    `,
      )
      .all(entry.Name);
    for (const row of rows)
      references.push({
        kind: "species",
        id: row.id,
        name: row.name,
        summary: JSON.parse(row.summary),
        role: row.roles.split(",").join(" · "),
        requirements: {},
        issue: null,
      });
  }
  const agrees = (field) =>
    Object.hasOwn(entry.JsonReview?.fields ?? {}, field) &&
    isDeepStrictEqual(entry[field], entry.JsonReview.fields[field]);
  const groups = {
    baselines: ["Strength", "Dexterity", "Vitality", "Special", "Insight"],
    limits: [
      "MaxStrength",
      "MaxDexterity",
      "MaxVitality",
      "MaxSpecial",
      "MaxInsight",
    ],
    "ordinary abilities": ["Ability1", "Ability2"],
  };
  for (const field of ["unresolved_fields", "unresolved_moves"]) {
    const unresolved = (entry.Creation?.[field] ?? []).filter((value) =>
      field === "unresolved_moves"
        ? !agrees("Moves")
        : !(groups[value] ?? [value]).every(agrees),
    );
    if (unresolved.length)
      warnings.push(
        `Metadata review required: ${field.replaceAll("_", " ")}: ${unresolved.join(", ")}`,
      );
  }
  if (entry.Review) {
    const fields = Object.entries(entry.Review.fields)
      .filter(([key, v]) => v.status !== "reviewed" && !agrees(key))
      .map(([k]) => k);
    if (fields.length)
      warnings.push(
        `Unverified metadata: ${fields.join(", ")}. Resolved references are not proof of reviewed rules.`,
      );
    if (entry.Review.notes) warnings.push(entry.Review.notes);
    if (kind !== "species") warnings.push(`Coverage: ${entry.Review.coverage}`);
  }
  if (entry.Creation?.review_note) warnings.push(entry.Creation.review_note);
  return { kind, entry, references, warnings };
}
