import { useState } from "react";
import type { Campaign } from "./bindings/Campaign";
import type { SavedCampaign } from "./bindings/SavedCampaign";
import { lastUpdated } from "./offline";

/** Campaign views saved on this computer, readable offline, each with where
 * it came from and when it was last updated. Saved copies can be deleted;
 * campaigns this computer hosted before the app became a client cannot. */
export default function SavedCampaigns({
  campaigns,
  saved,
  busy,
  onView,
  onDelete,
}: {
  campaigns: Campaign[];
  saved: SavedCampaign[];
  busy: boolean;
  onView: (campaign: Campaign) => void;
  onDelete: (campaignId: string) => void;
}) {
  const [confirming, setConfirming] = useState("");
  const savedById = new Map(saved.map((s) => [s.campaign_id, s]));
  return (
    <div className="panel" aria-label="Saved campaigns">
      <h2>View a saved campaign offline</h2>
      <p className="muted">
        Read-only copies of campaigns you opened, as last updated. They are
        deleted when you forget their server, are signed out or are removed from
        the campaign.
      </p>
      {!campaigns.length && <p>No saved campaigns on this computer.</p>}
      {campaigns.map((c) => {
        const copy = savedById.get(c.id);
        return (
          <div className="list-row" key={c.id}>
            <div>
              <strong>{c.name}</strong>
              <small>
                {copy
                  ? `${copy.server ?? "Server unknown"} · ${lastUpdated(copy.cached_at)}`
                  : "Hosted on this computer"}
              </small>
            </div>
            <div className="inline">
              <button disabled={busy} onClick={() => onView(c)}>
                View offline
              </button>
              {copy && (
                <button
                  disabled={busy}
                  onClick={() => {
                    if (confirming === c.id) {
                      setConfirming("");
                      onDelete(c.id);
                    } else setConfirming(c.id);
                  }}
                >
                  {confirming === c.id
                    ? "Confirm: delete saved copy"
                    : "Delete saved copy"}
                </button>
              )}
            </div>
          </div>
        );
      })}
    </div>
  );
}
