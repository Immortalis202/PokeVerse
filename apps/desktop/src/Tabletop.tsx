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
import TabletopPanel, { type PanelProps } from "./TabletopPanel";
import DiceResults from "./DiceResults";
import {
  Crosshair,
  ChevronDown,
  Dices,
  Maximize,
  Hand,
  MousePointer2,
  Ruler,
  Pencil,
  Undo2,
  Minus,
  Plus,
  Images,
  Users,
  Settings,
  X,
  Cloud,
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
import "./TabletopChrome.css";
import { useTablePresence } from "./useTablePresence";
import { rollLocalDice } from "./tabletopDice";

type PanelSection = NonNullable<PanelProps["section"]>;
let localIds = 0;

export default function Tabletop({
  campaign,
  playerId,
  catalog,
  connected,
  onExit,
}: {
  campaign: Campaign;
  playerId: string;
  catalog: Catalog;
  connected: boolean;
  onExit?: () => void;
}) {
  const [state, dispatch] = useReducer(reduceTable, emptyTable);
  const [chosenScene, setChosenScene] = useState<string | null>(null);
  const [selected, setSelected] = useState<string | null>(null);
  const panelRef = useRef<HTMLElement>(null);
  const scrollPanelTop = () => {
    if (panelRef.current) panelRef.current.scrollTop = 0;
  };
  const [snap, setSnap] = useState(true);
  const [fitRequest, setFitRequest] = useState(0);
  const [panelOpen, setPanelOpen] = useState(false);
  const [section, setSection] = useState<PanelSection>("scenes");
  const [boardMode, setBoardMode] = useState<
    "select" | "pan" | "ruler" | "pen"
  >("select");
  const [zoomRequest, setZoomRequest] = useState<{
    id: number;
    direction: 1 | -1;
  }>({ id: 0, direction: 1 });
  const [zoom, setZoom] = useState(100);
  const [undoAnnotations, setUndoAnnotations] = useState(0);
  const [clearAnnotations, setClearAnnotations] = useState(0);
  const [immersive, setImmersive] = useState(false);
  const home = useRef<HTMLButtonElement>(null);
  const online = useTablePresence(campaign.id, connected);
  useEffect(() => {
    const key = (event: KeyboardEvent) => {
      const target = event.target as HTMLElement;
      if (
        event.key === "Tab" &&
        !event.ctrlKey &&
        !event.altKey &&
        !event.metaKey &&
        !event.shiftKey &&
        (target === document.body ||
          target.classList.contains("tabletop-board"))
      ) {
        event.preventDefault();
        if (!event.repeat) setImmersive((v) => !v);
      }
      if (event.key === "Escape" && !event.defaultPrevented) {
        if (immersive) setImmersive(false);
        else if (!target.closest("details.scene-tree-actions[open]")) {
          setPanelOpen(false);
          diceOpenRef.current = false;
          setDiceOpen(false);
        }
      }
    };
    window.addEventListener("keydown", key);
    return () => window.removeEventListener("keydown", key);
  }, [immersive]);
  useEffect(() => {
    // Restore a keyboard entry point after leaving immersive view.
    if (!immersive && document.activeElement === document.body)
      home.current?.focus({ preventScroll: true });
  }, [immersive]);
  const [pointerMode, setPointerMode] = useState(false);
  const [diceOpen, setDiceOpen] = useState(false);
  const diceOpenRef = useRef(false);
  const [unreadRolls, setUnreadRolls] = useState(0);
  const [diceCount, setDiceCount] = useState(1);
  const [dice, setDice] = useState<number[]>([]);
  const [tool, setTool] = useState<FogTool>({ kind: "move" });
  const gm = campaign.gm_id === playerId;
  const playerNames = useMemo(() => {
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
    return names;
  }, [campaign.sheets, campaign.gm_id]);

  const [preloadStatus, setPreloadStatus] = useState<
    Record<string, Record<string, string>>
  >({});
  const [pendingRoll, setPendingRoll] = useState<{
    requestId: string;
    count: number;
    waiting: boolean;
  } | null>(null);
  const seenRolls = useRef(new Set<string>());
  useEffect(() => {
    setPreloadStatus((old) =>
      Object.fromEntries(
        Object.entries(old).map(([hash, statuses]) => [
          hash,
          Object.fromEntries(
            Object.entries(statuses).filter(([id]) => online.includes(id)),
          ),
        ]),
      ),
    );
  }, [online]);
  useEffect(() => {
    dispatch({ type: "connection" });
    setPreloadStatus({});
    setPendingRoll((pending) =>
      pending ? { ...pending, waiting: false } : null,
    );
    if (!desktop || !connected) return;
    let active = true;
    let unlisten: (() => void) | undefined;
    const preloadSequence = new Map<string, number>();
    void (async () => {
      try {
        const stop = await listen<ServerMessage>(
          "room-message",
          ({ payload: m }) => {
            if (!active) return;
            if (m.type === "table") dispatch({ type: "view", view: m.view });
            else if (m.type === "table_live" && m.op.type === "preload_map") {
              const hash = m.op.hash;
              if (gm) {
                setPreloadStatus((old) => ({ ...old, [hash]: {} }));
              } else {
                const sequence = (preloadSequence.get(hash) ?? 0) + 1;
                preloadSequence.set(hash, sequence);
                const current = () =>
                  active && preloadSequence.get(hash) === sequence;
                void (async () => {
                  try {
                    await api.tableLive({
                      type: "preload_status",
                      hash,
                      status: "loading",
                    });
                    await preloadTableMap(hash);
                    if (current())
                      await api.tableLive({
                        type: "preload_status",
                        hash,
                        status: "ready",
                      });
                  } catch {
                    if (current())
                      void api
                        .tableLive({
                          type: "preload_status",
                          hash,
                          status: "error",
                        })
                        .catch(() => undefined);
                  }
                })();
              }
            } else if (
              m.type === "table_live" &&
              m.op.type === "preload_status"
            ) {
              const { hash, status } = m.op;
              setPreloadStatus((old) => ({
                ...old,
                [hash]: { ...old[hash], [m.actor_id]: status },
              }));
            } else if (m.type === "table_live") {
              if (m.op.type === "dice_result") {
                const result = m.op;
                setPendingRoll((pending) =>
                  pending?.requestId === result.request_id &&
                  m.actor_id === playerId
                    ? null
                    : pending,
                );
                if (seenRolls.current.has(result.id)) return;
                seenRolls.current.add(result.id);
                if (seenRolls.current.size > 1024)
                  seenRolls.current.delete(
                    seenRolls.current.values().next().value!,
                  );
                if (!diceOpenRef.current)
                  setUnreadRolls((n) => Math.min(n + 1, 99));
              }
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
            else if (m.type === "read_failed")
              dispatch({
                type: "failed",
                requestId: "",
                message: m.error.message,
              });
          },
        );
        if (!active) {
          stop();
          return;
        }
        unlisten = stop;
        await api.tableRefresh();
      } catch (e) {
        if (active)
          dispatch({
            type: "failed",
            requestId: "",
            message: errorOf(e).message,
          });
      }
    })();
    return () => {
      active = false;
      unlisten?.();
    };
  }, [connected, playerId, gm]);
  useEffect(() => {
    if (!pendingRoll?.waiting) return;
    const timer = setTimeout(
      () =>
        setPendingRoll((pending) =>
          pending?.requestId === pendingRoll.requestId
            ? { ...pending, waiting: false }
            : pending,
        ),
      5000,
    );
    return () => clearTimeout(timer);
  }, [pendingRoll]);
  const sendSharedRoll = (requestId: string, count: number) => {
    setPendingRoll({ requestId, count, waiting: true });
    void api
      .tableLive({ type: "roll_dice", count, request_id: requestId })
      .catch(() =>
        setPendingRoll((pending) =>
          pending?.requestId === requestId
            ? { ...pending, waiting: false }
            : pending,
        ),
      );
  };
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

  const closeDice = () => {
    diceOpenRef.current = false;
    setDiceOpen(false);
  };
  const openPanel = (next: PanelSection) => {
    setPanelOpen(!panelOpen || section !== next);
    setSection(next);
    scrollPanelTop();
    closeDice();
  };
  const toggleDice = () => {
    const next = !diceOpen;
    diceOpenRef.current = next;
    setDiceOpen(next);
    setPanelOpen(false);
    if (next) setUnreadRolls(0);
  };

  const noBoard = !displayedScene || transition.waiting;
  const preview = gm && scene && scene.id !== view?.active_scene;
  const drawing = boardMode === "pen";
  const undoLabel = drawing ? "Undo drawing" : "Undo token action";
  return (
    <div className={`tabletop-workspace ${immersive ? "is-immersive" : ""}`}>
      <div className="tabletop-toolbar-wrap">
        <div className="tabletop-top-left">
          <button
            ref={home}
            className="tabletop-home"
            aria-label="Back to workspace"
            title="Back to workspace"
            onClick={onExit}
          >
            P
          </button>
          {gm ? (
            <button
              disabled={!view}
              aria-expanded={panelOpen && section === "scenes"}
              onClick={() => openPanel("scenes")}
            >
              <Images size={17} />
              <span>{scene?.settings.name || "Tabletop"}</span>
              <ChevronDown size={14} />
            </button>
          ) : (
            <span className="tabletop-scene-name">
              {scene?.settings.name || "Tabletop"}
            </span>
          )}
          <span
            className="tabletop-live"
            data-connected={connected && !preview}
          >
            {!connected ? "Offline" : preview ? "Preview" : "● Live"}
          </span>
        </div>
        <div className="tabletop-top-right" aria-label="Connected players">
          {online.map((id) => {
            const name =
              (playerNames.get(id) ?? `Player ${id.slice(0, 8)}`) +
              (id === playerId ? " (you)" : "");
            const initials = name.startsWith("Player ")
              ? id.slice(0, 2)
              : name.slice(0, 2);
            return (
              <span
                className="tabletop-avatar"
                title={name}
                aria-label={name}
                key={id}
              >
                {initials.toUpperCase()}
              </span>
            );
          })}
          <span className="tabletop-role">{gm ? "GM" : "Player"}</span>
          <button
            aria-label="Table settings"
            disabled={!view}
            onClick={() => openPanel("settings")}
          >
            <Settings size={19} />
          </button>
        </div>
        {diceOpen && (
          <div
            className="tabletop-dice panel"
            role="region"
            aria-label="Dice roller"
          >
            <div className="tabletop-popover-heading">
              <strong>Quick roll</strong>
              <button aria-label="Close dice" onClick={closeDice}>
                <X size={18} />
              </button>
            </div>
            <div className="tabletop-dice-count">
              <button
                disabled={diceCount <= 1}
                aria-label="Remove die"
                onClick={() => setDiceCount((n) => Math.max(1, n - 1))}
              >
                <Minus size={16} />
              </button>
              <label>
                D6
                <input
                  type="number"
                  min="1"
                  max="100"
                  value={diceCount}
                  onChange={(e) => setDiceCount(Number(e.target.value))}
                />
              </label>
              <button
                disabled={diceCount >= 100}
                aria-label="Add die"
                onClick={() => setDiceCount((n) => Math.min(100, n + 1))}
              >
                <Plus size={16} />
              </button>
            </div>
            <div className="tabletop-roll-actions">
              <button
                disabled={
                  !Number.isInteger(diceCount) ||
                  diceCount < 1 ||
                  diceCount > 100
                }
                onClick={() => {
                  setDice(rollLocalDice(diceCount));
                }}
              >
                Roll locally
              </button>
              <button
                className="tabletop-share-roll primary"
                title="The server rolls and shares the result with everyone at the table"
                disabled={
                  !connected ||
                  !!pendingRoll ||
                  !Number.isInteger(diceCount) ||
                  diceCount < 1 ||
                  diceCount > 100
                }
                onClick={() => sendSharedRoll(crypto.randomUUID(), diceCount)}
              >
                Roll for everyone
              </button>
            </div>
            {pendingRoll && (
              <p role="status">
                {pendingRoll.waiting
                  ? "Waiting for shared roll…"
                  : "Shared roll not confirmed. If the server restarted, retrying may produce a new roll."}{" "}
                {!pendingRoll.waiting && (
                  <button
                    disabled={!connected}
                    onClick={() =>
                      sendSharedRoll(pendingRoll.requestId, pendingRoll.count)
                    }
                  >
                    Retry same roll
                  </button>
                )}
                {!pendingRoll.waiting && (
                  <button onClick={() => setPendingRoll(null)}>
                    Dismiss unconfirmed roll
                  </button>
                )}
              </p>
            )}
            {state.rolls.length > 0 && (
              <div
                className="tabletop-roll-history"
                aria-label="Recent shared rolls"
              >
                <strong>Recent shared rolls</strong>
                {state.rolls.map((roll) => (
                  <div key={roll.id}>
                    <strong title={roll.actorId}>
                      {roll.actorId === playerId
                        ? "You"
                        : (playerNames.get(roll.actorId) ??
                          `Player ${roll.actorId.slice(0, 8)}`)}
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
            boardMode={boardMode}
            zoomRequest={zoomRequest}
            onZoomChange={setZoom}
            undoAnnotationRequest={undoAnnotations}
            clearAnnotationsRequest={clearAnnotations}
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
                if (!id && section === "editor") setPanelOpen(false);
                if (gm && id) {
                  setSection("editor");
                  setPanelOpen(true);
                  closeDice();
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
            <div className="tabletop-panel-heading">
              <strong>
                {
                  {
                    scenes: "Scenes",
                    tokens: "Tokens",
                    settings: "Settings",
                    editor: "Token",
                    fog: "Fog",
                  }[section]
                }
              </strong>
              <button
                aria-label="Close controls"
                onClick={() => setPanelOpen(false)}
              >
                <X size={18} />
              </button>
            </div>
            <TabletopPanel
              section={section}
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
              token={gm ? token : null}
              selectToken={(id) => {
                setSelected(id);
                if (!id) setPanelOpen(false);
              }}
              send={send}
              preloadMap={(hash) => {
                setPreloadStatus((old) => ({ ...old, [hash]: {} }));
                void api.tableLive({ type: "preload_map", hash }).catch((e) =>
                  dispatch({
                    type: "failed",
                    requestId: "",
                    message: errorOf(e).message,
                  }),
                );
              }}
              preloadStatus={preloadStatus}
              onlinePlayers={online.filter((id) => id !== playerId)}
              playerNames={playerNames}
              uploadImage={async (file, original) =>
                api.tableUpload(await prepareImage(file, original))
              }
              snap={snap}
              setSnap={setSnap}
              tool={tool}
              setTool={(next) => {
                setTool(next);
                setBoardMode("select");
                setPointerMode(false);
              }}
              disabled={!connected}
            />
          </aside>
        )}
      </div>
      <div className="tabletop-floating-tools" aria-label="Board tools">
        {(
          [
            ["pan", Hand, "Pan"],
            ["select", MousePointer2, "Select"],
            ["ruler", Ruler, "Measure"],
            ["pen", Pencil, "Draw"],
          ] as const
        ).map(([mode, Icon, label]) => (
          <button
            disabled={noBoard}
            key={mode}
            title={label}
            aria-label={label}
            aria-pressed={
              boardMode === mode && !pointerMode && tool.kind === "move"
            }
            onClick={() => {
              setBoardMode(mode);
              setPointerMode(false);
              setTool({ kind: "move" });
            }}
          >
            <Icon size={20} />
          </button>
        ))}
        <button
          title="Pointer"
          aria-label="Pointer"
          aria-pressed={pointerMode}
          disabled={!connected || !scene || transition.waiting}
          onClick={() => {
            setPointerMode((v) => !v);
            setBoardMode("select");
            setTool({ kind: "move" });
          }}
        >
          <Crosshair size={20} />
        </button>
        {gm && (
          <button
            disabled={!scene || transition.waiting}
            aria-pressed={
              tool.kind !== "move" || (panelOpen && section === "fog")
            }
            title="Fog controls"
            aria-label="Fog controls"
            onClick={() => openPanel("fog")}
          >
            <Cloud size={20} />
          </button>
        )}
        {boardMode === "pen" && (
          <button
            title="Clear drawings"
            disabled={noBoard}
            aria-label="Clear drawings"
            onClick={() => setClearAnnotations((n) => n + 1)}
          >
            <X size={20} />
          </button>
        )}
        {(drawing || gm) && (
          <button
            title={undoLabel}
            aria-label={undoLabel}
            disabled={noBoard || (!drawing && !connected)}
            onClick={() => {
              if (drawing) setUndoAnnotations((n) => n + 1);
              else if (scene) send({ type: "undo_token", scene_id: scene.id });
            }}
          >
            <Undo2 size={20} />
          </button>
        )}
      </div>
      <div className="tabletop-dock" aria-label="Tabletop controls">
        {gm && (
          <button
            disabled={!view}
            aria-pressed={panelOpen && section === "scenes"}
            onClick={() => openPanel("scenes")}
          >
            <Images size={20} />
            Scenes
          </button>
        )}
        {gm && (
          <button
            disabled={!view}
            aria-pressed={panelOpen && section === "tokens"}
            onClick={() => openPanel("tokens")}
          >
            <Users size={20} />
            Tokens
          </button>
        )}
        <button aria-pressed={diceOpen} onClick={toggleDice}>
          <Dices size={20} />
          Dice{unreadRolls > 0 && ` (${unreadRolls})`}
        </button>
        <button
          disabled={!view}
          aria-pressed={panelOpen && section === "settings"}
          onClick={() => openPanel("settings")}
        >
          <Settings size={20} />
          Settings
        </button>
      </div>
      <div className="tabletop-zoom">
        <button
          disabled={noBoard}
          aria-label="Zoom out"
          onClick={() =>
            setZoomRequest((v) => ({ id: v.id + 1, direction: -1 }))
          }
        >
          <Minus size={18} />
        </button>
        <span>{zoom}%</span>
        <button
          disabled={noBoard}
          aria-label="Zoom in"
          onClick={() =>
            setZoomRequest((v) => ({ id: v.id + 1, direction: 1 }))
          }
        >
          <Plus size={18} />
        </button>
        <button
          disabled={noBoard}
          aria-label="Fit map"
          onClick={() => setFitRequest((n) => n + 1)}
        >
          <Maximize size={18} />
        </button>
      </div>
      {immersive && (
        <button
          className="tabletop-restore"
          aria-label="Show controls (Esc)"
          title="Show controls (Esc)"
          onClick={() => setImmersive(false)}
        >
          <Maximize size={16} />
        </button>
      )}
    </div>
  );
}
