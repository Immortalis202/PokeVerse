import { genderLabel } from "./sheets";
import { useEffect, useState } from "react";
import type { Campaign } from "./bindings/Campaign";
import type { WorkflowPreview } from "./bindings/WorkflowPreview";
import type { Action } from "./bindings/Action";
import { api, errorOf } from "./api";
export default function WorkflowRoom({
  campaign,
  playerId,
  execute,
  disabled,
}: {
  campaign: Campaign;
  playerId: string;
  execute: (a: Action) => Promise<boolean>;
  disabled: boolean;
}) {
  const [reason, setReason] = useState("");
  const [decisionReasons, setDecisionReasons] = useState<
    Record<string, string>
  >({});
  const [profile, setProfile] = useState(campaign.rules_profile);
  const [previews, setPreviews] = useState<Record<string, WorkflowPreview>>({});
  const [error, setError] = useState("");
  const gm = campaign.gm_id === playerId;
  useEffect(() => {
    setPreviews({});
    setError("");
    setProfile(campaign.rules_profile);
    let cancelled = false;
    Promise.all(
      campaign.proposals.map(
        async (p) =>
          [
            p.id,
            await api.previewCampaignWorkflow(campaign, p.request),
          ] as const,
      ),
    )
      .then((values) => {
        if (!cancelled) setPreviews(Object.fromEntries(values));
      })
      .catch((e) => {
        if (!cancelled) setError(errorOf(e).message);
      });
    return () => {
      cancelled = true;
    };
  }, [campaign]);
  return (
    <div className="panel workflow-review">
      <h2>
        {gm
          ? `GM review · ${campaign.proposals.length} pending`
          : "My progression requests"}
      </h2>
      <p>Changes that need the GM wait here until they accept them.</p>
      {error && <div className="error">{error}</div>}
      {gm && (
        <label>
          Profile-change reason
          <input
            maxLength={1000}
            value={reason}
            onChange={(e) => setReason(e.target.value)}
          />
        </label>
      )}
      {campaign.proposals.length === 0 && (
        <p className="workflow-empty">No requests are waiting for review.</p>
      )}
      {campaign.proposals.map((p) => {
        const preview = previews[p.id];
        const current = campaign.sheets[p.request.sheet.id];
        const decisionReason = decisionReasons[p.id] ?? "";
        return (
          <details className="workflow-request" key={p.id} open>
            <summary>
              {p.request.sheet.name} · {p.request.kind}
            </summary>
            <p>{p.request.reason}</p>
            <p>
              Sheet revision {p.request.expected_revision} · Trainer revision{" "}
              {p.request.trainer_revision ?? "—"}
            </p>
            {preview && (
              <>
                {current ? (
                  <div>
                    <strong>Current → proposed</strong>
                    <p>
                      Rank: {current.rank} → {preview.sheet.rank} · HP:{" "}
                      {current.hp}/{current.max_hp} → {preview.sheet.hp}/
                      {preview.sheet.max_hp}
                    </p>
                    <p>
                      Attributes:{" "}
                      {Object.keys({ ...current.stats, ...preview.sheet.stats })
                        .map(
                          (k) =>
                            `${k} ${current.stats[k] ?? 0} → ${preview.sheet.stats[k] ?? 0}`,
                        )
                        .join(" · ")}
                    </p>
                    <p>
                      Skills:{" "}
                      {Object.keys({
                        ...current.skills,
                        ...preview.sheet.skills,
                      })
                        .map(
                          (k) =>
                            `${k} ${current.skills[k] ?? 0} → ${preview.sheet.skills[k] ?? 0}`,
                        )
                        .join(" · ")}
                    </p>
                    <p>
                      Moves: {current.moves.join(", ") || "none"} →{" "}
                      {preview.sheet.moves.join(", ") || "none"}
                    </p>
                    <p>
                      Ability: {current.ability || "none"} →{" "}
                      {preview.sheet.ability || "none"}
                    </p>
                    <p>
                      Inventory:{" "}
                      {Object.entries(current.inventory)
                        .map(([k, v]) => `${k} ${v}`)
                        .join(", ") || "none"}{" "}
                      →{" "}
                      {Object.entries(preview.sheet.inventory)
                        .map(([k, v]) => `${k} ${v}`)
                        .join(", ") || "none"}
                    </p>
                  </div>
                ) : (
                  <p className="error">
                    No prior sheet is available for comparison.
                  </p>
                )}
                <p>
                  Cost {preview.cost} TP · Result {preview.sheet.rank} · HP{" "}
                  {preview.sheet.hp}/{preview.sheet.max_hp} · TP{" "}
                  {preview.sheet.workflow?.training_points}
                </p>
                {preview.sheet.kind === "pokemon" && (
                  <p>Gender: {genderLabel(preview.sheet)}</p>
                )}
                {!current && (
                  <>
                    {" "}
                    <p>
                      Attributes:{" "}
                      {Object.entries(preview.sheet.stats)
                        .map(([k, v]) => `${k} ${v}`)
                        .join(" · ")}
                    </p>
                    <p>
                      Skills:{" "}
                      {Object.entries(preview.sheet.skills)
                        .map(([k, v]) => `${k} ${v}`)
                        .join(" · ")}
                    </p>
                    <p>
                      Moves: {preview.sheet.moves.join(", ") || "none"} ·
                      Ability: {preview.sheet.ability}
                    </p>
                    <p>
                      Inventory:{" "}
                      {Object.entries(preview.sheet.inventory)
                        .map(([k, v]) => `${k} ${v}`)
                        .join(" · ") || "none"}
                    </p>
                  </>
                )}{" "}
                {preview.warnings.map((warning, i) => (
                  <p role="status" key={i}>
                    Warning: {warning}
                  </p>
                ))}
                {preview.errors.map((e, i) => (
                  <p className="error" key={i}>
                    {e}
                  </p>
                ))}
                {preview.approvals.map((e, i) => (
                  <p key={i}>{e}</p>
                ))}
              </>
            )}
            {gm && (
              <div className="inline">
                <label>
                  Decision reason
                  <input
                    maxLength={1000}
                    value={decisionReason}
                    onChange={(e) =>
                      setDecisionReasons((old) => ({
                        ...old,
                        [p.id]: e.target.value,
                      }))
                    }
                  />
                </label>
                <button
                  disabled={
                    disabled ||
                    !decisionReason.trim() ||
                    !preview ||
                    !!preview.errors.length
                  }
                  onClick={() =>
                    execute({
                      type: "approve_workflow",
                      proposal_id: p.id,
                      accept: true,
                      reason: decisionReason,
                    })
                  }
                >
                  Accept reviewed result
                </button>
                <button
                  disabled={disabled || !decisionReason.trim()}
                  onClick={() =>
                    execute({
                      type: "approve_workflow",
                      proposal_id: p.id,
                      accept: false,
                      reason: decisionReason,
                    })
                  }
                >
                  Reject
                </button>
              </div>
            )}
          </details>
        );
      })}
      {gm && (
        <details>
          <summary>Campaign rules profile</summary>
          <p>
            Change between encounters. Characters with another profile require a
            reviewed rebuild.
          </p>
          <div className="form-grid">
            <label>
              Defenses
              <select
                value={profile.defenses}
                onChange={(e) =>
                  setProfile({ ...profile, defenses: e.target.value })
                }
              >
                <option value="split">Vitality DEF / Insight S.DEF</option>
                <option value="vitality">Vitality for both defenses</option>
              </select>
            </label>
            <label>
              HP rule
              <select
                value={profile.hp}
                onChange={(e) => setProfile({ ...profile, hp: e.target.value })}
              >
                <option value="vitality">Base HP + Vitality</option>
                <option value="highest_limit">
                  Attribute with higher species limit
                </option>
              </select>
            </label>
          </div>
          <button
            disabled={disabled || !!campaign.battle?.active || !reason.trim()}
            onClick={() =>
              execute({ type: "set_rules_profile", profile, reason })
            }
          >
            Set campaign profile
          </button>
        </details>
      )}
    </div>
  );
}
