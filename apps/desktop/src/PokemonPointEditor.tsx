import { useCharacterSession } from "./characterSession";
import { useEffect, useMemo, useRef, useState } from "react";
import { TriangleAlert } from "lucide-react";
import type { Sheet } from "./bindings/Sheet";
import type { WorkflowRequest } from "./bindings/WorkflowRequest";
import type { WorkflowPreview } from "./bindings/WorkflowPreview";
import type { Catalog } from "./catalog";
import { attributes, ranks } from "./catalog";
import { skills } from "./skills";
import { api, desktop, errorOf } from "./api";
import { previewPoints } from "./previewPoints";
import "./PokemonPointEditor.css";

export function pointErrors(errors: string[]) {
  const rank = errors.find(
    (message) =>
      message.startsWith("Your trainer must reach ") ||
      message === "Cannot train a Pokemon above its trainer's rank",
  );
  const tp = errors.find((message) =>
    /^Need \d+ (TP\. Available |Training Points; available )/.test(message),
  );
  return {
    rank,
    tp,
    other: errors.filter((message) => message !== rank && message !== tp),
  };
}

function PointLabel({ label, message }: { label: string; message?: string }) {
  return (
    <span className="point-label">
      {label}
      {message && (
        <>
          <button
            type="button"
            className="point-danger"
            aria-label={label + ": " + message}
            onClick={(event) => event.currentTarget.focus()}
          >
            <TriangleAlert size={17} aria-hidden="true" />
          </button>
          <span className="point-explanation" aria-hidden="true">
            {message}
          </span>
        </>
      )}
    </span>
  );
}

export function pointWarnings(warnings: string[]) {
  return warnings
    .filter((w) =>
      /budget exceeded|allocation must keep|allocation exceeds|^Skill .*must be between/.test(
        w,
      ),
    )
    .map((w) =>
      w
        .replace(
          /^(.+) allocation must keep the trained score between .+ and (\d+)$/,
          "$1 exceeds the usual trained limit of $2",
        )
        .replace(
          /^Skill (.+) must be between 0 and (\d+)$/,
          "$1 exceeds the usual skill limit of $2",
        ),
    );
}
type Props = {
  sheet: Sheet;
  trainer: Sheet;
  catalog: Catalog;
  rankUp: boolean;
  onClose: () => void;
  onSaved: (sheet: Sheet) => Promise<void>;
};
export function pointRequest(
  sheet: Sheet,
  trainer: Sheet,
  catalog: Catalog,
  draft: Sheet = sheet,
  rankUp = false,
  operationId: string = crypto.randomUUID(),
): WorkflowRequest {
  const original = sheet.workflow;
  const build = draft.workflow;
  const retraining =
    !!build &&
    !!original &&
    [original.allocations, original.socials, sheet.skills].some((pool, i) =>
      Object.entries(pool).some(
        ([key, value]) =>
          (value ?? 0) >
          ([build.allocations, build.socials, draft.skills][i][key] ?? 0),
      ),
    );
  return {
    operation_id: operationId,
    expected_revision: sheet.revision,
    trainer_revision: trainer.revision,
    rules_version: 1,
    catalog_hash: catalog.hash,
    kind: rankUp ? "rank_up_allocate" : retraining ? "retrain" : "allocate",
    sheet: {
      ...draft,
      rank: rankUp
        ? (ranks[ranks.indexOf(sheet.rank) + 1] ?? sheet.rank)
        : sheet.rank,
    },
    move_name: "",
    replacement: "",
    method: "overcap",
    target_species: "",
    amount: 0,
    reason: rankUp ? "Rank up and assign points" : "Adjust Pokemon points",
  };
}
export default function PokemonPointEditor({
  sheet,
  trainer,
  catalog,
  rankUp,
  onClose,
  onSaved,
}: Props) {
  const { campaign, readOnly, send } = useCharacterSession();
  const [draft, setDraft] = useState(() => structuredClone(sheet));
  const [preview, setPreview] = useState<WorkflowPreview | null>(null);
  const [pending, setPending] = useState(true);
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState("");
  const dialog = useRef<HTMLDivElement>(null);
  const sequence = useRef(0);
  const operation = useRef(crypto.randomUUID());
  const original = sheet.workflow;
  const build = draft.workflow;
  const nextRank = ranks[ranks.indexOf(sheet.rank) + 1];
  const request = useMemo(
    () =>
      pointRequest(sheet, trainer, catalog, draft, rankUp, operation.current),
    [sheet, trainer, catalog, draft, rankUp],
  );
  const retraining = request.kind === "retrain";

  useEffect(() => {
    const active = document.activeElement as HTMLElement | null;
    dialog.current?.focus();
    return () => active?.focus();
  }, []);
  useEffect(() => {
    const current = ++sequence.current;
    setPending(true);
    setError("");
    const timer = window.setTimeout(() => {
      (desktop
        ? campaign
          ? api.previewCampaignWorkflow(campaign, request)
          : Promise.reject({
              code: "campaign_required",
              message: "Open a campaign to check character changes.",
              conflicts: [],
            })
        : previewPoints(request, sheet, trainer)
      )
        .then((result) => {
          if (sequence.current === current) setPreview(result);
        })
        .catch((e) => {
          if (sequence.current === current) {
            setPreview(null);
            setError(errorOf(e).message);
          }
        })
        .finally(() => {
          if (sequence.current === current) setPending(false);
        });
    }, 180);
    return () => {
      window.clearTimeout(timer);
      sequence.current++;
    };
  }, [request, sheet, trainer, campaign]);

  const change = (
    pool: "Attributes" | "Socials" | "Skills",
    key: string,
    value: number,
  ) => {
    if (!Number.isSafeInteger(value) || value < 0 || !build) return;
    setPending(true);
    setDraft((current) =>
      pool === "Skills"
        ? { ...current, skills: { ...current.skills, [key]: value } }
        : {
            ...current,
            workflow: {
              ...current.workflow!,
              [pool === "Attributes" ? "allocations" : "socials"]: {
                ...(pool === "Attributes"
                  ? current.workflow!.allocations
                  : current.workflow!.socials),
                [key]: value,
              },
            },
          },
    );
  };
  const save = async () => {
    if (
      !preview ||
      readOnly ||
      pending ||
      saving ||
      preview.errors.length ||
      preview.approvals.length
    )
      return;
    setSaving(true);
    setError("");
    try {
      const result = desktop
        ? (await send!({ type: "commit_workflow", request })).sheets[sheet.id]!
        : preview.sheet;
      await onSaved(result);
      onClose();
    } catch (e) {
      setError(errorOf(e).message);
      setSaving(false);
    }
  };
  const warnings = pointWarnings(preview?.warnings ?? []);
  const { rank, tp, other } = pointErrors(preview?.errors ?? []);
  const pools = [
    {
      name: "Attributes" as const,
      keys: attributes,
      values: build?.allocations ?? {},
    },
    {
      name: "Socials" as const,
      keys: ["Tough", "Cool", "Beauty", "Cute", "Clever"],
      values: build?.socials ?? {},
    },
    {
      name: "Skills" as const,
      keys: [...new Set([...skills, ...Object.keys(draft.skills)])],
      values: draft.skills,
    },
  ];
  return (
    <div
      className="point-editor-backdrop"
      onMouseDown={(e) => {
        if (e.target === e.currentTarget && !saving) onClose();
      }}
    >
      <div
        className="point-editor"
        role="dialog"
        aria-modal="true"
        aria-labelledby="point-editor-title"
        aria-describedby="point-editor-description"
        tabIndex={-1}
        ref={dialog}
        onKeyDown={(e) => {
          if (e.key === "Escape" && !saving) {
            e.stopPropagation();
            onClose();
          }
          if (e.key === "Tab") {
            const nodes = dialog.current?.querySelectorAll<HTMLElement>(
              'button:not(:disabled), input:not(:disabled), [tabindex="0"]',
            );
            if (!nodes?.length) {
              e.preventDefault();
              return;
            }
            const first = nodes[0],
              last = nodes[nodes.length - 1];
            if (
              e.shiftKey &&
              (document.activeElement === first ||
                document.activeElement === dialog.current)
            ) {
              e.preventDefault();
              last.focus();
            } else if (
              !e.shiftKey &&
              (document.activeElement === last ||
                document.activeElement === dialog.current)
            ) {
              e.preventDefault();
              first.focus();
            }
          }
        }}
      >
        <header className="point-editor-header">
          <div>
            <span className="point-editor-eyebrow">
              {sheet.name} · Pokémon development
            </span>
            <h2 id="point-editor-title">
              {rankUp ? "Rank up & allocate" : "Allocate points"}
            </h2>
            <p id="point-editor-description">
              Effective scores include species baselines and ability modifiers.
            </p>
          </div>
          <button
            type="button"
            className="point-editor-close"
            aria-label="Close point editor"
            disabled={saving}
            onClick={onClose}
          >
            ×
          </button>
        </header>
        <div className="point-editor-body">
          <div className="point-editor-summary">
            <div>
              <PointLabel label="Rank" message={rank} />
              <strong>
                {sheet.rank}
                {rankUp && <> → {nextRank ?? "Maximum rank"}</>}
              </strong>
            </div>
            <div>
              <PointLabel label="Training Points" message={tp} />
              <strong>
                {original?.training_points ?? sheet.xp} <small>balance</small>
              </strong>
            </div>
            <div>
              <span>{retraining ? "Retraining cost" : "Cost"}</span>
              <strong>
                {pending ? "…" : (preview?.cost ?? "—")} <small>TP</small>
              </strong>
            </div>
            <div>
              <span>After saving</span>
              <strong>
                {pending
                  ? "…"
                  : preview
                    ? (original?.training_points ?? sheet.xp) - preview.cost
                    : "—"}{" "}
                <small>TP</small>
              </strong>
            </div>
          </div>
          {retraining && (
            <p className="point-editor-notice">
              Reducing assigned points counts as retraining and costs{" "}
              {preview?.cost ?? "…"} TP.
            </p>
          )}
          <p className="point-editor-hint">
            You can save points above the normal limits. Amber highlights show
            where you’ve gone over.
          </p>
          <div className="point-editor-pools">
            {pools.map((pool) => (
              <section
                className="point-editor-pool"
                key={pool.name}
                aria-labelledby={`point-pool-${pool.name}`}
              >
                <div className="point-editor-pool-heading">
                  <h3 id={`point-pool-${pool.name}`}>{pool.name}</h3>
                  <span
                    className={
                      (preview?.remaining[pool.name] ?? 0) < 0
                        ? "point-editor-warning"
                        : "point-editor-remaining"
                    }
                  >
                    {pending
                      ? "Calculating…"
                      : preview?.remaining[pool.name] == null
                        ? "—"
                        : preview.remaining[pool.name]! < 0
                          ? `${-preview.remaining[pool.name]!} over budget`
                          : `${preview.remaining[pool.name]} remaining`}
                  </span>
                </div>
                <div className="point-editor-grid">
                  {pool.keys.map((key) => {
                    const value = pool.values[key] ?? 0;
                    const capWarning = warnings.find((w) =>
                      w.startsWith(key + " "),
                    );
                    const effective =
                      pool.name === "Skills"
                        ? (preview?.sheet.skills[key] ?? 0)
                        : preview?.sheet.stats[key];
                    return (
                      <div
                        className={`point-editor-stat${capWarning ? " point-editor-stat-over" : ""}`}
                        key={key}
                      >
                        <div>
                          <label htmlFor={`point-${pool.name}-${key}`}>
                            {key}
                          </label>
                          <small>
                            Effective{" "}
                            <b>{pending ? "…" : (effective ?? "—")}</b>
                            {pool.name === "Attributes" &&
                              !pending &&
                              preview && (
                                <>
                                  {" "}
                                  · Base {preview.baselines[key] ?? "—"} ·
                                  Modifier {preview.modifiers[key] ?? 0}
                                </>
                              )}
                          </small>
                          {capWarning && (
                            <small className="point-editor-warning">
                              {capWarning}
                            </small>
                          )}
                        </div>
                        <div className="point-editor-stepper">
                          <button
                            type="button"
                            aria-label={`Decrease ${key}`}
                            disabled={
                              saving ||
                              value === 0 ||
                              !build ||
                              (rankUp &&
                                value <=
                                  ((pool.name === "Attributes"
                                    ? original?.allocations
                                    : pool.name === "Socials"
                                      ? original?.socials
                                      : sheet.skills)?.[key] ?? 0))
                            }
                            onClick={() => change(pool.name, key, value - 1)}
                          >
                            −
                          </button>
                          <input
                            id={`point-${pool.name}-${key}`}
                            aria-label={`${key} invested points`}
                            type="number"
                            min="0"
                            step="1"
                            value={value}
                            disabled={saving || !build}
                            onChange={(e) =>
                              change(pool.name, key, Number(e.target.value))
                            }
                          />
                          <button
                            type="button"
                            aria-label={`Increase ${key}`}
                            disabled={saving || !build}
                            onClick={() => change(pool.name, key, value + 1)}
                          >
                            +
                          </button>
                        </div>
                      </div>
                    );
                  })}
                </div>
              </section>
            ))}
          </div>
          <div aria-live="polite" className="point-editor-messages">
            {error && (
              <p role="alert" className="point-editor-error">
                {error}
              </p>
            )}
            {other.map((message, i) => (
              <p className="point-editor-error" key={`error-${i}`}>
                {message}
              </p>
            ))}
            {preview?.approvals.map((message, i) => (
              <p className="point-editor-notice" key={`approval-${i}`}>
                Approval required: {message}
              </p>
            ))}
            {preview?.warnings
              .filter(
                (w) => !pointWarnings([w]).length && !w.includes("unallocated"),
              )
              .map((message, i) => (
                <p className="point-editor-warning" key={`warning-${i}`}>
                  {message}
                </p>
              ))}
            {!build && (
              <p className="point-editor-error">
                Review this sheet in the sheet editor before allocating points.
              </p>
            )}
          </div>
        </div>
        <footer className="point-editor-footer">
          <span role="status">
            {saving
              ? "Saving…"
              : pending
                ? "Checking allocations…"
                : error ||
                  other[0] ||
                  preview?.approvals[0] ||
                  (rank && tp
                    ? "Check rank and training points"
                    : rank
                      ? "Check trainer rank"
                      : tp
                        ? "Check training points"
                        : "") ||
                  (warnings.length
                    ? "Above normal limits · Saving allowed"
                    : "Ready to save")}
          </span>
          <div>
            <button type="button" disabled={saving} onClick={onClose}>
              Cancel
            </button>
            <button
              type="button"
              className="point-editor-save"
              disabled={
                saving ||
                readOnly ||
                pending ||
                !preview ||
                !build ||
                !!preview.errors.length ||
                !!preview.approvals.length
              }
              onClick={save}
            >
              {saving ? "Saving…" : rankUp ? "Rank up & save" : "Save points"}
            </button>
          </div>
        </footer>
      </div>
    </div>
  );
}
