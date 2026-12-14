
import { renderToStaticMarkup } from "react-dom/server";
import BattlefieldFormation from "./BattlefieldFormation";
import BattleTargetFormation from "./BattleTargetFormation";
import { battleTargetIds, getBattleTargeting } from "./battleTargeting";
import BattleView from "./BattleView";
import BattleTools from "./BattleTools";
import { newSheet } from "./sheets";
import type { Campaign } from "./bindings/Campaign";
import type { Combatant } from "./bindings/Combatant";
import type { Catalog } from "./catalog";

const catalog: Catalog = {
  edition: "3.0",
  hash: "catalog",
  species: [],
  moves: [],
  abilities: [],
  natures: [],
  items: [],
  warnings: [],
};
const trainer = {
  ...newSheet("player", "trainer"),
  id: "trainer",
  name: "Player trainer",
};
const sheets = Object.fromEntries(
  [
    trainer,
    ...["active", "reserve", "waiting", "opponent"].map((id) => ({
      ...newSheet(id === "opponent" ? "gm" : "player", "pokemon"),
      id,
      trainer_id: trainer.id,
      name: id,
    })),
  ].map((s) => [s.id, s]),
);
const profile = { version: 1, defenses: "split", hp: "vitality" };
const campaign: Campaign = {
  form_memory: {},
  ability_inheritance: { minutes: 0, copies: {}, selected: {}, history: [] },
  id: "campaign",
  name: "Gym",
  host_id: "host",
  gm_id: "gm",
  revision: 1,
  engine: "0.2.0-core",
  catalog_hash: "catalog",
  sheets,
  battle: null,
  finished_battles: [],
  events: [],
  battle_undo: [],
  rules_profile: profile,
  proposals: [],
  battle_revision: 0,
  rollback: null,
  history_start: 0,
  moves: [],
  training_encounters: [],
};
function fighter(id: string): Combatant {
  return {
    runtime: {
      ability: { flags: [], counters: {} },
      will: 0,
      pain_ignored: 0,
      chance_round: 0,
      chance_cancelled: false,
      fate_round: 0,
      fate_pending: false,
      statuses: [],
      confusion_checked: 0,
      confusion_resisted: 0,
      love_resisted_turn: 0,
      flinch_round: 0,
      shield: 0,
      shield_round: 0,
      shield_streak: 0,
      healed: 0,
      recharge_actions: 0,
      recharge_round: 0,
      love_checked_turn: 0,
      will_enabled: false,
      adjudicated_round: 0,
      modifiers: {},
    },
    id,
    sheet_id: id,
    owner_id: id === "opponent" ? "gm" : "player",
    name: id,
    side: id === "opponent" ? "Opponents" : "Players",
    deployed: id !== "reserve",
    field_slot: id === "reserve" ? null : 0,
    available_round: id === "waiting" ? 2 : 0,
    hp: 10,
    max_hp: 10,
    conditions: [],
    actions: 0,
    reactions: 0,
    initiative: 0,
    initiative_rolled: false,
    used_moves: [],
    pending_damage: null,
    stat_overrides: {},
    skill_overrides: {},
    rules_profile: profile,
    selected_ability: "Static",
  };
}
function render(player: string, active = false, engine = campaign.engine) {
  const c = {
    ...campaign,
    engine,
    battle: active
      ? {
          flow: null,
          id: "battle",
          active: true,
          round: 1,
          phase: "",
          slots_per_side: 3,
          trainer_switches: {},
          trainer_actions: {},
          automatic_validation: true,
          combatants: ["active", "reserve", "waiting", "opponent"].map(fighter),
        }
      : null,
  };
  return renderToStaticMarkup(
    <BattleView
      campaign={c}
      playerId={player}
      catalog={catalog}
      execute={async () => true}
      disabled={false}
      error={null}
    />,
  );
}
function select(html: string, label: string) {
  return (
    html.match(new RegExp(`${label}<select[^>]*>(.*?)</select>`))?.[1] ?? ""
  );
}


export {campaign,catalog,fighter};
