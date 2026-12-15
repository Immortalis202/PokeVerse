import "./CampaignWorkspace.css";
import WorkflowRoom from "./WorkflowRoom";
import CharacterHistory from "./CharacterHistory";
import { api } from "./api";
import { readRun } from "./encounterReview";
import { readHandout } from "./handoutImages";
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
  disabled: boolean;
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
  disabled,
  execute,
  navigate,
  guardNavigation,
  adjust,
  award,
}: Props) {
  const [tab, setTab] = useState("Today");
  const [initialId, setInitialId] = useState<string>();
  const onOpenRecord = (kind: string, id: string) =>
    guardNavigation(() => {
      const target: Record<string, string> = {
        sheet: "Party",
        npc: "NPCs",
        enemy: "Enemies",
        encounter: "Encounters",
        note: "Notes",
        handout: "GM Handouts",
      };
      if (!target[kind]) return;
      if (kind === "sheet") setSelected(id);
      setInitialId(id);
      setTab(target[kind]);
    });
  const [notes, setNotes] = useState<WorkspaceRecord[]>([]);
  useEffect(() => {
    let live = true;
    if (connected)
      void workspaceList(campaign.id)
        .then((result) => {
          if (live)
            setNotes(
              result.records.filter(
                (r) =>
                  ["encounter", "note", "handout", "run"].includes(r.kind) &&
                  !r.archived,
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
    "Requests",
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
            onClick={() =>
              guardNavigation(() => {
                setInitialId(undefined);
                setTab(t);
              })
            }
          >
            {t}
          </button>
        ))}
      </nav>
      {tab === "Today" && (
        <div>
          <h2>Today</h2>
          {notes
            .filter((r) => r.kind === "handout" && r.id.startsWith("recap-"))
            .sort(
              (a, b) => Number(b.id.split("-")[1]) - Number(a.id.split("-")[1]),
            )
            .slice(0, 1)
            .map((r) => (
              <article key={r.id} className="panel">
                <h3>Last published recap</h3>
                <button onClick={() => onOpenRecord("handout", r.id)}>
                  {r.title}
                </button>
                <p>{readHandout(r.body).text}</p>
              </article>
            ))}
          {notes
            .filter((r) => r.kind === "run" && readRun(r).finished)
            .sort(
              (a, b) =>
                (readRun(b).finishedRevision ?? 0) -
                (readRun(a).finishedRevision ?? 0),
            )
            .slice(0, 1)
            .map((r) => {
              const run = readRun(r);
              return (
                <article className="panel" key={r.id}>
                  <h3>Last battle · {r.title}</h3>
                  <p>
                    {run.rounds ? "Ended in round " + run.rounds + " · " : ""}
                    {Object.keys(run.awards).length} of {run.trainers.length}{" "}
                    trainers awarded
                  </p>
                  <button onClick={() => onOpenRecord("encounter", run.source)}>
                    Review rewards and draft recap
                  </button>
                </article>
              );
            })}
          <h3>Prepared encounters</h3>
          <p>
            {!notes.some((r) => r.kind === "encounter") &&
              "No encounters prepared yet."}
            {notes
              .filter((r) => r.kind === "encounter")
              .map((r) => (
                <button key={r.id} onClick={() => onOpenRecord(r.kind, r.id)}>
                  {r.title}
                </button>
              ))}
          </p>
          <h3>Pinned notes</h3>
          {!notes.some((n) => n.kind === "note" && readNote(n.body).pinned) && (
            <p>Pin a private note to show it here and in Manage battle.</p>
          )}
          {notes
            .filter((n) => n.kind === "note" && readNote(n.body).pinned)
            .map((n) => (
              <p key={n.id}>
                <button onClick={() => onOpenRecord(n.kind, n.id)}>
                  {n.title}
                </button>{" "}
                · {readNote(n.body).text}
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
          <button onClick={() => setTab("Requests")}>Review requests</button>
        </div>
      )}
      {tab === "Requests" && (
        <WorkflowRoom
          campaign={campaign}
          playerId={playerId}
          disabled={disabled}
          execute={execute}
        />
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
                {sheet.trainer_bio && (
                  <dl>
                    {Object.entries(sheet.trainer_bio)
                      .filter(([, v]) => v)
                      .map(([k, v]) => (
                        <div key={k}>
                          <dt>{k.replaceAll("_", " ")}</dt>
                          <dd>{v}</dd>
                        </div>
                      ))}
                  </dl>
                )}
                {sheet.workflow && (
                  <p>
                    Will {sheet.workflow.will}/{sheet.workflow.max_will} ·{" "}
                    {sheet.workflow.training_points} TP ·{" "}
                    {sheet.workflow.status}
                  </p>
                )}
                <p>
                  {[sheet.ability, sheet.nature].filter(Boolean).join(" · ")}
                </p>
                <p>
                  Attributes ·{" "}
                  {Object.entries(sheet.stats)
                    .map(([name, value]) => name + " " + value)
                    .join(", ")}
                </p>
                <p>
                  Skills ·{" "}
                  {Object.entries(sheet.skills)
                    .filter(([, n]) => n)
                    .map(([name, value]) => name + " " + value)
                    .join(", ") || "None"}
                </p>
                <p>
                  Held items ·{" "}
                  {sheet.held_items?.map((i) => i.name).join(", ") || "None"}
                </p>
                <p>Conditions: {sheet.conditions.join(", ") || "None"}</p>
                <p>Moves: {sheet.moves.join(", ") || "None"}</p>
                <p>
                  Inventory:{" "}
                  {Object.entries(sheet.inventory)
                    .map(([name, quantity]) => `${name} × ${quantity}`)
                    .join(", ") || "Empty"}
                </p>
                <details>
                  <summary>Character history</summary>
                  <CharacterHistory
                    key={sheet.id}
                    onlySheetId={sheet.id}
                    campaign={campaign}
                    catalog={catalog}
                    connected={connected}
                    playerId={playerId}
                    load={(id, before) => api.characterHistory(id, before, 25)}
                  />
                </details>
                <button disabled={disabled} onClick={() => adjust(sheet.id)}>
                  Adjust as GM
                </button>
                {sheet.kind === "trainer" && (
                  <button onClick={() => award(sheet.id)}>
                    Award Training Points
                  </button>
                )}
                <button onClick={() => setTab("Requests")}>
                  Review requests
                </button>
              </article>
            )}
          </div>
        </div>
      )}
      {tab === "Encounters" && (
        <button onClick={() => navigate("Training encounters")}>
          Training encounters
        </button>
      )}
      {(tab === "NPCs" || tab === "Enemies" || tab === "Encounters") && (
        <CampaignPrep
          key={tab + initialId}
          initialId={initialId}
          onOpenRecord={onOpenRecord}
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
          key={`${campaign.id}:${playerId}:notes:${initialId}`}
          campaignId={campaign.id}
          playerId={playerId}
          connected={connected}
          campaign={campaign}
          initialId={initialId}
          onOpenRecord={onOpenRecord}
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
          initialId={initialId}
          mode="handouts"
          isGm
        />
      )}
    </section>
  );
}
