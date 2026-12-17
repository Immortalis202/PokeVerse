import React, { useState } from "react";
import { createRoot } from "react-dom/client";
import "./style.css";
import "./themes.css";

(window as any).isTauri = true;
let records: any[] = [];
(window as any).__TAURI_INTERNALS__ = {
  invoke: async (command: string, args: any) => {
    if (command === "campaign_workspace") {
      if (args.request.operation === "put") {
        const saved = { ...args.request, author_id: "gm", revision: 1 };
        records = [...records.filter((r) => r.id !== saved.id), saved];
        return { records: [saved], recipient_ids: ["player"] };
      }
      return { records, recipient_ids: ["player"] };
    }
    throw new Error(`Unexpected synthetic command: ${command}`);
  },
  transformCallback: () => 1,
  unregisterCallback: () => {},
};

async function main() {
  const [
    { default: CampaignWorkspace },
    { default: CampaignNotebook },
    { newSheet },
    { newEncounterField },
    { writeHandout },
  ] = await Promise.all([
    import("./CampaignWorkspace"),
    import("./CampaignNotebook"),
    import("./sheets"),
    import("./BattlefieldSetup"),
    import("./handoutImages"),
  ]);
  await import("./NeonShell.css");
  await import("./NeonField.css");
  await import("./MoveCards.css");
  const trainer = {
    ...newSheet("player", "trainer"),
    id: "trainer",
    name: "Alex Explorer",
  };
  const pokemon = {
    ...newSheet("player", "pokemon"),
    id: "pokemon",
    name: "Pikachu",
    trainer_id: "trainer",
  };
  const npc = {
    ...newSheet("gm", "trainer"),
    id: "npc-trainer",
    name: "Harbor guide",
  };
  const npcPokemon = {
    ...newSheet("gm", "pokemon"),
    id: "npc-pokemon",
    name: "Eevee",
    trainer_id: npc.id,
  };
  const data = [
    [
      "npc",
      "Harbor guide",
      { sheets: [npc, npcPokemon], description: "A friendly local guide" },
    ],
    ["enemy", "Forest rivals", { sheets: [npcPokemon], type: "wild" }],
    [
      "encounter",
      "Moonlit clearing",
      {
        instructions: "Explore the clearing",
        slots: 1,
        field: newEncounterField(),
        choices: {},
        rewards: "",
        revisions: {},
      },
    ],
    [
      "note",
      "The ancient lighthouse",
      {
        version: 1,
        text: "A beacon shines at midnight.",
        pinned: true,
        tags: "mystery",
        session: "1",
      },
    ],
    [
      "handout",
      "Welcome to the region",
      writeHandout({ text: "A new adventure begins." }),
    ],
    ["personal", "Travel journal", "A journey begins."],
  ];
  records = data.map(([kind, title, body], i) => ({
    id: `record-${i}`,
    kind,
    title,
    body: typeof body === "string" ? body : JSON.stringify(body),
    revision: 1,
    archived: false,
    author_id: "gm",
  }));
  const campaign: any = {
    id: "synthetic",
    name: "Synthetic Campaign",
    gm_id: "gm",
    sheets: { trainer, pokemon },
    proposals: [],
    rules_profile: {},
    battle: null,
  };
  const catalog: any = { species: [] };
  function App() {
    const [journal, setJournal] = useState(false);
    const [playerView, setPlayerView] = useState(false);
    return (
      <div className="app-shell">
        <aside className="sidebar" aria-label="Navigation" />
        <main>
          <button
            onClick={() => {
              setPlayerView(true);
              setJournal(true);
            }}
          >
            Open player journal
          </button>
          <button onClick={() => setJournal(!journal)}>
            {journal ? "Campaign workspace" : "Open Journal"}
          </button>
          {journal ? (
            <CampaignNotebook
              campaignId={campaign.id}
              playerId={playerView ? "player" : "gm"}
              connected
              mode="journal"
              isGm={!playerView}
              campaign={campaign}
            />
          ) : (
            <CampaignWorkspace
              campaign={campaign}
              catalog={catalog}
              playerId="gm"
              connected
              disabled={false}
              execute={async () => true}
              navigate={() => {}}
              guardNavigation={(action) => action()}
              adjust={() => {}}
              award={() => {}}
            />
          )}
        </main>
      </div>
    );
  }
  createRoot(document.getElementById("root")!).render(<App />);
}
void main();
