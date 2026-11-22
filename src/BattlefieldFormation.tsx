import type { InputHTMLAttributes } from "react";
import type { Campaign } from "./bindings/Campaign";
import type { Combatant } from "./bindings/Combatant";
import type { Catalog } from "./catalog";
import { battleAppearance, battleSheet } from "./sheets";

type TargetChoice = {
  control?: InputHTMLAttributes<HTMLInputElement>;
  state?: "Selected" | "Required" | "Unavailable" | "Target limit reached";
};

type Props = {
  campaign: Campaign;
  catalog: Catalog;
  playerId: string;
  selectableReserves?: ReadonlySet<string>;
  targetChoice?: (combatant: Combatant) => TargetChoice | undefined;
};

export default function BattlefieldFormation({
  campaign,
  catalog,
  playerId,
  selectableReserves,
  targetChoice,
}: Props) {
  const battle = campaign.battle!;
  const flow = battle.flow;
  const activeId = flow?.order[flow.cursor];
  const resolving =
    flow?.window && !flow.tactics?.enabled ? flow.queue.at(-1) : flow?.queue[0];
  const targetIds = new Set(
    resolving
      ? [
          resolving.target_id,
          ...(resolving.targets ?? []).map((hit) => hit.target_id),
        ]
      : [],
  );

  function card(p: Combatant, slot?: number) {
    const shown = battleAppearance(battle, p);
    const sheet = battleSheet(campaign, shown.id);
    const species = catalog.species.find(
      (entry) => entry.AppId === sheet?.species_id,
    );
    const conditions = [
      ...new Set([
        ...p.conditions,
        ...(p.runtime?.statuses ?? []).map((status) => status.kind),
        ...(p.hp === 0 ? ["Fainted"] : []),
      ]),
    ];
    const trainerId = campaign.sheets[p.sheet_id]?.trainer_id;
    const trainer = trainerId ? campaign.sheets[trainerId]?.name : undefined;
    const owner =
      p.owner_id === playerId
        ? "Yours"
        : p.owner_id === campaign.gm_id
          ? "GM"
          : (trainer ?? "Other player");
    const position = p.deployed
      ? slot !== undefined
        ? `Slot ${slot + 1}`
        : undefined
      : "Reserve";
    const acting = flow?.started && (resolving?.actor_id ?? activeId) === p.id;
    const targeted = targetIds.has(p.id);
    const choice = targetChoice?.(p);
    const state = choice?.state;
    const hasStates = acting || targeted || conditions.length > 0 || state;
    const className = [
      "field-card",
      acting && "acting",
      targeted && "targeted",
      choice?.control && "battle-target-option",
      (choice?.control?.checked || state === "Selected") &&
        "battle-target-selected",
      (state === "Unavailable" || state === "Target limit reached") &&
        "battle-target-unavailable",
    ]
      .filter(Boolean)
      .join(" ");

    return (
      <div key={p.id} className={className}>
        <span className="field-sprite" aria-hidden="true">
          {species?.Image && <img src={`/sprites/${species.Image}`} alt="" />}
        </span>
        <span className="field-card-info">
          <small className="field-card-owner">
            {position && `${position} · `}
            {owner}
          </small>
          <strong>{shown.name}</strong>
          <span className="field-card-vitals">
            <span>
              HP {p.hp}/{p.max_hp}
            </span>
            <meter
              min={0}
              max={Math.max(1, p.max_hp)}
              value={p.hp}
              aria-label={`${shown.name} HP`}
            />
          </span>
          {hasStates && (
            <span className="field-card-states">
              {acting && <small className="field-acting-label">Acting</small>}
              {targeted && (
                <small className="field-target-label">Targeted</small>
              )}
              {conditions.map((condition) => (
                <small className="field-condition" key={condition}>
                  {condition}
                </small>
              ))}
              {state && <small className="battle-target-state">{state}</small>}
            </span>
          )}
        </span>
        {choice?.control && (
          <label>
            <input
              {...choice.control}
              aria-label={[shown.name, p.side, position, state]
                .filter(Boolean)
                .join(", ")}
            />
          </label>
        )}
      </div>
    );
  }

  const sides = [
    ...new Set([
      ...(battle.slots_per_side > 0 ? ["Opponents", "Players"] : []),
      ...battle.combatants.map((p) => p.side),
    ]),
  ];
  return (
    <div className="battlefield-formation">
      {sides.map((side) => {
        const team = battle.combatants.filter((p) => p.side === side);
        const deployed = team.filter((p) => p.deployed);
        const reserves = team.filter((p) => !p.deployed);
        const shownReserves = reserves.filter((p) =>
          selectableReserves?.has(p.id),
        );
        const otherReserves = reserves.filter(
          (p) => !shownReserves.includes(p),
        );
        const slots = Array.from({ length: battle.slots_per_side }, (_, i) =>
          deployed.find((member) => member.field_slot === i),
        );
        const unplaced = deployed.filter((p) => !slots.includes(p));
        return (
          <section className="field-side" key={side} aria-label={side}>
            <header className="field-side-heading">
              <h3>{side}</h3>
              {!!otherReserves.length && (
                <p className="field-reserves">
                  <b>Reserves</b>{" "}
                  {otherReserves
                    .map((p) => battleAppearance(battle, p).name)
                    .join(", ")}
                </p>
              )}
            </header>
            <div className="field-slots">
              {!!slots.length && (
                <div
                  className="field-formation"
                  style={{
                    gridTemplateColumns: `repeat(${slots.length}, minmax(var(--field-slot-min, 0px), 1fr))`,
                  }}
                >
                  {slots.map((p, i) =>
                    p ? (
                      card(p, i)
                    ) : (
                      <div key={`empty-${i}`} className="field-empty">
                        <small>Slot {i + 1}</small>
                        <span>Empty</span>
                      </div>
                    ),
                  )}
                </div>
              )}
              {!!unplaced.length && (
                <div className="field-unplaced">
                  {unplaced.map((p) => card(p))}
                </div>
              )}
              {!!shownReserves.length && (
                <div className="field-unplaced">
                  {shownReserves.map((p) => card(p))}
                </div>
              )}
            </div>
          </section>
        );
      })}
    </div>
  );
}
