import "./CampaignWorkspace.css";
import { useState, useEffect } from "react";
import { workspaceList, type WorkspaceRecord } from "./campaignApi";
import { readNote } from "./campaignNotes";
import type { Campaign } from "./bindings/Campaign";
import type { Catalog } from "./catalog";
import type { Action } from "./bindings/Action";
import CampaignPrep from "./CampaignPrep";
import CampaignNotebook from "./CampaignNotebook";
import { sheetValues } from "./sheets";

type Props = {
  campaign: Campaign;
  catalog: Catalog;
  playerId: string;
  connected: boolean;
  execute: (action: Action) => Promise<boolean>;
  navigate: (page: string) => void;
  guardNavigation: (action: () => void) => void;
  adjust: (id: string) => void;
  award: (id: string) => void;
};
export default function CampaignWorkspace({
  campaign,
  catalog,
  playerId,
  connected,
  execute,
  navigate,
  guardNavigation,
  adjust,
  award,
}: Props) {
  const [tab, setTab] = useState("Today");
  const [notes, setNotes] = useState<WorkspaceRecord[]>([]);
  useEffect(() => {
    let live = true;
    if (connected)
      void workspaceList(campaign.id)
        .then((result) => {
          if (live)
            setNotes(
              result.records.filter(
                (r) => ["encounter", "note"].includes(r.kind) && !r.archived,
              ),
            );
        })
        .catch(() => {
          if (live) setNotes([]);
        });
    else setNotes([]);
    return () => {
      live = false;
    };
  }, [campaign.id, connected, tab]);
  const [selected, setSelected] = useState("");
  const sheets = sheetValues(campaign.sheets).filter((s) => !s.archived);
  const trainers = sheets.filter(
    (s) => s.kind === "trainer" && s.owner_id !== "campaign:opponent",
  );
  const sheet = sheets.find((s) => s.id === selected);
  const tabs = [
    "Today",
    "Party",
    "NPCs",
    "Enemies",
    "Encounters",
    "Notes",
    "GM Handouts",
  ];
  return (
    <section className="campaign-workspace">
      <h1>Campaign</h1>
      <p>{campaign.name} · GM</p>
      {!connected && (
        <p role="status">Connect to access campaign preparation.</p>
      )}
      <nav aria-label="Campaign sections">
        {tabs.map((t) => (
          <button
            key={t}
            type="button"
            aria-current={tab === t ? "page" : undefined}
            onClick={() => guardNavigation(() => setTab(t))}
          >
            {t}
          </button>
        ))}
      </nav>
      {tab === "Today" && (
        <div>
          <h2>Today</h2>
          <h3>Prepared encounters</h3>
          <p>
            {notes
              .filter((r) => r.kind === "encounter")
              .map((r) => r.title)
              .join(" · ") || "No encounters prepared yet."}
          </p>
          <h3>Pinned notes</h3>
          {!notes.some((n) => n.kind === "note" && readNote(n.body).pinned) && (
            <p>Pin a private note to show it here and in Manage battle.</p>
          )}
          {notes
            .filter((n) => n.kind === "note" && readNote(n.body).pinned)
            .map((n) => (
              <p key={n.id}>
                <strong>{n.title}</strong> · {readNote(n.body).text}
              </p>
            ))}
          {campaign.battle?.active && (
            <button onClick={() => navigate("Battle")}>
              Resume active battle
            </button>
          )}
          <p>
            {trainers.length} trainers · {campaign.proposals.length} requests
          </p>
          <button onClick={() => setTab("NPCs")}>New NPC</button>
          <button onClick={() => setTab("Enemies")}>Wild opponent</button>
          <button onClick={() => setTab("Encounters")}>Encounter</button>
          <button onClick={() => setTab("Notes")}>Note</button>
          <button onClick={() => setTab("GM Handouts")}>Publish recap</button>
          <button onClick={() => navigate("Room")}>Review requests</button>
        </div>
      )}
      {tab === "Party" && (
        <div>
          <h2>Party</h2>
          <div className="campaign-party">
            {" "}
            <div>
              {trainers.map((t) => (
                <div key={t.id}>
                  <button onClick={() => setSelected(t.id)}>
                    {t.owner_id} · {t.name}
                  </button>
                  {sheets
                    .filter((s) => s.trainer_id === t.id)
                    .map((s) => (
                      <div key={s.id}>
                        <button onClick={() => setSelected(s.id)}>
                          {s.name}
                        </button>
                      </div>
                    ))}
                </div>
              ))}
            </div>
            {sheet && (
              <article>
                <h3>{sheet.name}</h3>
                <p>
                  {sheet.rank} · HP {sheet.hp}/{sheet.max_hp}
                </p>
                <p>Conditions: {sheet.conditions.join(", ") || "None"}</p>
                <p>Moves: {sheet.moves.join(", ") || "None"}</p>
                <p>
                  Inventory:{" "}
                  {Object.entries(sheet.inventory)
                    .map(([name, quantity]) => `${name} × ${quantity}`)
                    .join(", ") || "Empty"}
                </p>
                <button disabled={!connected} onClick={() => adjust(sheet.id)}>
                  Adjust as GM
                </button>
                {sheet.kind === "trainer" && (
                  <button onClick={() => award(sheet.id)}>
                    Award Training Points
                  </button>
                )}
                <button onClick={() => navigate("Room")}>
                  Review requests
                </button>
              </article>
            )}
          </div>
        </div>
      )}
      {(tab === "NPCs" || tab === "Enemies" || tab === "Encounters") && (
        <CampaignPrep
          key={tab}
          tab={tab}
          campaign={campaign}
          catalog={catalog}
          playerId={playerId}
          connected={connected}
          execute={execute}
          onBattle={() => navigate("Battle")}
        />
      )}
      {tab === "Notes" && (
        <CampaignNotebook
          key={`${campaign.id}:${playerId}:notes`}
          campaignId={campaign.id}
          playerId={playerId}
          connected={connected}
          mode="notes"
          isGm
        />
      )}
      {tab === "GM Handouts" && (
        <CampaignNotebook
          key={`${campaign.id}:${playerId}:handouts`}
          campaignId={campaign.id}
          playerId={playerId}
          connected={connected}
          mode="handouts"
          isGm
        />
      )}
    </section>
  );
}
