import { useEffect, useId, useMemo, useRef, useState } from "react";
import { Dices } from "lucide-react";
import { api, errorOf } from "./api";
import BattleTargetFormation from "./BattleTargetFormation";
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
    <div className="journal-composer battle-move-declaration">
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
        opensDialog
        activePokemon={battleAppearance(battle, actor).name}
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
  const { mode, label } = targeting;
  const requiresGm = !!targeting.requiresGm && playerId !== campaign.gm_id;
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
      else setRejected("The server did not accept this action. Try again.");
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
        ) : (
          <>
            {requiresGm ? (
              <p>Only the GM can record the randomly selected foe.</p>
            ) : mode === "self" || mode === "automatic" ? (
              <p>
                {mode === "self"
                  ? `Targets ${battleAppearance(battle, actor).name}.`
                  : label || "The server determines the affected targets."}
              </p>
            ) : null}
            <BattleTargetFormation
              campaign={campaign}
              catalog={catalog}
              playerId={playerId}
              targeting={targeting}
              selectedIds={selectedIds}
              groupName={titleId}
              disabled={disabled || submitting}
              requiresGm={requiresGm}
              onToggle={(id) => {
                setRejected("");
                setTargets((selected) =>
                  mode === "single"
                    ? [id]
                    : selected.includes(id)
                      ? selected.filter((targetId) => targetId !== id)
                      : [...selected, id],
                );
              }}
            />
          </>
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
