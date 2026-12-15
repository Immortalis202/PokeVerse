import {
  useId,
  useEffect,
  useLayoutEffect,
  useRef,
  useState,
  type ReactNode,
} from "react";
import {
  Flag,
  ListOrdered,
  ScrollText,
  Settings,
  Shield,
  Users,
  SkipForward,
} from "lucide-react";
import { battleEventDescription } from "./battleHpVisibility";
import { battleMenuPosition } from "./battleMenuPosition";
import type { Action } from "./bindings/Action";
import type { Campaign } from "./bindings/Campaign";
import type { Combatant } from "./bindings/Combatant";
import type { Event as CampaignEvent } from "./bindings/Event";
import { errorOf } from "./api";
import { followWindow, prependPage, type OlderHistory } from "./history";
import { battleAppearance } from "./sheets";

import {
  campaignWorkspace,
  workspaceList,
  type WorkspaceRecord,
} from "./campaignApi";
import { readNote, writeNote } from "./campaignNotes";

function PinnedNotes({
  campaignId,
  onDirty,
}: {
  campaignId: string;
  onDirty: (value: boolean) => void;
}) {
  const [notes, setNotes] = useState<WorkspaceRecord[]>([]);
  const [title, setTitle] = useState("");
  const [text, setText] = useState("");
  useEffect(() => onDirty(!!(title || text)), [title, text, onDirty]);
  const [saving, setSaving] = useState(false);
  const [status, setStatus] = useState("");
  const pending = useRef<{
    key: string;
    id: string;
    operationId: string;
  } | null>(null);
  const save = async () => {
    if (saving || !title.trim() || !text.trim()) return;
    const key = JSON.stringify([campaignId, title, text]);
    if (pending.current?.key !== key)
      pending.current = {
        key,
        id: crypto.randomUUID(),
        operationId: crypto.randomUUID(),
      };
    const attempt = pending.current;
    setSaving(true);
    setStatus("Saving…");
    try {
      const result = await campaignWorkspace({
        operation: "put",
        campaign_id: campaignId,
        id: attempt.id,
        revision: 0,
        kind: "note",
        title: title.trim(),
        body: writeNote({ text, pinned: false, tags: "", session: "" }),
        archived: false,
        operation_id: attempt.operationId,
      });
      if (!result.records.some((r) => r.id === attempt.id))
        throw new Error("Saved note was not returned. Retry to confirm.");
      setTitle("");
      setText("");
      pending.current = null;
      setStatus("Saved private note.");
    } catch (e) {
      setStatus(errorOf(e).message);
    } finally {
      setSaving(false);
    }
  };
  const [message, setMessage] = useState("Loading pinned notes…");
  useEffect(() => {
    let live = true;
    workspaceList(campaignId)
      .then(({ records }) => {
        if (!live) return;
        setNotes(
          records.filter(
            (r) => r.kind === "note" && !r.archived && readNote(r.body).pinned,
          ),
        );
        setMessage("Pin notes in Campaign to see them here.");
      })
      .catch(() => {
        if (live) setMessage("Reconnect to see pinned notes.");
      });
    return () => {
      live = false;
    };
  }, [campaignId]);
  return (
    <details>
      <summary>Private GM notes</summary>
      {(title || text) && (
        <p data-unsaved="true">Save this note before ending the battle.</p>
      )}
      <label>
        Quick note title
        <input
          value={title}
          onChange={(e) => setTitle(e.target.value)}
          disabled={saving}
        />
      </label>
      <label>
        Quick note
        <textarea
          value={text}
          onChange={(e) => setText(e.target.value)}
          disabled={saving}
        />
      </label>
      <button
        type="button"
        disabled={saving || !title.trim() || !text.trim()}
        onClick={() => void save()}
      >
        Save private note
      </button>
      {(title || text) && (
        <button
          type="button"
          disabled={saving}
          onClick={() => {
            setText("");
            setTitle("");
            setStatus("");
            pending.current = null;
          }}
        >
          Discard quick note
        </button>
      )}
      {status && <p role="status">{status}</p>}
      {!notes.length && <p>{message}</p>}
      {notes.map((n) => (
        <article key={n.id}>
          <strong>{n.title}</strong>
          <p style={{ whiteSpace: "pre-wrap", overflowWrap: "anywhere" }}>
            {readNote(n.body).text}
          </p>
        </article>
      ))}
    </details>
  );
}
const eventsPerPage = 100;

/** Reading history older than the campaign's recent window. */
export type OlderEvents = {
  load: (
    before: number,
  ) => Promise<{ events: CampaignEvent[]; first_position: number }>;
  /** Not connected: older history cannot be read. */
  offline: boolean;
};

export default function BattleMenus({
  campaign,
  heading,
  tools,
  combatants,
  initiativeControls,
  management,
  olderEvents,
}: {
  campaign: Campaign;
  heading?: ReactNode;
  tools?: ReactNode;
  combatants?: ReactNode;
  initiativeControls?: (combatant: Combatant) => ReactNode;
  management?: {
    disabled: boolean;
    execute: (action: Action) => Promise<boolean>;
  };
  olderEvents?: OlderEvents;
}) {
  // Older pages read from the server, joined to the recent window.
  const [noteDirty, setNoteDirty] = useState(false);
  const [confirmEnd, setConfirmEnd] = useState(false);
  const [older, setOlder] = useState<OlderHistory | null>(null);
  const [loadingOlder, setLoadingOlder] = useState(false);
  const [olderError, setOlderError] = useState("");
  const shownWindow = useRef({
    start: campaign.history_start,
    events: campaign.events,
  });
  useEffect(() => {
    const next = { start: campaign.history_start, events: campaign.events };
    setOlder((known) => followWindow(known, shownWindow.current, next));
    shownWindow.current = next;
  }, [campaign.history_start, campaign.events]);
  const toolsId = useId();
  const combatantsId = useId();
  const combatantsButton = useRef<HTMLButtonElement>(null);
  const combatantsPanel = useRef<HTMLElement>(null);
  const toolsButton = useRef<HTMLButtonElement>(null);
  const toolsPanel = useRef<HTMLElement>(null);
  const toolsPinned = useRef(false);
  const returningFocus = useRef(false);
  const hoverTimer = useRef<ReturnType<typeof setTimeout> | null>(null);
  const logId = useId();
  const initiativeId = useId();
  const managementId = useId();
  const logButton = useRef<HTMLButtonElement>(null);
  const initiativeButton = useRef<HTMLButtonElement>(null);
  const managementButton = useRef<HTMLButtonElement>(null);
  const logPanel = useRef<HTMLElement>(null);
  const initiativePanel = useRef<HTMLElement>(null);
  const managementPanel = useRef<HTMLElement>(null);
  const [openMenu, setOpenMenu] = useState<
    "log" | "initiative" | "management" | "tools" | "combatants" | null
  >(null);
  const [olderPage, setOlderPage] = useState(0);
  const logOpen = openMenu === "log";
  const managementOpen = openMenu === "management";
  const allEvents = older
    ? [...older.events, ...campaign.events]
    : campaign.events;
  const oldestKnown = older?.start ?? campaign.history_start;
  const totalEvents = allEvents.length;
  const lastPage = Math.max(0, Math.ceil(totalEvents / eventsPerPage) - 1);
  const page = Math.min(olderPage, lastPage);
  const lastEvent = totalEvents - page * eventsPerPage;
  const events = logOpen
    ? allEvents
        .slice(Math.max(0, lastEvent - eventsPerPage), lastEvent)
        .reverse()
    : [];
  const loadOlder = async () => {
    if (!olderEvents) return;
    setLoadingOlder(true);
    setOlderError("");
    try {
      const read = await olderEvents.load(oldestKnown);
      setOlder((known) => prependPage(known, campaign.history_start, read));
      setOlderPage(lastPage + 1);
    } catch (e) {
      setOlderError(errorOf(e).message);
    } finally {
      setLoadingOlder(false);
    }
  };
  const battle = campaign.battle?.active ? campaign.battle : null;
  const opensAbove = !!battle;
  const flow = battle?.flow;
  const order = flow?.started && flow.order.length ? flow.order : null;
  const showingInitiative = !!battle && openMenu === "initiative";
  const participants =
    battle && showingInitiative
      ? order
        ? order.flatMap((id) => {
            const combatant = battle.combatants.find((p) => p.id === id);
            return combatant ? [combatant] : [];
          })
        : battle.combatants.filter(
            (p) =>
              p.deployed &&
              (!flow || (p.hp > 0 && p.available_round <= battle.round)),
          )
      : [];
  const active = flow?.started ? flow.order[flow.cursor] : undefined;
  const InitiativeList = order ? "ol" : "ul";

  const toolsOpen = openMenu === "tools";
  const cancelHoverClose = () => {
    if (hoverTimer.current) clearTimeout(hoverTimer.current);
    hoverTimer.current = null;
  };
  const scheduleHoverClose = () => {
    cancelHoverClose();
    hoverTimer.current = setTimeout(() => {
      if (
        !toolsPinned.current &&
        !toolsPanel.current?.contains(document.activeElement) &&
        document.activeElement !== toolsButton.current
      ) {
        setOpenMenu((open) => (open === "tools" ? null : open));
      }
    }, 180);
  };
  useEffect(() => () => cancelHoverClose(), []);
  useEffect(() => {
    if (!toolsOpen) toolsPinned.current = false;
  }, [toolsOpen]);
  useEffect(() => {
    const revealLinkedControl = (event: MouseEvent) => {
      const link =
        event.target instanceof Element
          ? event.target.closest<HTMLAnchorElement>('a[href^="#"]')
          : null;
      if (!link || !link.hash) return;
      const target = document.getElementById(link.hash.slice(1));
      if (!target) return;
      const menu = toolsPanel.current?.contains(target)
        ? "tools"
        : combatantsPanel.current?.contains(target)
          ? "combatants"
          : null;
      if (!menu) return;
      event.preventDefault();
      toolsPinned.current = menu === "tools";
      setOpenMenu(menu);
      let parent = target.parentElement;
      while (parent && parent !== toolsPanel.current) {
        if (parent instanceof HTMLDetailsElement) parent.open = true;
        parent = parent.parentElement;
      }
      requestAnimationFrame(() => {
        target.scrollIntoView({ block: "nearest" });
        target
          .querySelector<HTMLElement>("button, input, select, textarea")
          ?.focus({ preventScroll: true });
      });
    };
    document.addEventListener("click", revealLinkedControl);
    return () => document.removeEventListener("click", revealLinkedControl);
  }, []);

  useLayoutEffect(() => {
    if (!openMenu) return;
    const [trigger, panel] = {
      tools: [toolsButton.current, toolsPanel.current],
      combatants: [combatantsButton.current, combatantsPanel.current],
      log: [logButton.current, logPanel.current],
      initiative: [initiativeButton.current, initiativePanel.current],
      management: [managementButton.current, managementPanel.current],
    }[openMenu];
    if (!trigger || !panel) return;

    const dismissOutside = (event: Event) => {
      // Focusing the tools trigger opens its panel, including from another menu.
      if (event.type === "focusin" && event.target === toolsButton.current)
        return;
      if (
        event.target instanceof Node &&
        !trigger.contains(event.target) &&
        !panel.contains(event.target)
      ) {
        setOpenMenu(null);
      }
    };

    const dismissOnEscape = (event: KeyboardEvent) => {
      if (event.key === "Escape" && !event.defaultPrevented) {
        event.preventDefault();
        setOpenMenu(null);
        returningFocus.current = true;
        trigger.focus({ preventScroll: true });
        returningFocus.current = false;
      }
    };

    const positionPanel = () => {
      const viewport = {
        width: document.documentElement.clientWidth,
        height: document.documentElement.clientHeight,
      };
      const anchor = trigger.getBoundingClientRect();
      const list = panel.querySelector(".battle-menu-list");
      const bounds = panel.getBoundingClientRect();
      const listOverflow = list ? list.scrollHeight - list.clientHeight : 0;
      const { left, top, bottom, maxHeight } = battleMenuPosition(
        anchor,
        { width: bounds.width, height: bounds.height + listOverflow },
        viewport,
        opensAbove,
      );

      panel.style.left = `${left}px`;
      panel.style.top = top === undefined ? "auto" : `${top}px`;
      panel.style.bottom = bottom === undefined ? "auto" : `${bottom}px`;
      panel.style.maxHeight = `${maxHeight}px`;
    };

    const onScroll = (event: Event) => {
      if (event.target instanceof Node && panel.contains(event.target)) return;
      positionPanel();
    };

    positionPanel();
    if (openMenu !== "tools")
      panel.querySelector("button")?.focus({ preventScroll: true });
    const observer = new ResizeObserver(positionPanel);
    observer.observe(panel);
    observer.observe(trigger);
    if (trigger.parentElement) observer.observe(trigger.parentElement);
    const visibility = new IntersectionObserver(([entry]) => {
      if (!entry.isIntersecting) setOpenMenu(null);
    });
    visibility.observe(trigger);
    document.addEventListener("pointerdown", dismissOutside, true);
    document.addEventListener("focusin", dismissOutside);
    document.addEventListener("keydown", dismissOnEscape);
    window.addEventListener("scroll", onScroll, true);
    window.addEventListener("resize", positionPanel);
    return () => {
      observer.disconnect();
      visibility.disconnect();
      document.removeEventListener("pointerdown", dismissOutside, true);
      document.removeEventListener("focusin", dismissOutside);
      document.removeEventListener("keydown", dismissOnEscape);
      window.removeEventListener("scroll", onScroll, true);
      window.removeEventListener("resize", positionPanel);
    };
  }, [openMenu, opensAbove]);

  const closeManagement = () => {
    setOpenMenu(null);
    managementButton.current?.focus({ preventScroll: true });
  };
  const controls = (
    <div className="battle-menu-buttons">
      {battle && <span className="battle-round">Round {battle.round}</span>}
      <button
        ref={logButton}
        type="button"
        aria-controls={logId}
        aria-expanded={logOpen}
        onClick={() => setOpenMenu((open) => (open === "log" ? null : "log"))}
      >
        <ScrollText size={15} aria-hidden="true" /> Battle log
      </button>
      <section
        ref={logPanel}
        className="battle-menu-panel battle-log-panel"
        id={logId}
        aria-label="Battle and campaign log"
        hidden={!logOpen}
      >
        {logOpen && (
          <>
            <div className="battle-menu-heading">
              <h2>Battle &amp; campaign log</h2>
              <button
                type="button"
                aria-label="Close battle log"
                onClick={() => {
                  setOpenMenu(null);
                  logButton.current?.focus({ preventScroll: true });
                }}
              >
                Close
              </button>
            </div>
            {events.length > 0 ? (
              <ol
                key={page}
                className="event-log battle-menu-list"
                tabIndex={0}
              >
                {events.map((event) => (
                  <li className="event" key={event.sequence}>
                    <span className="event-number">
                      {String(event.sequence).padStart(3, "0")}
                    </span>
                    <div>
                      <p>{battleEventDescription(event.description)}</p>
                      {event.dice.length > 0 && (
                        <div className="dice-row">
                          {event.dice.map((die, index) => (
                            <span key={index}>{die}</span>
                          ))}
                        </div>
                      )}
                    </div>
                  </li>
                ))}
              </ol>
            ) : (
              <p className="muted">
                Events will appear as the campaign progresses.
              </p>
            )}
            {lastPage > 0 && (
              <div className="battle-log-pages">
                <button
                  type="button"
                  disabled={page === 0}
                  onClick={() => setOlderPage(page - 1)}
                >
                  Newer events
                </button>
                <span>
                  Page {page + 1} of {lastPage + 1}
                </span>
                <button
                  type="button"
                  disabled={page === lastPage}
                  onClick={() => setOlderPage(page + 1)}
                >
                  Older events
                </button>
              </div>
            )}
            {olderEvents && page === lastPage && oldestKnown > 0 && (
              <div className="battle-log-older">
                <button
                  type="button"
                  disabled={olderEvents.offline || loadingOlder}
                  onClick={loadOlder}
                >
                  Load older events
                </button>
                {olderEvents.offline && (
                  <span className="muted">
                    Older history needs a connection.
                  </span>
                )}
                {olderError && (
                  <span className="error" role="alert">
                    {olderError}
                  </span>
                )}
              </div>
            )}
          </>
        )}
      </section>
      {battle && (
        <>
          <button
            ref={initiativeButton}
            type="button"
            aria-controls={initiativeId}
            aria-expanded={showingInitiative}
            onClick={() =>
              setOpenMenu((open) =>
                open === "initiative" ? null : "initiative",
              )
            }
          >
            <ListOrdered size={15} aria-hidden="true" /> Initiative
          </button>
          <section
            ref={initiativePanel}
            className="battle-menu-panel"
            id={initiativeId}
            aria-label="Initiative order"
            hidden={!showingInitiative}
          >
            {showingInitiative && (
              <>
                <div className="battle-menu-heading">
                  <h2>{order ? "Turn order" : "Initiative scores"}</h2>
                  <button
                    type="button"
                    aria-label="Close initiative"
                    onClick={() => {
                      setOpenMenu(null);
                      initiativeButton.current?.focus({
                        preventScroll: true,
                      });
                    }}
                  >
                    Close
                  </button>
                </div>
                {flow?.started && !order && (
                  <p className="muted">No turns are scheduled.</p>
                )}
                {flow && !flow.started && (
                  <p className="muted">
                    The GM confirms the turn order after all rolls.
                  </p>
                )}
                {participants.length > 0 ? (
                  <InitiativeList
                    className="battle-menu-list initiative-list"
                    tabIndex={0}
                  >
                    {participants.map((p) => (
                      <li
                        key={p.id}
                        aria-current={p.id === active ? "step" : undefined}
                      >
                        <div className="initiative-row">
                          <strong>{battleAppearance(battle, p).name}</strong>
                          <span>
                            {!flow || p.initiative_rolled
                              ? `Score ${p.initiative}`
                              : "Awaiting roll"}
                          </span>
                          {p.id === active && <b>Current turn</b>}
                          {flow?.held.includes(p.id) && <span>Held</span>}
                          {initiativeControls?.(p)}
                        </div>
                      </li>
                    ))}
                  </InitiativeList>
                ) : (
                  <p className="muted">
                    No combatants with initiative this round.
                  </p>
                )}
              </>
            )}
          </section>
        </>
      )}
      {battle && tools && (
        <>
          <button
            ref={toolsButton}
            type="button"
            aria-controls={toolsId}
            aria-expanded={toolsOpen}
            onPointerEnter={(event) => {
              cancelHoverClose();
              if (event.pointerType === "mouse") {
                setOpenMenu((open) => (open === null ? "tools" : open));
              }
            }}
            onPointerLeave={scheduleHoverClose}
            onFocus={() => {
              cancelHoverClose();
              if (!returningFocus.current) setOpenMenu("tools");
            }}
            onClick={() => {
              cancelHoverClose();
              if (toolsPinned.current && toolsOpen) {
                toolsPinned.current = false;
                setOpenMenu(null);
              } else {
                toolsPinned.current = true;
                setOpenMenu("tools");
              }
            }}
          >
            <Shield size={15} aria-hidden="true" /> Rules &amp; targeting
          </button>
          <section
            ref={toolsPanel}
            className="battle-menu-panel battle-tools-panel"
            id={toolsId}
            aria-label="Battle rules and targeting"
            hidden={!toolsOpen}
            onPointerEnter={cancelHoverClose}
            onPointerLeave={scheduleHoverClose}
          >
            <div className="battle-menu-heading">
              <h2>Battle rules &amp; targeting</h2>
              <button
                type="button"
                aria-label="Close battle rules and targeting"
                onClick={() => {
                  setOpenMenu(null);
                  returningFocus.current = true;
                  toolsButton.current?.focus({ preventScroll: true });
                  returningFocus.current = false;
                }}
              >
                Close
              </button>
            </div>
            {tools}
          </section>
        </>
      )}
      {battle && combatants && (
        <>
          <button
            ref={combatantsButton}
            type="button"
            aria-controls={combatantsId}
            aria-expanded={openMenu === "combatants"}
            onClick={() =>
              setOpenMenu((open) =>
                open === "combatants" ? null : "combatants",
              )
            }
          >
            <Users size={15} aria-hidden="true" /> Combatants
          </button>
          <section
            ref={combatantsPanel}
            className="battle-menu-panel battle-tools-panel"
            id={combatantsId}
            aria-label="Combatant sheets, reserves and detailed rolls"
            hidden={openMenu !== "combatants"}
          >
            <div className="battle-menu-heading">
              <h2>Combatants</h2>
              <button
                type="button"
                aria-label="Close combatants"
                onClick={() => {
                  setOpenMenu(null);
                  combatantsButton.current?.focus({ preventScroll: true });
                }}
              >
                Close
              </button>
            </div>
            {combatants}
          </section>
        </>
      )}
      {battle && management && (
        <>
          <button
            ref={managementButton}
            type="button"
            aria-controls={managementId}
            aria-expanded={managementOpen}
            onClick={() =>
              setOpenMenu((open) =>
                open === "management" ? null : "management",
              )
            }
          >
            <Settings size={15} aria-hidden="true" /> Manage battle
          </button>
          <section
            ref={managementPanel}
            className="battle-menu-panel"
            id={managementId}
            aria-label="Battle management"
            hidden={!managementOpen}
          >
            {
              <>
                <div className="battle-menu-heading">
                  <h2>Manage battle</h2>
                  <button
                    type="button"
                    aria-label="Close battle management"
                    onClick={closeManagement}
                  >
                    Close
                  </button>
                </div>
                <PinnedNotes campaignId={campaign.id} onDirty={setNoteDirty} />
                {noteDirty && (
                  <p>Save or discard the quick note to end battle.</p>
                )}
                <div className="battle-management-actions">
                  <button
                    type="button"
                    disabled={management.disabled}
                    onClick={() => {
                      closeManagement();
                      void management.execute({ type: "next_round" });
                    }}
                  >
                    <SkipForward size={16} aria-hidden="true" /> Next round
                  </button>
                  <button
                    type="button"
                    disabled={management.disabled || noteDirty}
                    onClick={() => {
                      if (
                        battle.combatants.some(
                          (c) => c.owner_id === "campaign:opponent",
                        )
                      )
                        setConfirmEnd(true);
                      else {
                        closeManagement();
                        void management.execute({ type: "end_battle" });
                      }
                    }}
                  >
                    <Flag size={16} aria-hidden="true" /> End battle
                  </button>
                </div>
                {confirmEnd &&
                  battle.combatants.some(
                    (c) => c.owner_id === "campaign:opponent",
                  ) && (
                    <div
                      role="alertdialog"
                      aria-label="Confirm end prepared battle"
                    >
                      <h3>End this prepared battle?</h3>
                      <p>
                        Player HP and conditions will be written back. Opponent
                        battle copies are discarded; saved NPC teams start fresh
                        next time.
                      </p>
                      {battle.combatants.some((c) => c.pending_damage) && (
                        <p>Pending damage decisions remain.</p>
                      )}
                      {battle.flow &&
                        (battle.flow.queue.length > 0 ||
                          battle.flow.window ||
                          battle.flow.deferred ||
                          battle.flow.held.length > 0) && (
                          <p>
                            Queued actions, held actions or a decision window
                            remain unresolved.
                          </p>
                        )}
                      <button
                        type="button"
                        disabled={management.disabled || noteDirty}
                        onClick={() => {
                          setConfirmEnd(false);
                          closeManagement();
                          void management.execute({ type: "end_battle" });
                        }}
                      >
                        Confirm end battle
                      </button>
                      <button
                        type="button"
                        onClick={() => setConfirmEnd(false)}
                      >
                        Cancel
                      </button>
                    </div>
                  )}
              </>
            }
          </section>
        </>
      )}
    </div>
  );

  return battle ? (
    <div className="battle-island" role="group" aria-label="Battle controls">
      {controls}
    </div>
  ) : (
    <header className="page-head battle-setup-head">
      {heading}
      {controls}
    </header>
  );
}
