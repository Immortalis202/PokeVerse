import { useState } from "react";
import { api, errorOf } from "./api";
import {
  battleTargetIds,
  buildBattleDeclaration,
  getBattleTargeting,
  supportsAdvancedTargeting,
} from "./battleTargeting";
import type { Action } from "./bindings/Action";
import type { Campaign } from "./bindings/Campaign";
import type { Combatant } from "./bindings/Combatant";
import type { Catalog } from "./catalog";
import MoveCards, { useBattleMoveTarget } from "./MoveCards";
import { battleSheet } from "./sheets";

type Props = {
  campaign: Campaign;
  catalog: Catalog;
  playerId: string;
  execute: (action: Action) => Promise<boolean>;
  disabled: boolean;
};

function toggleTarget(ids: string[], id: string) {
  return ids.includes(id)
    ? ids.filter((target) => target !== id)
    : [...ids, id];
}

function ActivePokemon({
  active,
  value,
  onChange,
}: {
  active: Combatant[];
  value: string;
  onChange: (id: string) => void;
}) {
  return (
    <label>
      Acting Pokémon
      <select value={value} onChange={(event) => onChange(event.target.value)}>
        <option value="">Choose a Pokémon</option>
        {active.map((pokemon) => (
          <option key={pokemon.id} value={pokemon.id}>
            {pokemon.name}
          </option>
        ))}
      </select>
    </label>
  );
}

function RangeEditor({
  active,
  ranges,
  execute,
  disabled,
}: {
  active: Combatant[];
  ranges: { [id: string]: string[] | undefined };
  execute: Props["execute"];
  disabled: boolean;
}) {
  const [actorId, setActorId] = useState("");
  const [selection, setSelection] = useState<string[] | null>(null);
  const [reason, setReason] = useState("");
  const actor = active.find((pokemon) => pokemon.id === actorId);
  const selected = selection ?? ranges[actorId] ?? active.map(({ id }) => id);

  return (
    <section
      id="battle-targeting"
      className="panel"
      aria-label="GM battle range"
    >
      <h3>Battle range</h3>
      <fieldset disabled={disabled}>
        <ActivePokemon
          active={active}
          value={actorId}
          onChange={(id) => {
            setActorId(id);
            setSelection(null);
          }}
        />
        {actor && (
          <>
            <fieldset>
              <legend>Pokémon in range</legend>
              <div className="toolbar">
                {active.map((target) => (
                  <label key={target.id} className="checkbox">
                    <input
                      type="checkbox"
                      checked={selected.includes(target.id)}
                      onChange={() =>
                        setSelection(toggleTarget(selected, target.id))
                      }
                    />
                    {target.name} · {target.side}
                  </label>
                ))}
              </div>
            </fieldset>
            <label>
              Decision reason
              <input
                value={reason}
                onChange={(event) => setReason(event.target.value)}
                maxLength={1000}
              />
            </label>
            <button
              disabled={!reason.trim()}
              onClick={async () => {
                const saved = await execute({
                  type: "set_battle_range",
                  combatant_id: actor.id,
                  in_range_ids: selected,
                  reason: reason.trim(),
                });
                if (saved) {
                  setSelection(null);
                  setReason("");
                }
              }}
            >
              Confirm selected Pokémon in range
            </button>
          </>
        )}
      </fieldset>
    </section>
  );
}

function TargetedMove({
  active,
  campaign,
  catalog,
  mode,
  playerId,
  execute,
  disabled,
}: Props & {
  active: Combatant[];
  mode: "reaction" | "ambush" | "adjudication";
}) {
  const [actorId, setActorId] = useState("");
  const [move, setMove] = useState("");
  const [selection, setSelection] = useState<string[]>([]);
  const [reason, setReason] = useState("");
  const [notice, setNotice] = useState("");
  const actor = active.find((pokemon) => pokemon.id === actorId);
  const title =
    mode === "reaction"
      ? "Targeted reactions"
      : mode === "ambush"
        ? "Pre-initiative moves"
        : "Declare a move outside turn order";
  const battle = campaign.battle!;
  const allowCatalog = mode === "adjudication" && campaign.gm_id === playerId;
  const ambush = actor && battle.flow?.completion?.ambush?.[actor.id];
  const knownMoves = (battleSheet(campaign, actor?.id)?.moves ?? []).filter(
    (name) =>
      mode !== "ambush" || (ambush ? name !== "Ambush" : name === "Ambush"),
  );
  const { loading, move: detail } = useBattleMoveTarget(catalog, move);
  const targeting =
    actor && move && getBattleTargeting(campaign, actor, move, detail);
  const ids = targeting ? battleTargetIds(actorId, targeting, selection) : null;
  const eligible =
    !loading &&
    targeting &&
    (knownMoves.includes(move) ||
      (allowCatalog && catalog.moves.some((entry) => entry.Name === move)));
  const blocked =
    targeting &&
    mode !== "reaction" &&
    targeting.requiresGm &&
    campaign.gm_id !== playerId;
  let action: Action | null = null;
  if (targeting && eligible && !blocked && ids) {
    if (mode === "reaction") {
      action = {
        type: "tactics",
        command: {
          kind: "Reaction",
          combatant_id: actorId,
          move_name: move,
          target_ids: ids,
        },
        reason: reason.trim() || `${move} reaction targets`,
      };
    } else {
      const declaration = buildBattleDeclaration(
        campaign,
        actorId,
        move,
        targeting,
        selection,
      );
      if (declaration) {
        action = {
          ...declaration,
          reason: reason.trim() || declaration.reason,
        };
      }
    }
  }
  return (
    <section
      id={mode === "reaction" ? "battle-targeting" : "battle-exceptional-move"}
      className="panel"
      aria-label={title}
    >
      <h3>{title}</h3>
      <fieldset disabled={disabled}>
        <ActivePokemon
          active={active}
          value={actorId}
          onChange={(id) => {
            setActorId(id);
            setMove("");
            setSelection([]);
            setNotice("");
          }}
        />
        <label>
          Decision reason
          <input
            value={reason}
            onChange={(event) => setReason(event.target.value)}
            maxLength={1000}
          />
        </label>
      </fieldset>
      <MoveCards
        catalog={catalog}
        knownMoves={knownMoves}
        value={move}
        disabled={disabled || !actor}
        allowCatalog={allowCatalog}
        clearLabel="Clear move selection"
        emptyLabel={actor ? "No moves available." : "Choose an acting Pokémon."}
        onChange={(name) => {
          setMove(name);
          setSelection([]);
          setNotice("");
        }}
      />
      {loading && move && <p role="status">Loading move details…</p>}
      {blocked && <p>Only the GM can record the randomly selected foe.</p>}
      {eligible &&
        !blocked &&
        targeting &&
        (targeting.mode === "automatic" || targeting.mode === "self" ? (
          <p>{targeting.label}</p>
        ) : (
          <fieldset disabled={disabled}>
            <legend>
              {(mode !== "reaction" || !targeting.requiresGm
                ? targeting.label
                : undefined) || "Targets"}
            </legend>
            <div className="toolbar">
              {targeting.options.map((target) => {
                const required = target.id === targeting.requiredTargetId;
                const multiple = targeting.mode === "multiple";
                return (
                  <label key={target.id} className="checkbox">
                    <input
                      name={multiple ? undefined : "reaction-target"}
                      type={multiple ? "checkbox" : "radio"}
                      checked={required || selection.includes(target.id)}
                      disabled={
                        required ||
                        (targeting.maxTargets !== undefined &&
                          (ids?.length ?? 0) >= targeting.maxTargets &&
                          !selection.includes(target.id))
                      }
                      onChange={() => {
                        setSelection(
                          multiple
                            ? toggleTarget(selection, target.id)
                            : [target.id],
                        );
                        setNotice("");
                      }}
                    />
                    {target.name} · {target.side}
                  </label>
                );
              })}
            </div>
            {!targeting.options.length && <p>No available targets.</p>}
          </fieldset>
        ))}
      {notice && (
        <p role="status" className="notice">
          {notice}
        </p>
      )}
      <div className="toolbar">
        <button
          disabled={disabled || !action}
          onClick={async () => {
            if (!action) return;
            try {
              const preview = await api.previewBattleAction(campaign, action);
              setNotice(
                `${preview.dice} server accuracy dice. ${preview.warnings.join(" ")}`,
              );
            } catch (error) {
              setNotice(errorOf(error).message);
            }
          }}
        >
          Preview target legality and accuracy
        </button>
        <button
          className="primary"
          disabled={disabled || !action}
          onClick={() => action && void execute(action)}
        >
          {mode === "reaction"
            ? "Roll targeted reaction"
            : "Roll targeted move"}
        </button>
      </div>
    </section>
  );
}

export default function AdvancedTargeting(props: Props) {
  const { campaign, playerId } = props;
  const battle = campaign.battle;
  const flow = battle?.flow;
  if (!supportsAdvancedTargeting(campaign.engine) || !battle?.active || !flow) {
    return null;
  }
  const gm = campaign.gm_id === playerId;
  const active = battle.combatants.filter(
    (pokemon) =>
      pokemon.deployed &&
      pokemon.hp > 0 &&
      pokemon.available_round <= battle.round,
  );
  const owned = active.filter((pokemon) => gm || pokemon.owner_id === playerId);
  if (flow.tactics?.enabled && flow.window) {
    return owned.length ? (
      <TargetedMove
        key={`${battle.id}:${flow.turn}:${flow.queue[0]?.target_id}`}
        {...props}
        active={owned}
        mode="reaction"
      />
    ) : null;
  }
  if (flow.queue.length) return null;
  const ambush =
    !flow.started &&
    flow.turn === 0 &&
    flow.completion?.blocks?.includes("MOVE-A52")
      ? owned.filter((pokemon) => {
          const state = flow.completion.ambush?.[pokemon.id];
          return state
            ? !state.used
            : battleSheet(campaign, pokemon.id)?.moves.includes("Ambush");
        })
      : [];
  const adjudication = !battle.automatic_validation;
  const casters = adjudication ? owned : ambush;
  return (
    <>
      {gm && (
        <RangeEditor
          key={battle.id}
          active={active}
          ranges={flow.ranges ?? {}}
          execute={props.execute}
          disabled={props.disabled}
        />
      )}
      {casters.length > 0 && (
        <TargetedMove
          key={`${battle.id}:${adjudication ? "adjudication" : "ambush"}`}
          {...props}
          active={casters}
          mode={adjudication ? "adjudication" : "ambush"}
        />
      )}
    </>
  );
}
