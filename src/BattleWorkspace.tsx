import { useEffect, useState } from "react";
import type { ComponentProps } from "react";
import { api, errorOf } from "./api";
import type { Action } from "./bindings/Action";
import BattleNextAction from "./BattleNextAction";
import type { Combatant } from "./bindings/Combatant";
import { battleSheet } from "./sheets";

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
  const moves =
    campaign.gm_id === playerId && !battle.automatic_validation
      ? catalog.moves.map((entry) => entry.Name)
      : (battleSheet(campaign, activeId)?.moves ?? []);
  const allowedMoves = moves.filter(
    (name) => !flow.house_rules || name !== "Mirror Coat",
  );
  const canDeclare = declaring && allowedMoves.includes(move) && !!selected;
  const [preview, setPreview] = useState("");
  useEffect(() => {
    setPreview("");
    if (!canDeclare || !activeId) return;
    let stale = false;
    api
      .previewBattleAction(campaign, declaration(activeId, target, move))
      .then((result) => {
        if (!stale)
          setPreview(
            [result.dice + " accuracy dice", ...result.warnings].join(" � "),
          );
      })
      .catch((error) => {
        if (!stale) setPreview(errorOf(error).message);
      });
    return () => {
      stale = true;
    };
  }, [campaign, canDeclare, activeId, target, move]);
  function appearance(p: Combatant) {
    const disguise = flow.forms?.choices[`illusion:${p.id}`];
    return battle.combatants.find((other) => other.id === disguise) ?? p;
  }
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
      ]),
    ];
    const content = (
      <>
        <small>
          {slot !== undefined && `Slot ${slot + 1} · `}
          {p.id === activeId && flow.started
            ? "Acting"
            : p.owner_id === playerId
              ? "Yours"
              : p.side}
        </small>
        {species?.Image && <img src={`/sprites/${species.Image}`} alt="" />}
        <strong>{shown.name}</strong>
        <span>
          HP {p.hp}/{p.max_hp}
        </span>
        <meter
          min={0}
          max={Math.max(1, p.max_hp)}
          value={p.hp}
          aria-label={`${shown.name} HP`}
        />
        {!!conditions.length && <small>{conditions.join(" · ")}</small>}
        {declaring && selected?.id === p.id && <small>Selected target</small>}
      </>
    );
    const className = `field-card${p.id === activeId && flow.started ? " acting" : ""}`;
    return declaring ? (
      <button
        key={p.id}
        className={className}
        disabled={disabled}
        aria-label={`Target ${shown.name}`}
        aria-pressed={selected?.id === p.id}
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
  const composer = active && (
    <div className="journal-composer">
      <label>
        Choose a move
        <select
          value={allowedMoves.includes(move) ? move : ""}
          onChange={(e) => setMove(e.target.value)}
          disabled={disabled}
        >
          <option value="">Select move</option>
          {allowedMoves.map((name) => (
            <option key={name}>{name}</option>
          ))}
        </select>
      </label>
      <label>
        Target
        <select
          value={selected?.id ?? ""}
          onChange={(e) => setTarget(e.target.value)}
          disabled={disabled}
        >
          <option value="">Select on field or here</option>
          {deployed.map((p) => (
            <option value={p.id} key={p.id}>
              {appearance(p).name}
            </option>
          ))}
        </select>
      </label>
      {canDeclare && preview && <small role="status">{preview}</small>}
      <button
        className="primary"
        disabled={disabled || !allowedMoves.includes(move) || !selected}
        onClick={() => execute(declaration(active.id, target, move))}
      >
        Roll accuracy
      </button>
    </div>
  );
  const sides = [...new Set(battle.combatants.map((p) => p.side))];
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
        <h2>Battlefield</h2>
        {sides.map((side) => {
          const team = deployed.filter((p) => p.side === side);
          const reserves = battle.combatants.filter(
            (p) => p.side === side && !p.deployed,
          );
          return (
            <div className="field-side" key={side}>
              <h3>{side}</h3>
              <div className="field-slots">
                {battle.slots_per_side > 0
                  ? Array.from({ length: battle.slots_per_side }, (_, i) => {
                      const p = team.find((member) => member.field_slot === i);
                      return p ? (
                        card(p, i)
                      ) : (
                        <div key={i} className="field-empty">
                          Slot {i + 1}
                          <br />
                          Empty
                        </div>
                      );
                    })
                  : team.map((p) => card(p))}
                {battle.slots_per_side > 0 &&
                  team
                    .filter(
                      (p) =>
                        p.field_slot == null ||
                        p.field_slot >= battle.slots_per_side,
                    )
                    .map((p) => card(p))}
              </div>
              {!!reserves.length && (
                <small>
                  Reserves ·{" "}
                  {reserves.map((p) => appearance(p).name).join(", ")}
                </small>
              )}
            </div>
          );
        })}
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
      </section>
      <BattleNextAction {...props} composer={composer} />
    </div>
  );
}
