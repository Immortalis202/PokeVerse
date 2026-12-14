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
import { useCallback, useEffect, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import {
  ArrowUpRight,
  Users,
  Swords,
  History,
  Plus,
  Download,
  Upload,
  Leaf,
  Check,
  X,
  WifiOff,
} from "lucide-react";
import { api, call, desktop, download, errorOf } from "./api";
import type { Catalog } from "./catalog";
import type { Library } from "./bindings/Library";
import type { Sheet } from "./bindings/Sheet";
import type { Campaign } from "./bindings/Campaign";
import type { Action } from "./bindings/Action";
import type { Command } from "./bindings/Command";
import type { AppError } from "./bindings/AppError";
import type { ServerMessage } from "./bindings/ServerMessage";
import { cloneTrainer, newSheet, sheetValues } from "./sheets";
import SheetEditor from "./SheetEditor";
import CatalogView from "./CatalogView";
import BattleView from "./BattleView";
import WorkflowRoom from "./WorkflowRoom";
import TrainingEncounters from "./TrainingEncounters";
import ThemeSettings from "./ThemeSettings";
import { WorkspaceRail, WorkspaceToolbar } from "./WorkspaceChrome";
import ServerAccess, { withdrawnNotice } from "./ServerAccess";
import CampaignExport, { exportFileName } from "./CampaignExport";
import type { KnownServer } from "./bindings/KnownServer";
import type { LocalCharacter } from "./bindings/LocalCharacter";
import LocalCharacters from "./LocalCharacters";
import TrainerRollHistory from "./TrainerRollHistory";
import CharacterHistory from "./CharacterHistory";
import { lastUpdated, offlineNotice } from "./offline";

export default function App() {
  const [page, setPage] = useState("Library");
  const [compendiumVisited, setCompendiumVisited] = useState(false);
  useEffect(() => {
    if (page === "Compendium") setCompendiumVisited(true);
  }, [page]);
  const [catalog, setCatalog] = useState<Catalog | null>(null);
  const [library, setLibrary] = useState<Library>({
    player_id: "browser-preview",
    sheets: [],
    history: [],
  });
  const [campaigns, setCampaigns] = useState<Campaign[]>([]);
  const [campaign, setCampaign] = useState<Campaign | null>(null);
  const [offlineView, setOfflineView] = useState(false);
  const [historySheet, setHistorySheet] = useState("");
  const [connected, setConnected] = useState(false);
  const diceCursor = useRef(new DiceEventCursor());
  const diceLive = useRef(false);
  const [diceRolls, setDiceRolls] = useState<DicePresentation[]>([]);
  const dismissDice = useCallback(
    () => setDiceRolls((previous) => previous.slice(1)),
    [],
  );
  const setRoomConnection = (live: boolean) => {
    diceLive.current = live;
    if (!live) {
      diceCursor.current.reset();
      setDiceRolls([]);
    }
    setConnected(live);
  };
  const [connectionMessage, setConnectionMessage] = useState("");
  // Why reconnecting stopped (`revoked`, `removed`, `not_member`), if it did.
  const [roomEnded, setRoomEnded] = useState<string | null>(null);
  const [servers, setServers] = useState<KnownServer[]>([]);
  // The player this install acts as in each campaign it joined.
  const [campaignPlayers, setCampaignPlayers] = useState<
    Record<string, string>
  >({});
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<AppError | null>(null);
  const [toast, setToast] = useState("");
  const [editor, setEditor] = useState<Sheet | null>(null);
  // When each saved campaign view was last updated (seconds; 0 unknown).
  const [cacheTimes, setCacheTimes] = useState<Record<string, number>>({});
  // This computer's characters: campaign, local changes, moved.
  const [local, setLocal] = useState<LocalCharacter[]>([]);
  const [trainerId, setTrainerId] = useState("");
  const [showArchived, setShowArchived] = useState(false);
  const [address, setAddress] = useState("");
  const [token, setToken] = useState("");
  const [selection, setSelection] = useState<string[]>([]);
  const [resolutions, setResolutions] = useState<Record<string, string>>({});
  const [retrySync, setRetrySync] = useState(false);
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
  const campaignRef = useRef<Campaign | null>(null);
  // Whether the last campaign save from the editor was a proposal to the GM.
  const proposed = useRef(false);
  const importRef = useRef<HTMLInputElement>(null);
  const mainRef = useRef<HTMLElement>(null);
  useEffect(() => {
    mainRef.current?.scrollTo({ top: 0, left: 0 });
  }, [page]);
  // Who this install is in the open campaign: its own identity, or the
  // account's on a server it was paired to. The library stays its own.
  const me = (campaign && campaignPlayers[campaign.id]) || library.player_id;
  const pairedHere = me !== library.player_id;
  // The Library works on the open campaign's characters you own (saved on
  // the server); without a campaign, on this computer's own library.
  const sheets = campaign
    ? sheetValues(campaign.sheets).filter((s) => s.owner_id === me)
    : library.sheets;
  const owner = campaign ? me : library.player_id;
  // Characters change only in an open campaign while connected: no offline
  // editing, and this computer's own library is read-only.
  const editable = !!campaign && connected;
  const campaignNames = Object.fromEntries(
    campaigns.map((c) => [c.id, c.name]),
  );
  // Where a library character went, for the read-only library.
  const whereabouts = (id: string) => {
    const status = local.find((l) => l.sheet_id === id);
    if (status?.moved_to)
      return `Moved to ${campaignNames[status.moved_to] ?? "a campaign"}`;
    if (status?.campaign_id)
      return `In ${campaignNames[status.campaign_id] ?? "a campaign"}: finish moving there`;
    return "On this computer only";
  };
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
  const setRoom = (next: Campaign) => {
    if (
      !campaignRef.current ||
      next.id !== campaignRef.current.id ||
      next.revision >= campaignRef.current.revision
    ) {
      if (campaignRef.current?.id !== next.id) setDiceRolls([]);
      const rolls = diceCursor.current.consume(next, diceLive.current);
      if (rolls.length) setDiceRolls((previous) => [...previous, ...rolls]);
      campaignRef.current = next;
      setCampaign(next);
    }
  };
  const refresh = async () => {
    const [l, cs, lc, ss, ps, ct] = await Promise.all([
      api.library(),
      api.campaigns(),
      api.localCharacters(),
      api.servers(),
      api.campaignPlayers(),
      api.cacheTimes(),
    ]);
    setLibrary(l);
    setCampaigns(cs);
    setLocal(lc);
    setCacheTimes(ct);
    setServers(ss);
    setCampaignPlayers(ps);
  };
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
      Promise.all([
        api.catalog(),
        api.library(),
        api.campaigns(),
        call<string[]>("list_backups"),
        api.localCharacters(),
        api.servers(),
        api.campaignPlayers(),
        api.cacheTimes(),
      ])
        .then(([c, l, cs, bs, lc, ss, ps, ct]) => {
          setCatalog(c);
          setLibrary(l);
          setCampaigns(cs);
          setBackups(bs);
          setLocal(lc);
          setCacheTimes(ct);
          setServers(ss);
          setCampaignPlayers(ps);
        })
        .catch((e) => setError(errorOf(e)));
    } else
      api
        .catalog()
        .then(async (catalog) => {
          const sample = await loadBrowserPreview(catalog);
          setCatalog(catalog);
          setLibrary(sample);
        })
        .catch((e) => setError(errorOf(e)));
    const listeners = desktop
      ? [
          listen<ServerMessage>("room-message", (event) => {
            const m = event.payload;
            if ("campaign" in m) setRoom(m.campaign);
            if (m.type === "error" && !m.command_id) setError(m.error);
          }),
          listen<{ connected: boolean; message: string; code?: string }>(
            "room-status",
            (event) => {
              setRoomConnection(event.payload.connected);
              setConnectionMessage(event.payload.message);
              setRoomEnded(
                event.payload.connected ? null : (event.payload.code ?? null),
              );
              // Offline notices show when the saved view was last updated.
              if (!event.payload.connected)
                api
                  .cacheTimes()
                  .then(setCacheTimes)
                  .catch(() => {});
            },
          ),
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
    setPending(cmd);
    if (cmd) localStorage.setItem(`pending:${cid}`, JSON.stringify(cmd));
    else localStorage.removeItem(`pending:${cid}`);
  };
  const loadPending = (cid: string) => {
    try {
      setPending(JSON.parse(localStorage.getItem(`pending:${cid}`) ?? "null"));
    } catch {
      setPending(null);
    }
  };
  async function send(action: Action) {
    const c = campaignRef.current;
    if (!c || c.id !== campaign?.id)
      throw new Error("Reopen the campaign before saving.");
    if (pending)
      throw new Error(
        "Resolve the unacknowledged command before submitting another action.",
      );
    const cmd: Command & { dice_appearance?: DiceAppearance | null } = {
      id: crypto.randomUUID(),
      expected_revision: c.revision,
      action,
      dice_appearance: readDiceAppearance(library.player_id),
    };
    rememberPending(cmd, c.id);
    try {
      const result = await api.command(cmd);
      setRoom(result);
      rememberPending(null, c.id);
      return result;
    } catch (value) {
      const e = errorOf(value);
      // The originating editor may have been dismissed while awaiting the server.
      setError(e);
      if (!["timeout", "disconnected", "pending"].includes(e.code))
        rememberPending(null, c.id);
      throw e;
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
  // Finishes moving characters already in the open campaign: brings their
  // last local changes (one final synchronization), then records them as
  // moved, leaving a read-only copy on this computer.
  async function finishMoving(
    ids: string[] = selection,
    choices: Record<string, string> = resolutions,
  ) {
    if (!campaign) return;
    setRetrySync(false);
    setSelection(ids);
    await run(async () => {
      try {
        // A paired install acts as another account: the server would refuse
        // its local copies, so it keeps the campaign's version.
        const changed = pairedHere
          ? []
          : ids.filter((id) => local.find((l) => l.sheet_id === id)?.changed);
        if (changed.length) {
          const submitted = await api.prepareSync(
            changed,
            campaign.id,
            choices,
          );
          await send({ type: "sync", sheets: submitted });
        }
        await api.markMoved(campaign.id, ids);
        await refresh();
        setResolutions({});
        setToast(
          changed.length
            ? "Final changes brought; these characters now live in the campaign."
            : "These characters now live in the campaign.",
        );
      } catch (e) {
        if (errorOf(e).code === "conflict") setRetrySync(true);
        throw e;
      }
    });
  }
  function swapPokemon(first: string, second: string) {
    if (busy || !trainer || trainer.archived) return;
    const ordered = swapSquad(squad, first, second);
    if (!ordered) return;
    if (!desktop) {
      const positions = new Map(ordered.map((sheet, i) => [sheet.id, i]));
      setLibrary((current) => ({
        ...current,
        sheets: current.sheets.map((sheet) => {
          const index = positions.get(sheet.id);
          return index === undefined ? sheet : { ...sheet, squad_order: index };
        }),
      }));
      return;
    }

    void execute({
      type: "reorder_squad",
      trainer_id: trainer.id,
      ordered: ordered.map((s) => [s.id, s.revision]),
    });
  }
  const makeCopy = () =>
    run(async () => {
      if (!trainer) return;
      const copies = cloneTrainer(sheets, trainer);
      if (!desktop) {
        setLibrary((current) => ({
          ...current,
          sheets: [...current.sheets, ...copies],
        }));
        setTrainerId(copies[0].id);
        setToast("Trainer copied for this preview session.");
        return;
      }

      await send({
        type: "propose_move",
        move_id: crypto.randomUUID(),
        sheets: copies,
        reason: "Copy trainer and squad",
      });
      setToast("Trainer and squad copies sent for GM approval.");
    });
  // Asks the GM to accept library characters into the open campaign; each
  // Pokémon brings its trainer unless the trainer is already there.
  const moveCharacters = async (ids: string[], reason: string) => {
    if (!campaign) return;
    await run(async () => {
      const chosen = new Set(ids);
      for (const id of ids) {
        const trainerId = library.sheets.find((s) => s.id === id)?.trainer_id;
        if (
          trainerId &&
          !campaign.sheets[trainerId] &&
          library.sheets.some((s) => s.id === trainerId)
        )
          chosen.add(trainerId);
      }
      await send({
        type: "propose_move",
        move_id: crypto.randomUUID(),
        sheets: library.sheets.filter((s) => chosen.has(s.id)),
        reason,
      });
      setToast("Sent to the GM; the characters join once they accept.");
    });
  };
  // Characters the GM accepted into the open campaign are recorded as moved.
  useEffect(() => {
    if (!campaign || !desktop) return;
    const arrived = local
      .filter(
        (l) =>
          !l.moved_to &&
          !l.campaign_id &&
          campaign.sheets[l.sheet_id]?.owner_id === me,
      )
      .map((l) => l.sheet_id);
    if (!arrived.length) return;
    api
      .markMoved(campaign.id, arrived)
      .then(refresh)
      .catch((e) => setError(errorOf(e)));
  }, [campaign, local, me]);
  const activeBattle = page === "Battle" && !!campaign?.battle?.active;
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
      <WorkspaceRail
        page={page}
        navigate={setPage}
        connected={connected}
        desktop={desktop}
      />
      <div className="workspace">
        {!activeBattle && (
          <WorkspaceToolbar
            offlineView={offlineView}
            page={page}
            campaign={campaign}
            playerId={me}
            connected={connected}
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
                  onClick={() => setEditor(newSheet(owner, "trainer"))}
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
                : undefined
          }
          ref={mainRef}
        >
          {error && (
            <div className="error" role="alert">
              <div>
                <strong>
                  {error.code === "conflict"
                    ? "Reconciliation needs your choice"
                    : "Could not complete this action"}
                </strong>
                <p>{error.message}</p>
                {error.conflicts.map((path) => (
                  <label className="conflict" key={path}>
                    {path}
                    <select
                      value={resolutions[path] ?? ""}
                      onChange={(e) =>
                        setResolutions((r) => ({
                          ...r,
                          [path]: e.target.value,
                        }))
                      }
                    >
                      <option value="">Choose value</option>
                      <option value="local">Personal value</option>
                      <option value="remote">Campaign value</option>
                    </select>
                  </label>
                ))}
                {retrySync && error.conflicts.length > 0 && (
                  <button
                    disabled={
                      busy || error.conflicts.some((p) => !resolutions[p])
                    }
                    onClick={() => finishMoving()}
                  >
                    Reconcile with these choices
                  </button>
                )}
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
          {campaign && !connected && (
            <div className="notice" role={activeBattle ? "status" : undefined}>
              <WifiOff size={16} />
              {offlineNotice(
                offlineView,
                cacheTimes[campaign.id],
                withdrawnNotice(roomEnded) ??
                  (connectionMessage ||
                    "Server unavailable; battle is paused."),
              )}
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
                    try {
                      const result = await api.command(pending);
                      setRoom(result);
                      rememberPending(null, campaign.id);
                      setToast("Original command acknowledged.");
                    } catch (e) {
                      if (
                        !["timeout", "disconnected", "pending"].includes(
                          errorOf(e).code,
                        )
                      )
                        rememberPending(null, campaign.id);
                      throw e;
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
                      : "ON THIS COMPUTER"}
                  </span>
                  <h1>
                    {campaign
                      ? "Your characters"
                      : trainers.length
                        ? "Trainer library"
                        : "A partner for every journey."}
                  </h1>
                  <p>
                    {campaign
                      ? connected
                        ? "Saved on the server: the GM and your other devices see changes as you make them."
                        : "Offline: read-only until you reconnect to the campaign."
                      : "Read-only copies on this computer. Characters now live in campaigns: open one to move these into it."}
                  </p>
                </div>
              </div>
              {!campaign && !library.sheets.length && (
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
                    <button onClick={() => setPage("Room")}>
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
                      onClick={() => setEditor(newSheet(owner, "trainer"))}
                    >
                      Create trainer
                    </button>
                  ) : (
                    <button onClick={() => setPage("Room")}>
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
                    onEdit={() => setEditor(structuredClone(trainer))}
                    onPokemon={(sheet) => setEditor(structuredClone(sheet))}
                    onSheetSaved={async (saved, updatedTrainer) => {
                      if (!desktop)
                        setLibrary((current) => ({
                          ...current,
                          sheets: current.sheets.map((s) =>
                            s.id === saved.id
                              ? saved
                              : updatedTrainer?.id === s.id
                                ? updatedTrainer
                                : s,
                          ),
                        }));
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
                          setEditor(newSheet(owner, "pokemon", trainer.id))
                        }
                        onCopy={makeCopy}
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
                  <button
                    disabled={busy}
                    onClick={() =>
                      run(async () => {
                        await api.leave();
                        setRoomEnded(null);
                        setCampaign(null);
                        campaignRef.current = null;
                        setRoomConnection(false);
                        setPending(null);
                        await refresh();
                      })
                    }
                  >
                    Leave room
                  </button>
                )}
              </div>
              {!campaign ? (
                <>
                  {desktop && (
                    <ServerAccess
                      servers={servers}
                      localPlayerId={library.player_id}
                      busy={busy}
                      notify={setToast}
                      onServersChanged={refresh}
                      onOpen={(address, campaignId) =>
                        run(async () => {
                          const c = await api.openServerCampaign(
                            address,
                            campaignId,
                          );
                          await refresh();
                          setRoomEnded(null);
                          setRoom(c);
                          setOfflineView(false);
                          setRoomConnection(true);
                          loadPending(c.id);
                          setSelection([]);
                        })
                      }
                    />
                  )}
                  <div className="two-columns">
                    <div className="panel">
                      <Users size={26} />
                      <h2>Join with an invitation</h2>
                      <p className="muted">
                        Ask your GM for the server address and the campaign's
                        join token. Internet servers use wss://; plain ws://
                        only works on your local network. After joining once,
                        the campaign appears under My servers.
                      </p>
                      <label>
                        Server address
                        <input
                          placeholder="wss://your-server.example/room"
                          value={address}
                          onChange={(e) => setAddress(e.target.value)}
                        />
                      </label>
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
                            const c = await api.join(address, token);
                            await refresh();
                            setRoomEnded(null);
                            setRoom(c);
                            setOfflineView(false);
                            setRoomConnection(true);
                            loadPending(c.id);
                            setSelection([]);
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
                    <div className="panel">
                      {" "}
                      <label>
                        View a saved campaign offline
                        <select
                          value=""
                          onChange={(e) => {
                            const cached = campaigns.find(
                              (c) => c.id === e.target.value,
                            );
                            if (cached) {
                              setOfflineView(true);
                              setRoom(cached);
                              setRoomConnection(false);
                              setSelection([]);
                              loadPending(cached.id);
                            }
                          }}
                        >
                          <option value="">
                            Choose a saved campaign (read-only)…
                          </option>
                          {campaigns.map((c) => (
                            <option key={c.id} value={c.id}>
                              {c.name} · {lastUpdated(cacheTimes[c.id])}
                            </option>
                          ))}
                        </select>
                      </label>
                    </div>
                  </div>
                  <CampaignExport
                    campaigns={campaigns}
                    localPlayerId={library.player_id}
                    busy={busy}
                    onExport={(c) =>
                      run(async () => {
                        download(
                          exportFileName(c.name),
                          await api.exportCampaign(c.id),
                        );
                        setToast("Campaign exported.");
                      })
                    }
                  />
                </>
              ) : (
                <>
                  <div className="panel">
                    <h2>Campaign roster</h2>
                    {!Object.keys(campaign.sheets).length && (
                      <p>
                        Bring your trainer and squad into this campaign below.
                      </p>
                    )}
                    {sheetValues(campaign.sheets).map((s) => (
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
                            {s.owner_id === me ? "Your sheet" : "Other player"}{" "}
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
                    <button onClick={() => setPage("Battle")}>
                      Open battle control <Swords size={16} />
                    </button>
                  </div>
                  {desktop && (
                    <LocalCharacters
                      campaign={campaign}
                      playerId={me}
                      sheets={library.sheets}
                      local={local}
                      campaignNames={campaignNames}
                      paired={pairedHere}
                      disabled={busy || !connected || !!pending}
                      onFinish={(ids) => finishMoving(ids, resolutions)}
                      onMove={moveCharacters}
                    />
                  )}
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
                              .filter((s) => !s.archived)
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
                  <span className="eyebrow">ON THIS COMPUTER</span>
                  <h1>Your progression journal</h1>
                  <p>
                    What this computer recorded before characters moved to
                    campaigns. Open a campaign to see its characters&apos;
                    history.
                  </p>
                </div>
              </div>
              <div className="panel">
                {!!library.history.length && (
                  <label>
                    Filter by sheet
                    <select
                      value={historySheet}
                      onChange={(e) => setHistorySheet(e.target.value)}
                    >
                      <option value="">All sheets</option>
                      {Array.from(
                        new Map(
                          library.history.map((h) => [
                            h.sheet_id,
                            h.after.name,
                          ]),
                        ),
                        ([id, name]) => (
                          <option key={id} value={id}>
                            {name}
                          </option>
                        ),
                      )}
                    </select>
                  </label>
                )}
                {[...library.history]
                  .reverse()
                  .filter((h) => !historySheet || h.sheet_id === historySheet)
                  .map((h) => (
                    <div className="list-row" key={h.id}>
                      <div>
                        <strong>{h.after.name}</strong>
                        <p>{h.description}</p>
                        <small>
                          Revision {h.revision} · Points spent {h.xp_cost}
                        </small>
                      </div>
                      <span className="pill">{h.after.rank}</span>
                    </div>
                  ))}
                {!library.history.length && (
                  <div className="empty">
                    <History size={30} />
                    <h3>Your story is still unwritten.</h3>
                    <p>Nothing was recorded on this computer.</p>
                  </div>
                )}
              </div>
            </>
          )}
          {page === "Settings" && (
            <>
              <div className="page-head">
                <div>
                  <span className="eyebrow">YOUR DATA, ON YOUR COMPUTER</span>
                  <h1>Workspace settings</h1>
                  <p>
                    Appearance, backups, portable sheets, and campaign rules.
                  </p>
                </div>
              </div>
              <ThemeSettings />
              <DiceAppearanceSettings
                key={library.player_id}
                playerId={library.player_id}
              />
              <div className="two-columns">
                <div className="panel">
                  <h2>Personal library</h2>
                  <p>
                    Exports are portable JSON. Import creates new identities so
                    sheets never overwrite existing characters.
                  </p>
                  <div className="inline">
                    <button
                      disabled={busy}
                      onClick={() =>
                        run(async () => {
                          download(
                            "pokeverse-library.json",
                            await call<string>("export_library"),
                          );
                        })
                      }
                    >
                      <Download size={16} /> Export
                    </button>
                    <button
                      disabled={busy}
                      onClick={() => importRef.current?.click()}
                    >
                      <Upload size={16} /> Import
                    </button>
                    <input
                      hidden
                      type="file"
                      accept=".json,application/json"
                      ref={importRef}
                      onChange={(e) => {
                        const file = e.target.files?.[0];
                        if (file)
                          run(async () => {
                            await call("import_library", {
                              text: await file.text(),
                            });
                            await refresh();
                            setToast(
                              "Library imported as new character copies.",
                            );
                          });
                        e.target.value = "";
                      }}
                    />
                  </div>
                </div>
                <div className="panel">
                  <h2>Back up this workspace</h2>
                  <p>
                    Workspace backups cover local databases only. They exclude
                    device-only portraits and backgrounds. The server backs up
                    campaign data.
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
      {editor && (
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
          readOnly={
            campaign
              ? undefined
              : `${whereabouts(editor.id)}. Characters on this computer are read-only: open a campaign to move them into it.`
          }
          previewRequest={
            campaign
              ? (request) => api.previewCampaignWorkflow(campaign, request)
              : undefined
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
  return (
    <NotesDraftProvider key={library.player_id}>{shell}</NotesDraftProvider>
  );
}
