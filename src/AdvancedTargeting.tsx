import { battleSheet } from "./sheets";
import { useEffect, useState } from "react";
import type { Action } from "./bindings/Action";
import type { Campaign } from "./bindings/Campaign";
import type { Catalog, Move } from "./catalog";
import { api, errorOf } from "./api";

export default function AdvancedTargeting({
  campaign,
  catalog,
  playerId,
  execute,
  disabled,
}: {
  campaign: Campaign;
  catalog: Catalog;
  playerId: string;
  execute: (a: Action) => Promise<boolean>;
  disabled: boolean;
}) {
  const [actor, setActor] = useState(""),
    [move, setMove] = useState("");
  const [targets, setTargets] = useState<string[]>([]),
    [reason, setReason] = useState("");
  const [notice, setNotice] = useState("");
  const [asReaction, setAsReaction] = useState(false);
  const [m, setMoveDetail] = useState<Move | null>(null);
  useEffect(() => {
    let stale = false;
    setMoveDetail(null);
    const entry = catalog.moves.find((v) => v.Name === move);
    if (entry)
      api
        .catalogEntry<Move>("moves", entry.AppId)
        .then((v) => {
          if (!stale) setMoveDetail(v);
        })
        .catch((e) => {
          if (!stale) setNotice(errorOf(e).message);
        });
    return () => {
      stale = true;
    };
  }, [move, catalog]);
  const b = campaign.battle;
  if (
    ![
      "0.4.0-core",
      "0.5.0-core",
      "0.6.0-core",
      "0.7.0-core",
      "0.8.0-core",
      "0.9.0-core",
      "0.10.0-core",
      "0.11.0-core",
      "0.94.0-core",
      "0.93.0-core",
      "0.92.0-core",
      "0.91.0-core",
      "0.90.0-core",
      "0.89.0-core",
      "0.88.0-core",
      "0.87.0-core",
      "0.86.0-core",
      "0.85.0-core",
      "0.84.0-core",
      "0.83.0-core",
      "0.82.0-core",
      "0.81.0-core",
      "0.80.0-core",
      "0.79.0-core",
      "0.78.0-core",
      "0.77.0-core",
      "0.76.0-core",
      "0.75.0-core",
      "0.74.0-core",
      "0.73.0-core",
      "0.72.0-core",
      "0.71.0-core",
      "0.70.0-core",
      "0.69.0-core",
      "0.68.0-core",
      "0.67.0-core",
      "0.66.0-core",
      "0.65.0-core",
      "0.64.0-core",
      "0.63.0-core",
      "0.62.0-core",
      "0.61.0-core",
      "0.60.0-core",
      "0.59.0-core",
      "0.58.0-core",
      "0.57.0-core",
      "0.56.0-core",
      "0.55.0-core",
      "0.54.0-core",
      "0.53.0-core",
      "0.52.0-core",
      "0.51.0-core",
      "0.50.0-core",
      "0.49.0-core",
      "0.48.0-core",
      "0.47.0-core",
      "0.46.0-core",
      "0.45.0-core",
      "0.44.0-core",
      "0.43.0-core",
      "0.42.0-core",
      "0.41.0-core",
      "0.40.0-core",
      "0.39.0-core",
      "0.38.0-core",
      "0.37.0-core",
      "0.36.0-core",
      "0.35.0-core",
      "0.34.0-core",
      "0.33.0-core",
      "0.32.0-core",
      "0.31.0-core",
      "0.30.0-core",
      "0.29.0-core",
      "0.28.0-core",
      "0.27.0-core",
      "0.26.0-core",
      "0.25.0-core",
      "0.24.0-core",
      "0.23.0-core",
      "0.22.0-core",
      "0.21.0-core",
      "0.20.0-core",
      "0.19.0-core",
      "0.18.0-core",
      "0.17.0-core",
      "0.16.0-core",
      "0.15.0-core",
      "0.14.0-core",
      "0.13.0-core",
      "0.12.0-core",
    ].includes(campaign.engine) ||
    !b?.active
  )
    return null;
  const gm = campaign.gm_id === playerId;
  const active = b.combatants.filter(
    (p) => p.deployed && p.hp > 0 && p.available_round <= b.round,
  );
  const p = active.find((p) => p.id === actor);
  const sheet = p && battleSheet(campaign, p.id);
  const coaching =
    move === "Coaching" && !!b.flow?.completion.blocks.includes("MOVE-A08");
  const targetPattern =
    move === "Baddy Bad" && b.flow?.completion.blocks.includes("MOVE-A20")
      ? "Foe"
      : m?.Target;
  const automaticAllies =
    b.flow?.special.enabled &&
    [
      "Aromatherapy",
      "Heal Bell",
      "Jungle Healing",
      "Crafty Shield",
      "Mat Block",
      "Quick Guard",
      "Wide Guard",
    ].includes(move);
  const automatic =
    automaticAllies ||
    targetPattern === "Area" ||
    targetPattern?.includes("Battlefield");
  const toggle = (id: string) =>
    setTargets((v) =>
      v.includes(id) ? v.filter((k) => k !== id) : [...v, id],
    );
  const action: Action =
    asReaction && b.flow?.tactics?.enabled
      ? {
          type: "tactics",
          command: {
            kind: "Reaction",
            combatant_id: actor,
            move_name: move,
            target_ids: automatic ? [] : targets,
          },
          reason: reason.trim() || `${move} reaction targets`,
        }
      : {
          type: "accuracy_targets",
          combatant_id: actor,
          target_ids: automatic ? [] : targets,
          move_name: move,
          pool_modifier: 0,
          success_modifier: 0,
          reason: reason.trim() || `${move} targeting`,
        };
  async function preview() {
    try {
      const v = await api.previewBattleAction(campaign, action);
      setNotice(`${v.dice} host accuracy dice. ${v.warnings.join(" ")}`);
    } catch (e) {
      setNotice(errorOf(e).message);
    }
  }
  return (
    <section className="panel" aria-label="Advanced battle targeting">
      <h3>Multiple targets and battlefield moves</h3>
      <p>
        One accuracy roll and one action for the whole move. The host enforces
        rank limits. Damage shares the same dice, progressing from highest
        defense to lowest. Area moves automatically include foes first, then
        allies in range.
      </p>
      {b.flow?.tactics?.enabled && (
        <label className="checkbox">
          <input
            type="checkbox"
            checked={asReaction}
            onChange={(e) => setAsReaction(e.target.checked)}
          />
          Use selected targets for a reaction move
        </label>
      )}
      <div className="form-grid">
        <label>
          Acting Pokémon
          <select
            value={actor}
            onChange={(e) => {
              setActor(e.target.value);
              setMove("");
              setTargets([]);
              setNotice("");
            }}
          >
            <option value="">Choose a Pokémon</option>
            {active
              .filter((p) => gm || p.owner_id === playerId)
              .map((p) => (
                <option key={p.id} value={p.id}>
                  {p.name}
                </option>
              ))}
          </select>
        </label>
        <label>
          Move
          <select
            value={move}
            onChange={(e) => {
              setMove(e.target.value);
              setTargets([]);
              setNotice("");
            }}
          >
            <option value="">Choose a move</option>
            {sheet?.moves.map((name) => (
              <option key={name}>{name}</option>
            ))}
          </select>
        </label>
        <label>
          Decision reason
          <input
            value={reason}
            onChange={(e) => setReason(e.target.value)}
            maxLength={1000}
          />
        </label>
      </div>
      {m && (
        <p>
          Target pattern: {targetPattern}.{" "}
          {automaticAllies
            ? b.slots_per_side > 0
              ? "Automatically includes the user and allies in adjacent slots."
              : "Automatically includes the user and all active allies."
            : automatic
              ? "Targets are determined by field scope or the GM-confirmed range."
              : coaching
                ? "Select allies; Coaching cannot target its user."
                : "Select the affected Pokémon below; user-and-allies moves must include the user."}
        </p>
      )}
      <fieldset disabled={disabled || !actor}>
        <legend>{gm ? "Targets / range selection" : "Targets"}</legend>
        <div className="toolbar">
          {active.map((t) => (
            <label key={t.id} className="checkbox">
              <input
                type="checkbox"
                checked={targets.includes(t.id)}
                onChange={() => toggle(t.id)}
                disabled={
                  automaticAllies ||
                  (automatic && !gm) ||
                  (coaching && (t.id === actor || t.side !== p?.side))
                }
              />
              {t.name} · {t.side}
            </label>
          ))}
        </div>
      </fieldset>
      {p && !automaticAllies && (
        <p>
          Current range:{" "}
          {b.flow?.ranges[actor]
            ?.map((id) => active.find((v) => v.id === id)?.name || id)
            .join(", ") ?? "All active Pokémon"}
          . This range applies to moves with manual targeting.
        </p>
      )}
      {notice && (
        <p role="status" className="notice">
          {notice}
        </p>
      )}
      <div className="toolbar">
        <button disabled={disabled || !actor || !m} onClick={preview}>
          Preview target legality and accuracy
        </button>
        <button
          className="primary"
          disabled={
            disabled ||
            !actor ||
            !m ||
            (asReaction ? !b.flow?.window : !!b.flow?.queue.length)
          }
          onClick={() => execute(action)}
        >
          {asReaction ? "Roll targeted reaction" : "Roll targeted move"}
        </button>
        {gm && (
          <button
            disabled={
              disabled || !actor || !!b.flow?.queue.length || !reason.trim()
            }
            onClick={() =>
              execute({
                type: "set_battle_range",
                combatant_id: actor,
                in_range_ids: targets,
                reason,
              })
            }
          >
            Confirm selected Pokémon in range
          </button>
        )}
      </div>
    </section>
  );
}
