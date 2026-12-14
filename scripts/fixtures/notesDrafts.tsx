import React, { useState } from "react";
import { createRoot } from "react-dom/client";
import TrainerNotes from "./TrainerNotes";
import { NotesDraftProvider } from "./notesDrafts";
import { CharacterSession } from "./characterSession";
import { newSheet } from "./sheets";
import "./style.css";
import "./themes.css";
function App() {
  const [campaign, setCampaign] = useState("A");
  const [trainer, setTrainer] = useState("one");
  const [viewer, setViewer] = useState("viewer");
  const [visible, setVisible] = useState(true);
  const [mode, setMode] = useState("accepted");
  const [sheets, setSheets] = useState({});
  const [count, setCount] = useState(0);
  const key = campaign + trainer;
  const t = sheets[key] || {
    ...newSheet("owner", "trainer"),
    id: trainer,
    name: "Trainer " + trainer,
    revision: 1,
    notes: "Server " + key,
  };
  async function send(a) {
    setCount((c) => c + 1);
    if (mode === "delay") await new Promise((r) => setTimeout(r, 1400));
    if (mode === "rejected") throw new Error("JavaScript rejection preserved");
    const saved = { ...a.sheet, revision: a.sheet.revision + 1 };
    setSheets((s) => ({ ...s, [key]: saved }));
    return { sheets: { [saved.id]: saved } };
  }
  return (
    <>
      <aside>
        <select
          aria-label="Campaign"
          value={campaign}
          onChange={(e) => setCampaign(e.target.value)}
        >
          <option>A</option>
          <option>B</option>
        </select>
        <select
          aria-label="Trainer"
          value={trainer}
          onChange={(e) => setTrainer(e.target.value)}
        >
          <option>one</option>
          <option>two</option>
        </select>
        <select
          aria-label="Response"
          value={mode}
          onChange={(e) => setMode(e.target.value)}
        >
          <option>accepted</option>
          <option>delay</option>
          <option>rejected</option>
        </select>
        <button onClick={() => setVisible(!visible)}>Navigate</button>
        <button
          onClick={() => setViewer(viewer === "viewer" ? "other" : "viewer")}
        >
          Change viewer
        </button>
        <button
          onClick={() =>
            setSheets((s) => ({
              ...s,
              [key]: {
                ...t,
                revision: t.revision + 1,
                notes: "New remote value",
              },
            }))
          }
        >
          Remote edit
        </button>
        <output>{count} requests</output>
      </aside>
      <NotesDraftProvider key={viewer}>
        <CharacterSession.Provider value={{ campaign: { id: campaign }, send }}>
          {visible && <TrainerNotes trainer={t} onSaved={async () => {}} />}
        </CharacterSession.Provider>
      </NotesDraftProvider>
    </>
  );
}
createRoot(document.getElementById("root")).render(<App />);
