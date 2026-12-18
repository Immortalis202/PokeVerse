// The tabletop page: the shared map of the open campaign, live for everyone
// connected (docs/VIRTUAL-TABLETOP.md). Online only: nothing of it is saved
// on this computer.
import { useEffect, useReducer, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { api, desktop, errorOf } from "./api";
import type { Campaign } from "./bindings/Campaign";
import type { LiveOp } from "./bindings/LiveOp";
import type { ServerMessage } from "./bindings/ServerMessage";
import type { TableOp } from "./bindings/TableOp";
import type { Catalog } from "./catalog";
import TabletopBoard from "./TabletopBoard";
import TabletopPanel from "./TabletopPanel";
import { clearTableImages, prepareImage } from "./tabletopImages";
import {
  boardScene,
  emptyTable,
  reduceTable,
  type FogTool,
} from "./tabletopState";
import "./Tabletop.css";

let localIds = 0;

export default function Tabletop({
  campaign,
  playerId,
  catalog,
  connected,
}: {
  campaign: Campaign;
  playerId: string;
  catalog: Catalog;
  connected: boolean;
}) {
  const [state, dispatch] = useReducer(reduceTable, emptyTable);
  const [chosenScene, setChosenScene] = useState<string | null>(null);
  const [selected, setSelected] = useState<string | null>(null);
  const [snap, setSnap] = useState(true);
  const [tool, setTool] = useState<FogTool>({ kind: "move" });
  const gm = campaign.gm_id === playerId;

  useEffect(() => {
    if (!desktop) return;
    const stop = listen<ServerMessage>("room-message", ({ payload: m }) => {
      if (m.type === "table") dispatch({ type: "view", view: m.view });
      else if (m.type === "table_live")
        dispatch({ type: "live", op: m.op, at: Date.now() });
      else if (m.type === "table_accepted")
        dispatch({ type: "accepted", requestId: m.request_id });
      else if (m.type === "table_failed")
        dispatch({
          type: "failed",
          requestId: m.request_id,
          message: m.error.message,
        });
      // Other reads wait for their own answers; an unclaimed failure is the table's.
      else if (m.type === "read_failed")
        dispatch({ type: "failed", requestId: "", message: m.error.message });
    });
    return () => {
      stop.then((unlisten) => unlisten());
    };
  }, []);
  // Losing or regaining the connection ends every pending drop and drag;
  // the view asked for on reconnecting shows where tokens really are.
  useEffect(() => dispatch({ type: "connection" }), [connected]);
  // The view on opening, and again after every reconnect.
  useEffect(() => {
    if (desktop && connected)
      api.tableRefresh().catch((e) =>
        dispatch({
          type: "failed",
          requestId: "",
          message: errorOf(e).message,
        }),
      );
  }, [connected]);
  useEffect(() => clearTableImages, []);
  const animating =
    state.pings.length > 0 || Object.keys(state.drags).length > 0;
  useEffect(() => {
    if (!animating) return;
    const timer = setInterval(
      () => dispatch({ type: "expire", now: Date.now() }),
      100,
    );
    return () => clearInterval(timer);
  }, [animating]);

  const send = (op: TableOp) => {
    // A drop shows where it landed at once, under a local ID until the
    // request has its own; if it cannot even be sent, it goes back.
    const local = `local-${++localIds}`;
    if (op.type === "move_token")
      dispatch({
        type: "moved",
        tokenId: op.token_id,
        requestId: local,
        x: op.x,
        y: op.y,
      });
    api
      .tableSend(op)
      .then((requestId) =>
        dispatch({ type: "rekey", from: local, to: requestId }),
      )
      .catch((e) =>
        dispatch({
          type: "failed",
          requestId: local,
          message: errorOf(e).message,
        }),
      );
  };
  const live = (op: LiveOp) => {
    api.tableLive(op).catch(() => undefined);
  };
  const view = state.view;
  const scene = boardScene(view, chosenScene);
  const token = scene?.tokens.find((t) => t.id === selected) ?? null;
  // Fog tools only while the scene on the board uses fog.
  const fogOn = gm && !!scene?.fog.enabled;
  useEffect(() => {
    if (!fogOn) setTool({ kind: "move" });
  }, [fogOn, scene?.id]);

  return (
    <>
      <div className="page-head">
        <div>
          <span className="eyebrow">{campaign.name.toUpperCase()}</span>
          <h1>Tabletop</h1>
          <p>
            {gm
              ? "Prepare scenes and tokens, then show a scene to your players."
              : "The scene your GM shows, live for everyone connected."}
          </p>
        </div>
      </div>
      {!connected && (
        <div className="notice">
          The tabletop needs the server. It comes back when the connection does.
        </div>
      )}
      {state.error && (
        <div className="error" role="alert">
          <div>
            <strong>The table did not change</strong>
            <p>{state.error}</p>
          </div>
          <button onClick={() => dispatch({ type: "dismiss" })}>Dismiss</button>
        </div>
      )}
      <div className="tabletop">
        {view && scene ? (
          <TabletopBoard
            view={view}
            scene={scene}
            state={state}
            campaign={campaign}
            playerId={playerId}
            species={catalog.species}
            snap={snap}
            disabled={!connected}
            selected={gm ? selected : null}
            select={(id) => setSelected(gm ? id : null)}
            move={(t, point) =>
              send({
                type: "move_token",
                scene_id: scene.id,
                token_id: t.id,
                x: point.x,
                y: point.y,
              })
            }
            drag={(t, point) =>
              live({
                type: "drag",
                scene_id: scene.id,
                token_id: t.id,
                x: point.x,
                y: point.y,
              })
            }
            ping={(point) => {
              const op: LiveOp = { type: "ping", scene_id: scene.id, ...point };
              live(op);
              // The server relays pings to the others only.
              dispatch({ type: "live", op, at: Date.now() });
            }}
            tool={fogOn && connected ? tool : { kind: "move" }}
            drawFog={(shape) =>
              send({ type: "add_fog", scene_id: scene.id, shape })
            }
            problem={(message) =>
              dispatch({ type: "failed", requestId: "", message })
            }
          />
        ) : (
          <div className="tabletop-board tabletop-empty">
            <p>
              {!view
                ? connected
                  ? "Loading the table…"
                  : "Not connected."
                : gm
                  ? "Create a scene to start."
                  : "Your GM has not shown a scene yet."}
            </p>
          </div>
        )}
        {view && (
          <aside className="panel tabletop-panel">
            <TabletopPanel
              campaign={campaign}
              playerId={playerId}
              species={catalog.species}
              view={view}
              scene={scene}
              chooseScene={(id) => {
                setChosenScene(id);
                setSelected(null);
              }}
              token={gm ? token : null}
              selectToken={setSelected}
              send={send}
              uploadImage={async (file, original) =>
                api.tableUpload(await prepareImage(file, original))
              }
              snap={snap}
              setSnap={setSnap}
              tool={tool}
              setTool={setTool}
              disabled={!connected}
            />
          </aside>
        )}
      </div>
    </>
  );
}
