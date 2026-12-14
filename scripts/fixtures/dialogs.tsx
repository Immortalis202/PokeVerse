import React, { useEffect, useRef, useState } from "react";
import { createRoot } from "react-dom/client";
import { HeldItemPicker } from "./TrainerBag";
import SheetEditor from "./SheetEditor";
import { CharacterSession } from "./characterSession";
import { newSheet } from "./sheets";
import { api } from "./api";
import "./style.css";
import "./themes.css";
import "./compendium-navigation.css";
const catalog = {
  edition: "3.0",
  hash: "test",
  species: [],
  moves: [],
  abilities: [],
  natures: [],
  items: [{ AppId: "potion", Name: "Potion" }],
  warnings: [],
};
api.catalogEntry = async () => ({
  Name: "Potion",
  Description: "Synthetic item",
});
const preview = async (r) => ({
  sheet: r.sheet,
  errors: [],
  warnings: [],
  approvals: [],
  remaining: {},
  baselines: {},
  modifiers: {},
  derived: {},
  cost: 0,
});
function App() {
  const [trainer, setTrainer] = useState({
    ...newSheet("player", "trainer"),
    id: "trainer",
    revision: 1,
    workflow: { ...newSheet("player", "trainer").workflow, status: "strict" },
    inventory: { Potion: 2 },
  });
  const [pokemon, setPokemon] = useState({
    ...newSheet("player", "pokemon", "trainer"),
    id: "pokemon",
    name: "Companion",
  });
  const [offline, setOffline] = useState(false);
  const [pending, setPending] = useState(false);
  const [heldVisible, setHeldVisible] = useState(true);
  const [editor, setEditor] = useState(false);
  const [readOnly, setReadOnly] = useState(false);
  const [error, setError] = useState("");
  const [calls, setCalls] = useState(0);
  const [editorCalls, setEditorCalls] = useState(0);
  const [settled, setSettled] = useState(0);
  const [ids, setIds] = useState([]);
  const current = useRef(null);
  const resolve = useRef(null);
  useEffect(() => {
    window.dialogFixture = {
      disconnect: () => setOffline(true),
      reconnect: () => setOffline(false),
      resolve: () => resolve.current?.(),
      reject: () => resolve.current?.("rejected"),
      timeout: () => resolve.current?.("timeout"),
    };
    return () => {
      delete window.dialogFixture;
    };
  }, []);
  async function send(action) {
    if (pending) throw Error("Resolve retained command");
    setCalls((n) => n + 1);
    setPending(true);
    current.current = action;
    setIds((v) => [...v, action.request.operation_id]);
    const result = await new Promise((r) => (resolve.current = r));
    if (result === "timeout")
      throw {
        code: "disconnected",
        message: "Disconnected before acknowledgement",
        conflicts: [],
      };
    setPending(false);
    if (result === "rejected") throw new Error("Rejected transfer");
    return accept(action);
  }
  function accept(action) {
    const t = {
      ...trainer,
      revision: trainer.revision + 1,
      inventory: { Potion: trainer.inventory.Potion - 1 },
    };
    const p = {
      ...pokemon,
      held_items: [
        {
          name: "Potion",
          id: "held",
          item_id: "potion",
          uses: 0,
          origin_sheet_id: t.id,
        },
      ],
    };
    setTrainer(t);
    setPokemon(p);
    setSettled((n) => n + 1);
    return { sheets: { trainer: t, pokemon: p } };
  }
  async function commit(request) {
    if (pending) throw Error("Resolve retained command");
    setEditorCalls((n) => n + 1);
    setPending(true);
    const result = await new Promise((r) => (resolve.current = r));
    setPending(false);
    if (result === "rejected") throw new Error("Rejected sheet");
    setTrainer({ ...request.sheet, revision: trainer.revision + 1 });
  }
  return (
    <>
      <button onClick={() => setHeldVisible(!heldVisible)}>
        Navigate held
      </button>
      <button
        id="editor-launch"
        onClick={() => {
          setReadOnly(false);
          setEditor(true);
        }}
      >
        Open editor
      </button>
      <button
        id="readonly-launch"
        onClick={() => {
          setReadOnly(true);
          setEditor(true);
        }}
      >
        Open read-only editor
      </button>
      <button
        onClick={() => {
          setOffline(false);
          setIds((v) => [...v, current.current.request.operation_id]);
          accept(current.current);
          setPending(false);
        }}
      >
        Retry original action
      </button>
      <output data-testid="counts">
        {JSON.stringify({ calls, editorCalls, settled, ids })}
      </output>
      {error && <p role="alert">{error}</p>}
      <CharacterSession.Provider
        value={{
          campaign: { id: "campaign" },
          pending,
          send: offline ? undefined : send,
        }}
      >
        {heldVisible && (
          <HeldItemPicker
            trainer={trainer}
            sheet={pokemon}
            catalog={catalog}
            onSaved={async () => {}}
          />
        )}
      </CharacterSession.Provider>
      {editor && (
        <SheetEditor
          initial={trainer}
          catalog={catalog}
          trainers={[]}
          close={() => setEditor(false)}
          onError={(error) => setError(error.message)}
          saved={async () => {}}
          previewRequest={preview}
          readOnly={readOnly ? "Read-only local copy" : undefined}
          campaign={{ offline, pending, commit, propose: commit }}
        />
      )}
    </>
  );
}
createRoot(document.getElementById("root")).render(<App />);
