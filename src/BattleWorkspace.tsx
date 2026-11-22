import type { ComponentProps } from "react";
import BattleMoveDeclaration from "./BattleMoveDeclaration";
import BattleNextAction from "./BattleNextAction";
import BattlefieldFormation from "./BattlefieldFormation";

type Props = ComponentProps<typeof BattleNextAction>;

export default function BattleWorkspace(props: Props) {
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
          <h2>Battlefield</h2>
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
