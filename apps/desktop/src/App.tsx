import { CharacterSession } from "./characterSession";
import { NotesDraftProvider } from "./notesDrafts";
import DiceAppearanceSettings from "./DiceAppearanceSettings";
import { readDiceAppearance, type DiceAppearance } from "./diceAppearance";
import DiceOverlay from "./DiceOverlay";
import { DiceEventCursor, type DicePresentation } from "./dicePresentation";
import { canViewBattleHp } from "./battleHpVisibility";
import TrainingPointPool from "./TrainingPointPool";
import { localPortrait, uploadPortrait } from "./portraitSync";
import { savedRegion } from "./TrainerBanner";
import TrainerPortrait from "./TrainerPortrait";
import TrainerWallet from "./TrainerWallet";
import TrainerProfile from "./TrainerProfile";
import TrainerRoster from "./TrainerRoster";
import { swapSquad } from "./squadOrder";
import { loadBrowserPreview } from "./browserPreview";
import {
  lazy,
  Suspense,
  useCallback,
  useEffect,
  useRef,
  useState,
} from "react";
import { listen } from "@tauri-apps/api/event";
import {
  ArrowUpRight,
  Users,
  Swords,
  History,
  Plus,
  Download,
  Leaf,
  Check,
  X,
} from "lucide-react";
import { api, call, desktop, errorOf } from "./api";
import type { Catalog } from "./catalog";
import type { Sheet } from "./bindings/Sheet";
import type { Campaign } from "./bindings/Campaign";
import type { Action } from "./bindings/Action";
import type { Command } from "./bindings/Command";
import type { AppError } from "./bindings/AppError";
import type { ServerMessage } from "./bindings/ServerMessage";
import { newSheet, sheetValues } from "./sheets";
import SheetEditor from "./SheetEditor";
import CatalogView from "./CatalogView";
import BattleView from "./BattleView";
import WorkflowRoom from "./WorkflowRoom";
import CampaignWorkspace from "./CampaignWorkspace";
import CampaignNotebook from "./CampaignNotebook";
import TrainingEncounters from "./TrainingEncounters";
import ThemeSettings from "./ThemeSettings";
import { WorkspaceRail, WorkspaceToolbar } from "./WorkspaceChrome";
import ServerAccess from "./ServerAccess";
import ConnectionBanner, { type Connection } from "./ConnectionBanner";
import StartupProblem from "./StartupProblem";
import type { RoomStatus } from "./bindings/RoomStatus";
import type { KnownServer } from "./bindings/KnownServer";
import TrainerRollHistory from "./TrainerRollHistory";
import CharacterHistory from "./CharacterHistory";
import { prunePending } from "./offline";
import { readPending, writePending } from "./pendingStorage";
import { roomUpdate } from "./roomUpdate";
import SavedCampaigns from "./SavedCampaigns";
import ServerAddressField from "./ServerAddressField";
import { defaultServer } from "./server";
import type { SavedCampaign } from "./bindings/SavedCampaign";

// The tabletop and its canvas library load only when the page is opened.
const Tabletop = lazy(() => import("./Tabletop"));

export default function App() {
  const [page, setPage] = useState("Library");
  const [pendingNavigation, setPendingNavigation] = useState<
    (() => void) | null
  >(null);
  const guardNavigation = (action: () => void) => {
    if (document.querySelector('[data-unsaved="true"]'))
      setPendingNavigation(() => action);
    else action();
  };
  const beforeTabletop = useRef("Library");
  const navigateSafely = (next: string) =>
    guardNavigation(() => {
      if (next === "Tabletop" && page !== next) beforeTabletop.current = page;
      setPage(next);
    });
  const [compendiumVisited, setCompendiumVisited] = useState(false);
  useEffect(() => {
    if (page === "Compendium") setCompendiumVisited(true);
  }, [page]);
  const [previewSheets, setPreviewSheets] = useState<Sheet[]>([]);
  const [catalog, setCatalog] = useState<Catalog | null>(null);
  // This install's own player identity (campaigns on a server it was
  // paired to use the account's, `campaignPlayers`).
  const [installId, setInstallId] = useState("browser-preview");
  const [campaigns, setCampaigns] = useState<Campaign[]>([]);
  const [campaign, setCampaign] = useState<Campaign | null>(null);
  const [offlineView, setOfflineView] = useState(false);
  // The open campaign's connection as the client reports it (`null` when
  // none is open or a saved copy is viewed offline).
  const [connection, setConnection] = useState<Connection>(null);
  const connected = !offlineView && connection?.state === "connected";
  const diceCursor = useRef(new DiceEventCursor());
  const diceLive = useRef(false);
  const [diceRolls, setDiceRolls] = useState<DicePresentation[]>([]);
  const dismissDice = useCallback(
    () => setDiceRolls((previous) => previous.slice(1)),
    [],
  );
  const setRoomConnection = (status: Connection) => {
    const live = status?.state === "connected";
    diceLive.current = live;
    if (!live) {
      diceCursor.current.reset();
      setDiceRolls([]);
    }
    setConnection(status);
  };
  const connecting: Connection = {
    state: "connecting",
    message: "",
    cleared: [],
  };
  const [servers, setServers] = useState<KnownServer[]>([]);
  // The player this install acts as in each campaign it joined.
  const [campaignPlayers, setCampaignPlayers] = useState<
    Record<string, string>
  >({});
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<AppError | null>(null);
  const [startupProblem, setStartupProblem] = useState<AppError | null>(null);
  const [toast, setToast] = useState("");
  const [editor, setEditor] = useState<Sheet | null>(null);
  // When each saved campaign view was last updated (seconds; 0 unknown).
  const [saved, setSaved] = useState<SavedCampaign[]>([]);
  const cacheTimes = Object.fromEntries(
    saved.map((s) => [s.campaign_id, s.cached_at]),
  );
  const [trainerId, setTrainerId] = useState("");
  const [showArchived, setShowArchived] = useState(false);
  const [address, setAddress] = useState(defaultServer);
  const [token, setToken] = useState("");
  const [rewardSheet, setRewardSheet] = useState("");
  const [rewardXP, setRewardXP] = useState(0);
  const [rewardReason, setRewardReason] = useState("");
  // The GM is adjusting a campaign character directly (any owner).
  const [adjusting, setAdjusting] = useState(false);
  const [adjustSheet, setAdjustSheet] = useState("");
  const [backups, setBackups] = useState<string[]>([]);
  const [restoreId, setRestoreId] = useState("");
  const [confirmRestore, setConfirmRestore] = useState(false);
  const [pending, setPending] = useState<Command | null>(null);
  const pendingRef = useRef<Command | null>(null);
  const pendingBlocked = useRef(false);
  const inFlight = useRef(false);
  const campaignRef = useRef<Campaign | null>(null);
  // Whether the last campaign save from the editor was a proposal to the GM.
  const proposed = useRef(false);
  const mainRef = useRef<HTMLElement>(null);
  useEffect(() => {
    mainRef.current?.scrollTo({ top: 0, left: 0 });
  }, [page]);
  // Who this install is in the open campaign: its own identity, or the
  // account's on a server it was paired to.
  const me = (campaign && campaignPlayers[campaign.id]) || installId;
  // The Library works on the open campaign's characters you own, saved on
  // the server. Characters live only in campaigns.
  const sheets = campaign
    ? sheetValues(campaign.sheets).filter((s) => s.owner_id === me)
    : desktop
      ? []
      : previewSheets;
  // Characters change only in an open campaign while connected: no offline
  // editing.
  const editable = !!campaign && connected;
  const trainers = sheets.filter(
    (s) => s.kind === "trainer" && (showArchived || !s.archived),
  );
  const trainer = trainers.find((t) => t.id === trainerId) ?? trainers[0];
  const squad = sheets
    .filter(
      (s) =>
        s.kind === "pokemon" &&
        s.trainer_id === trainer?.id &&
        (showArchived || !s.archived),
    )
    .sort((a, b) => a.squad_order - b.squad_order);
  const setRoom = (next: Campaign, authoritative = false) => {
    const update = roomUpdate(campaignRef.current, next, authoritative);
    if (update.accept) {
      if (update.resetDice) {
        diceCursor.current.reset();
        setDiceRolls([]);
      }
      const rolls = diceCursor.current.consume(next, diceLive.current);
      if (rolls.length) setDiceRolls((previous) => [...previous, ...rolls]);
      campaignRef.current = next;
      setCampaign(next);
    }
  };
  const refresh = async () => {
    const [cs, ss, ps, ct] = await Promise.all([
      api.campaigns(),
      api.servers(),
      api.campaignPlayers(),
      api.savedCampaigns(),
    ]);
    setCampaigns(cs);
    setSaved(ct);
    // Retained commands of campaigns no longer saved here go with them.
    try {
      prunePending(localStorage, new Set(cs.map((c) => c.id)));
    } catch {
      /* Storage may be unavailable; loading a command will report it. */
    }
    setServers(ss);
    setCampaignPlayers(ps);
  };
  // The latest refresh, for event listeners registered once.
  const refreshRef = useRef(refresh);
  refreshRef.current = refresh;
  // A saved campaign viewed offline whose copy was deleted is left.
  useEffect(() => {
    if (
      offlineView &&
      campaign &&
      !campaigns.some((c) => c.id === campaign.id)
    ) {
      setCampaign(null);
      campaignRef.current = null;
      setOfflineView(false);
      setPending(null);
      pendingRef.current = null;
      pendingBlocked.current = false;
    }
  }, [campaigns, campaign, offlineView]);
  async function run(work: () => Promise<void>) {
    setBusy(true);
    setError(null);
    try {
      await work();
      return true;
    } catch (e) {
      setError(errorOf(e));
      return false;
    } finally {
      setBusy(false);
    }
  }
  useEffect(() => {
    if (desktop) {
      // When the data cannot be opened, nothing else is available: show why.
      api
        .startupProblem()
        .then((problem) => {
          if (problem) {
            setStartupProblem(problem);
            return;
          }
          return loadWorkspace();
        })
        .catch((e) => setError(errorOf(e)));
    } else
      api
        .catalog()
        .then(async (catalog) => {
          const sample = await loadBrowserPreview(catalog);
          setCatalog(catalog);
          setPreviewSheets(sample.sheets);
        })
        .catch((e) => setError(errorOf(e)));
    function loadWorkspace() {
      return Promise.all([
        api.catalog(),
        api.installPlayerId(),
        api.campaigns(),
        call<string[]>("list_backups"),
        api.servers(),
        api.campaignPlayers(),
        api.savedCampaigns(),
      ])
        .then(([c, id, cs, bs, ss, ps, ct]) => {
          setCatalog(c);
          setInstallId(id);
          setCampaigns(cs);
          setBackups(bs);
          setSaved(ct);
          try {
            prunePending(localStorage, new Set(cs.map((c) => c.id)));
          } catch {
            /* Storage may be unavailable; loading a command will report it. */
          }
          setServers(ss);
          setCampaignPlayers(ps);
        })
        .catch((e) => setError(errorOf(e)));
    }
    const listeners = desktop
      ? [
          listen<ServerMessage>("room-message", (event) => {
            const m = event.payload;
            // The open call installs its initial view. Ignore delayed events
            // from a room that has since been left or replaced.
            if ("campaign" in m && campaignRef.current?.id === m.campaign.id)
              setRoom(m.campaign, m.type === "snapshot");
            if (m.type === "error" && !m.command_id) setError(m.error);
          }),
          listen<RoomStatus>("room-status", (event) => {
            setRoomConnection(event.payload);
            // Offline notices show when the saved view was last updated;
            // withdrawn access also deletes saved views.
            if (event.payload.cleared.length) refreshRef.current();
            else if (event.payload.state !== "connected")
              api
                .savedCampaigns()
                .then(setSaved)
                .catch(() => {});
          }),
        ]
      : [];
    return () => {
      listeners.forEach((p) => p.then((unlisten) => unlisten()));
    };
  }, []);
  useEffect(() => {
    if (toast) {
      const t = setTimeout(() => setToast(""), 5000);
      return () => clearTimeout(t);
    }
  }, [toast]);
  const rememberPending = (cmd: Command | null, cid: string) => {
    writePending(localStorage, cid, cmd);
    if (campaignRef.current?.id === cid) {
      pendingRef.current = cmd;
      setPending(cmd);
    }
  };
  const loadPending = (cid: string) => {
    try {
      const saved = readPending(localStorage, cid);
      pendingBlocked.current = false;
      pendingRef.current = saved;
      setPending(saved);
    } catch {
      pendingBlocked.current = true;
      pendingRef.current = null;
      setPending(null);
      setError({
        code: "storage",
        message:
          "Cannot read the retained action. Restore access to local storage before sending actions.",
        conflicts: [],
      });
    }
  };
  async function send(action: Action) {
    const c = campaignRef.current;
    if (!c || c.id !== campaign?.id)
      throw new Error("Reopen the campaign before saving.");
    if (pendingBlocked.current)
      throw new Error(
        "Cannot access retained actions. Restore local storage before sending.",
      );
    if (pendingRef.current || inFlight.current)
      throw new Error(
        "Resolve the unacknowledged command before submitting another action.",
      );
    const cmd: Command & { dice_appearance?: DiceAppearance | null } = {
      id: crypto.randomUUID(),
      expected_revision: c.revision,
      action,
      dice_appearance: readDiceAppearance(installId),
    };
    inFlight.current = true;
    try {
      // Do not send unless the original ID can be retained for retry.
      try {
        rememberPending(cmd, c.id);
      } catch {
        pendingBlocked.current = true;
        throw new Error(
          "Cannot retain the action in local storage. Restore storage access before sending.",
        );
      }
      let result: Campaign;
      try {
        result = await api.command(cmd);
      } catch (value) {
        const e = errorOf(value);
        if (!["timeout", "disconnected", "pending"].includes(e.code)) {
          try {
            rememberPending(null, c.id);
          } catch {
            throw new Error(
              "Cannot clear the retained action. Restore storage access and retry its original ID.",
            );
          }
        }
        throw e;
      }
      if (campaignRef.current?.id === c.id) setRoom(result);
      try {
        rememberPending(null, c.id);
      } catch {
        setError({
          code: "storage",
          message:
            "Action acknowledged, but its retained ID could not be cleared. Restore storage access and retry it.",
          conflicts: [],
        });
      }
      return result;
    } finally {
      inFlight.current = false;
    }
  }
  // Migrate at most one preference per command. The server checks absence
  // atomically, including when two installations connect together.
  const attemptedAppearance = useRef(new Set<string>());
  useEffect(() => {
    if (!campaign || !connected) {
      attemptedAppearance.current.clear();
      return;
    }
    if (!desktop || pending || busy) return;
    let cancelled = false;
    const runMigration = async () => {
      for (const trainer of Object.values(campaign.sheets)) {
        if (
          !trainer ||
          trainer.owner_id !== me ||
          trainer.kind !== "trainer" ||
          trainer.archived
        )
          continue;
        const id = trainer.id;
        const key = JSON.stringify([campaign.id, me, id]);
        if (
          !campaign.portraits?.[id] &&
          !attemptedAppearance.current.has(key)
        ) {
          const value = await localPortrait(id).catch(() => undefined);
          const action = value ? await uploadPortrait(id, 0, value) : undefined;
          if (cancelled) return;
          attemptedAppearance.current.add(key);
          if (action) {
            await send(action);
            return;
          }
        }
        if (
          !campaign.backgrounds?.[id] &&
          !attemptedAppearance.current.has(key + "region")
        ) {
          const region = savedRegion("pokeverse:trainer-canvas:" + id);
          attemptedAppearance.current.add(key + "region");
          if (region !== "Default") {
            await send({
              type: "set_background",
              trainer_id: id,
              previous: null,
              region,
            });
            return;
          }
        }
      }
    };
    void runMigration().catch((e) => {
      if (!cancelled) setError(errorOf(e));
    });
    return () => {
      cancelled = true;
    };
  }, [campaign, connected, pending, busy, me]);
  const execute = (action: Action) =>
    run(async () => {
      await send(action);
    });
  // Joins or opens a campaign: connecting until the client reports.
  async function connectTo(open: () => Promise<Campaign>) {
    setRoomConnection(connecting);
    try {
      return await open();
    } catch (e) {
      setRoomConnection(null);
      throw e;
    }
  }
  function swapPokemon(first: string, second: string) {
    if (busy || !editable || !trainer || trainer.archived) return;
    const ordered = swapSquad(squad, first, second);
    if (!ordered) return;
    void execute({
      type: "reorder_squad",
      trainer_id: trainer.id,
      ordered: ordered.map((s) => [s.id, s.revision]),
    });
  }
  const leaveRoom = () =>
    run(async () => {
      await api.leave();
      setCampaign(null);
      campaignRef.current = null;
      setRoomConnection(null);
      setPending(null);
      pendingRef.current = null;
      pendingBlocked.current = false;
      await refresh();
    });
  const activeBattle = page === "Battle" && !!campaign?.battle?.active;
  const activeTable = page === "Tabletop" && !!campaign && desktop;
  if (startupProblem) return <StartupProblem problem={startupProblem} />;
  if (!catalog)
    return (
      <div className="loading">
        <div className="brand-mark">P</div>
        <h2>Opening your field journal…</h2>
        {error && <p>{error.message}</p>}
      </div>
    );
  const shell = (
    <div className={activeBattle ? "app-shell active-battle" : "app-shell"}>
      <DiceOverlay rolls={diceRolls} dismiss={dismissDice} />
      {pendingNavigation && (
        <div role="dialog" aria-modal="true" className="navigation-confirm">
          <p>Discard unsaved changes?</p>
          <button
            onClick={() => {
              const action = pendingNavigation;
              setPendingNavigation(null);
              action();
            }}
          >
            Discard
          </button>
          <button onClick={() => setPendingNavigation(null)}>
            Keep editing
          </button>
        </div>
      )}
      {!activeTable && (
        <WorkspaceRail
          page={page}
          navigate={navigateSafely}
          connected={connected}
          desktop={desktop}
          isGm={!!campaign && campaign.gm_id === me}
        />
      )}
      <div className="workspace">
        {!activeBattle && !activeTable && (
          <WorkspaceToolbar
            offlineView={offlineView}
            page={page}
            campaign={campaign}
            playerId={me}
            connection={connection}
            avatar={trainer?.name[0]?.toUpperCase() ?? "P"}
            libraryHeading={
              page === "Library" ? (
                <>
                  {trainers.length > 0 && (
                    <select
                      aria-label="Select trainer"
                      value={trainer?.id}
                      onChange={(event) => setTrainerId(event.target.value)}
                    >
                      {trainers.map((t) => (
                        <option key={t.id} value={t.id}>
                          {t.name} · {t.rank}
                          {t.archived ? " · Archived" : ""}
                        </option>
                      ))}
                    </select>
                  )}
                  <label className="checkbox muted">
                    <input
                      type="checkbox"
                      checked={showArchived}
                      onChange={(event) =>
                        setShowArchived(event.target.checked)
                      }
                    />
                    Show archived
                  </label>
                </>
              ) : undefined
            }
            actions={
              page === "Library" && campaign ? (
                <button
                  className="primary"
                  disabled={!editable || busy}
                  onClick={() => setEditor(newSheet(me, "trainer"))}
                >
                  <Plus size={17} /> New trainer
                </button>
              ) : undefined
            }
          />
        )}
        <main
          className={
            page === "Compendium"
              ? "compendium-main"
              : page === "Library"
                ? "library-main"
                : activeTable
                  ? "tabletop-main"
                  : undefined
          }
          ref={mainRef}
        >
          {page === "Campaign" &&
            campaign &&
            catalog &&
            campaign.gm_id === me && (
              <CampaignWorkspace
                disabled={busy || !connected || !!pending}
                key={JSON.stringify([campaign.id, me])}
                campaign={campaign}
                catalog={catalog}
                playerId={me}
                connected={connected}
                execute={execute}
                navigate={navigateSafely}
                guardNavigation={guardNavigation}
                adjust={(id) => {
                  const target = sheetValues(campaign.sheets).find(
                    (s) => s.id === id,
                  );
                  if (target && connected && !busy && !pending) {
                    setAdjusting(true);
                    setEditor(structuredClone(target));
                  }
                }}
                award={(id) => {
                  setRewardSheet(id);
                  navigateSafely("Room");
                }}
              />
            )}
          {page === "Campaign" && (!campaign || campaign.gm_id !== me) && (
            <section>
              <h1>Campaign unavailable</h1>
              <p>Open a campaign where you are the GM.</p>
              <button onClick={() => navigateSafely("Room")}>Open Room</button>
            </section>
          )}
          {page === "Journal" && !campaign && (
            <section>
              <h1>Journal</h1>
              <p>Open a campaign to access its journal.</p>
              <button onClick={() => navigateSafely("Room")}>Open Room</button>
            </section>
          )}
          {page === "Journal" && campaign && (
            <CampaignNotebook
              key={`${campaign.id}:${me}:${campaign.gm_id === me}:journal`}
              campaignId={campaign.id}
              playerId={me}
              connected={connected}
              mode="journal"
              isGm={campaign.gm_id === me}
            />
          )}
          {error && (
            <div className="error" role="alert">
              <div>
                <strong>Could not complete this action</strong>
                <p>{error.message}</p>
              </div>
              <button
                className="icon"
                aria-label="Dismiss error"
                onClick={() => setError(null)}
              >
                <X size={18} />
              </button>
            </div>
          )}
          {campaign && (
            <ConnectionBanner
              connection={connection}
              offlineView={offlineView}
              revision={campaign.revision}
              updated={cacheTimes[campaign.id]}
              busy={busy}
              live={activeBattle}
              onRetry={() => run(api.retryRoom)}
              onLeave={leaveRoom}
            />
          )}
          {pendingBlocked.current && campaign && (
            <div className="notice">
              <strong>Retained action unavailable.</strong> Restore local
              storage access and reopen the campaign. If the record is corrupt,
              you can discard it; its server outcome may be unknown.
              <button
                onClick={() => {
                  if (
                    !window.confirm(
                      "Discard the retained action? Its server outcome may be unknown.",
                    )
                  )
                    return;
                  try {
                    writePending(localStorage, campaign.id, null);
                    pendingBlocked.current = false;
                    pendingRef.current = null;
                    setPending(null);
                    setError(null);
                  } catch {
                    setError({
                      code: "storage",
                      message:
                        "Cannot clear the retained action. Restore local storage access first.",
                      conflicts: [],
                    });
                  }
                }}
              >
                Discard retained action
              </button>
            </div>
          )}
          {pending && campaign && (
            <div className="notice">
              <div>
                <strong>Unacknowledged action retained.</strong> Retry its
                original ID to discover whether the server committed it. No new
                actions can be submitted yet.
              </div>
              <button
                disabled={busy || !connected}
                onClick={() =>
                  run(async () => {
                    const cid = campaign.id;
                    if (
                      inFlight.current ||
                      pendingRef.current?.id !== pending.id ||
                      campaignRef.current?.id !== cid
                    )
                      throw new Error(
                        "The retained action is no longer available for retry.",
                      );
                    inFlight.current = true;
                    try {
                      let result: Campaign;
                      try {
                        result = await api.command(pending);
                      } catch (value) {
                        const e = errorOf(value);
                        if (
                          !["timeout", "disconnected", "pending"].includes(
                            e.code,
                          )
                        ) {
                          try {
                            rememberPending(null, cid);
                          } catch {
                            throw new Error(
                              "Cannot clear the retained action. Restore storage access and retry its original ID.",
                            );
                          }
                        }
                        throw e;
                      }
                      if (campaignRef.current?.id === cid) setRoom(result);
                      try {
                        rememberPending(null, cid);
                      } catch {
                        setError({
                          code: "storage",
                          message:
                            "Action acknowledged, but its retained ID could not be cleared. Restore storage access and retry it.",
                          conflicts: [],
                        });
                      }
                      setToast("Original command acknowledged.");
                    } finally {
                      inFlight.current = false;
                    }
                  })
                }
              >
                Retry original action
              </button>
            </div>
          )}
          {page === "Library" && (
            <>
              <div className="page-head">
                <div>
                  <span className="eyebrow">
                    {campaign
                      ? campaign.name.toUpperCase()
                      : "NO CAMPAIGN OPEN"}
                  </span>
                  <h1>
                    {campaign
                      ? "Your characters"
                      : "A partner for every journey."}
                  </h1>
                  <p>
                    {campaign
                      ? connected
                        ? "Saved on the server: the GM and your other devices see changes as you make them."
                        : "Offline: read-only until you reconnect to the campaign."
                      : "Characters live in campaigns: open one to create and play yours."}
                  </p>
                </div>
              </div>
              {!campaign && (
                <div className="hero">
                  <div>
                    <span className="eyebrow">BUILT FOR YOUR NEXT SESSION</span>
                    <h2>
                      Train on your own.
                      <br />
                      Adventure together.
                    </h2>
                    <p>
                      Your trainers and squads live in your campaigns.
                      <br className="wide" /> Open one to create and play your
                      characters.
                    </p>
                    <button onClick={() => navigateSafely("Room")}>
                      Open a room <ArrowUpRight size={17} />
                    </button>
                  </div>
                  <div className="hero-art">
                    <div className="orbit" />
                    <img
                      className="hero-pokemon one"
                      src="/sprites/bulbasaur.png"
                      alt="Bulbasaur"
                    />
                    <img
                      className="hero-pokemon two"
                      src="/sprites/charmander.png"
                      alt="Charmander"
                    />
                    <img
                      className="hero-pokemon three"
                      src="/sprites/squirtle.png"
                      alt="Squirtle"
                    />
                    <span className="hero-tag">
                      <Leaf size={15} /> A little progress, every day.
                    </span>
                  </div>
                </div>
              )}
              {!trainers.length && (
                <div className="empty">
                  <Users size={28} />
                  <h3>Make your first trainer</h3>
                  <p>
                    Your trainer is the home for your squad, inventory, and
                    story.
                  </p>
                  {campaign ? (
                    <button
                      disabled={!editable}
                      onClick={() => setEditor(newSheet(me, "trainer"))}
                    >
                      Create trainer
                    </button>
                  ) : (
                    <button onClick={() => navigateSafely("Room")}>
                      Open a campaign
                    </button>
                  )}
                </div>
              )}
              {trainer && (
                <CharacterSession.Provider
                  value={{
                    campaign,
                    send: editable && !busy ? send : undefined,
                    pending: !!pending,
                  }}
                >
                  <TrainerProfile
                    key={JSON.stringify([campaign?.id, trainer.id])}
                    trainer={trainer}
                    pokemon={squad}
                    catalog={catalog}
                    diceAppearanceId={installId}
                    onEdit={() => setEditor(structuredClone(trainer))}
                    onPokemon={(sheet) => setEditor(structuredClone(sheet))}
                    onSheetSaved={async (saved, updatedTrainer) => {
                      if (!desktop)
                        setPreviewSheets((current) =>
                          current.map((s) =>
                            s.id === saved.id
                              ? saved
                              : updatedTrainer?.id === s.id
                                ? updatedTrainer
                                : s,
                          ),
                        );
                      setToast(
                        desktop
                          ? saved.kind === "trainer"
                            ? "Character sheet saved."
                            : updatedTrainer
                              ? "Held item updated."
                              : "Pokémon progression saved."
                          : "Updated for this preview session.",
                      );
                    }}
                    training={
                      !campaign ? (
                        <p className="muted">
                          Training Points are distributed in a campaign.
                        </p>
                      ) : (
                        <TrainingPointPool
                          trainer={trainer}
                          pokemon={sheets.filter(
                            (s) =>
                              s.kind === "pokemon" &&
                              s.trainer_id === trainer.id &&
                              !s.archived,
                          )}
                          catalogHash={catalog.hash}
                          onChanged={refresh}
                          disabled={busy || !desktop || trainer.archived}
                          campaign={{
                            offline: !connected,
                            preview: (request) =>
                              api.previewCampaignPointTransfer(
                                campaign,
                                request,
                              ),
                            commit: async (request) => {
                              await send({ type: "transfer_points", request });
                            },
                          }}
                        />
                      )
                    }
                  >
                    {(select) => (
                      <TrainerRoster
                        trainer={trainer}
                        pokemon={squad}
                        catalog={catalog}
                        busy={busy || (desktop && !editable)}
                        onPokemon={select}
                        onAdd={() =>
                          setEditor(newSheet(me, "pokemon", trainer.id))
                        }
                        onSwap={swapPokemon}
                      />
                    )}
                  </TrainerProfile>
                </CharacterSession.Provider>
              )}
            </>
          )}
          {(compendiumVisited || page === "Compendium") && (
            <CatalogView
              key={catalog.hash}
              catalog={catalog}
              active={page === "Compendium"}
            />
          )}
          {page === "Room" && (
            <>
              <div className="page-head">
                <div>
                  <span className="eyebrow">ONE SHARED STORY</span>
                  <h1>{campaign ? campaign.name : "Gather your party."}</h1>
                  <p>
                    {campaign
                      ? `Campaign revision ${campaign.revision} · ${(campaign.host_id || campaign.gm_id) === me ? "Host · " : ""}${campaign.gm_id === me ? "You are the GM" : "You are a player"}`
                      : "Open a campaign on your server, or join one with an invitation."}
                  </p>
                </div>
                {campaign && (
                  <button disabled={busy} onClick={leaveRoom}>
                    Leave room
                  </button>
                )}
              </div>
              {!campaign ? (
                <>
                  {desktop && (
                    <ServerAccess
                      servers={servers}
                      localPlayerId={installId}
                      busy={busy}
                      notify={setToast}
                      onServersChanged={refresh}
                      onOpen={(address, campaignId) =>
                        run(async () => {
                          const c = await connectTo(() =>
                            api.openServerCampaign(address, campaignId),
                          );
                          setRoom(c);
                          setOfflineView(false);
                          loadPending(c.id);
                          await refresh();
                        })
                      }
                    />
                  )}
                  <div className="two-columns">
                    <div className="panel">
                      <Users size={26} />
                      <h2>Join with an invitation</h2>
                      <p className="muted">
                        {defaultServer
                          ? "Ask your GM for the campaign's join token. "
                          : "Ask your GM for the server address and the campaign's join token. "}
                        Internet servers use wss://; plain ws:// only works on
                        your local network. After joining once, the campaign
                        appears under My servers.
                      </p>
                      <ServerAddressField
                        value={address}
                        onChange={setAddress}
                      />
                      <label>
                        Room access token
                        <input
                          value={token}
                          onChange={(e) => setToken(e.target.value)}
                          autoComplete="off"
                        />
                      </label>
                      <button
                        className="primary"
                        disabled={busy || !address || !token}
                        onClick={() =>
                          run(async () => {
                            const c = await connectTo(() =>
                              api.join(address, token),
                            );
                            setRoom(c);
                            setOfflineView(false);
                            loadPending(c.id);
                            await refresh();
                          })
                        }
                      >
                        Join room <ArrowUpRight size={16} />
                      </button>
                      <p className="notice">
                        No cloud account required: joining signs this device in
                        to the server. The server administrator must allow the
                        server port through its firewall.
                      </p>
                    </div>
                    <SavedCampaigns
                      campaigns={campaigns}
                      saved={saved}
                      busy={busy}
                      onView={(cached) => {
                        setOfflineView(true);
                        setRoom(cached);
                        setRoomConnection(null);
                        loadPending(cached.id);
                      }}
                      onDelete={(campaignId) =>
                        run(async () => {
                          await api.deleteSavedCampaign(campaignId);
                          await refresh();
                          setToast("Saved copy deleted from this computer.");
                        })
                      }
                    />
                  </div>
                </>
              ) : (
                <>
                  <div className="panel">
                    <h2>Campaign roster</h2>
                    {!Object.keys(campaign.sheets).length && (
                      <p>No characters yet: create your trainer in Library.</p>
                    )}
                    {sheetValues(campaign.sheets)
                      .filter((s) => s.owner_id !== "campaign:opponent")
                      .map((s) => (
                        <div className="list-row" key={s.id}>
                          {s.kind === "trainer" && (
                            <CharacterSession.Provider
                              value={{
                                campaign,
                                send: connected ? send : undefined,
                              }}
                            >
                              <div
                                className="roster-scene"
                                style={{
                                  backgroundImage:
                                    campaign.backgrounds?.[s.id] &&
                                    campaign.backgrounds[s.id] !== "Default"
                                      ? "url(/trainer-fields/" +
                                        campaign.backgrounds[
                                          s.id
                                        ]!.toLowerCase() +
                                        ".webp)"
                                      : undefined,
                                }}
                              >
                                <TrainerPortrait
                                  viewOnly
                                  trainerId={s.id}
                                  name={s.name}
                                />
                              </div>
                            </CharacterSession.Provider>
                          )}
                          <div>
                            <strong>{s.name}</strong>
                            <small>
                              {s.owner_id === me
                                ? "Your sheet"
                                : "Other player"}{" "}
                              · {s.kind} · {s.rank}
                            </small>
                          </div>
                          {s.kind === "trainer" &&
                            (campaign.gm_id === me || s.owner_id === me) && (
                              <CharacterSession.Provider
                                value={{
                                  campaign,
                                  send: editable && !busy ? send : undefined,
                                  pending: !!pending,
                                }}
                              >
                                <TrainerWallet trainer={s} />
                              </CharacterSession.Provider>
                            )}
                          <span>
                            {canViewBattleHp(campaign, me, s)
                              ? `HP ${s.hp}/${s.max_hp} · `
                              : ""}
                            TP{" "}
                            {s.workflow?.training_points ??
                              (s.kind === "trainer" ? 0 : s.xp)}
                          </span>
                        </div>
                      ))}
                    <button onClick={() => navigateSafely("Battle")}>
                      Open battle control <Swords size={16} />
                    </button>
                  </div>
                  <WorkflowRoom
                    campaign={campaign}
                    playerId={me}
                    disabled={busy || !connected || !!pending}
                    execute={execute}
                  />
                  {campaign.gm_id === me && (
                    <div className="panel">
                      <h3>Campaign rewards</h3>
                      <div className="form-grid">
                        <label>
                          Trainer
                          <select
                            value={rewardSheet}
                            onChange={(e) => setRewardSheet(e.target.value)}
                          >
                            <option value="">Select recipient</option>
                            {sheetValues(campaign.sheets)
                              .filter(
                                (s) => s.kind === "trainer" && !s.archived,
                              )
                              .map((s) => (
                                <option key={s.id} value={s.id}>
                                  {s.name}
                                </option>
                              ))}
                          </select>
                        </label>
                        <label>
                          Training Points
                          <input
                            type="number"
                            min={1}
                            value={rewardXP}
                            onChange={(e) =>
                              setRewardXP(Number(e.target.value))
                            }
                          />
                        </label>
                        <label>
                          Reason
                          <input
                            value={rewardReason}
                            onChange={(e) => setRewardReason(e.target.value)}
                          />
                        </label>
                      </div>
                      <button
                        disabled={
                          busy ||
                          !connected ||
                          !!pending ||
                          !rewardSheet ||
                          rewardXP <= 0 ||
                          !rewardReason.trim() ||
                          !!campaign.battle?.active
                        }
                        onClick={() =>
                          execute({
                            type: "reward",
                            sheet_id: rewardSheet,
                            xp: rewardXP,
                            reason: rewardReason,
                          })
                        }
                      >
                        Award Training Points
                      </button>
                      <div className="form-grid">
                        <label>
                          Adjust a character
                          <select
                            value={adjustSheet}
                            onChange={(e) => setAdjustSheet(e.target.value)}
                          >
                            <option value="">Select character</option>
                            {sheetValues(campaign.sheets)
                              .filter(
                                (s) =>
                                  !s.archived &&
                                  s.owner_id !== "campaign:opponent",
                              )
                              .map((s) => (
                                <option key={s.id} value={s.id}>
                                  {s.name} ·{" "}
                                  {s.kind === "pokemon" ? "Pokémon" : "trainer"}
                                </option>
                              ))}
                          </select>
                        </label>
                      </div>
                      <p className="muted">
                        Award or correct Training Points, grant items, heal or
                        set Happiness and Loyalty directly; it applies at once.
                      </p>
                      <button
                        disabled={
                          busy || !connected || !!pending || !adjustSheet
                        }
                        onClick={() => {
                          const sheet = sheetValues(campaign.sheets).find(
                            (s) => s.id === adjustSheet,
                          );
                          if (!sheet) return;
                          setAdjusting(true);
                          setEditor(structuredClone(sheet));
                        }}
                      >
                        Adjust as GM
                      </button>
                    </div>
                  )}
                </>
              )}
            </>
          )}
          {page === "Training encounters" && (
            <TrainingEncounters
              campaign={campaign}
              catalog={catalog}
              playerId={me}
              execute={execute}
              connected={connected}
              busy={busy || !!pending}
            />
          )}
          {page === "Battle" && (
            <BattleView
              error={error}
              campaign={campaign}
              playerId={me}
              catalog={catalog}
              execute={execute}
              disabled={busy || !connected || !!pending}
              olderEvents={
                desktop
                  ? {
                      offline: !connected,
                      load: (before) => api.campaignHistory(before, 100),
                    }
                  : undefined
              }
            />
          )}
          {page === "Tabletop" && campaign && desktop && (
            <Suspense fallback={<p>Opening the tabletop…</p>}>
              <Tabletop
                key={campaign.id}
                onExit={() => navigateSafely(beforeTabletop.current)}
                campaign={campaign}
                playerId={me}
                catalog={catalog}
                connected={connected}
              />
            </Suspense>
          )}
          {page === "Tabletop" && (!campaign || !desktop) && (
            <>
              <div className="page-head">
                <div>
                  <span className="eyebrow">ONLINE ONLY</span>
                  <h1>Tabletop</h1>
                  <p>
                    {desktop
                      ? "Open a campaign to see its shared map."
                      : "Open the desktop app to use the shared map."}
                  </p>
                </div>
              </div>
              {desktop && (
                <div className="empty">
                  <button onClick={() => setPage("Room")}>
                    Open a campaign
                  </button>
                </div>
              )}
            </>
          )}
          {page === "History" && campaign && (
            <>
              <div className="page-head">
                <div>
                  <span className="eyebrow">{campaign.name.toUpperCase()}</span>
                  <h1>Character history</h1>
                  <p>
                    {campaign.gm_id === me
                      ? "Every change to the campaign's characters, as the server recorded it."
                      : "Every change to your characters in this campaign, as the server recorded it."}
                  </p>
                </div>
              </div>
              <TrainerRollHistory
                key={JSON.stringify([campaign.id, me, campaign.gm_id])}
                campaign={campaign}
                connected={connected && desktop}
              />
              <CharacterHistory
                key={campaign.id}
                campaign={campaign}
                playerId={me}
                catalog={catalog}
                connected={connected && desktop}
                load={(sheetId, before) =>
                  api.characterHistory(sheetId, before, 25)
                }
              />
            </>
          )}
          {page === "History" && !campaign && (
            <>
              <div className="page-head">
                <div>
                  <span className="eyebrow">NO CAMPAIGN OPEN</span>
                  <h1>Character history</h1>
                  <p>Open a campaign to see its characters&apos; history.</p>
                </div>
              </div>
              <div className="empty">
                <History size={30} />
                <h3>Your story is still unwritten.</h3>
                <button onClick={() => navigateSafely("Room")}>
                  Open a campaign
                </button>
              </div>
            </>
          )}
          {page === "Settings" && (
            <>
              <div className="page-head">
                <div>
                  <span className="eyebrow">YOUR DATA, ON YOUR COMPUTER</span>
                  <h1>Workspace settings</h1>
                  <p>Appearance, dice and backups.</p>
                </div>
              </div>
              <ThemeSettings />
              <DiceAppearanceSettings key={installId} playerId={installId} />
              <div className="two-columns">
                <div className="panel">
                  <h2>Back up this workspace</h2>
                  <p>
                    Consistent SQLite backups include this computer&apos;s
                    identity, server sign-ins, saved campaign views and
                    encounter drafts. Device-only portraits and backgrounds are
                    excluded; the server backs up campaign data.
                  </p>
                  <button
                    disabled={busy}
                    onClick={() =>
                      run(async () => {
                        const path = await call<string>("backup");
                        setBackups(await call<string[]>("list_backups"));
                        setToast(`Backup saved: ${path}`);
                      })
                    }
                  >
                    <Download size={16} /> Create backup
                  </button>
                  <details>
                    <summary>Restore from backup</summary>
                    {campaign && (
                      <p>Leave the campaign to restore a workspace backup.</p>
                    )}
                    <label>
                      Backup to restore
                      <select
                        value={restoreId}
                        onChange={(e) => {
                          setRestoreId(e.target.value);
                          setConfirmRestore(false);
                        }}
                      >
                        <option value="">Select backup</option>
                        {backups.map((id) => (
                          <option key={id}>{id}</option>
                        ))}
                      </select>
                    </label>
                    <label className="checkbox">
                      <input
                        type="checkbox"
                        checked={confirmRestore}
                        onChange={(e) => setConfirmRestore(e.target.checked)}
                      />{" "}
                      Replace current data with this backup
                    </label>
                    <button
                      disabled={
                        busy || !!campaign || !restoreId || !confirmRestore
                      }
                      onClick={() =>
                        run(async () => {
                          await call("restore_backup", { backupId: restoreId });
                          await refresh();
                          setBackups(await call<string[]>("list_backups"));
                          setConfirmRestore(false);
                          setToast(
                            "Backup restored. A safety backup was created first.",
                          );
                        })
                      }
                    >
                      Restore selected backup
                    </button>
                  </details>
                </div>
                <div className="panel">
                  <h2>Rules & compatibility</h2>
                  <div className="list-row">
                    <span>Edition</span>
                    <strong>Pokerole {catalog.edition}</strong>
                  </div>
                  <div className="list-row">
                    <span>Engine</span>
                    <strong>0.8.0 · Special moves and battle automation</strong>
                  </div>
                  <div className="list-row">
                    <span>Transport</span>
                    <strong>
                      Encrypted server (wss) or local-network server (ws)
                    </strong>
                  </div>
                  <div className="list-row">
                    <span>Storage</span>
                    <strong>Local SQLite</strong>
                  </div>
                  <label>
                    Catalog fingerprint
                    <code className="break">{catalog.hash}</code>
                  </label>
                  <div className="notice">
                    Shared Rust rules calculate supported rolls, derived stats,
                    turn order, reactions, Will and reviewed status/effect
                    definitions. Unreviewed effects and conflicting manual
                    entries require recorded GM adjudication. Compendium
                    warnings distinguish verified fields from resolved
                    references.
                  </div>
                  <details>
                    <summary>
                      {catalog.warnings.length} source reference warnings
                    </summary>
                    {catalog.warnings.map((w, i) => (
                      <p className="muted" key={i}>
                        {w}
                      </p>
                    ))}
                  </details>
                </div>
              </div>
            </>
          )}
        </main>
      </div>
      {editor && campaign && (
        <SheetEditor
          initial={editor}
          onError={setError}
          catalog={catalog}
          trainers={(adjusting && campaign
            ? sheetValues(campaign.sheets)
            : sheets
          ).filter((s) => s.kind === "trainer" && !s.archived)}
          close={() => {
            setEditor(null);
            setAdjusting(false);
          }}
          previewRequest={(request) =>
            api.previewCampaignWorkflow(campaign, request)
          }
          campaign={
            campaign
              ? {
                  offline: !connected,
                  pending: !!pending,
                  commit: async (request) => {
                    proposed.current = false;
                    await send({ type: "commit_workflow", request });
                  },
                  propose: async (request) => {
                    proposed.current = true;
                    await send({ type: "propose_workflow", request });
                  },
                  adjust: adjusting
                    ? async (request) => {
                        proposed.current = false;
                        await send({ type: "gm_adjust", request });
                      }
                    : undefined,
                  gmOwn: campaign.gm_id === me,
                }
              : undefined
          }
          saved={async () => {
            await refresh();
            setToast(
              adjusting
                ? "Applied as GM."
                : proposed.current
                  ? "Sent to the GM; it applies once they accept."
                  : "Saved to the campaign.",
            );
          }}
        />
      )}
      {toast && (
        <div className="toast" role="status">
          <Check size={18} />
          {toast}
        </div>
      )}
    </div>
  );
  return <NotesDraftProvider key={me}>{shell}</NotesDraftProvider>;
}
