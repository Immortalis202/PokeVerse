import type { RulesProfile } from "./bindings/RulesProfile";
export function readyFor(s: Sheet, rules: RulesProfile) {
  const profile = s.workflow?.profile;
  return (
    !!profile &&
    profile.version === rules.version &&
    profile.hp === rules.hp &&
    profile.defenses === rules.defenses &&
    ["strict", "exception"].includes(s.workflow!.status)
  );
}
import type { Sheet } from "./bindings/Sheet";
import type { WorkspaceRecord } from "./campaignApi";

export type RunSummary = {
  source: string;
  publicTitle?: string | null;
  startedRevision?: number;
  finishedRevision?: number;
  rounds?: number;
  finished: boolean;
  trainers: string[];
  awards: Record<string, number>;
};
export function readRun(r: WorkspaceRecord): RunSummary {
  return JSON.parse(r.body);
}
export function recapDraft(record: WorkspaceRecord) {
  const run = readRun(record);
  if (!run.finished) throw Error("Finish the battle before creating a recap.");
  const title = run.publicTitle?.trim() || "Session recap";
  return {
    id: "recap-" + (run.finishedRevision ?? 0) + "-" + record.id,
    kind: "handout" as const,
    archived: true,
    title,
    body: [
      title,
      run.rounds ? "Battle ended in round " + run.rounds + "." : "",
      "What happened",
      "What comes next",
    ]
      .filter(Boolean)
      .join("\n\n"),
  };
}
export function snapshot(s: Sheet) {
  return {
    HP: s.hp + "/" + s.max_hp,
    conditions: s.conditions.join(", ") || "None",
    moves: s.moves.join(", ") || "None",
    equipment:
      [...(s.held_items ?? []), ...(s.stored_items ?? [])]
        .map((i) => i.name + " (" + i.uses + ")")
        .join(", ") || "None",
    ability: s.ability,
    rank: s.rank,
    Will: s.workflow?.will ?? 0,
    form: s.species_id ?? "",
    review: s.workflow?.status ?? "unreviewed",
  };
}
export function differences(
  before: ReturnType<typeof snapshot> | undefined,
  s: Sheet,
) {
  if (!before) return ["A newer revision is available"];
  const after = snapshot(s);
  const changes = (Object.keys(after) as (keyof typeof after)[])
    .filter((k) => before[k] !== after[k])
    .map((k) => k + " · " + before[k] + " → " + after[k]);
  return changes.length ? changes : ["Other sheet or profile details changed"];
}
