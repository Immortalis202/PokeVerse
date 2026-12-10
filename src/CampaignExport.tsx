import { useState } from "react";
import { Download } from "lucide-react";
import type { Campaign } from "./bindings/Campaign";

/** Campaigns this install hosted before the app became a client. */
export function hostedHere(campaigns: Campaign[], localPlayerId: string) {
  return campaigns.filter((c) => (c.host_id || c.gm_id) === localPlayerId);
}

/** A file name for an exported campaign. */
export function exportFileName(name: string) {
  const slug = name
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, "-")
    .replace(/^-|-$/g, "");
  return `${slug || "campaign"}.pokeverse-campaign.json`;
}

/**
 * Exports a campaign this computer used to host, so the server's
 * administrator can import it (`pokeverse-server import-campaign`).
 */
export default function CampaignExport({
  campaigns,
  localPlayerId,
  busy,
  onExport,
}: {
  campaigns: Campaign[];
  localPlayerId: string;
  busy: boolean;
  onExport: (campaign: Campaign) => void;
}) {
  const hosted = hostedHere(campaigns, localPlayerId);
  const [selected, setSelected] = useState("");
  if (!hosted.length) return null;
  const campaign = hosted.find((c) => c.id === selected);
  return (
    <div className="panel">
      <Download size={26} />
      <h2>Move a campaign to a server</h2>
      <p className="muted">
        This app no longer hosts campaigns. Campaigns this computer hosted stay
        readable offline; export one and give the file to your server's
        administrator, who imports it with{" "}
        <code>pokeverse-server import-campaign</code>. Players then join with
        the new token from the same install they played on, and keep their
        characters.
      </p>
      <label>
        Campaign hosted on this computer
        <select value={selected} onChange={(e) => setSelected(e.target.value)}>
          <option value="">Select campaign</option>
          {hosted.map((c) => (
            <option key={c.id} value={c.id}>
              {c.name} · revision {c.revision}
            </option>
          ))}
        </select>
      </label>
      <p className="notice">
        The file contains every player's private details. Share it only with the
        server's administrator.
      </p>
      <button
        disabled={busy || !campaign}
        onClick={() => campaign && onExport(campaign)}
      >
        <Download size={16} /> Export campaign
      </button>
    </div>
  );
}
