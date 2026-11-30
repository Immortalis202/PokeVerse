import {
  useId,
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
  SkipForward,
} from "lucide-react";
import { battleMenuPosition } from "./battleMenuPosition";
import type { Action } from "./bindings/Action";
import type { Campaign } from "./bindings/Campaign";
import { battleAppearance } from "./sheets";

const eventsPerPage = 100;

export default function BattleMenus({
  campaign,
  heading,
  management,
}: {
  campaign: Campaign;
  heading?: ReactNode;
  management?: {
    disabled: boolean;
    execute: (action: Action) => Promise<boolean>;
  };
}) {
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
    "log" | "initiative" | "management" | null
  >(null);
  const [olderPage, setOlderPage] = useState(0);
  const logOpen = openMenu === "log";
  const managementOpen = openMenu === "management";
  const totalEvents = campaign.events.length;
  const lastPage = Math.max(0, Math.ceil(totalEvents / eventsPerPage) - 1);
  const page = Math.min(olderPage, lastPage);
  const lastEvent = totalEvents - page * eventsPerPage;
  const events = logOpen
    ? campaign.events
        .slice(Math.max(0, lastEvent - eventsPerPage), lastEvent)
        .reverse()
    : [];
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

  useLayoutEffect(() => {
    if (!openMenu) return;
    const [trigger, panel] = {
      log: [logButton.current, logPanel.current],
      initiative: [initiativeButton.current, initiativePanel.current],
      management: [managementButton.current, managementPanel.current],
    }[openMenu];
    if (!trigger || !panel) return;

    const dismissOutside = (event: Event) => {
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
        trigger.focus({ preventScroll: true });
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
                      <p>{event.description}</p>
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
            {managementOpen && (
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
                    disabled={management.disabled}
                    onClick={() => {
                      closeManagement();
                      void management.execute({ type: "end_battle" });
                    }}
                  >
                    <Flag size={16} aria-hidden="true" /> End battle
                  </button>
                </div>
              </>
            )}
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
