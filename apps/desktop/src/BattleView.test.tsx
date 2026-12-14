import { describe, it, expect } from "vitest";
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

describe("battlefield target formation", () => {
  const actor = fighter("active");
  const foe = { ...fighter("opponent"), field_slot: 2, hp: 6 };
  const ally = { ...fighter("waiting"), field_slot: 1, available_round: 1 };
  const reserve = { ...fighter("reserve"), hp: 0 };
  const encounter = {
    ...campaign,
    engine: "0.77.0-core",
    sheets: {
      ...sheets,
      active: { ...sheets.active, rank: "Rookie" },
      opponent: { ...sheets.opponent, species_id: "foe-species" },
    },
    battle: {
      flow: null,
      id: "battle",
      active: true,
      round: 1,
      phase: "",
      slots_per_side: 3,
      trainer_switches: {},
      trainer_actions: {},
      automatic_validation: true,
      combatants: [actor, foe, ally, reserve],
    },
  };
  const foeCatalog: Catalog = {
    ...catalog,
    species: [
      {
        AppId: "foe-species",
        DexID: "25",
        Name: "Test species",
        Type1: "Electric",
        Type2: "",
        Image: "foe.png",
        Ability1: "Static",
        Ability2: "",
      },
    ],
  };
  function formation(
    targeting: ReturnType<typeof getBattleTargeting>,
    ids: string[] = [],
    requiresGm = false,
  ) {
    return renderToStaticMarkup(
      <BattleTargetFormation
        campaign={encounter}
        catalog={foeCatalog}
        playerId="player"
        targeting={targeting}
        selectedIds={battleTargetIds(actor.id, targeting, ids) ?? []}
        groupName="target-option"
        requiresGm={requiresGm}
        disabled={false}
        onToggle={() => {}}
      />,
    );
  }

  it("keeps saved slots, empty positions and ineligible Pokémon visible alongside sprite choices", () => {
    const html = formation(
      {
        mode: "single",
        options: [foe, reserve],
      },
      [foe.id],
    );
    expect(html.match(/class="field-empty"/g)).toHaveLength(3);
    expect(html.match(/type="radio"/g)).toHaveLength(2);
    expect(html.match(/battle-target-unavailable/g)).toHaveLength(2);
    expect(html).toContain(
      'class="field-card battle-target-option battle-target-selected"',
    );
    expect(html).toContain('aria-label="opponent, Opponents, Slot 3"');
    expect(html).toContain('aria-label="reserve, Players, Reserve"');
    expect(html).toContain('src="/sprites/foe.png"');
    expect(html).not.toContain("HP 6/10");
    expect(html).not.toContain('aria-label="opponent HP"');
    expect(html).toContain("Fainted");
  });

  it("keeps required and capped choices disabled and leaves automatic, self and GM-gated scopes read-only", () => {
    const allAllies = getBattleTargeting(encounter, actor, "Allies", {
      Target: "All Allies",
    });
    const html = formation({ ...allAllies, maxTargets: 1 });
    expect(html).toMatch(
      /<input[^>]*type="checkbox"[^>]*disabled=""[^>]*Players, Slot 1, Required[^>]*checked=""/,
    );
    expect(html).toMatch(
      /<input[^>]*type="checkbox"[^>]*disabled=""[^>]*Players, Slot 2, Target limit reached/,
    );

    const self = formation(
      getBattleTargeting(encounter, actor, "Self", {
        Target: "Self",
      }),
    );
    expect(self).toContain('class="field-card battle-target-selected"');
    expect(self).not.toContain("<input");
    for (const view of [
      formation(
        getBattleTargeting(encounter, actor, "Area", { Target: "Area" }),
      ),
      formation(
        getBattleTargeting(encounter, actor, "Random", {
          Target: "Random Foe",
        }),
        [],
        true,
      ),
    ]) {
      expect(view).toContain("battlefield-formation");
      expect(view).not.toContain("<input");
      expect(view).not.toContain("battle-target-selected");
    }
  });
});

describe("registered battle teams", () => {
  it("offers starting conditions only to the GM before a current multiplayer battle", () => {
    expect(render("gm", false, "0.25.0-core")).toContain(
      "Starting battlefield",
    );
    expect(render("player", false, "0.25.0-core")).not.toContain(
      "Starting battlefield",
    );
    expect(render("host", false, "0.25.0-core")).not.toContain(
      "Starting battlefield",
    );
    expect(render("gm", true, "0.25.0-core")).not.toContain(
      "Starting battlefield",
    );
    expect(render("gm", false, "0.24.0-core")).not.toContain(
      "Starting battlefield",
    );
  });

  it("GM preparation exposes starters and three active slots", () => {
    const html = render("gm");
    expect(html).toContain("Active slots per side");
    expect(html).toContain('min="1" max="6" value="3"');
    expect(html).toContain("Start reserve active");
    expect(html).not.toContain("Start Player trainer active");
  });
  it("players can act only with ready active Pokémon and target incoming opponents", () => {
    const html = render("player", true);
    expect(select(html, "Acting combatant")).toContain('value="active"');
    for (const id of ["reserve", "waiting", "opponent"])
      expect(select(html, "Acting combatant")).not.toContain(`value="${id}"`);
    expect(html).toContain("Can act from round 2");
    expect(select(html, "Target")).toContain('value="waiting"');
    expect(select(html, "Target")).not.toContain('value="reserve"');
    expect(select(html, "Recall / replace")).not.toContain('value="opponent"');
    expect(html).not.toContain("GM exception: waive switching cost");
  });
  it("appointed GM has switching overrides while a separate host does not", () => {
    expect(render("gm", true)).toContain("GM exception: waive switching cost");
    expect(select(render("gm", true), "Recall / replace")).toContain(
      'value="opponent"',
    );
    expect(render("host", true)).not.toContain(
      "GM exception: waive switching cost",
    );
  });
});

describe("structured core battle controls", () => {
  const learnedMoves = [
    "Megahorn",
    "Tackle",
    "Protect",
    "Quick Attack",
    "Body Slam",
    "Rest",
    "Double Team",
    "Iron Tail",
  ];

  function core(
    player: string,
    queued = false,
    engine = "0.3.0-core",
    field = false,
    ability = false,
    provenance = false,
    events = false,
    heldItems = false,
    symbiosis = "",
    completion = false,
    groupRules = false,
    stage?:
      | "damage"
      | "effects"
      | "round-complete"
      | "multi-damage"
      | "judgment-ruling"
      | "slotted-move-picker",
  ) {
    const combatants = ["active", "opponent"].map(fighter);
    if (provenance) combatants[0].selected_ability = "Sheer Force";
    combatants[0].runtime.will = 6;
    combatants[0].runtime.will_enabled = true;
    const c: Campaign = {
      ...campaign,
      engine,
      battle: {
        id: "core",
        active: true,
        round: 1,
        phase: "",
        slots_per_side: 1,
        trainer_switches: {},
        trainer_actions: {},
        automatic_validation: true,
        combatants,
        flow: {
          battlefield_review: [
            "0.94.0-core",
            "0.93.0-core",
            "0.92.0-core",
            "0.91.0-core",
            "0.90.0-core",
            "0.89.0-core",
            "0.88.0-core",
            "0.87.0-core",
            "0.86.0-core",
            "0.85.0-core",
            "0.84.0-core",
            "0.83.0-core",
            "0.82.0-core",
            "0.81.0-core",
            "0.80.0-core",
            "0.79.0-core",
            "0.78.0-core",
            "0.77.0-core",
            "0.76.0-core",
            "0.75.0-core",
            "0.74.0-core",
            "0.73.0-core",
            "0.72.0-core",
            "0.71.0-core",
            "0.70.0-core",
            "0.69.0-core",
            "0.68.0-core",
            "0.67.0-core",
            "0.66.0-core",
            "0.65.0-core",
            "0.64.0-core",
            "0.63.0-core",
            "0.62.0-core",
            "0.61.0-core",
            "0.60.0-core",
            "0.59.0-core",
            "0.58.0-core",
            "0.57.0-core",
            "0.56.0-core",
            "0.55.0-core",
            "0.54.0-core",
            "0.53.0-core",
            "0.52.0-core",
            "0.51.0-core",
            "0.50.0-core",
            "0.49.0-core",
            "0.48.0-core",
            "0.47.0-core",
            "0.46.0-core",
            "0.45.0-core",
            "0.44.0-core",
            "0.43.0-core",
            "0.42.0-core",
            "0.41.0-core",
            "0.40.0-core",
            "0.39.0-core",
            "0.38.0-core",
            "0.37.0-core",
            "0.36.0-core",
            "0.35.0-core",
          ].includes(engine),
          entry_hazards: [
            "0.94.0-core",
            "0.93.0-core",
            "0.92.0-core",
            "0.91.0-core",
            "0.90.0-core",
            "0.89.0-core",
            "0.88.0-core",
            "0.87.0-core",
            "0.86.0-core",
            "0.85.0-core",
            "0.84.0-core",
            "0.83.0-core",
            "0.82.0-core",
            "0.81.0-core",
            "0.80.0-core",
            "0.79.0-core",
            "0.78.0-core",
            "0.77.0-core",
            "0.76.0-core",
            "0.75.0-core",
            "0.74.0-core",
            "0.73.0-core",
            "0.72.0-core",
            "0.71.0-core",
            "0.70.0-core",
            "0.69.0-core",
            "0.68.0-core",
            "0.67.0-core",
            "0.66.0-core",
            "0.65.0-core",
            "0.64.0-core",
            "0.63.0-core",
            "0.62.0-core",
            "0.61.0-core",
            "0.60.0-core",
            "0.59.0-core",
            "0.58.0-core",
            "0.57.0-core",
            "0.56.0-core",
            "0.55.0-core",
            "0.54.0-core",
            "0.53.0-core",
            "0.52.0-core",
            "0.51.0-core",
            "0.50.0-core",
            "0.49.0-core",
            "0.48.0-core",
            "0.47.0-core",
            "0.46.0-core",
            "0.45.0-core",
            "0.44.0-core",
            "0.43.0-core",
            "0.42.0-core",
            "0.41.0-core",
            "0.40.0-core",
            "0.39.0-core",
            "0.38.0-core",
            "0.37.0-core",
          ].includes(engine),
          completion: {
            lucky_all_rolls: Number(engine.split(".")[1]) >= 94,
            lucky_shared_spent: [],
            powder_sources: {},
            blocks: [
              ...(Number(engine.split(".")[1]) >= 38 ? ["MOVE-A03"] : []),
              ...(Number(engine.split(".")[1]) >= 39 ? ["MOVE-A04"] : []),
              ...(Number(engine.split(".")[1]) >= 40 ? ["MOVE-A05"] : []),
              ...(Number(engine.split(".")[1]) >= 41 ? ["MOVE-A06"] : []),
              ...(Number(engine.split(".")[1]) >= 42 ? ["MOVE-A07"] : []),
              ...(Number(engine.split(".")[1]) >= 43 ? ["MOVE-A08"] : []),
              ...(Number(engine.split(".")[1]) >= 44 ? ["MOVE-A09"] : []),
              ...(Number(engine.split(".")[1]) >= 45 ? ["MOVE-A10"] : []),
              ...(Number(engine.split(".")[1]) >= 46 ? ["MOVE-A11"] : []),
              ...(Number(engine.split(".")[1]) >= 47 ? ["MOVE-A12"] : []),
              ...(Number(engine.split(".")[1]) >= 48 ? ["MOVE-A13"] : []),
              ...(Number(engine.split(".")[1]) >= 49 ? ["MOVE-A14"] : []),
              ...(Number(engine.split(".")[1]) >= 50 ? ["MOVE-A15"] : []),
              ...(Number(engine.split(".")[1]) >= 51 ? ["MOVE-A16"] : []),
              ...(Number(engine.split(".")[1]) >= 52 ? ["MOVE-A17"] : []),
              ...(Number(engine.split(".")[1]) >= 53 ? ["MOVE-A18"] : []),
              ...(Number(engine.split(".")[1]) >= 54 ? ["MOVE-A19"] : []),
              ...(Number(engine.split(".")[1]) >= 55 ? ["MOVE-A20"] : []),
              ...(Number(engine.split(".")[1]) >= 56 ? ["MOVE-A21"] : []),
              ...(Number(engine.split(".")[1]) >= 57 ? ["MOVE-A22"] : []),
              ...(Number(engine.split(".")[1]) >= 58 ? ["MOVE-A23"] : []),
              ...(Number(engine.split(".")[1]) >= 59 ? ["MOVE-A24"] : []),
              ...(Number(engine.split(".")[1]) >= 60 ? ["MOVE-A25"] : []),
              ...(Number(engine.split(".")[1]) >= 61 ? ["MOVE-A26"] : []),
              ...(Number(engine.split(".")[1]) >= 62 ? ["MOVE-A27"] : []),
              ...(Number(engine.split(".")[1]) >= 63 ? ["MOVE-A28"] : []),
              ...(Number(engine.split(".")[1]) >= 64 ? ["MOVE-A29"] : []),
              ...(Number(engine.split(".")[1]) >= 65 ? ["MOVE-A30"] : []),
              ...(Number(engine.split(".")[1]) >= 66 ? ["MOVE-A31"] : []),
              ...(Number(engine.split(".")[1]) >= 67 ? ["MOVE-A32"] : []),
              ...(Number(engine.split(".")[1]) >= 68 ? ["MOVE-A33"] : []),
              ...(Number(engine.split(".")[1]) >= 69 ? ["MOVE-A34"] : []),
              ...(Number(engine.split(".")[1]) >= 70 ? ["MOVE-A35"] : []),
              ...(Number(engine.split(".")[1]) >= 71 ? ["MOVE-A36"] : []),
              ...(Number(engine.split(".")[1]) >= 72 ? ["MOVE-A37"] : []),
              ...(Number(engine.split(".")[1]) >= 73 ? ["MOVE-A38"] : []),
              ...(Number(engine.split(".")[1]) >= 74 ? ["MOVE-A39"] : []),
              ...(Number(engine.split(".")[1]) >= 75 ? ["MOVE-A40"] : []),
              ...(Number(engine.split(".")[1]) >= 76 ? ["MOVE-A41"] : []),
              ...(Number(engine.split(".")[1]) >= 77 ? ["MOVE-A42"] : []),
              ...(Number(engine.split(".")[1]) >= 78 ? ["MOVE-A43"] : []),
              ...(Number(engine.split(".")[1]) >= 79 ? ["MOVE-A44"] : []),
              ...(Number(engine.split(".")[1]) >= 80 ? ["MOVE-A45"] : []),
              ...(Number(engine.split(".")[1]) >= 81 ? ["MOVE-A46"] : []),
              ...(Number(engine.split(".")[1]) >= 82 ? ["MOVE-A47"] : []),
              ...(Number(engine.split(".")[1]) >= 83 ? ["MOVE-A48"] : []),
              ...(Number(engine.split(".")[1]) >= 84 ? ["MOVE-A49"] : []),
              ...(Number(engine.split(".")[1]) >= 85 ? ["MOVE-A50"] : []),
              ...(Number(engine.split(".")[1]) >= 86 ? ["MOVE-A51"] : []),
              ...(Number(engine.split(".")[1]) >= 87 ? ["MOVE-A52"] : []),
              ...(Number(engine.split(".")[1]) >= 88 ? ["MOVE-A53"] : []),
              ...(Number(engine.split(".")[1]) >= 89 ? ["MOVE-A54"] : []),
              ...(Number(engine.split(".")[1]) >= 90 ? ["MOVE-A55"] : []),
              ...(Number(engine.split(".")[1]) >= 91 ? ["MOVE-A56"] : []),
              ...(Number(engine.split(".")[1]) >= 92 ? ["MOVE-A57"] : []),
              ...(Number(engine.split(".")[1]) >= 93 ? ["MOVE-A58"] : []),
              ...(Number(engine.split(".")[1]) >= 94 ? ["MOVE-A59"] : []),
            ],
            uses: [],
            entered: {},
            hold_hands: {},
            metronome_table: null,
            metronome_draw: null,
            copied_cast: null,
            techno_blast_prepared: {},
            judgment_prepared: {},
            judgment_casts: {},
            stat_bases: {},
            move_options: {},
            open_options: {},
            stolen: [],
            conversion_choices: {},
            performed: {},
            last_accuracy: {},
            lowered: {},
            damaged: {},
            ruined: [],
            tantrum: [],
            initiative: {},
            ambush: {},
            move_log: {},
            encored: {},
            encore_casts: {},
            reaction_timing: {},
            evasions: {},
            helping_accuracy: [],
            helping_damage: [],
            help_dice: {},
            beat_up: {},
            round_chorus: {},
            delayed: [],
            rage: {},
            destiny_bond: {},
            destiny_casts: {},
            pursued: {},
            glaive: [],
            powdered: [],
            powder_due: {},
            embargoed: [],
            memento: {},
            money: [],
            mimicked: {},
          },
          damaging_stats: {
            enabled: [
              "0.94.0-core",
              "0.93.0-core",
              "0.92.0-core",
              "0.91.0-core",
              "0.90.0-core",
              "0.89.0-core",
              "0.88.0-core",
              "0.87.0-core",
              "0.86.0-core",
              "0.85.0-core",
              "0.84.0-core",
              "0.83.0-core",
              "0.82.0-core",
              "0.81.0-core",
              "0.80.0-core",
              "0.79.0-core",
              "0.78.0-core",
              "0.77.0-core",
              "0.76.0-core",
              "0.75.0-core",
              "0.74.0-core",
              "0.73.0-core",
              "0.72.0-core",
              "0.71.0-core",
              "0.70.0-core",
              "0.69.0-core",
              "0.68.0-core",
              "0.67.0-core",
              "0.66.0-core",
              "0.65.0-core",
              "0.64.0-core",
              "0.63.0-core",
              "0.62.0-core",
              "0.61.0-core",
              "0.60.0-core",
              "0.59.0-core",
              "0.58.0-core",
              "0.57.0-core",
              "0.56.0-core",
              "0.55.0-core",
              "0.54.0-core",
              "0.53.0-core",
              "0.52.0-core",
              "0.51.0-core",
              "0.50.0-core",
              "0.49.0-core",
              "0.48.0-core",
              "0.47.0-core",
              "0.46.0-core",
              "0.45.0-core",
              "0.44.0-core",
              "0.43.0-core",
              "0.42.0-core",
              "0.41.0-core",
              "0.40.0-core",
              "0.39.0-core",
              "0.38.0-core",
              "0.37.0-core",
              "0.36.0-core",
            ].includes(engine),
            completed: [],
          },
          standalone: {
            enabled: false,
            profiles: {},
            rivalry_basis: null,
            torrent_bonus: null,
            perish: {},
            ended_round: 0,
            history: [],
          },
          information: { enabled: false, active: [], offers: {}, reveals: [] },
          forms: {
            enabled: false,
            originals: {},
            current: {},
            plans: {},
            choices: {},
            seen: [],
            mega_trainers: [],
            key_stones: [],
            equipment: {},
            history: [],
          },
          items: {
            completion: {
              enabled: completion,
              choices: {},
              rulings: {},
              used: [],
              entries: [],
              frozen: {},
              payers: [],
              species: {},
              recycled: {},
              recycle_recipients: {},
            },
            enabled: false,
            initialized: false,
            finalized: false,
            return_policy: null,
            units: {},
            history: [],
            unburdened: [],
            symbiosis_chains: {},
            thefts: {},
            theft_seen: [],
            end_round: 0,
            redacted: false,
            frisk_active: [],
            reveals: [],
            natural_gift: {},
            berry_moves: {},
            fling: {},
            fling_moves: {},
            fling_hits: [],
            berry_hits: {},
            recycle: {},
            recycle_uses: {},
            recycle_attempts: [],
            recycle_moves: {},
            chew_charges: {},
            chew_serial: 0,
            stages: {},
            life_orb_moves: {},
            chance_moves: {},
            fetches: {},
          },
          events: {
            enabled: events,
            pressure_sources: [],
            pressure_targets: [],
            history: events
              ? [
                  "Pressure: opponent entered; active spent 3 Will without gaining an effect",
                ]
              : [],
          },
          provenance_rules: provenance,
          sequencing: {
            enabled: engine === "0.15.0-core",
            identities: {},
            gorilla: {},
            visits: {},
            visited_turn: null,
            truant: {},
            penalties: [],
            preparing: [],
            dancer_round: {},
            pending: [],
            dances: {},
            resume: false,
            copies: [],
            parental: {},
            history: [],
          },
          stat_channels: {
            enabled: engine === "0.14.0-core",
            active: [],
            grants: [],
            removed: {},
            removed_abilities: {},
            choices: {},
            history: [],
          },
          identity_moves: false,
          status_escalation: [
            "0.94.0-core",
            "0.93.0-core",
            "0.92.0-core",
            "0.91.0-core",
            "0.90.0-core",
            "0.89.0-core",
            "0.88.0-core",
            "0.87.0-core",
            "0.86.0-core",
            "0.85.0-core",
            "0.84.0-core",
            "0.83.0-core",
            "0.82.0-core",
            "0.81.0-core",
            "0.80.0-core",
            "0.79.0-core",
            "0.78.0-core",
            "0.77.0-core",
            "0.76.0-core",
            "0.75.0-core",
            "0.74.0-core",
            "0.73.0-core",
            "0.72.0-core",
            "0.71.0-core",
            "0.70.0-core",
            "0.69.0-core",
            "0.68.0-core",
            "0.67.0-core",
            "0.66.0-core",
            "0.65.0-core",
            "0.64.0-core",
            "0.63.0-core",
            "0.62.0-core",
            "0.61.0-core",
            "0.60.0-core",
            "0.59.0-core",
            "0.58.0-core",
            "0.57.0-core",
            "0.56.0-core",
            "0.55.0-core",
            "0.54.0-core",
            "0.53.0-core",
            "0.52.0-core",
            "0.51.0-core",
            "0.50.0-core",
            "0.49.0-core",
            "0.48.0-core",
            "0.47.0-core",
            "0.46.0-core",
            "0.45.0-core",
            "0.44.0-core",
            "0.43.0-core",
            "0.42.0-core",
            "0.41.0-core",
            "0.40.0-core",
            "0.39.0-core",
            "0.38.0-core",
            "0.37.0-core",
            "0.36.0-core",
            "0.35.0-core",
            "0.34.0-core",
            "0.33.0-core",
            "0.32.0-core",
            "0.31.0-core",
            "0.30.0-core",
            "0.29.0-core",
            "0.28.0-core",
            "0.27.0-core",
          ].includes(engine),
          spite: [
            "0.94.0-core",
            "0.93.0-core",
            "0.92.0-core",
            "0.91.0-core",
            "0.90.0-core",
            "0.89.0-core",
            "0.88.0-core",
            "0.87.0-core",
            "0.86.0-core",
            "0.85.0-core",
            "0.84.0-core",
            "0.83.0-core",
            "0.82.0-core",
            "0.81.0-core",
            "0.80.0-core",
            "0.79.0-core",
            "0.78.0-core",
            "0.77.0-core",
            "0.76.0-core",
            "0.75.0-core",
            "0.74.0-core",
            "0.73.0-core",
            "0.72.0-core",
            "0.71.0-core",
            "0.70.0-core",
            "0.69.0-core",
            "0.68.0-core",
            "0.67.0-core",
            "0.66.0-core",
            "0.65.0-core",
            "0.64.0-core",
            "0.63.0-core",
            "0.62.0-core",
            "0.61.0-core",
            "0.60.0-core",
            "0.59.0-core",
            "0.58.0-core",
            "0.57.0-core",
            "0.56.0-core",
            "0.55.0-core",
            "0.54.0-core",
            "0.53.0-core",
            "0.52.0-core",
            "0.51.0-core",
            "0.50.0-core",
            "0.49.0-core",
            "0.48.0-core",
            "0.47.0-core",
            "0.46.0-core",
            "0.45.0-core",
            "0.44.0-core",
            "0.43.0-core",
            "0.42.0-core",
            "0.41.0-core",
            "0.40.0-core",
            "0.39.0-core",
            "0.38.0-core",
            "0.37.0-core",
            "0.36.0-core",
            "0.35.0-core",
            "0.34.0-core",
            "0.33.0-core",
            "0.32.0-core",
            "0.31.0-core",
            "0.30.0-core",
            "0.29.0-core",
            "0.28.0-core",
          ].includes(engine),
          will_drains: [
            "0.94.0-core",
            "0.93.0-core",
            "0.92.0-core",
            "0.91.0-core",
            "0.90.0-core",
            "0.89.0-core",
            "0.88.0-core",
            "0.87.0-core",
            "0.86.0-core",
            "0.85.0-core",
            "0.84.0-core",
            "0.83.0-core",
            "0.82.0-core",
            "0.81.0-core",
            "0.80.0-core",
            "0.79.0-core",
            "0.78.0-core",
            "0.77.0-core",
            "0.76.0-core",
            "0.75.0-core",
            "0.74.0-core",
            "0.73.0-core",
            "0.72.0-core",
            "0.71.0-core",
            "0.70.0-core",
            "0.69.0-core",
            "0.68.0-core",
            "0.67.0-core",
            "0.66.0-core",
            "0.65.0-core",
            "0.64.0-core",
            "0.63.0-core",
            "0.62.0-core",
            "0.61.0-core",
            "0.60.0-core",
            "0.59.0-core",
            "0.58.0-core",
            "0.57.0-core",
            "0.56.0-core",
            "0.55.0-core",
            "0.54.0-core",
            "0.53.0-core",
            "0.52.0-core",
            "0.51.0-core",
            "0.50.0-core",
            "0.49.0-core",
            "0.48.0-core",
            "0.47.0-core",
            "0.46.0-core",
            "0.45.0-core",
            "0.44.0-core",
            "0.43.0-core",
            "0.42.0-core",
            "0.41.0-core",
            "0.40.0-core",
            "0.39.0-core",
            "0.38.0-core",
            "0.37.0-core",
            "0.36.0-core",
            "0.35.0-core",
            "0.34.0-core",
            "0.33.0-core",
            "0.32.0-core",
            "0.31.0-core",
            "0.30.0-core",
            "0.29.0-core",
          ].includes(engine),
          direct_status: [
            "0.94.0-core",
            "0.93.0-core",
            "0.92.0-core",
            "0.91.0-core",
            "0.90.0-core",
            "0.89.0-core",
            "0.88.0-core",
            "0.87.0-core",
            "0.86.0-core",
            "0.85.0-core",
            "0.84.0-core",
            "0.83.0-core",
            "0.82.0-core",
            "0.81.0-core",
            "0.80.0-core",
            "0.79.0-core",
            "0.78.0-core",
            "0.77.0-core",
            "0.76.0-core",
            "0.75.0-core",
            "0.74.0-core",
            "0.73.0-core",
            "0.72.0-core",
            "0.71.0-core",
            "0.70.0-core",
            "0.69.0-core",
            "0.68.0-core",
            "0.67.0-core",
            "0.66.0-core",
            "0.65.0-core",
            "0.64.0-core",
            "0.63.0-core",
            "0.62.0-core",
            "0.61.0-core",
            "0.60.0-core",
            "0.59.0-core",
            "0.58.0-core",
            "0.57.0-core",
            "0.56.0-core",
            "0.55.0-core",
            "0.54.0-core",
            "0.53.0-core",
            "0.52.0-core",
            "0.51.0-core",
            "0.50.0-core",
            "0.49.0-core",
            "0.48.0-core",
            "0.47.0-core",
            "0.46.0-core",
            "0.45.0-core",
            "0.44.0-core",
            "0.43.0-core",
            "0.42.0-core",
            "0.41.0-core",
            "0.40.0-core",
            "0.39.0-core",
            "0.38.0-core",
            "0.37.0-core",
            "0.36.0-core",
            "0.35.0-core",
            "0.34.0-core",
            "0.33.0-core",
            "0.32.0-core",
            "0.31.0-core",
            "0.30.0-core",
          ].includes(engine),
          chance_status: [
            "0.94.0-core",
            "0.93.0-core",
            "0.92.0-core",
            "0.91.0-core",
            "0.90.0-core",
            "0.89.0-core",
            "0.88.0-core",
            "0.87.0-core",
            "0.86.0-core",
            "0.85.0-core",
            "0.84.0-core",
            "0.83.0-core",
            "0.82.0-core",
            "0.81.0-core",
            "0.80.0-core",
            "0.79.0-core",
            "0.78.0-core",
            "0.77.0-core",
            "0.76.0-core",
            "0.75.0-core",
            "0.74.0-core",
            "0.73.0-core",
            "0.72.0-core",
            "0.71.0-core",
            "0.70.0-core",
            "0.69.0-core",
            "0.68.0-core",
            "0.67.0-core",
            "0.66.0-core",
            "0.65.0-core",
            "0.64.0-core",
            "0.63.0-core",
            "0.62.0-core",
            "0.61.0-core",
            "0.60.0-core",
            "0.59.0-core",
            "0.58.0-core",
            "0.57.0-core",
            "0.56.0-core",
            "0.55.0-core",
            "0.54.0-core",
            "0.53.0-core",
            "0.52.0-core",
            "0.51.0-core",
            "0.50.0-core",
            "0.49.0-core",
            "0.48.0-core",
            "0.47.0-core",
            "0.46.0-core",
            "0.45.0-core",
            "0.44.0-core",
            "0.43.0-core",
            "0.42.0-core",
            "0.41.0-core",
            "0.40.0-core",
            "0.39.0-core",
            "0.38.0-core",
            "0.37.0-core",
            "0.36.0-core",
            "0.35.0-core",
            "0.34.0-core",
            "0.33.0-core",
            "0.32.0-core",
            "0.31.0-core",
          ].includes(engine),
          cure_protection: [
            "0.94.0-core",
            "0.93.0-core",
            "0.92.0-core",
            "0.91.0-core",
            "0.90.0-core",
            "0.89.0-core",
            "0.88.0-core",
            "0.87.0-core",
            "0.86.0-core",
            "0.85.0-core",
            "0.84.0-core",
            "0.83.0-core",
            "0.82.0-core",
            "0.81.0-core",
            "0.80.0-core",
            "0.79.0-core",
            "0.78.0-core",
            "0.77.0-core",
            "0.76.0-core",
            "0.75.0-core",
            "0.74.0-core",
            "0.73.0-core",
            "0.72.0-core",
            "0.71.0-core",
            "0.70.0-core",
            "0.69.0-core",
            "0.68.0-core",
            "0.67.0-core",
            "0.66.0-core",
            "0.65.0-core",
            "0.64.0-core",
            "0.63.0-core",
            "0.62.0-core",
            "0.61.0-core",
            "0.60.0-core",
            "0.59.0-core",
            "0.58.0-core",
            "0.57.0-core",
            "0.56.0-core",
            "0.55.0-core",
            "0.54.0-core",
            "0.53.0-core",
            "0.52.0-core",
            "0.51.0-core",
            "0.50.0-core",
            "0.49.0-core",
            "0.48.0-core",
            "0.47.0-core",
            "0.46.0-core",
            "0.45.0-core",
            "0.44.0-core",
            "0.43.0-core",
            "0.42.0-core",
            "0.41.0-core",
            "0.40.0-core",
            "0.39.0-core",
            "0.38.0-core",
            "0.37.0-core",
            "0.36.0-core",
            "0.35.0-core",
            "0.34.0-core",
          ].includes(engine),
          recurring: {
            enabled: [
              "0.94.0-core",
              "0.93.0-core",
              "0.92.0-core",
              "0.91.0-core",
              "0.90.0-core",
              "0.89.0-core",
              "0.88.0-core",
              "0.87.0-core",
              "0.86.0-core",
              "0.85.0-core",
              "0.84.0-core",
              "0.83.0-core",
              "0.82.0-core",
              "0.81.0-core",
              "0.80.0-core",
              "0.79.0-core",
              "0.78.0-core",
              "0.77.0-core",
              "0.76.0-core",
              "0.75.0-core",
              "0.74.0-core",
              "0.73.0-core",
              "0.72.0-core",
              "0.71.0-core",
              "0.70.0-core",
              "0.69.0-core",
              "0.68.0-core",
              "0.67.0-core",
              "0.66.0-core",
              "0.65.0-core",
              "0.64.0-core",
              "0.63.0-core",
              "0.62.0-core",
              "0.61.0-core",
              "0.60.0-core",
              "0.59.0-core",
              "0.58.0-core",
              "0.57.0-core",
              "0.56.0-core",
              "0.55.0-core",
              "0.54.0-core",
              "0.53.0-core",
              "0.52.0-core",
              "0.51.0-core",
              "0.50.0-core",
              "0.49.0-core",
              "0.48.0-core",
              "0.47.0-core",
              "0.46.0-core",
              "0.45.0-core",
              "0.44.0-core",
              "0.43.0-core",
              "0.42.0-core",
              "0.41.0-core",
              "0.40.0-core",
              "0.39.0-core",
              "0.38.0-core",
              "0.37.0-core",
              "0.36.0-core",
              "0.35.0-core",
              "0.34.0-core",
              "0.33.0-core",
            ].includes(engine),
            yawn: {},
            nightmares: {},
            perish: {},
            malignant: {},
            pending_talk: null,
            executing: null,
            ended_round: 0,
          },
          compound: {
            enabled: [
              "0.94.0-core",
              "0.93.0-core",
              "0.92.0-core",
              "0.91.0-core",
              "0.90.0-core",
              "0.89.0-core",
              "0.88.0-core",
              "0.87.0-core",
              "0.86.0-core",
              "0.85.0-core",
              "0.84.0-core",
              "0.83.0-core",
              "0.82.0-core",
              "0.81.0-core",
              "0.80.0-core",
              "0.79.0-core",
              "0.78.0-core",
              "0.77.0-core",
              "0.76.0-core",
              "0.75.0-core",
              "0.74.0-core",
              "0.73.0-core",
              "0.72.0-core",
              "0.71.0-core",
              "0.70.0-core",
              "0.69.0-core",
              "0.68.0-core",
              "0.67.0-core",
              "0.66.0-core",
              "0.65.0-core",
              "0.64.0-core",
              "0.63.0-core",
              "0.62.0-core",
              "0.61.0-core",
              "0.60.0-core",
              "0.59.0-core",
              "0.58.0-core",
              "0.57.0-core",
              "0.56.0-core",
              "0.55.0-core",
              "0.54.0-core",
              "0.53.0-core",
              "0.52.0-core",
              "0.51.0-core",
              "0.50.0-core",
              "0.49.0-core",
              "0.48.0-core",
              "0.47.0-core",
              "0.46.0-core",
              "0.45.0-core",
              "0.44.0-core",
              "0.43.0-core",
              "0.42.0-core",
              "0.41.0-core",
              "0.40.0-core",
              "0.39.0-core",
              "0.38.0-core",
              "0.37.0-core",
              "0.36.0-core",
              "0.35.0-core",
              "0.34.0-core",
              "0.33.0-core",
              "0.32.0-core",
            ].includes(engine),
            entered: {},
            venom: [],
            crashes: [],
            crash_pools: {},
            environments: [],
            alignments: {},
            relic: [],
            minimized: [],
          },
          house_rules: groupRules,
          interaction_rules: false,
          reviewed_rules: engine === "0.13.0-core",
          transfers: {
            enabled: false,
            contact_overrides: {},
            seen: [],
            offers: {},
            history: [],
          },
          ability_changes: {
            enabled: false,
            originals: {},
            assignments: {},
            negated: [],
            suppressed: [],
            trace: {},
            active: [],
            gas_rulings: [],
            history: [],
          },
          decoys: {
            enabled: engine === "0.10.0-core",
            active:
              engine === "0.10.0-core"
                ? {
                    active: {
                      hp: 1,
                      defenses: [4, 5],
                      source: "active",
                      move_name: "Substitute",
                    },
                  }
                : {},
            intercepted: [],
            history: [],
          },
          tactics: {
            enabled: ["0.9.0-core", "0.10.0-core"].includes(engine),
            lures: [],
            switches: [],
            switchers: {},
            redirect_choices: {},
            priority_choices: {},
            coat_rules: {},
            clash_damage: {},
            clash_pending: {},
            baton: {},
            history: [],
            payer: null,
          },
          special: {
            grudges: {},
            enabled: ["0.8.0-core", "0.9.0-core", "0.10.0-core"].includes(
              engine,
            ),
            bides: {},
            charges: {},
            rampages: {},
            shields: {},
            effects: [],
            history: [],
            parameters: {},
            selections: {},
            random: {},
            series: null,
          },
          extra: {
            enabled: [
              "0.7.0-core",
              "0.8.0-core",
              "0.9.0-core",
              "0.10.0-core",
              "0.13.0-core",
            ].includes(engine),
            active: [],
            fainted: [],
            round_started: 0,
          },
          battlefield: {
            initial: null,
            enabled: [
              "0.6.0-core",
              "0.7.0-core",
              "0.8.0-core",
              "0.9.0-core",
              "0.10.0-core",
              "0.13.0-core",
            ].includes(engine),
            natural: null,
            weather: null,
            rules: [],
            events: [],
            sheltered: [],
            known_active: [],
            start_round: 0,
            end_round: 0,
            serial: 0,
            indoors: false,
            sunlight: true,
            night: false,
            corrections: [],
            species_types: {},
          },
          started: true,
          order: ["active", "opponent"],
          cursor: 0,
          turn: 1,
          held: [],
          reacted: [],
          window: queued && !field,
          deferred: null,
          ability_rules: [
            "0.5.0-core",
            "0.6.0-core",
            "0.7.0-core",
            "0.8.0-core",
            "0.9.0-core",
          ].includes(engine),
          ability_events: ability
            ? [
                {
                  id: "trigger",
                  combatant_id: "active",
                  target_id: "opponent",
                  ability: "Rough Skin",
                  kind: "retaliate",
                  move_name: "Tackle",
                  choices: ["neutral", "roll"],
                },
              ]
            : [],
          intimidate: {},
          ranges: {},
          covers: {},
          field_effects: [],
          queue: queued
            ? [
                {
                  response_to: null,
                  sequencing_penalty: false,
                  sheer_force: false,
                  special_index: 0,
                  actor_id: "opponent",
                  target_id: "active",
                  move_name: "Tackle",
                  sequence: 1,
                  successes: 2,
                  critical: false,
                  timing: "main",
                  priority: 0,
                  cancelled: false,
                  damage_done: false,
                  damage: 0,
                  raw_damage_successes: 0,
                  ice: false,
                  targets: events
                    ? [
                        {
                          target_id: "active",
                          successes: 2,
                          critical: true,
                          responded: false,
                          avoided: false,
                          resolved: false,
                        },
                      ]
                    : [],
                  field_scope: field ? "side:Opponents" : null,
                  shared_dice: [],
                  damage_modifiers: null,
                  defense_key: "",
                  damage_context: null,
                },
              ]
            : [],
        },
      },
    };
    if (heldItems) {
      const items = c.battle!.flow!.items;
      items.enabled = true;
      items.initialized = true;
      for (const [holder, berry] of [
        ["active", "Oran Berry"],
        ["opponent", "Sitrus Berry"],
      ]) {
        items.units[holder] = {
          unit: {
            id: holder,
            item_id: berry,
            name: berry,
            origin_sheet_id: holder,
            uses: 0,
          },
          initial_holder: holder,
          initial_slot: 0,
          holder,
          slot: 0,
          state: "held",
          harvest_pending: false,
        };
      }
    }
    if (symbiosis) {
      c.battle!.flow!.ability_rules = true;
      c.battle!.flow!.ability_events = [
        {
          id: "symbiosis-event",
          combatant_id: "active",
          target_id: "opponent",
          ability: "Symbiosis",
          kind: symbiosis,
          move_name: "Held-item loss",
          choices: ["give:active"],
        },
      ];
    }
    if (symbiosis === "item-frisk") {
      c.battle!.flow!.ability_events[0].ability = "Frisk";
      c.battle!.flow!.ability_events[0].choices = ["opponent"];
      c.battle!.flow!.items.reveals = [
        {
          owner_id: "player",
          source_id: "active",
          target_id: "opponent",
          items: ["Revealed Berry"],
          round: 1,
        },
      ];
    }
    if (symbiosis === "item-theft") {
      c.battle!.flow!.ability_events[0].ability = "Magician";
      c.battle!.flow!.ability_events[0].choices = ["swap:0", "decline"];
      c.battle!.flow!.items.thefts["symbiosis-event"] = {
        "swap:0": {
          thief_id: "active",
          target_id: "opponent",
          stolen_id: "opponent",
          outgoing_id: "active",
        },
      };
    }
    if (symbiosis === "natural-gift") {
      c.sheets = structuredClone(c.sheets);
      c.sheets.active!.moves = ["Natural Gift"];
      c.battle!.combatants[0].selected_ability = "Ripen";
      c.battle!.flow!.ability_events = [];
      c.battle!.flow!.items.units.active!.unit.flavor = "Spicy";
    }
    if (symbiosis === "fling") {
      c.sheets = structuredClone(c.sheets);
      c.sheets.active!.moves = ["Fling"];
      c.battle!.flow!.ability_events = [];
      c.battle!.flow!.items.units.opponent!.state = "ground";
    }
    if (symbiosis === "item-cud-chew") {
      c.battle!.flow!.ability_events[0].ability = "Cud Chew";
      c.battle!.flow!.ability_events[0].choices = ["activate"];
      c.battle!.flow!.items.berry_hits["symbiosis-event"] = "opponent";
      c.battle!.flow!.items.units.opponent!.state = "berry_hit_pending";
    }
    if (symbiosis === "recycle") {
      c.sheets = structuredClone(c.sheets);
      c.sheets.active!.moves = ["Recycle"];
      c.battle!.combatants[0].selected_ability = "Cud Chew";
      c.battle!.flow!.ability_events = [];
      const items = c.battle!.flow!.items;
      items.units.opponent!.state = "consumed";
      items.recycle_uses.active = 1;
      items.chew_charges.saved = {
        combatant_id: "active",
        unit: items.units.opponent!.unit,
        source: "recycle",
      };
    }
    if (symbiosis === "fetch") {
      c.sheets = structuredClone(c.sheets);
      c.sheets.trainer!.inventory = { Pokeball: 1 };
      c.sheets.opponent!.trainer_id = null;
      c.battle!.combatants[0].selected_ability = "Ball Fetch";
      c.battle!.flow!.ability_events = [];
      c.battle!.flow!.items.fetches["capture-roll-1"] = {
        trainer_id: "trainer",
        fetcher_id: "active",
        target_id: "opponent",
        unit: {
          id: "protected-ball",
          item_id: "pokeball",
          name: "Pokeball",
          origin_sheet_id: "trainer",
          uses: 0,
        },
        round: 1,
        returned: false,
      };
    }
    if (symbiosis === "grudge" || symbiosis === "grudge-checked") {
      const f = c.battle!.flow!;
      f.will_drains = true;
      f.special.enabled = true;
      f.battlefield.end_round = c.battle!.round;
      f.special.grudges.active = {
        source: "opponent",
        difficulty: 2,
        checked_round: symbiosis === "grudge-checked" ? c.battle!.round : 0,
      };
    }
    if (symbiosis === "review-gluttony" || symbiosis === "review-klutz") {
      c.battle!.flow!.ability_events = [];
      c.battle!.combatants[0].selected_ability =
        symbiosis === "review-gluttony" ? "Gluttony" : "Klutz";
      c.battle!.flow!.items.units.active!.unit.name = "Choice Band";
      c.battle!.flow!.items.units.active!.review = {
        scope: "manual",
        note: "Manual-review marker: this effect requires GM adjudication.",
      };
    }
    if (stage) {
      const flow = c.battle!.flow!;
      flow.window = false;
      if (stage === "slotted-move-picker") {
        c.battle!.slots_per_side = 3;
        c.battle!.automatic_validation = false;
        combatants[0].field_slot = 1;
        combatants[1].field_slot = 2;
        c.sheets = {
          ...c.sheets,
          active: {
            ...c.sheets.active!,
            moves: [...learnedMoves, "Mirror Coat"],
          },
          opponent: { ...c.sheets.opponent!, moves: ["Flamethrower"] },
        };
      } else if (stage === "round-complete") {
        flow.order = [];
      } else if (stage === "effects" || stage === "judgment-ruling") {
        flow.queue[0].damage_done = true;
        flow.queue[0].damage = 3;
        if (stage === "judgment-ruling") {
          flow.completion.blocks.push("MOVE-A47");
          flow.special.enabled = true;
          flow.queue[0].move_name = "Judgment";
          flow.queue[0].actor_id = "active";
        }
      } else if (stage === "multi-damage") {
        flow.queue[0].targets = combatants.map((p) => ({
          target_id: p.id,
          successes: 2,
          critical: false,
          responded: true,
          avoided: false,
          resolved: p.id !== "active",
        }));
      }
    }
    c.events = [
      {
        sequence: 1,
        command_id: "initiative-command",
        actor_id: "gm",
        description: "Example campaign event with dice",
        dice: [5, 6],
      },
    ];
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
  it("puts the current turn and available response ahead of the advanced controls", () => {
    const overview = (html: string) =>
      html.match(
        /<section[^>]*aria-label="Battle next action"[^>]*>(.*?)<\/section>/,
      )?.[1];
    const ready = core("player");
    expect(ready.indexOf('aria-label="Battle next action"')).toBeLessThan(
      ready.indexOf('aria-label="Core battle turn flow"'),
    );
    expect(overview(ready)).toContain("Choose a move");
    expect(overview(ready)).not.toContain("Next up");
    expect(overview(ready)).not.toContain("You can act for");
    expect(overview(ready)).not.toContain("Roll accuracy");
    expect(overview(core("player", true))).toContain("Pass reaction");
    expect(overview(core("player", true))).toContain(
      "opponent used Tackle on active",
    );
    expect(overview(core("host", true))).toContain(
      "Waiting for Player trainer",
    );
    expect(overview(core("host", true))).not.toContain("Pass reaction");
  });
  it("keeps campaign events and initiative order behind separate closed controls", () => {
    for (const html of [core("player"), core("player", true)]) {
      expect(html).toContain(
        '<div class="battle-island" role="group" aria-label="Battle controls"><div class="battle-menu-buttons"><span class="battle-round">Round 1</span>',
      );
      expect(html).toMatch(
        /<button[^>]*aria-expanded="false"[^>]*><svg.*?<\/svg> Battle log<\/button>/,
      );
      expect(html).toMatch(
        /<button[^>]*aria-expanded="false"[^>]*><svg.*?<\/svg> Initiative<\/button>/,
      );
      expect(html).not.toContain("Example campaign event with dice");
      expect(html).not.toContain("Turn order");
      expect(html).not.toContain("Latest");
      expect(html).not.toContain("<h1>");
      expect(html).not.toContain("Manage battle");
    }
    expect(core("gm")).toContain("Manage battle</button>");
    expect(core("player")).not.toContain("active’s turn");
    expect(core("host")).toContain(
      "Waiting for Player trainer to act with active.",
    );
  });
  it("places battle menus in the action panel footer beside the turn controls", () => {
    const html = core("player");
    const footer = html.indexOf('class="battle-action-footer"');
    const island = html.indexOf('class="battle-island"');
    expect(footer).toBeGreaterThan(
      html.indexOf('aria-label="Battle next action"'),
    );
    expect(island).toBeGreaterThan(footer);
    expect(html.slice(footer, island)).toContain("Hold / skip turn");
    expect(html.slice(footer, island)).toContain("Turn options");
    expect(html.match(/class="battle-island"/g)).toHaveLength(1);
  });
  it("keeps rules and targeting controls inside the closed island panel", () => {
    const html = core("player");
    const panelStart = html.indexOf(
      'aria-label="Battle rules and targeting" hidden=""',
    );
    expect(panelStart).toBeGreaterThan(html.indexOf('class="battle-island"'));
    expect(html.indexOf("Battle rules, abilities and items")).toBeGreaterThan(
      panelStart,
    );
    expect(html.indexOf("Targeting, turns and reactions")).toBeGreaterThan(
      panelStart,
    );
    expect(html.indexOf('aria-label="Core battle turn flow"')).toBeGreaterThan(
      panelStart,
    );
    expect(html).toMatch(
      /<button[^>]*aria-expanded="false"[^>]*><svg.*?<\/svg> Rules &amp; targeting<\/button>/,
    );
  });
  it("shows occupied slots and the acting Pokémon’s whole eligible hand in one grid", () => {
    const view = (player: string) =>
      core(
        player,
        false,
        undefined,
        false,
        false,
        false,
        false,
        false,
        "",
        false,
        true,
        "slotted-move-picker",
      );
    const owner = view("player");
    expect(owner.match(/class="field-empty"/g)).toHaveLength(4);
    expect(owner).not.toContain('<button class="field-card');
    expect(owner).not.toContain('class="battle-target-dialog"');
    const hand = owner.match(
      /<div class="journal-composer battle-move-declaration"><fieldset[^>]*><legend>.*?Choose a move.*?Active.*?<\/legend><div class="move-card-grid">(.*?)<\/div>/,
    )?.[1];
    expect(
      Array.from(
        (hand ?? "").matchAll(/aria-label="([^"]+)" aria-haspopup="dialog"/g),
        ([, name]) => name,
      ),
    ).toEqual(learnedMoves);
    expect(owner).not.toContain("Search catalog for GM override");

    const waiting = view("host");
    expect(waiting).toContain("Waiting for Player trainer");
    expect(waiting).not.toContain('class="move-card"');
    expect(waiting).not.toContain('<button class="field-card');
    expect(view("gm")).toContain("Search catalog for GM override");
  });
  it("shows damage, effects and round advancement to the person who can act", () => {
    const stage = (player: string, stage: Parameters<typeof core>[11]) =>
      core(
        player,
        stage !== "round-complete",
        undefined,
        false,
        false,
        false,
        false,
        false,
        "",
        false,
        false,
        stage,
      ).match(
        /<section[^>]*aria-label="Battle next action"[^>]*>(.*?)<\/section>/,
      )?.[1];
    expect(stage("gm", "damage")).toContain("Roll damage");
    expect(stage("player", "damage")).not.toContain("Roll damage");
    expect(stage("gm", "effects")).toContain(
      "active took 3 damage from Tackle",
    );
    expect(stage("gm", "effects")).toContain("Resolve effects");
    expect(stage("gm", "effects")).not.toContain("Roll damage");
    expect(stage("gm", "round-complete")).toContain("Advance round");
    expect(stage("gm", "multi-damage")).toContain(
      "Resolve damage for Tackle on active",
    );
    expect(stage("gm", "multi-damage")).toContain("opponent · resolved");
    expect(stage("gm", "multi-damage")).toContain("Roll damage");
    expect(stage("gm", "judgment-ruling")).toContain('href="#battle-judgment"');
    expect(stage("player", "judgment-ruling")).toContain("Waiting for the GM.");
    expect(stage("player", "judgment-ruling")).not.toContain("Resolve effects");
  });
  it("shows private item effect reviews and printed Gluttony/Klutz boundaries", () => {
    const html = (player: string, kind: string) =>
      core(player, false, "0.17.0-core", false, true, false, false, true, kind);
    expect(html("player", "review-gluttony")).toContain(
      "no negative ingestion effects",
    );
    expect(html("player", "review-gluttony")).toContain("Manual-review marker");
    expect(html("gm", "review-klutz")).toContain(
      "printed form/type-changing exceptions",
    );
    expect(html("host", "review-klutz")).not.toContain("Manual-review marker");
  });
  it("shows Ball Fetch recording only to the GM and protected balls only to their trainer", () => {
    const html = (player: string) =>
      core(
        player,
        false,
        "0.17.0-core",
        false,
        true,
        false,
        false,
        true,
        "fetch",
      );
    expect(html("gm")).toContain("Record failed capture and protect this ball");
    expect(html("player")).not.toContain(
      "Record failed capture and protect this ball",
    );
    expect(html("player")).toContain("capture-roll-1");
    expect(html("host")).not.toContain("capture-roll-1");
    expect(html("gm")).toContain("Adjudicate its action cost first");
  });
  it("offers spent-item Recycle choices and saved Cud Chew effects only for owned participants", () => {
    const html = (player: string) =>
      core(
        player,
        false,
        "0.17.0-core",
        false,
        true,
        false,
        false,
        true,
        "recycle",
      );
    expect(html("player")).toContain("Select Sitrus Berry for Recycle");
    expect(html("player")).toContain("Recycle attempts this battle: 1/3");
    expect(html("player")).toContain("Chew Sitrus Berry again");
    expect(html("host")).not.toContain("Select Sitrus Berry for Recycle");
    expect(html("host")).not.toContain("Chew Sitrus Berry again");
    expect(html("gm")).toContain("Record item spent after adjudication");
    expect(html("player")).not.toContain(
      "Record item spent after adjudication",
    );
  });
  it("offers Fling selection and paid ground retrieval only through owned combatants", () => {
    const html = (player: string) =>
      core(
        player,
        false,
        "0.17.0-core",
        false,
        true,
        false,
        false,
        true,
        "fling",
      );
    expect(html("player")).toContain("Use Oran Berry for Fling");
    expect(html("player")).toContain(
      "Retrieve Sitrus Berry for active · spend one action",
    );
    expect(html("host")).not.toContain("Use Oran Berry for Fling");
    expect(html("host")).not.toContain("Retrieve Sitrus Berry for active");
  });
  it("names Cud Chew's thrown-berry decision for its owner and GM", () => {
    const html = (player: string) =>
      core(
        player,
        false,
        "0.17.0-core",
        false,
        true,
        false,
        false,
        true,
        "item-cud-chew",
      );
    expect(html("player")).toContain("Activate the berry; save another chew");
    expect(html("player")).toContain("Sitrus Berry");
    expect(html("host")).not.toContain("Sitrus Berry");
    expect(html("gm")).toContain("Activate the berry; save another chew");
    expect(html("host")).not.toContain("Activate the berry; save another chew");
  });
  it("offers Natural Gift selection to owners and leaves flavor and Ripen healing rulings with the GM", () => {
    const html = (player: string) =>
      core(
        player,
        false,
        "0.17.0-core",
        false,
        true,
        false,
        false,
        true,
        "natural-gift",
      );
    expect(html("player")).toContain("Use Oran Berry for Natural Gift");
    expect(html("player")).toContain("flavor Spicy");
    expect(html("player")).not.toContain("GM Ripen extra healing");
    expect(html("gm")).toContain("GM Ripen extra healing");
    expect(html("gm")).toContain("Record the berry&#x27;s actual flavor");
    expect(html("host")).not.toContain("Use Oran Berry for Natural Gift");
  });
  it("keeps Frisk findings with the trainer and reserves the target choice for the GM", () => {
    const html = (player: string) =>
      core(
        player,
        false,
        "0.17.0-core",
        false,
        true,
        false,
        false,
        true,
        "item-frisk",
      );
    expect(html("player")).toContain("Revealed Berry");
    expect(html("player")).not.toContain("Reveal held items of opponent");
    expect(html("gm")).toContain("Reveal held items of opponent");
    expect(html("gm")).toContain("Revealed Berry");
    expect(html("host")).not.toContain("Revealed Berry");
    expect(html("host")).not.toContain("Reveal held items of opponent");
  });
  it("labels Magician exchanges and the choice to keep an item for its owner", () => {
    const html = (player: string) =>
      core(
        player,
        false,
        "0.17.0-core",
        false,
        true,
        false,
        false,
        true,
        "item-theft",
      );
    expect(html("player")).toContain("Exchange Oran Berry for Sitrus Berry");
    expect(html("player")).toContain("Keep my held item");
    expect(html("gm")).toContain("Exchange Oran Berry for Sitrus Berry");
    expect(html("host")).not.toContain("Exchange Oran Berry for Sitrus Berry");
  });
  it("shows named Symbiosis handoffs to the donor owner and simultaneous ordering only to the GM", () => {
    const html = (player: string, kind: string) =>
      core(player, false, "0.17.0-core", false, true, false, false, true, kind);
    expect(html("player", "item-symbiosis")).toContain(
      "Give Oran Berry from active to opponent",
    );
    expect(html("host", "item-symbiosis")).not.toContain("Give Oran Berry");
    expect(html("player", "item-symbiosis-order")).not.toContain(
      "Give Oran Berry",
    );
    expect(html("gm", "item-symbiosis-order")).toContain(
      "Give Oran Berry from active to opponent",
    );
    expect(html("gm", "item-symbiosis-cycle")).toContain(
      "Repeated Symbiosis handoffs would form a cycle",
    );
  });
  it("exposes held berry use only to owners and reserves item rulings for the GM", () => {
    const html = (player: string) =>
      core(player, false, "0.17.0-core", false, false, false, false, true);
    const player = html("player");
    expect(player).toContain("Consume Oran Berry for active");
    expect(player).not.toContain("Sitrus Berry");
    expect(player).not.toContain("Record transfer");
    const gm = html("gm");
    expect(gm).toContain("Consume Sitrus Berry for opponent");
    expect(gm).toContain("Record atomic swap");
    expect(gm).toContain("Explicitly override Sticky Hold");
    expect(gm).toContain("Return surviving items");
    const host = html("host");
    expect(host).not.toContain("Oran Berry");
    expect(host).not.toContain("Sitrus Berry");
    expect(host).not.toContain("Record item loss");
    expect(core("gm")).not.toContain("Held battle items");
  });
  it("shows owned Will/reaction decisions and reserves GM adjudication for the appointed GM", () => {
    const player = core("player", true);
    expect(player).toContain("Will: fate");
    expect(player).toContain("Pass reaction");
    expect(player).not.toContain("Record GM resolution");
    expect(player).not.toContain("Structured status decision");
    const gm = core("gm", true);
    expect(gm).toContain("Structured status decision");
    expect(gm).toContain("GM severe status damage this round");
    expect(core("host", true)).not.toContain("Structured status decision");
  });
  it("shows saved Pressure history and per-target accuracy results", () => {
    const html = core("player", true, "0.9.0-core", true, false, false, true);
    expect(html).toContain("Battle ability events");
    expect(html).toContain("spent 3 Will without gaining an effect");
    expect(html).toContain("2 accuracy successes, critical");
    expect(core("player", true, "0.9.0-core")).not.toContain(
      "Battle ability events",
    );
  });
  it("shows the Sheer Force tradeoff to its owner and GM", () => {
    for (const player of ["player", "gm"]) {
      expect(core(player, false, "0.9.0-core", false, false, true)).toContain(
        "Trade added effects for damage",
      );
    }
    expect(core("host", false, "0.9.0-core", false, false, true)).not.toContain(
      "Trade added effects for damage",
    );
    expect(core("player", false, "0.9.0-core")).not.toContain(
      "Trade added effects for damage",
    );
  });
  it("shows current turn and exposes no combatant controls to a separate host", () => {
    expect(core("player")).toContain("Turn 1: active");
    expect(core("player")).toContain(
      "The server calculates ordinary Pokémon damage",
    );
    expect(core("player")).not.toContain("The host calculates");
    expect(core("player")).toContain("Hold / resolve skipped turn");
    expect(core("host")).not.toContain("Hold / resolve skipped turn");
  });
  it("routes declarations through move cards and keeps range and field rulings GM-only", () => {
    const player = core("player", false, "0.4.0-core");
    expect(player).not.toContain("Multiple targets and battlefield moves");
    expect(player).not.toContain("Roll targeted move");
    expect(player).not.toContain('aria-label="GM battle range"');
    expect(core("gm", false, "0.4.0-core")).toContain(
      'aria-label="GM battle range"',
    );
    const gmField = core("gm", true, "0.4.0-core", true);
    expect(gmField).toContain("Record field effect and finish action");
    expect(gmField).not.toContain("Resolve automatic damage");
    expect(core("host", true, "0.4.0-core", true)).not.toContain(
      "Record field effect and finish action",
    );
  });
  it("lets the ability owner choose retaliation while the separate host only observes", () => {
    const player = core("player", false, "0.5.0-core", false, true);
    expect(player).toContain("Pending: Rough Skin");
    expect(player).toContain("Deal 1 neutral damage");
    expect(player).not.toContain("Record manual ability resolution");
    expect(core("gm", false, "0.5.0-core", false, true)).toContain(
      "Record manual ability resolution",
    );
    const host = core("host", false, "0.5.0-core", false, true);
    expect(host).toContain("Pending: Rough Skin");
    expect(host).not.toContain("Deal 1 neutral damage");
  });
  it("exposes battlefield environment, typing and arena controls only to the appointed GM", () => {
    const gm = core("gm", false, "0.6.0-core");
    expect(gm).toContain("Apply environment");
    expect(gm).toContain("Apply temporary typing");
    expect(gm).toContain("Add arena condition");
    expect(core("host", false, "0.6.0-core")).not.toContain(
      "Apply environment",
    );
    expect(core("player", false, "0.6.0-core")).toContain("Battlefield");
    expect(core("player", false, "0.6.0-core")).not.toContain(
      "Apply temporary typing",
    );
  });
  it("reserves sourced stat effects for the GM in the extended ability engine", () => {
    expect(core("gm", false, "0.7.0-core")).toContain(
      "Apply sourced stat effect",
    );
    expect(core("player", false, "0.7.0-core")).not.toContain(
      "Apply sourced stat effect",
    );
    expect(core("host", false, "0.7.0-core")).not.toContain(
      "Apply sourced stat effect",
    );
    expect(core("gm", false, "0.6.0-core")).not.toContain(
      "Apply sourced stat effect",
    );
  });
  it("exposes successive sequences and keeps physical parameters exclusive to the GM", () => {
    const gm = core("gm", false, "0.8.0-core");
    expect(gm).toContain("Special move automation");
    expect(gm).toContain("Commit successive");
    expect(gm).toContain("Use as a reaction");
    expect(gm).toContain("Weight override");
    expect(core("host", false, "0.8.0-core")).not.toContain("Weight override");
    expect(core("player", false, "0.7.0-core")).not.toContain(
      "Special move automation",
    );
  });
  it("exposes targeted reactions and reserves GM timing/redirector rulings for the GM", () => {
    const gm = core("gm", false, "0.9.0-core");
    expect(gm).not.toContain('aria-label="Targeted reactions"');
    expect(core("player", true, "0.9.0-core")).toContain(
      'aria-label="Targeted reactions"',
    );
    expect(gm).toContain("Targeting and replacements");
    expect(gm).toContain("Record competing redirector");
    expect(gm).toContain("Record Magic Coat duration");
    const player = core("player", false, "0.9.0-core");
    expect(player).toContain("Targeting and replacements");
    expect(player).not.toContain("Record priority ruling");
    expect(core("host", false, "0.9.0-core")).not.toContain(
      "Record competing redirector",
    );
    expect(core("gm", false, "0.8.0-core")).not.toContain(
      "Targeting and replacements",
    );
  });
  it("shows decoy resources and excluded transformations for owners, GM and host", () => {
    for (const player of ["gm", "player", "host"]) {
      const html = core(player, false, "0.10.0-core");
      expect(html).toContain("Substitute decoy");
      expect(html).toContain("1/2 HP");
      expect(html).toContain("Frozen Defense 4");
      expect(html).toContain("Dynamax");
      expect(html).toContain("Z-Moves are out of scope");
      expect(html).toContain("Targeting and replacements");
    }
    expect(core("gm", false, "0.9.0-core")).not.toContain("Substitute decoy");
  });
  it("shows explicit night state to players and reserves its control for the GM", () => {
    expect(core("gm", false, "0.13.0-core")).toContain(
      "Night time (Mind’s Eye)",
    );
    expect(core("player", false, "0.13.0-core")).toContain("Day time.");
    expect(core("player", false, "0.13.0-core")).not.toContain(
      "Night time (Mind’s Eye)",
    );
    expect(core("host", false, "0.13.0-core")).not.toContain(
      "Night time (Mind’s Eye)",
    );
  });
  it("shows milestone 6 medicine to owners and reserves policy choices for GM", () => {
    const html = (who: string, enabled = true) =>
      core(
        who,
        false,
        "0.23.0-core",
        false,
        false,
        false,
        false,
        true,
        "",
        enabled,
      );
    expect(html("player")).toContain("Use owned medicine");
    expect(html("player")).toContain("Use this recipient for Recycle");
    expect(html("player")).not.toContain("Record GM item ruling");
    expect(html("gm")).toContain("Record GM item ruling");
    expect(html("player", false)).not.toContain("Use owned medicine");
  });
  it("shows group interpretations and removes obsolete Magic Coat and item policy prompts", () => {
    const html = core(
      "gm",
      false,
      "0.26.0-core",
      false,
      false,
      false,
      false,
      true,
      "",
      true,
      true,
    );
    expect(html).toContain("Group battle rules");
    expect(html).toContain("last Pokémon");
    expect(html).not.toContain("Record Magic Coat duration");
    expect(html).not.toContain("Full-HP revive versus round cap");
  });
  it("shows recurring Grudge difficulty and restricts roll controls to target owner or GM", () => {
    const html = (who: string, state = "grudge") =>
      core(who, false, "0.30.0-core", false, false, false, false, false, state);
    expect(html("player")).toContain("Loyalty needs 2 successes");
    expect(html("player")).toContain("Roll Grudge Loyalty");
    expect(html("gm")).toContain("Roll Grudge Loyalty");
    expect(html("host")).not.toContain("Roll Grudge Loyalty");
    expect(html("player", "grudge-checked")).not.toContain(
      "Roll Grudge Loyalty",
    );
  });
  it("automates severe statuses in new battles and retains historical GM controls", () => {
    const current = core("gm", false, "0.29.0-core");
    expect(current).toContain("each increases by 2");
    expect(current).toContain("4/6/8 cumulative successes");
    expect(current).not.toContain("Record severe status outcome");
    expect(core("gm", false, "0.26.0-core")).toContain(
      "Record severe status outcome",
    );
    expect(core("player", false, "0.29.0-core")).not.toContain(
      "Record severe status outcome",
    );
  });
});

describe("battle HP ownership", () => {
  const owner = { ...fighter("active"), hp: 7, max_hp: 17 };
  const teammate = {
    ...fighter("waiting"),
    owner_id: "other-player",
    hp: 4,
    max_hp: 13,
    field_slot: 1,
  };
  const foe = { ...fighter("opponent"), hp: 6, max_hp: 19 };
  const reserve = {
    ...fighter("reserve"),
    owner_id: "other-player",
    hp: 3,
    max_hp: 23,
  };
  const combatants = [owner, teammate, foe, reserve];
  const encounter: Campaign = {
    ...campaign,
    battle: {
      id: "hp-battle",
      active: true,
      flow: null,
      round: 1,
      phase: "",
      slots_per_side: 3,
      trainer_switches: {},
      trainer_actions: {},
      automatic_validation: true,
      combatants,
    },
    finished_battles: [
      {
        id: "hp-finished",
        active: false,
        flow: null,
        round: 1,
        phase: "",
        slots_per_side: 3,
        trainer_switches: {},
        trainer_actions: {},
        automatic_validation: true,
        combatants,
      },
    ],
  };
  function view(playerId: string) {
    return renderToStaticMarkup(
      <BattleView
        campaign={encounter}
        playerId={playerId}
        catalog={catalog}
        execute={async () => true}
        disabled={false}
        error={null}
      />,
    );
  }
  it("hides other trainers' current and maximum HP in combatant details and finished encounters", () => {
    const html = view("player");
    expect(html).toContain("7 / 17");
    expect(html).toContain("Final HP 7/17");
    for (const [hp, max] of [
      [4, 13],
      [6, 19],
      [3, 23],
    ]) {
      expect(html).not.toContain(`${hp} / ${max}`);
      expect(html).not.toContain(`${hp}/${max}`);
      expect(html).not.toContain(`Max HP ${max}`);
    }
  });
  it("shows battlefield vitals only for the viewer's Pokemon, irrespective of side", () => {
    const renderField = (playerId: string) =>
      renderToStaticMarkup(
        <BattlefieldFormation
          campaign={encounter}
          catalog={catalog}
          playerId={playerId}
        />,
      );
    const player = renderField("player");
    expect(player.match(/<meter /g)).toHaveLength(1);
    expect(player).toContain('aria-label="active HP"');
    expect(player).not.toContain('aria-label="waiting HP"');
    expect(player).not.toContain('aria-label="opponent HP"');
    const otherPlayer = renderField("other-player");
    expect(otherPlayer.match(/<meter /g)).toHaveLength(1);
    expect(otherPlayer).toContain('aria-label="waiting HP"');
    expect(otherPlayer).not.toContain('aria-label="active HP"');
    expect(otherPlayer).not.toContain('aria-label="opponent HP"');
    expect(renderField("gm").match(/<meter /g)).toHaveLength(1);
  });
  it("shows only GM-owned HP to the GM in completed encounters", () => {
    const html = view("gm");
    for (const [hp, max] of [
      [7, 17],
      [4, 13],
      [6, 19],
    ]) {
      if (hp === 6) expect(html).toContain(`Final HP ${hp}/${max}`);
      else expect(html).not.toContain(`Final HP ${hp}/${max}`);
    }
  });
  it("applies ownership in the target picker, including same-side other trainers and reserves", () => {
    const renderTargets = (playerId: string) =>
      renderToStaticMarkup(
        <BattleTargetFormation
          campaign={encounter}
          catalog={catalog}
          playerId={playerId}
          targeting={{ mode: "multiple", options: combatants }}
          selectedIds={[]}
          groupName="hp-targets"
          disabled={false}
          requiresGm={false}
          onToggle={() => {}}
        />,
      );
    const player = renderTargets("player");
    expect(player).toContain("HP 7/17");
    expect(player).toContain('aria-label="active HP"');
    for (const p of [teammate, foe, reserve]) {
      expect(player).not.toContain(`HP ${p.hp}/${p.max_hp}`);
      expect(player).not.toContain(`aria-label="${p.name} HP"`);
      expect(player).not.toContain(`max="${p.max_hp}"`);
    }
    const gm = renderTargets("gm");
    expect(gm).toContain("HP 6/19");
    for (const p of [owner, teammate, reserve])
      expect(gm).not.toContain(`HP ${p.hp}/${p.max_hp}`);
    const teammateView = renderTargets("other-player");
    expect(teammateView).toContain("HP 4/13");
    expect(teammateView).toContain("HP 3/23");
    expect(teammateView).not.toContain("HP 7/17");
  });
});

describe("battle rollback", () => {
  it("offers the next step from the server's summary", () => {
    const battling: Campaign = {
      ...campaign,
      battle: {
        flow: null,
        slots_per_side: 1,
        trainer_switches: {},
        trainer_actions: {},
        id: "battle",
        active: true,
        round: 2,
        phase: "actions",
        combatants: [],
        automatic_validation: true,
      },
      rollback: { event_sequence: 7, description: "Tackle hit", steps: 3 },
    };
    const html = renderToStaticMarkup(
      <BattleTools
        campaign={battling}
        playerId="gm"
        disabled={false}
        execute={async () => true}
      />,
    );
    expect(html).toContain("3 steps available");
    expect(html).toContain("Next rollback: #7 · Tackle hit");
    expect(html).toContain("Ending the battle is final");
    const none = renderToStaticMarkup(
      <BattleTools
        campaign={{ ...battling, rollback: null }}
        playerId="gm"
        disabled={false}
        execute={async () => true}
      />,
    );
    expect(none).toContain("0 steps available");
    expect(none).not.toContain("Next rollback");
  });
});
