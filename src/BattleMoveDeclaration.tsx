import { useEffect, useId, useMemo, useRef, useState } from "react";
import { Dices } from "lucide-react";
import { api, errorOf } from "./api";
import {
  battleTargetIds,
  buildBattleDeclaration,
  getBattleTargeting,
} from "./battleTargeting";
import type { Action } from "./bindings/Action";
import type { ActionPreview } from "./bindings/ActionPreview";
import type { AppError } from "./bindings/AppError";
import type { Campaign } from "./bindings/Campaign";
import type { Combatant } from "./bindings/Combatant";
import type { Catalog } from "./catalog";
import MoveCards, { useBattleMoveTarget } from "./MoveCards";
import { battleAppearance, battleSheet } from "./sheets";

type Props = {
  campaign: Campaign;
  catalog: Catalog;
  actor: Combatant;
  playerId: string;
  disabled: boolean;
  error: AppError | null;
  execute: (action: Action) => Promise<boolean>;
};

export default function BattleMoveDeclaration(props: Props) {
  const { campaign, catalog, actor, playerId, disabled } = props;
  const battle = campaign.battle!;
  const [choice, setChoice] = useState<{
    moveName: string;
    opener: HTMLButtonElement;
  }>();
  return (
    <div className="journal-composer">
      <MoveCards
        catalog={catalog}
        knownMoves={battleSheet(campaign, actor.id)?.moves ?? []}
        value={choice?.moveName ?? ""}
        onChange={(moveName, opener) => setChoice({ moveName, opener })}
        disabled={disabled}
        allowCatalog={
          campaign.gm_id === playerId && !battle.automatic_validation
        }
        exclude={battle.flow?.house_rules ? "Mirror Coat" : undefined}
        scrollHand
        opensDialog
      />
      {choice && (
        <TargetDialog
          {...props}
          moveName={choice.moveName}
          opener={choice.opener}
          onClose={() => setChoice(undefined)}
        />
      )}
    </div>
  );
}

function TargetDialog({
  campaign,
  catalog,
  actor,
  playerId,
  disabled,
  error,
  execute,
  moveName,
  opener,
  onClose,
}: Props & {
  moveName: string;
  opener: HTMLButtonElement;
  onClose: () => void;
}) {
  const titleId = useId();
  const dialog = useRef<HTMLDialogElement>(null);
  const title = useRef<HTMLHeadingElement>(null);
  const [targets, setTargets] = useState<string[]>([]);
  const [submitting, setSubmitting] = useState(false);
  const submitLock = useRef(false);
  const [rejected, setRejected] = useState("");
  const [checked, setChecked] = useState<{
    action: Action;
    result?: ActionPreview;
    error?: string;
  }>();
  const { loading, move } = useBattleMoveTarget(catalog, moveName);
  const targeting = useMemo(
    () => getBattleTargeting(campaign, actor, moveName, move),
    [campaign, actor, moveName, move],
  );
  const { mode, label, options, requiredTargetId, maxTargets } = targeting;
  const manual = mode === "single" || mode === "multiple";
  const requiresGm = targeting.requiresGm && playerId !== campaign.gm_id;
  const selectedIds = battleTargetIds(actor.id, targeting, targets) ?? [];
  const action = useMemo(
    () =>
      loading || requiresGm
        ? null
        : buildBattleDeclaration(
            campaign,
            actor.id,
            moveName,
            targeting,
            targets,
          ),
    [loading, requiresGm, campaign, actor.id, moveName, targeting, targets],
  );
  const preview = checked?.action === action ? checked : undefined;

  useEffect(() => {
    const element = dialog.current;
    if (!element) return;
    element.showModal();
    title.current?.focus();
    return () => element.close();
  }, []);

  useEffect(() => {
    const element = dialog.current;
    if (loading || !element?.open) return;
    const focused = document.activeElement;
    if (
      focused !== element &&
      focused !== title.current &&
      focused !== document.body
    )
      return;
    const firstOption = element.querySelector<HTMLInputElement>(
      ".battle-target-options input:enabled",
    );
    (firstOption ?? title.current)?.focus();
  }, [loading]);

  useEffect(() => {
    if (!action) return;
    let stale = false;
    api.previewBattleAction(campaign, action).then(
      (result) => {
        if (!stale) setChecked({ action, result });
      },
      (problem) => {
        if (!stale) setChecked({ action, error: errorOf(problem).message });
      },
    );
    return () => {
      stale = true;
    };
  }, [campaign, action]);

  function close() {
    dialog.current?.close();
    if (opener.isConnected) opener.focus({ preventScroll: true });
    onClose();
  }

  async function confirm() {
    if (submitLock.current || disabled || !action || !preview) return;
    submitLock.current = true;
    setSubmitting(true);
    setRejected("");
    try {
      if (await execute(action)) close();
      else setRejected("The host did not accept this action. Try again.");
    } catch (problem) {
      setRejected(errorOf(problem).message);
    } finally {
      submitLock.current = false;
      setSubmitting(false);
    }
  }

  const battle = campaign.battle!;
  return (
    <dialog
      className="battle-target-dialog"
      ref={dialog}
      aria-labelledby={titleId}
      onCancel={(event) => {
        event.preventDefault();
        if (!submitLock.current) close();
      }}
    >
      <h2 id={titleId} ref={title} tabIndex={-1}>
        Targets for {moveName}
      </h2>
      <div className="battle-target-body">
        {loading ? (
          <p role="status">Loading move details…</p>
        ) : requiresGm ? (
          <p>Only the GM can record the randomly selected foe.</p>
        ) : manual ? (
          <fieldset
            className="battle-target-options"
            disabled={disabled || submitting}
          >
            <legend>
              {label ||
                (mode === "single" ? "Choose a target" : "Choose targets")}
            </legend>
            {options.length === 0 && <p>No eligible Pokémon.</p>}
            {options.map((target) => (
              <label className="battle-target-option" key={target.id}>
                <input
                  type={mode === "single" ? "radio" : "checkbox"}
                  name={titleId}
                  checked={selectedIds.includes(target.id)}
                  disabled={
                    target.id === requiredTargetId ||
                    (maxTargets !== undefined &&
                      selectedIds.length >= maxTargets &&
                      !selectedIds.includes(target.id))
                  }
                  onChange={() => {
                    setRejected("");
                    setTargets((selected) =>
                      mode === "single"
                        ? [target.id]
                        : selected.includes(target.id)
                          ? selected.filter((id) => id !== target.id)
                          : [...selected, target.id],
                    );
                  }}
                />
                <span>
                  <strong>{battleAppearance(battle, target).name}</strong>
                  <small>
                    {target.side}
                    {!target.deployed
                      ? " · Reserve"
                      : target.field_slot !== null
                        ? ` · Slot ${target.field_slot + 1}`
                        : ""}
                  </small>
                </span>
              </label>
            ))}
          </fieldset>
        ) : (
          <p>
            {mode === "self"
              ? `Targets ${battleAppearance(battle, actor).name}.`
              : label || "The host determines the affected targets."}
          </p>
        )}
        {action && (
          <p className="battle-target-preview" role="status">
            {preview?.error ||
              (preview?.result
                ? `${preview.result.dice} accuracy dice`
                : "Checking accuracy…")}
          </p>
        )}
        {!!preview?.result?.warnings.length && (
          <details className="battle-target-notes">
            <summary>Preview details</summary>
            <ul>
              {preview.result.warnings.map((warning) => (
                <li key={warning}>{warning}</li>
              ))}
            </ul>
          </details>
        )}
        {rejected && (
          <p className="battle-next-error" role="alert">
            {error?.message || rejected}
          </p>
        )}
      </div>
      <div className="toolbar battle-target-controls">
        <button type="button" disabled={submitting} onClick={close}>
          Cancel
        </button>
        <button
          type="button"
          className="primary"
          disabled={disabled || submitting || !action || !preview}
          onClick={() => void confirm()}
        >
          <Dices size={16} aria-hidden="true" />{" "}
          {submitting ? "Rolling…" : "Roll accuracy"}
        </button>
      </div>
    </dialog>
  );
}
