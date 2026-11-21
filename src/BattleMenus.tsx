import { useId, useRef, useState, type ReactNode } from "react";
import { ListOrdered, ScrollText } from "lucide-react";
import type { Campaign } from "./bindings/Campaign";
import { battleAppearance } from "./sheets";

const eventsPerPage = 100;

export default function BattleMenus({
  campaign,
  heading,
  management,
}: {
  campaign: Campaign;
  heading: ReactNode;
  management?: ReactNode;
}) {
  const logId = useId();
  const initiativeId = useId();
  const logButton = useRef<HTMLButtonElement>(null);
  const initiativeButton = useRef<HTMLButtonElement>(null);
  const [logOpen, setLogOpen] = useState(false);
  const [olderPage, setOlderPage] = useState(0);
  const [initiativeOpen, setInitiativeOpen] = useState(false);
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
  const flow = battle?.flow;
  const order = flow?.started && flow.order.length ? flow.order : null;
  const showingInitiative = !!battle && initiativeOpen;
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

  return (
    <div className="battle-menus">
      <header className={battle ? "page-head battle-page-head" : "page-head"}>
        {heading}
        <div className="battle-menu-buttons">
          <button
            ref={logButton}
            type="button"
            aria-controls={logId}
            aria-expanded={logOpen}
            onClick={() => setLogOpen((open) => !open)}
          >
            <ScrollText size={15} aria-hidden="true" /> Battle log
          </button>
          {battle && (
            <button
              ref={initiativeButton}
              type="button"
              aria-controls={initiativeId}
              aria-expanded={showingInitiative}
              onClick={() => setInitiativeOpen((open) => !open)}
            >
              <ListOrdered size={15} aria-hidden="true" /> Initiative
            </button>
          )}
          {management}
        </div>
      </header>
      <div
        className="battle-menu-panels"
        hidden={!logOpen && !showingInitiative}
      >
        <section
          className="battle-menu-panel"
          id={logId}
          aria-label="Battle and campaign log"
          hidden={!logOpen}
        >
          {logOpen && (
            <>
              <header className="battle-menu-heading">
                <h2>Battle &amp; campaign log</h2>
                <button
                  type="button"
                  aria-label="Close battle log"
                  onClick={() => {
                    setLogOpen(false);
                    logButton.current?.focus();
                  }}
                >
                  Close
                </button>
              </header>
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
          <section
            className="battle-menu-panel"
            id={initiativeId}
            aria-label="Initiative order"
            hidden={!showingInitiative}
          >
            {showingInitiative && (
              <>
                <header className="battle-menu-heading">
                  <h2>{order ? "Turn order" : "Initiative scores"}</h2>
                  <button
                    type="button"
                    aria-label="Close initiative"
                    onClick={() => {
                      setInitiativeOpen(false);
                      initiativeButton.current?.focus();
                    }}
                  >
                    Close
                  </button>
                </header>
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
        )}
      </div>
    </div>
  );
}
