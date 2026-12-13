import { genderLabel } from "./sheets";
import { useEffect, useState } from "react";
import type { Campaign } from "./bindings/Campaign";
import type { WorkflowPreview } from "./bindings/WorkflowPreview";
import type { Action } from "./bindings/Action";
import type { Sheet } from "./bindings/Sheet";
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
  const [profile, setProfile] = useState(campaign.rules_profile);
  const [previews, setPreviews] = useState<Record<string, WorkflowPreview>>({});
  const [error, setError] = useState("");
  const gm = campaign.gm_id === playerId;
  useEffect(() => {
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
    <div className="panel">
      <h2>
        {gm
          ? `GM review · ${campaign.proposals.length} pending`
          : "My progression requests"}
      </h2>
      <p>
        Changes that need the GM wait here until they accept them; characters
        moving in from a computer wait here too.
      </p>
      {error && <div className="error">{error}</div>}
      {gm && (
        <label>
          GM decision / profile-change reason
          <input
            maxLength={1000}
            value={reason}
            onChange={(e) => setReason(e.target.value)}
          />
        </label>
      )}
      {campaign.proposals.map((p) => {
        const preview = previews[p.id];
        return (
          <details key={p.id} open>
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
                <p>
                  Cost {preview.cost} TP · Result {preview.sheet.rank} · HP{" "}
                  {preview.sheet.hp}/{preview.sheet.max_hp} · TP{" "}
                  {preview.sheet.workflow?.training_points}
                </p>
                {preview.sheet.kind === "pokemon" && (
                  <p>Gender: {genderLabel(preview.sheet)}</p>
                )}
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
                  Moves: {preview.sheet.moves.join(", ") || "none"} · Ability:{" "}
                  {preview.sheet.ability}
                </p>
                <p>
                  Inventory:{" "}
                  {Object.entries(preview.sheet.inventory)
                    .map(([k, v]) => `${k} ${v}`)
                    .join(" · ") || "none"}
                </p>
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
                <button
                  disabled={
                    disabled ||
                    !reason.trim() ||
                    !preview ||
                    !!preview.errors.length
                  }
                  onClick={() =>
                    execute({
                      type: "approve_workflow",
                      proposal_id: p.id,
                      accept: true,
                      reason,
                    })
                  }
                >
                  Accept reviewed result
                </button>
                <button
                  disabled={disabled || !reason.trim()}
                  onClick={() =>
                    execute({
                      type: "approve_workflow",
                      proposal_id: p.id,
                      accept: false,
                      reason,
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
      {campaign.moves.map((m) => (
        <details key={m.id} open>
          <summary>
            {gm ? "Move request" : "Waiting for the GM"} ·{" "}
            {m.sheets.map((sheet) => sheet.name).join(", ")}
          </summary>
          <p>{m.reason}</p>
          {m.sheets.map((sheet) => (
            <MovedSheet key={sheet.id} sheet={sheet} />
          ))}
          {gm && (
            <div className="inline">
              <button
                disabled={disabled || !reason.trim()}
                onClick={() =>
                  execute({
                    type: "resolve_move",
                    move_id: m.id,
                    accept: true,
                    reason,
                  })
                }
              >
                Accept into the campaign
              </button>
              <button
                disabled={disabled || !reason.trim()}
                onClick={() =>
                  execute({
                    type: "resolve_move",
                    move_id: m.id,
                    accept: false,
                    reason,
                  })
                }
              >
                Reject
              </button>
            </div>
          )}
        </details>
      ))}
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

/** What the GM checks before accepting a character into the campaign. */
function MovedSheet({ sheet }: { sheet: Sheet }) {
  const pairs = (values: Record<string, number | undefined>) =>
    Object.entries(values)
      .map(([k, v]) => `${k} ${v}`)
      .join(" · ") || "none";
  return (
    <div className="list-row">
      <div>
        <strong>
          {sheet.name} · {sheet.kind === "pokemon" ? "Pokémon" : "trainer"} ·{" "}
          {sheet.rank}
        </strong>
        <small>
          HP {sheet.hp}/{sheet.max_hp} · TP{" "}
          {sheet.workflow?.training_points ?? 0} · Ability{" "}
          {sheet.ability || "none"}
        </small>
        <small>Attributes: {pairs(sheet.stats)}</small>
        <small>Skills: {pairs(sheet.skills)}</small>
        <small>Moves: {sheet.moves.join(", ") || "none"}</small>
        <small>Inventory: {pairs(sheet.inventory)}</small>
      </div>
    </div>
  );
}
