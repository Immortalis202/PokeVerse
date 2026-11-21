import { useEffect, useState } from "react";
import type { ComponentProps } from "react";
import { Dices } from "lucide-react";
import { api, errorOf } from "./api";
import type { Action } from "./bindings/Action";
import type { ActionPreview } from "./bindings/ActionPreview";
import type { Campaign } from "./bindings/Campaign";
import BattleNextAction from "./BattleNextAction";
import type { Combatant } from "./bindings/Combatant";
import { battleSheet } from "./sheets";
import MoveCards from "./MoveCards";

function declaration(actor: string, target: string, move: string): Action {
  return {
    type: "accuracy",
    combatant_id: actor,
    target_id: target,
    move_name: move,
    pool_modifier: 0,
    success_modifier: 0,
    reason: move + " accuracy",
  };
}

type Props = ComponentProps<typeof BattleNextAction>;

export default function BattleWorkspace(props: Props) {
  const { campaign, playerId, catalog, disabled, execute } = props;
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
  const [move, setMove] = useState("");
  const [target, setTarget] = useState("");
  const deployed = battle.combatants.filter((p) => p.deployed);
  const selected = deployed.find((p) => p.id === target);
  const knownMoves = battleSheet(campaign, activeId)?.moves ?? [];
  const allowCatalog =
    campaign.gm_id === playerId && !battle.automatic_validation;
  const excludedMove = flow.house_rules ? "Mirror Coat" : undefined;
  const moveAllowed =
    !!move &&
    move !== excludedMove &&
    (knownMoves.includes(move) ||
      (allowCatalog && catalog.moves.some((entry) => entry.Name === move)));
  const canDeclare = declaring && moveAllowed && !!selected;
  const [checked, setChecked] = useState<{
    campaign: Campaign;
    target: string;
    move: string;
    result?: ActionPreview;
    error?: string;
  }>();
  const preview =
    checked?.campaign === campaign &&
    checked.target === target &&
    checked.move === move
      ? checked
      : undefined;
  useEffect(() => {
    if (!canDeclare || !activeId) return;
    let stale = false;
    api
      .previewBattleAction(campaign, declaration(activeId, target, move))
      .then((result) => {
        if (!stale) setChecked({ campaign, target, move, result });
      })
      .catch((error) => {
        if (!stale)
          setChecked({ campaign, target, move, error: errorOf(error).message });
      });
    return () => {
      stale = true;
    };
  }, [campaign, canDeclare, activeId, target, move]);
  function appearance(p: Combatant) {
    const disguise = flow.forms?.choices[`illusion:${p.id}`];
    return battle.combatants.find((other) => other.id === disguise) ?? p;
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
    const picked = declaring && selected?.id === p.id;
    const targeted = targetIds.has(p.id);
    const hasStates = acting || picked || targeted || !!conditions.length;
    const ownerId = `field-owner-${p.id}`;
    const vitalsId = `field-vitals-${p.id}`;
    const statesId = `field-states-${p.id}`;
    const content = (
      <>
        <span className="field-sprite" aria-hidden="true">
          {species?.Image && <img src={`/sprites/${species.Image}`} alt="" />}
        </span>
        <span className="field-card-info">
          <small className="field-card-owner">
            {slot !== undefined && `Slot ${slot + 1} · `}
            <span id={ownerId}>{owner}</span>
          </small>
          <strong>{shown.name}</strong>
          <span className="field-card-vitals" id={vitalsId}>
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
            <span className="field-card-states" id={statesId}>
              {acting && <small className="field-acting-label">Acting</small>}
              {picked && (
                <small className="field-target-label">Selected target</small>
              )}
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
    const className = `field-card${acting ? " acting" : ""}${targeted || picked ? " targeted" : ""}`;
    return declaring ? (
      <button
        key={p.id}
        className={className}
        disabled={disabled}
        aria-label={`Target ${shown.name}, ${p.side}${slot !== undefined ? `, slot ${slot + 1}` : ""}`}
        aria-describedby={`${ownerId} ${vitalsId}${hasStates ? ` ${statesId}` : ""}`}
        aria-pressed={picked}
        onClick={() => setTarget(p.id)}
      >
        {content}
      </button>
    ) : (
      <div key={p.id} className={className}>
        {content}
      </div>
    );
  }
  const composer = declaring && active && (
    <div className="journal-composer">
      <div className="journal-declaration">
        <div className="journal-target-summary" role="status">
          {moveAllowed && (
            <span>
              <b>Move</b> {move}
            </span>
          )}
          <span>
            {selected ? (
              <>
                <b>Target</b> {appearance(selected).name}
              </>
            ) : (
              "Select a target on the battlefield"
            )}
          </span>
          {canDeclare && preview?.result && (
            <b className="journal-dice-count">
              {preview.result.dice} accuracy dice
            </b>
          )}
          {canDeclare && !preview && <span>Checking accuracy…</span>}
        </div>
        <button
          className="primary"
          disabled={disabled || !canDeclare}
          onClick={() => void execute(declaration(active.id, target, move))}
        >
          <Dices size={16} aria-hidden="true" /> Roll accuracy
        </button>
        {canDeclare && preview?.error && (
          <p className="journal-preview-error" role="status">
            {preview.error}
          </p>
        )}
        {canDeclare && !!preview?.result?.warnings.length && (
          <details className="journal-preview-notes">
            <summary>
              Preview details ({preview.result.warnings.length})
            </summary>
            <ul>
              {preview.result.warnings.map((warning, i) => (
                <li key={i}>{warning}</li>
              ))}
            </ul>
          </details>
        )}
      </div>
      <MoveCards
        catalog={catalog}
        knownMoves={knownMoves}
        value={moveAllowed ? move : ""}
        onChange={setMove}
        disabled={disabled}
        allowCatalog={allowCatalog}
        exclude={excludedMove}
        scrollHand
      />
    </div>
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
          {!!flow.order.length && (
            <p className="field-order">
              <b>Turn order</b>{" "}
              {flow.order
                .map((id) => battle.combatants.find((p) => p.id === id))
                .filter((p): p is Combatant => !!p)
                .map((p) => appearance(p).name)
                .join(" → ")}
            </p>
          )}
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
