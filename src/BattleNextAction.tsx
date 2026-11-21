import { supportsAdvancedTargeting } from "./AdvancedTargeting";
import { useEffect, useState, type ReactNode } from "react";
import { api } from "./api";
import type { Action } from "./bindings/Action";
import type { AppError } from "./bindings/AppError";
import type { Campaign } from "./bindings/Campaign";
import type { Combatant } from "./bindings/Combatant";
import type { QueuedAction } from "./bindings/QueuedAction";
import type { Catalog } from "./catalog";
import { battleSheet } from "./sheets";
import { abilityDecisionNeedsGm } from "./AbilityControls";

type Reaction = { label: string; action: Action };

function reactionChoice(
  defender: Combatant,
  kind: "evade" | "clash" | "move",
  move = "",
): Reaction {
  return {
    label:
      kind === "evade"
        ? "Evade"
        : kind === "clash"
          ? `Clash with ${move}`
          : move,
    action: {
      type: "react",
      combatant_id: defender.id,
      kind,
      move_name: move,
      reason: "Battle reaction",
    },
  };
}

export default function BattleNextAction({
  campaign,
  catalog,
  playerId,
  disabled,
  error,
  execute,
  chooseMove,
  composer,
}: {
  campaign: Campaign;
  catalog: Catalog;
  playerId: string;
  disabled: boolean;
  error: AppError | null;
  execute: (action: Action) => Promise<boolean>;
  chooseMove: (combatantId: string) => void;
  composer?: ReactNode;
}) {
  const battle = campaign.battle;
  const flow = battle?.active ? battle.flow : null;
  const pokemon = (id?: string) => battle?.combatants.find((p) => p.id === id);
  const turn = pokemon(flow?.order[flow.cursor]);
  const pending = flow?.queue[0];
  const incoming = flow?.window
    ? flow.tactics?.enabled
      ? pending
      : flow.queue.at(-1)
    : undefined;
  const defender = pokemon(incoming?.target_id);
  const gm = campaign.gm_id === playerId;
  const canRespond = !!defender && (gm || defender.owner_id === playerId);
  const fieldEvent = flow?.battlefield?.enabled && flow.battlefield.events[0];
  const abilityEvent = flow?.ability_rules && flow.ability_events[0];
  const [checked, setChecked] = useState<{
    campaign: Campaign;
    action: QueuedAction;
    choices: Reaction[];
  }>();
  useEffect(() => {
    if (
      !incoming ||
      !defender ||
      !canRespond ||
      disabled ||
      fieldEvent ||
      abilityEvent
    )
      return;
    let stale = false;
    const moves = [...new Set(battleSheet(campaign, defender.id)?.moves ?? [])];
    const candidates = [
      reactionChoice(defender, "evade"),
      ...moves
        .filter(
          (name) =>
            catalog.moves.find((m) => m.Name === name)?.Category !== "Support",
        )
        .map((name) => reactionChoice(defender, "clash", name)),
      ...moves.map((name) => reactionChoice(defender, "move", name)),
    ];
    void Promise.allSettled(
      candidates.map(async (option) => {
        await api.previewBattleAction(campaign, option.action);
        return option;
      }),
    ).then((results) => {
      if (!stale)
        setChecked({
          campaign,
          action: incoming,
          choices: results.flatMap((result) =>
            result.status === "fulfilled" ? [result.value] : [],
          ),
        });
    });
    return () => {
      stale = true;
    };
  }, [
    campaign,
    catalog,
    incoming,
    defender,
    canRespond,
    disabled,
    fieldEvent,
    abilityEvent,
  ]);

  if (!battle?.active || !flow) return null;

  const owner = (p?: Combatant) => {
    if (!p) return "the GM";
    if (p.owner_id === playerId) return "you";
    if (p.owner_id === campaign.gm_id) return "the GM";
    const trainer = campaign.sheets[p.sheet_id]?.trainer_id;
    return (trainer && campaign.sheets[trainer]?.name) || `${p.name}’s Trainer`;
  };
  const who = (p?: Combatant) =>
    p?.owner_id === playerId
      ? `You can act for ${p.name}.`
      : `Waiting for ${owner(p)}.${gm && p ? " You can resolve this as GM." : ""}`;
  const button = (label: string, action: Action, primary = true) => (
    <button
      className={primary ? "primary" : undefined}
      disabled={disabled}
      onClick={() => void execute(action)}
    >
      {label}
    </button>
  );
  const latest = campaign.events.at(-1);
  let stage: string;
  let headline: string;
  let detail: string;
  let controls;
  let moveComposer;
  let targets: ReactNode;

  if (abilityEvent || fieldEvent) {
    const privateDecision =
      abilityEvent && abilityEvent.kind.startsWith("info-");
    const decider = abilityEvent
      ? abilityDecisionNeedsGm(abilityEvent.kind) || privateDecision
        ? undefined
        : pokemon(abilityEvent.combatant_id)
      : fieldEvent && ["heal", "weather-choice"].includes(fieldEvent.kind)
        ? pokemon(fieldEvent.target)
        : undefined;
    const anchor = privateDecision
      ? "#battle-private-information"
      : abilityEvent
        ? "#battle-abilities"
        : "#battlefield-controls";
    stage = "Resolve a trigger";
    headline = privateDecision
      ? "A private decision is pending"
      : abilityEvent
        ? `${abilityEvent.ability} needs a decision`
        : "A battlefield effect needs a decision";
    detail = decider
      ? who(decider)
      : gm
        ? "You can resolve this as GM."
        : "Waiting for the GM.";
    controls = (gm || decider?.owner_id === playerId) && (
      <a href={anchor}>Go to trigger controls</a>
    );
  } else if (incoming && defender) {
    stage = "Reaction";
    headline = `${pokemon(incoming.actor_id)?.name ?? "A Pokémon"} used ${incoming.move_name} on ${defender.name}`;
    detail = who(defender);
    if (canRespond) {
      const choices =
        checked?.campaign === campaign && checked.action === incoming
          ? checked.choices
          : undefined;
      controls = (
        <>
          {choices?.map((choice, index) => (
            <span key={choice.label}>
              {button(choice.label, choice.action, index === 0)}
            </span>
          ))}
          {button(
            "Pass reaction",
            {
              type: "pass_reaction",
              combatant_id: defender.id,
              reason: "Pass reaction",
            },
            false,
          )}
          {!choices && !disabled && (
            <span className="muted">Checking available reactions…</span>
          )}
          {choices?.length === 0 && (
            <span className="muted">No reactions confirmed.</span>
          )}
          <a href="#battle-turn-controls">More reaction options</a>
        </>
      );
    }
  } else if (pending) {
    const attacker = pokemon(pending.actor_id);
    const target = pokemon(pending.target_id);
    const category = catalog.moves.find(
      (move) => move.Name === pending.move_name,
    )?.Category;
    const support =
      category === "Support" ||
      (flow.special?.enabled &&
        (pending.move_name === "Present" ||
          (pending.move_name === "Bide" &&
            (flow.special.bides[pending.actor_id]?.received ?? 0) < 2)));
    const damage = !pending.field_scope && !pending.damage_done && !support;
    const specialRuling =
      pending.move_name === "Judgment" &&
      pending.damage_done &&
      flow.completion?.blocks.includes("MOVE-A47");
    const modifiers = pending.damage_modifiers ?? [0, 0, 0];
    const requiresGm =
      specialRuling || (damage && modifiers.some((value) => value !== 0));
    stage = damage ? "Damage" : "Move effects";
    headline = specialRuling
      ? "Judgment needs a GM ruling"
      : pending.damage_done && target
        ? `${target.name} took ${pending.damage} damage from ${pending.move_name}`
        : damage
          ? `Resolve damage for ${pending.move_name}${pending.targets.length > 1 && target ? ` on ${target.name}` : ""}`
          : `Resolve effects for ${pending.move_name}`;
    detail = requiresGm
      ? gm
        ? "You can resolve this as GM."
        : "Waiting for the GM."
      : who(attacker);
    if (pending.targets.length > 1) {
      targets = (
        <ul className="battle-action-targets" aria-label="Move targets">
          {pending.targets.map((impact) => (
            <li key={impact.target_id}>
              {pokemon(impact.target_id)?.name ?? impact.target_id} ·{" "}
              {impact.avoided
                ? "avoided"
                : impact.resolved
                  ? "resolved"
                  : impact.target_id === pending.target_id
                    ? "current target"
                    : "pending"}
            </li>
          ))}
        </ul>
      );
    }
    if (gm || (!requiresGm && attacker?.owner_id === playerId)) {
      controls = (
        <>
          {specialRuling ? (
            <a href="#battle-judgment">Go to Judgment ruling</a>
          ) : damage ? (
            button("Roll damage", {
              type: "damage",
              combatant_id: pending.actor_id,
              sequence: pending.sequence,
              pool_modifier: modifiers[0],
              success_modifier: modifiers[1],
              damage_modifier: modifiers[2],
              reason: "Resolve damage",
            })
          ) : (
            (!pending.field_scope || flow.battlefield?.enabled) &&
            button("Resolve effects", {
              type: "resolve_effect",
              sequence: pending.sequence,
              reason: "Resolve move effects",
            })
          )}
          {!specialRuling && (
            <a href="#battle-turn-controls">More resolution options</a>
          )}
          {!specialRuling && flow.special?.enabled && (
            <a href="#battle-special-moves">Move choices</a>
          )}
        </>
      );
    }
  } else if (!flow.started) {
    const ready = battle.combatants.filter(
      (p) => p.deployed && p.hp > 0 && p.available_round <= battle.round,
    );
    const waiting = ready.filter((p) => !p.initiative_rolled);
    const mine = waiting.filter((p) => gm || p.owner_id === playerId);
    stage = "Initiative";
    headline = waiting.length ? "Roll initiative" : "Confirm the turn order";
    detail = waiting.length
      ? `Still waiting: ${waiting.map((p) => p.name).join(", ")}.`
      : "The GM can start the first turn.";
    controls = waiting.length
      ? mine.map((p) => (
          <span key={p.id}>
            {button(`Roll for ${p.name}`, {
              type: "initiative",
              combatant_id: p.id,
            })}
          </span>
        ))
      : gm && button("Start turns", { type: "start_turns" });
  } else if (turn) {
    stage = "Declare a move";
    headline = `${turn.name}’s turn`;
    detail = who(turn);
    if (gm || turn.owner_id === playerId) {
      moveComposer = composer;
      controls = (
        <>
          {!composer && (
            <button
              className="primary"
              disabled={disabled}
              onClick={() => chooseMove(turn.id)}
            >
              Choose a move
            </button>
          )}
          {supportsAdvancedTargeting(campaign.engine) && (
            <a href="#battle-targeting">Multi-target moves</a>
          )}
          {gm &&
            flow.completion?.blocks.includes("MOVE-A47") &&
            battleSheet(campaign, turn.id)?.moves.includes("Judgment") &&
            flow.completion.judgment_prepared?.[turn.id]?.turn !==
              flow.turn && <a href="#battle-judgment">Prepare Judgment</a>}
          {button(
            "Hold / skip turn",
            {
              type: "pass_turn",
              combatant_id: turn.id,
              reason: "Hold or skip turn",
            },
            false,
          )}
          <a href="#battle-turn-controls">Turn options</a>
        </>
      );
    }
  } else {
    stage = "Round complete";
    headline = `Round ${battle.round} actions complete`;
    detail = "The GM can advance the round or resolve held turns.";
    controls = gm && (
      <>
        {button("Advance round", { type: "next_round" })}
        <a href="#battle-turn-controls">Review turn options</a>
      </>
    );
  }

  return (
    <section
      className="panel battle-next-action"
      aria-label="Battle next action"
    >
      <div className="battle-next-status" role="status" aria-atomic="true">
        <span className="eyebrow">Next up · {stage}</span>
        <h2>{headline}</h2>
        <p>{detail}</p>
      </div>
      {error && (
        <p role="alert" className="battle-next-error">
          {error.message}
        </p>
      )}
      {moveComposer && latest && (
        <div className="battle-next-event battle-next-event-compact">
          <details>
            <summary>
              <strong>Latest</strong> {latest.description}
            </summary>
          </details>
          <a href="#battle-event-log">View log</a>
        </div>
      )}
      {moveComposer}
      {targets}
      {controls && (
        <div className="toolbar battle-next-controls">{controls}</div>
      )}
      {!moveComposer && latest && (
        <div className="battle-next-event">
          <p>
            <strong>Latest:</strong> {latest.description}
          </p>
          <a href="#battle-event-log">View log</a>
        </div>
      )}
    </section>
  );
}
