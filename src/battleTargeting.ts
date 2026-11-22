import type { Action } from "./bindings/Action";
import type { Campaign } from "./bindings/Campaign";
import type { Combatant } from "./bindings/Combatant";
import { ranks, type Move } from "./catalog";

export function supportsAdvancedTargeting(engine: string) {
  const version = /^0\.([1-9]\d*)\.0-core$/.exec(engine)?.[1];
  return !!version && Number(version) >= 4 && Number(version) <= 94;
}

export type BattleTargeting = {
  mode: "single" | "multiple" | "automatic" | "self";
  options: Combatant[];
  label?: string;
  requiredTargetId?: string;
  maxTargets?: number;
  requiresGm?: boolean;
  useTargetList?: boolean;
};

const automaticAllyMoves = [
  "Aromatherapy",
  "Heal Bell",
  "Jungle Healing",
  "Crafty Shield",
  "Mat Block",
  "Quick Guard",
  "Wide Guard",
];

export function getBattleTargeting(
  campaign: Campaign,
  actor: Combatant,
  moveName: string,
  move?: Pick<Move, "Target"> | null,
): BattleTargeting {
  const battle = campaign.battle;
  const flow = battle?.flow;
  const special = flow?.special?.enabled;
  const blocks = flow?.completion?.blocks ?? [];
  const copied = flow?.completion?.copied_cast;
  const pattern =
    (moveName === "Baddy Bad" && blocks.includes("MOVE-A20")) ||
    (moveName === "Sunsteel Strike" && blocks.includes("MOVE-A49")) ||
    (copied?.actor_id === actor.id &&
      copied.template === moveName &&
      copied.origin === "Metronome")
      ? "Foe"
      : move?.Target;
  const combatants = battle?.combatants ?? [];
  const living = combatants.filter(
    (target) => target.deployed && target.hp > 0,
  );
  const active = living.filter(
    (target) => target.available_round <= (battle?.round ?? 0),
  );
  const range = flow?.ranges?.[actor.id];
  const inRange = active.filter(
    (target) =>
      target.id === actor.id ||
      moveName === "Sonic Boom" ||
      !range ||
      range.includes(target.id),
  );
  const others = inRange.filter((target) => target.id !== actor.id);
  const foes = others.filter((target) => target.side !== actor.side);
  if (
    !supportsAdvancedTargeting(campaign.engine) &&
    pattern !== "Self" &&
    pattern !== "Ally" &&
    pattern !== "Foe"
  ) {
    return { mode: "single", options: inRange };
  }
  const rank = campaign.sheets[actor.sheet_id]?.rank ?? "";
  const cap = [1, 2, 3, 4, 5, 6, 8, 10][ranks.indexOf(rank)];
  const automatic = (label: string): BattleTargeting => ({
    mode: "automatic",
    options: [],
    label,
    useTargetList: true,
  });

  if (special && automaticAllyMoves.includes(moveName)) {
    return automatic(
      battle?.slots_per_side
        ? "User and allies in adjacent slots"
        : "User and all active allies",
    );
  }
  const bide = flow?.special?.bides?.[actor.id];
  if (moveName === "Bide" && flow?.house_rules && bide && bide.received >= 2) {
    return automatic("Bide’s last attacker");
  }
  if (special && (moveName === "Wish" || moveName === "Lunar Blessing")) {
    return {
      mode: "single",
      options: living.filter((target) => target.side === actor.side),
      useTargetList: true,
    };
  }
  if (special && moveName === "Revival Blessing") {
    return {
      mode: "single",
      options: combatants.filter(
        (target) => target.side === actor.side && target.hp === 0,
      ),
      useTargetList: true,
    };
  }
  const field = flow?.battlefield;
  const psychicTerrain =
    field?.enabled &&
    field.rules?.some(
      ({ kind, scope }) =>
        kind === "Psychic Terrain" &&
        (scope === "all" ||
          scope === `side:${actor.side}` ||
          scope === `combatant:${actor.id}` ||
          (scope.startsWith("opponents-of:") &&
            scope !== `opponents-of:${actor.side}`)),
    );
  if (
    special &&
    moveName === "Expanding Force" &&
    psychicTerrain &&
    cap !== 1
  ) {
    return {
      mode: "multiple",
      options: others,
      label: "Choose one target or two foes",
      maxTargets: 2,
      useTargetList: true,
    };
  }

  switch (pattern) {
    case "Area":
      return automatic("Pokémon in range");
    case "Battlefield":
      return automatic("Entire battlefield");
    case "Ally's Battlefield":
      return automatic("Ally side of the battlefield");
    case "Foe's Battlefield":
      return automatic("Opposing side of the battlefield");
    case "Self":
      return { mode: "self", options: [actor], label: "User" };
    case "All Foes":
      return {
        mode: "multiple",
        options: foes,
        maxTargets: cap,
        useTargetList: true,
      };
    case "All Allies": {
      const excludeSelf =
        moveName === "Coaching" && blocks.includes("MOVE-A08");
      return {
        mode: "multiple",
        options: inRange.filter(
          (target) =>
            target.side === actor.side &&
            (!excludeSelf || target.id !== actor.id),
        ),
        requiredTargetId: excludeSelf ? undefined : actor.id,
        maxTargets: cap,
        useTargetList: true,
      };
    }
    case "Random Foe":
      return {
        mode: "single",
        options: foes,
        label: "GM records the randomly selected foe",
        requiresGm: true,
        useTargetList: true,
      };
    case "Ally":
      return {
        mode: "single",
        options: others.filter((target) => target.side === actor.side),
      };
    case "Foe":
      return { mode: "single", options: others };
    default:
      return { mode: "single", options: inRange };
  }
}

export function battleTargetIds(
  actorId: string,
  targeting: BattleTargeting,
  selectedIds: string[],
): string[] | null {
  if (targeting.mode === "automatic") return [];
  if (targeting.mode === "self") return [actorId];
  const allowed = new Set(targeting.options.map((target) => target.id));
  const ids = [
    ...new Set([
      ...(targeting.requiredTargetId ? [targeting.requiredTargetId] : []),
      ...selectedIds,
    ]),
  ].filter((id) => allowed.has(id));
  const max = targeting.mode === "single" ? 1 : targeting.maxTargets;
  return ids.length && (max === undefined || ids.length <= max) ? ids : null;
}

export function buildBattleDeclaration(
  campaign: Campaign,
  actorId: string,
  moveName: string,
  targeting: BattleTargeting,
  selectedIds: string[],
): Extract<Action, { type: "accuracy" | "accuracy_targets" }> | null {
  const ids = battleTargetIds(actorId, targeting, selectedIds);
  if (!moveName || !ids) return null;
  const common = {
    combatant_id: actorId,
    move_name: moveName,
    pool_modifier: 0,
    success_modifier: 0,
    reason: `${moveName} accuracy`,
  };
  if (targeting.useTargetList && supportsAdvancedTargeting(campaign.engine)) {
    return { ...common, type: "accuracy_targets", target_ids: ids };
  }
  return ids.length <= 1
    ? { ...common, type: "accuracy", target_id: ids[0] ?? null }
    : null;
}
