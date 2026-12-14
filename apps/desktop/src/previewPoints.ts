import { api } from "./api";
import type { Sheet } from "./bindings/Sheet";
import type { WorkflowRequest } from "./bindings/WorkflowRequest";
import type { WorkflowPreview } from "./bindings/WorkflowPreview";
import { attributes, ranks, type Species } from "./catalog";

// Sandbox only. Desktop saves and previews always use core's creation rules.
const budgets = [0, 2, 4, 6, 8, 10, 10, 14];
const skillBudgets = [5, 10, 14, 17, 19, 20, 22, 25];
const skillCaps = [1, 2, 3, 4, 5, 5, 5, 5];
const promotion = [5, 15, 25, 30, 35, 40, 50];
const retraining = [1, 10, 20, 25, 30, 35, 40, 45];
const socialNames = ["Tough", "Cool", "Beauty", "Cute", "Clever"];
const spent = (values: Sheet["stats"]) =>
  Object.values(values).reduce<number>((sum, n) => sum + (n ?? 0), 0);

export async function previewPoints(
  request: WorkflowRequest,
  original: Sheet,
  trainer: Sheet,
): Promise<WorkflowPreview> {
  const species = await api.catalogEntry<Species>(
    "species",
    original.species_id ?? "",
  );
  const sheet = structuredClone(request.sheet);
  const build = sheet.workflow;
  const from = ranks.indexOf(original.rank);
  if (!species || !build || from < 0)
    throw new Error("Missing species or progression data.");
  const errors: string[] = [],
    warnings: string[] = [];
  const advance = request.kind === "rank_up_allocate";
  const rank = advance ? Math.min(from + 1, 7) : from;
  if (advance && from === 7) errors.push("Champion is the highest rank.");
  if (advance && rank > ranks.indexOf(trainer.rank))
    errors.push("Your trainer must reach " + ranks[rank] + " first.");
  const cost = advance
    ? (promotion[from] ?? 0)
    : request.kind === "retrain"
      ? retraining[from]
      : 0;
  const balance = original.workflow?.training_points ?? 0;
  if (cost > balance)
    errors.push("Need " + cost + " TP. Available " + balance + " TP.");
  sheet.rank = ranks[rank];
  sheet.xp = build.training_points = balance - cost;
  const baselines: Sheet["stats"] = {},
    modifiers: Sheet["stats"] = {};
  for (const a of attributes) {
    const base = Number(species[a] ?? 0);
    const cap = Number(species["Max" + a] ?? base) + (rank === 7 ? 2 : 0);
    const trained = base + (build.allocations[a] ?? 0);
    if (trained > cap)
      warnings.push(
        a +
          " allocation must keep the trained score between " +
          base +
          " and " +
          cap,
      );
    const modifier =
      a === "Strength" && ["Huge Power", "Pure Power"].includes(sheet.ability)
        ? rank >= 4
          ? 2
          : 1
        : 0;
    baselines[a] = base;
    modifiers[a] = modifier;
    sheet.stats[a] = trained + modifier;
  }
  for (const a of socialNames) {
    const score = 1 + (build.socials[a] ?? 0);
    sheet.stats[a] = score;
    if (score > (rank === 7 ? 7 : 5))
      warnings.push(a + " allocation exceeds its score limit");
  }
  for (const [name, n] of Object.entries(sheet.skills)) {
    if ((n ?? 0) > skillCaps[rank])
      warnings.push(
        "Skill " + name + " must be between 0 and " + skillCaps[rank],
      );
  }
  for (const [values, before] of [
    [build.allocations, original.workflow?.allocations ?? {}],
    [build.socials, original.workflow?.socials ?? {}],
    [sheet.skills, original.skills],
  ]) {
    if (
      Object.values(values).some(
        (n) => n !== undefined && (!Number.isInteger(n) || n < 0 || n > 999),
      )
    )
      errors.push("Use whole points between 0 and 999.");
    if (
      request.kind !== "retrain" &&
      Object.keys(before).some((k) => (values[k] ?? 0) < (before[k] ?? 0))
    )
      errors.push("Redistribution requires retraining.");
  }
  const remaining = {
    Attributes: budgets[rank] - spent(build.allocations),
    Socials: budgets[rank] - spent(build.socials),
    Skills: skillBudgets[rank] - spent(sheet.skills),
  };
  for (const [key, n] of Object.entries(remaining))
    if (n < 0) warnings.push(key + " budget exceeded by " + -n + " points");
  const bonus = rank >= 6 ? 3 : 0;
  sheet.max_hp =
    species.BaseHP + (sheet.stats[build.hp_attribute] ?? 0) + bonus;
  if (sheet.max_hp > 999) errors.push("Maximum HP cannot exceed 999.");
  sheet.hp =
    original.hp === 0
      ? 0
      : Math.max(0, sheet.max_hp - original.max_hp + original.hp);
  build.max_will = (sheet.stats.Insight ?? 0) + 3 + bonus;
  build.will = Math.max(
    0,
    build.max_will -
      (original.workflow?.max_will ?? 0) +
      (original.workflow?.will ?? 0),
  );
  sheet.revision = original.revision + 1;
  return {
    sheet,
    errors,
    warnings,
    approvals: [],
    remaining,
    cost,
    baselines,
    modifiers,
    derived: {},
  };
}
