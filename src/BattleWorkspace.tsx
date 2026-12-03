import { useId, useRef, type ComponentProps } from "react";
import { Layers, Settings, X } from "lucide-react";
import BattleTools from "./BattleTools";
import BattleMoveDeclaration from "./BattleMoveDeclaration";
import BattleNextAction from "./BattleNextAction";
import BattlefieldFormation from "./BattlefieldFormation";

type Props = ComponentProps<typeof BattleNextAction>;

export default function BattleWorkspace(props: Props) {
  const configuration = useRef<HTMLDialogElement>(null);
  const configurationTitle = useId();
  const { campaign, playerId, catalog } = props;
  const battle = campaign.battle!;
  const flow = battle.flow!;
  const activeId = flow.order[flow.cursor];
  const active = battle.combatants.find((p) => p.id === activeId);
  const declaring =
    !!active &&
    flow.started &&
    !flow.queue.length &&
    !flow.window &&
    !(flow.ability_rules && flow.ability_events.length) &&
    !(flow.battlefield?.enabled && flow.battlefield.events.length) &&
    (active.owner_id === playerId || campaign.gm_id === playerId);
  const composer = declaring && active && (
    <BattleMoveDeclaration
      campaign={campaign}
      catalog={catalog}
      actor={active}
      playerId={playerId}
      disabled={props.disabled}
      error={props.error}
      execute={props.execute}
    />
  );
  return (
    <div
      className="journal-workspace"
      onClick={(event) => {
        const link =
          event.target instanceof Element &&
          event.target.closest<HTMLAnchorElement>('a[href^="#"]');
        if (!link) return;
        let parent = document.getElementById(link.hash.slice(1))?.parentElement;
        while (parent) {
          if (parent instanceof HTMLDetailsElement) parent.open = true;
          parent = parent.parentElement;
        }
      }}
    >
      <section className="journal-field" aria-label="Battlefield positions">
        <header className="field-heading">
          <h2>
            <span className="neon-pokeball" aria-hidden="true" />
            Battlefield{" "}
            <span className="field-title-slashes" aria-hidden="true">
              //
            </span>
          </h2>
          <span className="field-round">
            <Layers size={21} aria-hidden="true" />
            Round {battle.round}
          </span>
          {campaign.gm_id === playerId && (
            <>
              <button
                type="button"
                className="icon battle-configuration-trigger"
                aria-label="GM configuration and recovery"
                aria-haspopup="dialog"
                title="GM configuration and recovery"
                onClick={() => configuration.current?.showModal()}
              >
                <Settings size={17} aria-hidden="true" />
              </button>
              <dialog
                ref={configuration}
                className="battle-configuration-dialog"
                aria-labelledby={configurationTitle}
                onClick={(event) => {
                  if (event.target === event.currentTarget) {
                    const bounds = event.currentTarget.getBoundingClientRect();
                    if (
                      event.clientX < bounds.left ||
                      event.clientX > bounds.right ||
                      event.clientY < bounds.top ||
                      event.clientY > bounds.bottom
                    )
                      configuration.current?.close();
                  }
                }}
              >
                <div className="battle-menu-heading">
                  <h2 id={configurationTitle}>GM configuration and recovery</h2>
                  <button
                    type="button"
                    className="icon"
                    aria-label="Close GM configuration"
                    onClick={() => configuration.current?.close()}
                  >
                    <X size={17} aria-hidden="true" />
                  </button>
                </div>
                <BattleTools
                  campaign={campaign}
                  playerId={playerId}
                  disabled={props.disabled}
                  execute={props.execute}
                />
              </dialog>
            </>
          )}
        </header>
        <BattlefieldFormation
          campaign={campaign}
          catalog={catalog}
          playerId={playerId}
        />
      </section>
      <BattleNextAction {...props} composer={composer} />
    </div>
  );
}
