// The tabletop page: the shared map of the open campaign, live for everyone
// connected (docs/VIRTUAL-TABLETOP.md). Online only: nothing of it is saved
// on this computer.
import { useEffect, useMemo, useReducer, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { api, desktop, errorOf } from "./api";
import type { Campaign } from "./bindings/Campaign";
import type { LiveOp } from "./bindings/LiveOp";
import type { ServerMessage } from "./bindings/ServerMessage";
import type { TableOp } from "./bindings/TableOp";
import type { Catalog } from "./catalog";
import TabletopBoard from "./TabletopBoard";
import TabletopPanel from "./TabletopPanel";
import DiceResults from "./DiceResults";
import {
  Crosshair,
  Dices,
  Maximize,
  PanelRightClose,
  PanelRightOpen,
} from "lucide-react";
import { clearTableImages, prepareImage } from "./tabletopImages";
import { clearTableMaps, preloadTableMap } from "./tabletopMaps";
import { useTableScene } from "./useTableScene";
import {
  boardScene,
  emptyTable,
  reduceTable,
  tokenOwners,
  type FogTool,
} from "./tabletopState";
import "./Tabletop.css";
import { rollLocalDice } from "./tabletopDice";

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
  const [editorFocus, setEditorFocus] = useState(0);
  const panelRef = useRef<HTMLElement>(null);
  const scrollPanelTop = () => {
    if (panelRef.current) panelRef.current.scrollTop = 0;
  };
  const [snap, setSnap] = useState(true);
  const [fitRequest, setFitRequest] = useState(0);
  const [panelOpen, setPanelOpen] = useState(campaign.gm_id === playerId);
  const [pointerMode, setPointerMode] = useState(false);
  const [diceOpen, setDiceOpen] = useState(false);
  const diceOpenRef = useRef(false);
  const [unreadRolls, setUnreadRolls] = useState(0);
  const [diceCount, setDiceCount] = useState(1);
  const [dice, setDice] = useState<number[]>([]);
  const [tool, setTool] = useState<FogTool>({ kind: "move" });
  const gm = campaign.gm_id === playerId;
  const rollNames = useMemo(() => {
    const names = new Map(
      tokenOwners(campaign).map(({ id, name }) => {
        const short = id.slice(0, 8);
        return [
          id,
          name === `Player ${short}` ? name : `${name} · ${short}`,
        ] as const;
      }),
    );
    names.set(campaign.gm_id, "GM");
    names.set(playerId, "You");
    return names;
  }, [campaign.sheets, campaign.gm_id, playerId]);

  useEffect(() => {
    if (!desktop) return;
    const stop = listen<ServerMessage>("room-message", ({ payload: m }) => {
      if (m.type === "table") dispatch({ type: "view", view: m.view });
      else if (m.type === "table_live" && m.op.type === "preload_map") {
        preloadTableMap(m.op.hash).catch(() => undefined);
      } else if (m.type === "table_live") {
        if (m.op.type === "dice_result" && !diceOpenRef.current)
          setUnreadRolls((n) => Math.min(n + 1, 99));
        dispatch({
          type: "live",
          op: m.op,
          at: Date.now(),
          actorId: m.actor_id,
        });
      } else if (m.type === "table_accepted")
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
  useEffect(
    () => () => {
      clearTableImages();
      clearTableMaps();
    },
    [],
  );
  const animating =
    state.pings.length > 0 ||
    Object.keys(state.drags).length > 0 ||
    Object.keys(state.lasers).length > 0;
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
  const transition = useTableScene(view, scene, connected);
  const displayedScene = transition.displayed?.scene ?? null;
  const token = scene?.tokens.find((t) => t.id === selected) ?? null;
  // Fog tools only while the scene on the board uses fog.
  const fogOn = gm && !!scene?.fog.enabled;
  useEffect(() => {
    if (!fogOn) setTool({ kind: "move" });
  }, [fogOn, scene?.id]);

  return (
    <>
      <div className="tabletop-toolbar-wrap">
        <div className="tabletop-toolbar">
          <strong>{scene?.settings.name || "Tabletop"}</strong>
          <button
            disabled={!displayedScene || transition.waiting}
            onClick={() => setFitRequest((n) => n + 1)}
          >
            <Maximize size={16} /> Fit map
          </button>
          <button
            aria-pressed={pointerMode}
            disabled={!connected || !scene || transition.waiting}
            onClick={() => {
              setPointerMode(!pointerMode);
              setTool({ kind: "move" });
            }}
          >
            <Crosshair size={16} /> Pointer
          </button>
          <button
            aria-expanded={diceOpen}
            onClick={() => {
              const open = !diceOpen;
              diceOpenRef.current = open;
              setDiceOpen(open);
              if (open) setUnreadRolls(0);
            }}
          >
            <Dices size={16} /> Dice{" "}
            {unreadRolls > 0 && (
              <span aria-label={`${unreadRolls} new shared rolls`}>
                ({unreadRolls})
              </span>
            )}
          </button>
          <button
            aria-expanded={panelOpen}
            aria-controls="tabletop-controls"
            onClick={() => setPanelOpen(!panelOpen)}
          >
            {panelOpen ? (
              <PanelRightClose size={16} />
            ) : (
              <PanelRightOpen size={16} />
            )}
            {panelOpen ? "Hide controls" : "Show controls"}
          </button>
        </div>
        {diceOpen && (
          <div
            className="tabletop-dice panel"
            role="region"
            aria-label="Dice roller"
          >
            <label>
              D6 dice{" "}
              <input
                type="number"
                min="1"
                max="100"
                value={diceCount}
                onChange={(e) => setDiceCount(Number(e.target.value))}
              />
            </label>
            <button
              disabled={
                !Number.isInteger(diceCount) || diceCount < 1 || diceCount > 100
              }
              onClick={() => {
                setDice(rollLocalDice(diceCount));
              }}
            >
              Roll locally
            </button>
            <button
              className="tabletop-share-roll"
              disabled={
                !connected ||
                !Number.isInteger(diceCount) ||
                diceCount < 1 ||
                diceCount > 100
              }
              onClick={() => {
                api
                  .tableLive({ type: "roll_dice", count: diceCount })
                  .catch((e) =>
                    dispatch({
                      type: "failed",
                      requestId: "",
                      message: errorOf(e).message,
                    }),
                  );
              }}
            >
              Roll for everyone
            </button>
            <span>
              Local rolls are visible only to you. Shared rolls are generated by
              the server.
            </span>
            {state.rolls.length > 0 && (
              <div
                className="tabletop-roll-history"
                aria-label="Recent shared rolls"
              >
                <strong>Recent shared rolls</strong>
                {state.rolls.map((roll) => (
                  <div key={roll.id}>
                    <strong title={roll.actorId}>
                      {rollNames.get(roll.actorId) ??
                        `Player ${roll.actorId.slice(0, 8)}`}
                    </strong>
                    <span>
                      {roll.dice.filter((die) => die >= 4).length} /{" "}
                      {roll.dice.length} successes (4+)
                    </span>
                    <div>{roll.dice.join(", ")}</div>
                  </div>
                ))}
              </div>
            )}
            {dice.length > 0 && (
              <>
                <strong>Last local roll</strong>
                <DiceResults dice={dice} />
                <strong>
                  Successes (4+): {dice.filter((die) => die >= 4).length}
                </strong>
              </>
            )}
          </div>
        )}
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
      {transition.error && (
        <div className="error" role="alert">
          Map failed to load. <button onClick={transition.retry}>Retry</button>
        </div>
      )}
      <div className="tabletop">
        {transition.displayed && displayedScene ? (
          <TabletopBoard
            view={transition.displayed.view}
            scene={displayedScene}
            mapImage={transition.displayed.image}
            state={
              transition.waiting
                ? { ...state, drags: {}, lasers: {}, pings: [], moved: {} }
                : state
            }
            campaign={campaign}
            playerId={playerId}
            species={catalog.species}
            snap={snap}
            fitRequest={fitRequest}
            pointerMode={pointerMode}
            laser={(point, active) => {
              const op: LiveOp = {
                type: "laser",
                scene_id: displayedScene.id,
                ...point,
                active,
              };
              live(op);
            }}
            disabled={!connected || transition.waiting}
            selected={gm ? selected : null}
            select={(id) => {
              if (!transition.waiting) {
                setSelected(gm ? id : null);
                if (gm && id) {
                  setEditorFocus((n) => n + 1);
                  scrollPanelTop();
                }
              }
            }}
            move={(t, point) =>
              send({
                type: "move_token",
                scene_id: displayedScene.id,
                token_id: t.id,
                x: point.x,
                y: point.y,
              })
            }
            drag={(t, point) =>
              live({
                type: "drag",
                scene_id: displayedScene.id,
                token_id: t.id,
                x: point.x,
                y: point.y,
              })
            }
            ping={(point) => {
              const op: LiveOp = {
                type: "ping",
                scene_id: displayedScene.id,
                ...point,
              };
              live(op);
              // The server relays pings to the others only.
              dispatch({ type: "live", op, at: Date.now() });
            }}
            tool={
              fogOn && connected && !transition.waiting
                ? tool
                : { kind: "move" }
            }
            drawFog={(shape) =>
              send({ type: "add_fog", scene_id: displayedScene.id, shape })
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
          <aside
            ref={panelRef}
            id="tabletop-controls"
            hidden={!panelOpen}
            className="panel tabletop-panel"
          >
            <TabletopPanel
              campaign={campaign}
              playerId={playerId}
              species={catalog.species}
              view={view}
              scene={scene}
              chooseScene={(id) => {
                setChosenScene(id);
                setSelected(null);
                scrollPanelTop();
              }}
              editorFocus={editorFocus}
              scrollToTop={scrollPanelTop}
              token={gm ? token : null}
              selectToken={setSelected}
              send={send}
              preloadMap={(hash) => live({ type: "preload_map", hash })}
              uploadImage={async (file, original) =>
                api.tableUpload(await prepareImage(file, original))
              }
              snap={snap}
              setSnap={setSnap}
              tool={tool}
              setTool={(next) => {
                setTool(next);
                setPointerMode(false);
              }}
              disabled={!connected}
            />
          </aside>
        )}
      </div>
    </>
  );
}
