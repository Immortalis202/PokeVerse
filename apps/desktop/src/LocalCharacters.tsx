import { useState } from "react";
import type { Campaign } from "./bindings/Campaign";
import type { LocalCharacter } from "./bindings/LocalCharacter";
import type { Sheet } from "./bindings/Sheet";

/** Where one of this computer's characters stands for the open campaign. */
export type LocalPlace =
  | "moved" // moved into a campaign for good; a read-only copy remains
  | "finish" // already in this campaign: finish moving it
  | "waiting" // in a move request the GM has not resolved
  | "elsewhere" // brought into another campaign: finish there
  | "movable"; // in no campaign yet: the GM can accept it here

export function localPlace(
  sheet: Sheet,
  status: LocalCharacter | undefined,
  campaign: Campaign,
  playerId: string,
): LocalPlace {
  if (status?.moved_to) return "moved";
  const here = !!campaign.sheets[sheet.id];
  if (here && (!status?.campaign_id || status.campaign_id === campaign.id))
    return "finish";
  if (
    campaign.moves.some(
      (m) => m.actor_id === playerId && m.sheets.some((s) => s.id === sheet.id),
    )
  )
    return "waiting";
  if (status?.campaign_id && status.campaign_id !== campaign.id)
    return "elsewhere";
  return "movable";
}

/** The characters of this computer's library, for the open campaign: finish
 * moving those already in it (bringing their last local changes), and ask
 * the GM to accept the others. */
export default function LocalCharacters({
  campaign,
  playerId,
  sheets,
  local,
  campaignNames,
  paired,
  disabled,
  onFinish,
  onMove,
}: {
  campaign: Campaign;
  playerId: string;
  sheets: Sheet[];
  local: LocalCharacter[];
  campaignNames: Record<string, string>;
  /** This install acts as another account here: its local changes cannot
   * be brought, only the campaign's version kept. */
  paired: boolean;
  disabled: boolean;
  onFinish: (ids: string[]) => Promise<void>;
  onMove: (ids: string[], reason: string) => Promise<void>;
}) {
  const [selected, setSelected] = useState<string[]>([]);
  const [reason, setReason] = useState("Bringing my characters");
  const status = (id: string) => local.find((l) => l.sheet_id === id);
  const groups: Record<LocalPlace, Sheet[]> = {
    moved: [],
    finish: [],
    waiting: [],
    elsewhere: [],
    movable: [],
  };
  for (const sheet of sheets)
    groups[localPlace(sheet, status(sheet.id), campaign, playerId)].push(sheet);
  const changed = groups.finish.filter((s) => status(s.id)?.changed);
  const label = (s: Sheet) => (
    <>
      {s.name} <span className="muted">{s.kind}</span>
    </>
  );
  const nothing =
    !groups.finish.length &&
    !groups.waiting.length &&
    !groups.elsewhere.length &&
    !groups.movable.length;
  return (
    <div className="panel" aria-label="Characters on this computer">
      <h2>Characters on this computer</h2>
      <p className="muted">
        Characters now live in campaigns on the server. Finish moving the ones
        already in this campaign, or ask the GM to accept new ones. This
        computer keeps a read-only copy.
      </p>
      {nothing && <p>Nothing left to move from this computer.</p>}
      {!!groups.finish.length && (
        <section>
          <h3>Already in this campaign</h3>
          {groups.finish.map((s) => (
            <div className="list-row" key={s.id}>
              <span>{label(s)}</span>
              <span className="pill">
                {status(s.id)?.changed
                  ? "Local changes to bring"
                  : "Up to date"}
              </span>
            </div>
          ))}
          {paired && !!changed.length && (
            <p className="notice">
              This install acts as another account in this campaign, so its
              local changes cannot be brought from here. Finishing keeps the
              campaign&apos;s version.
            </p>
          )}
          <button
            className="primary"
            disabled={disabled}
            onClick={() => onFinish(groups.finish.map((s) => s.id))}
          >
            Finish moving {groups.finish.length}
            {!paired && changed.length
              ? ` (brings ${changed.length} with local changes)`
              : ""}
          </button>
        </section>
      )}
      {!!groups.movable.length && (
        <section>
          <h3>Not in a campaign yet</h3>
          {groups.movable.map((s) => (
            <div className="list-row" key={s.id}>
              <label className="checkbox">
                <input
                  type="checkbox"
                  checked={selected.includes(s.id)}
                  onChange={() =>
                    setSelected((ids) =>
                      ids.includes(s.id)
                        ? ids.filter((x) => x !== s.id)
                        : [...ids, s.id],
                    )
                  }
                />
                {label(s)}
              </label>
            </div>
          ))}
          <label>
            Message to the GM
            <input
              value={reason}
              maxLength={1000}
              onChange={(e) => setReason(e.target.value)}
            />
          </label>
          <button
            disabled={disabled || !selected.length || !reason.trim()}
            onClick={async () => {
              await onMove(selected, reason);
              setSelected([]);
            }}
          >
            {`Ask the GM to move ${selected.length ? `${selected.length} ` : ""}into this campaign`}
          </button>
          <p className="muted">
            A Pokémon moves with its trainer. The GM accepts the characters as
            they are; they then belong to you in this campaign.
          </p>
        </section>
      )}
      {!!groups.waiting.length && (
        <section>
          <h3>Waiting for the GM</h3>
          {groups.waiting.map((s) => (
            <div className="list-row" key={s.id}>
              <span>{label(s)}</span>
            </div>
          ))}
        </section>
      )}
      {!!groups.elsewhere.length && (
        <section>
          <h3>In other campaigns</h3>
          {groups.elsewhere.map((s) => {
            const where = status(s.id)?.campaign_id ?? "";
            return (
              <div className="list-row" key={s.id}>
                <span>{label(s)}</span>
                <span className="muted">
                  {campaignNames[where] ?? "Another campaign"}: open it to
                  finish moving
                </span>
              </div>
            );
          })}
        </section>
      )}
    </div>
  );
}
