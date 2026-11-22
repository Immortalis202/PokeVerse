import type { ComponentProps } from "react";
import BattleMoveDeclaration from "./BattleMoveDeclaration";
import BattleNextAction from "./BattleNextAction";
import type { Combatant } from "./bindings/Combatant";
import { battleAppearance, battleSheet } from "./sheets";

type Props = ComponentProps<typeof BattleNextAction>;

export default function BattleWorkspace(props: Props) {
  const { campaign, playerId, catalog } = props;
  const battle = campaign.battle!;
  const flow = battle.flow!;
  const activeId = flow.order[flow.cursor];
  const active = battle.combatants.find((p) => p.id === activeId);
  const declaring =
    !!active &&
    flow.started &&
    !flow.queue.length &&
    !flow.window &&
    !(flow.ability_rules && flow.ability_events.length) &&
    !(flow.battlefield?.enabled && flow.battlefield.events.length) &&
    (active.owner_id === playerId || campaign.gm_id === playerId);
  const deployed = battle.combatants.filter((p) => p.deployed);
  function appearance(p: Combatant) {
    return battleAppearance(battle, p);
  }
  const resolving =
    flow.window && !flow.tactics?.enabled ? flow.queue.at(-1) : flow.queue[0];
  const targetIds = new Set(
    resolving
      ? [
          resolving.target_id,
          ...(resolving.targets ?? []).map((hit) => hit.target_id),
        ]
      : [],
  );
  function card(p: Combatant, slot?: number) {
    const shown = appearance(p);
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
    const acting = flow.started && (resolving?.actor_id ?? activeId) === p.id;
    const targeted = targetIds.has(p.id);
    const hasStates = acting || targeted || !!conditions.length;
    const content = (
      <>
        <span className="field-sprite" aria-hidden="true">
          {species?.Image && <img src={`/sprites/${species.Image}`} alt="" />}
        </span>
        <span className="field-card-info">
          <small className="field-card-owner">
            {slot !== undefined && `Slot ${slot + 1} · `}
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
            </span>
          )}
        </span>
      </>
    );
    const className = `field-card${acting ? " acting" : ""}${targeted ? " targeted" : ""}`;
    return (
      <div key={p.id} className={className}>
        {content}
      </div>
    );
  }
  const composer = declaring && active && (
    <BattleMoveDeclaration
      campaign={campaign}
      catalog={catalog}
      actor={active}
      playerId={playerId}
      disabled={props.disabled}
      error={props.error}
      execute={props.execute}
    />
  );
  const sides = [
    ...new Set([
      ...(battle.slots_per_side > 0 ? ["Opponents", "Players"] : []),
      ...battle.combatants.map((p) => p.side),
    ]),
  ];
  return (
    <div
      className="journal-workspace"
      onClick={(event) => {
        const link =
          event.target instanceof Element &&
          event.target.closest<HTMLAnchorElement>('a[href^="#"]');
        if (!link) return;
        let parent = document.getElementById(link.hash.slice(1))?.parentElement;
        while (parent) {
          if (parent instanceof HTMLDetailsElement) parent.open = true;
          parent = parent.parentElement;
        }
      }}
    >
      <section className="journal-field" aria-label="Battlefield positions">
        <header className="field-heading">
          <h2>Battlefield</h2>
        </header>
        {sides.map((side) => {
          const team = deployed.filter((p) => p.side === side);
          const reserves = battle.combatants.filter(
            (p) => p.side === side && !p.deployed,
          );
          const slots = Array.from({ length: battle.slots_per_side }, (_, i) =>
            team.find((member) => member.field_slot === i),
          );
          const unplaced = team.filter((p) => !slots.includes(p));
          return (
            <section className="field-side" key={side} aria-label={side}>
              <header className="field-side-heading">
                <h3>{side}</h3>
                {!!reserves.length && (
                  <p className="field-reserves">
                    <b>Reserves</b>{" "}
                    {reserves.map((p) => appearance(p).name).join(", ")}
                  </p>
                )}
              </header>
              <div className="field-slots">
                {slots.length ? (
                  <div
                    className="field-formation"
                    style={{
                      gridTemplateColumns: `repeat(${slots.length}, minmax(0, 1fr))`,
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
                ) : null}
                {!!unplaced.length && (
                  <div className="field-unplaced">
                    {unplaced.map((p) => card(p))}
                  </div>
                )}
              </div>
            </section>
          );
        })}
      </section>
      <BattleNextAction {...props} composer={composer} />
    </div>
  );
}
