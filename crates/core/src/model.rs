use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use ts_rs::TS;

pub const ENGINE: &str = "0.94.0-core";
pub const SCENE_OPS_ENGINE: &str = "0.93.0-core";
pub const ITEM_OPS_ENGINE: &str = "0.92.0-core";
pub const FIELD_OPS_ENGINE: &str = "0.91.0-core";
pub const TRIGGER_OPS_ENGINE: &str = "0.90.0-core";
pub const DELAYED_OPS_ENGINE: &str = "0.89.0-core";
pub const ALLIED_OPS_ENGINE: &str = "0.88.0-core";
pub const INITIATIVE_OPS_ENGINE: &str = "0.87.0-core";
pub const CONDITION_OPS_ENGINE: &str = "0.86.0-core";
pub const DAMAGE_OPS_ENGINE: &str = "0.85.0-core";
pub const TYPE_OPS_ENGINE: &str = "0.84.0-core";
pub const STAT_OPS_ENGINE: &str = "0.83.0-core";
pub const JUDGMENT_ENGINE: &str = "0.82.0-core";
pub const METRONOME_ENGINE: &str = "0.81.0-core";
pub const HOLD_HANDS_ENGINE: &str = "0.80.0-core";
pub const ORDER_UP_ENGINE: &str = "0.79.0-core";
pub const CRASH_MOVES_ENGINE: &str = "0.78.0-core";
pub const ELECTRIFY_ENGINE: &str = "0.77.0-core";
pub const NORMAL_ELECTRIC_ENGINE: &str = "0.76.0-core";
pub const MAGNET_RISE_ENGINE: &str = "0.75.0-core";
pub const MAGIC_POWDER_ENGINE: &str = "0.74.0-core";
pub const EXPLOSION_MOVES_ENGINE: &str = "0.73.0-core";
pub const FALSE_SWIPE_ENGINE: &str = "0.72.0-core";
pub const FICKLE_BEAM_ENGINE: &str = "0.71.0-core";
pub const TELEKINESIS_MOVES_ENGINE: &str = "0.70.0-core";
pub const DETECTION_MOVES_ENGINE: &str = "0.69.0-core";
pub const STAT_RESET_MOVES_ENGINE: &str = "0.68.0-core";
pub const SHELTER_ENGINE: &str = "0.67.0-core";
pub const DRAGON_CHEER_ENGINE: &str = "0.66.0-core";
pub const LASER_FOCUS_ENGINE: &str = "0.65.0-core";
pub const CHARGE_MOVE_ENGINE: &str = "0.64.0-core";
pub const SELF_AUXILIARY_MOVES_ENGINE: &str = "0.63.0-core";
pub const TAR_SHOT_ENGINE: &str = "0.62.0-core";
pub const SPORT_FIELDS_ENGINE: &str = "0.61.0-core";
pub const AURA_WHEEL_ENGINE: &str = "0.60.0-core";
pub const FIRST_IMPRESSION_ENGINE: &str = "0.59.0-core";
pub const TERRAIN_REACTION_ENGINE: &str = "0.58.0-core";
pub const SPIDER_WEB_ENGINE: &str = "0.57.0-core";
pub const BATTLEFIELD_SUPPORT_ENGINE: &str = "0.56.0-core";
pub const PARTNER_MOVES_ENGINE: &str = "0.55.0-core";
pub const EXISTING_MOVE_COMPLETION_ENGINE: &str = "0.54.0-core";
pub const RANGE_IMMUNITY_MOVES_ENGINE: &str = "0.53.0-core";
pub const BYPASS_ATTACKS_ENGINE: &str = "0.52.0-core";
pub const MOVE_HISTORY_ENGINE: &str = "0.51.0-core";
pub const MOVE_RESTRICTIONS_ENGINE: &str = "0.50.0-core";
pub const COST_STAT_MOVES_ENGINE: &str = "0.49.0-core";
pub const CONTEXT_DAMAGE_MOVES_ENGINE: &str = "0.48.0-core";
pub const FIELD_CLEANSE_MOVES_ENGINE: &str = "0.47.0-core";
pub const STACK_STAT_MOVES_ENGINE: &str = "0.46.0-core";
pub const ACCURACY_LOSS_MOVES_ENGINE: &str = "0.45.0-core";
pub const DAMAGE_RULE_ATTACKS_ENGINE: &str = "0.44.0-core";
pub const SUPPORT_STAT_MOVES_ENGINE: &str = "0.43.0-core";
pub const REMAINING_STAT_ATTACKS_ENGINE: &str = "0.42.0-core";
pub const ORDINARY_ATTACKS_ENGINE: &str = "0.41.0-core";
pub const ONGOING_EXCEPTIONS_ENGINE: &str = "0.40.0-core";
pub const ONGOING_MOVES_ENGINE: &str = "0.39.0-core";
pub const BASIC_BLOCK_ENGINE: &str = "0.38.0-core";
pub const ENTRY_HAZARDS_ENGINE: &str = "0.37.0-core";
pub const DAMAGING_STATS_ENGINE: &str = "0.36.0-core";
pub const BATTLEFIELD_REVIEW_ENGINE: &str = "0.35.0-core";
pub const CURE_PROTECTION_ENGINE: &str = "0.34.0-core";
pub const RECURRING_STATUS_ENGINE: &str = "0.33.0-core";
pub const COMPOUND_STATUS_ENGINE: &str = "0.32.0-core";
pub const CHANCE_STATUS_ENGINE: &str = "0.31.0-core";
pub const DIRECT_STATUS_ENGINE: &str = "0.30.0-core";
pub const WILL_ENGINE: &str = "0.29.0-core";
pub const SPITE_ENGINE: &str = "0.28.0-core";
pub const STATUS_ENGINE: &str = "0.27.0-core";
pub const IDENTITY_ENGINE: &str = "0.26.0-core";
pub const ENVIRONMENT_ENGINE: &str = "0.25.0-core";
pub const GROUP_RULES_ENGINE: &str = "0.24.0-core";
pub const ITEM_COMPLETION_ENGINE: &str = "0.23.0-core";
pub const INTERACTION_ENGINE: &str = "0.22.0-core";
pub const STANDALONE_ENGINE: &str = "0.21.0-core";
pub const INFORMATION_ENGINE: &str = "0.20.0-core";
pub const FORM_ENGINE: &str = "0.19.0-core";
pub const ITEM_ENGINE: &str = "0.18.0-core";
pub const EVENT_ENGINE: &str = "0.17.0-core";
pub const PROVENANCE_ENGINE: &str = "0.16.0-core";
pub const SEQUENCING_ENGINE: &str = "0.15.0-core";
pub const STAT_ENGINE: &str = "0.14.0-core";
pub const REVIEWED_ENGINE: &str = "0.13.0-core";
pub const TRANSFER_ENGINE: &str = "0.12.0-core";
pub const ASSIGNMENT_ENGINE: &str = "0.11.0-core";
pub const DECOY_ENGINE: &str = "0.10.0-core";
pub const TACTICS_ENGINE: &str = "0.9.0-core";
pub const SPECIAL_ENGINE: &str = "0.8.0-core";
pub const EXTRA_ENGINE: &str = "0.7.0-core";
pub const FIELD_ENGINE: &str = "0.6.0-core";
pub const ABILITY_ENGINE: &str = "0.5.0-core";
pub const TARGET_ENGINE: &str = "0.4.0-core";
pub const TURN_ENGINE: &str = "0.3.0-core";
pub const PREVIOUS_ENGINE: &str = "0.2.0-core";
pub fn core_engine(engine: &str) -> bool {
    [
        ENGINE,
        SCENE_OPS_ENGINE,
        ITEM_OPS_ENGINE,
        FIELD_OPS_ENGINE,
        TRIGGER_OPS_ENGINE,
        DELAYED_OPS_ENGINE,
        ALLIED_OPS_ENGINE,
        INITIATIVE_OPS_ENGINE,
        CONDITION_OPS_ENGINE,
        DAMAGE_OPS_ENGINE,
        TYPE_OPS_ENGINE,
        STAT_OPS_ENGINE,
        JUDGMENT_ENGINE,
        METRONOME_ENGINE,
        HOLD_HANDS_ENGINE,
        ORDER_UP_ENGINE,
        CRASH_MOVES_ENGINE,
        ELECTRIFY_ENGINE,
        NORMAL_ELECTRIC_ENGINE,
        MAGNET_RISE_ENGINE,
        MAGIC_POWDER_ENGINE,
        EXPLOSION_MOVES_ENGINE,
        FALSE_SWIPE_ENGINE,
        FICKLE_BEAM_ENGINE,
        TELEKINESIS_MOVES_ENGINE,
        DETECTION_MOVES_ENGINE,
        STAT_RESET_MOVES_ENGINE,
        SHELTER_ENGINE,
        DRAGON_CHEER_ENGINE,
        LASER_FOCUS_ENGINE,
        CHARGE_MOVE_ENGINE,
        SELF_AUXILIARY_MOVES_ENGINE,
        TAR_SHOT_ENGINE,
        SPORT_FIELDS_ENGINE,
        AURA_WHEEL_ENGINE,
        FIRST_IMPRESSION_ENGINE,
        TERRAIN_REACTION_ENGINE,
        SPIDER_WEB_ENGINE,
        BATTLEFIELD_SUPPORT_ENGINE,
        PARTNER_MOVES_ENGINE,
        EXISTING_MOVE_COMPLETION_ENGINE,
        RANGE_IMMUNITY_MOVES_ENGINE,
        BYPASS_ATTACKS_ENGINE,
        MOVE_HISTORY_ENGINE,
        MOVE_RESTRICTIONS_ENGINE,
        COST_STAT_MOVES_ENGINE,
        CONTEXT_DAMAGE_MOVES_ENGINE,
        FIELD_CLEANSE_MOVES_ENGINE,
        STACK_STAT_MOVES_ENGINE,
        ACCURACY_LOSS_MOVES_ENGINE,
        DAMAGE_RULE_ATTACKS_ENGINE,
        SUPPORT_STAT_MOVES_ENGINE,
        REMAINING_STAT_ATTACKS_ENGINE,
        ORDINARY_ATTACKS_ENGINE,
        ONGOING_EXCEPTIONS_ENGINE,
        ONGOING_MOVES_ENGINE,
        BASIC_BLOCK_ENGINE,
        ENTRY_HAZARDS_ENGINE,
        DAMAGING_STATS_ENGINE,
        BATTLEFIELD_REVIEW_ENGINE,
        CURE_PROTECTION_ENGINE,
        RECURRING_STATUS_ENGINE,
        COMPOUND_STATUS_ENGINE,
        CHANCE_STATUS_ENGINE,
        DIRECT_STATUS_ENGINE,
        WILL_ENGINE,
        SPITE_ENGINE,
        STATUS_ENGINE,
        IDENTITY_ENGINE,
        ENVIRONMENT_ENGINE,
        GROUP_RULES_ENGINE,
        ITEM_COMPLETION_ENGINE,
        INTERACTION_ENGINE,
        STANDALONE_ENGINE,
        INFORMATION_ENGINE,
        FORM_ENGINE,
        ITEM_ENGINE,
        EVENT_ENGINE,
        PROVENANCE_ENGINE,
        SEQUENCING_ENGINE,
        STAT_ENGINE,
        REVIEWED_ENGINE,
        TRANSFER_ENGINE,
        ASSIGNMENT_ENGINE,
        DECOY_ENGINE,
        TACTICS_ENGINE,
        SPECIAL_ENGINE,
        EXTRA_ENGINE,
        FIELD_ENGINE,
        ABILITY_ENGINE,
        TARGET_ENGINE,
        TURN_ENGINE,
        PREVIOUS_ENGINE,
    ]
    .contains(&engine)
}
pub const LEGACY_ENGINE: &str = "0.1.0-manual";
pub fn enabled() -> bool {
    true
}
pub fn id() -> String {
    uuid::Uuid::new_v4().to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../apps/desktop/src/bindings/")]
pub struct AppError {
    pub code: String,
    pub message: String,
    pub conflicts: Vec<String>,
}
impl AppError {
    pub fn new(code: &str, message: impl Into<String>) -> Self {
        crate::diagnostics::record(code);
        Self {
            code: code.into(),
            message: message.into(),
            conflicts: vec![],
        }
    }
}
impl From<rusqlite::Error> for AppError {
    fn from(e: rusqlite::Error) -> Self {
        Self::new("storage", e.to_string())
    }
}
impl From<std::io::Error> for AppError {
    fn from(e: std::io::Error) -> Self {
        Self::new("io", e.to_string())
    }
}
impl From<serde_json::Error> for AppError {
    fn from(e: serde_json::Error) -> Self {
        Self::new("format", e.to_string())
    }
}
pub type Result<T> = std::result::Result<T, AppError>;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "../../../apps/desktop/src/bindings/")]
pub enum PokemonGender {
    Male,
    Female,
    Genderless,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, TS)]
#[serde(default)]
#[ts(export, export_to = "../../../apps/desktop/src/bindings/")]
pub struct TrainerBio {
    pub middle_name: String,
    pub surname: String,
    pub nickname: String,
    pub pronouns: String,
    pub age: String,
    pub birthday: String,
    pub height: String,
    pub weight: String,
    pub hair: String,
    pub eyes: String,
    pub appearance: String,
    pub hometown: String,
    pub region: String,
    pub occupation: String,
    pub affiliation: String,
    pub personality: String,
    pub goals: String,
    pub bonds: String,
    pub flaws: String,
    pub backstory: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, TS)]
#[ts(export, export_to = "../../../apps/desktop/src/bindings/")]
pub struct Sheet {
    /// None is Unspecified; omitted to preserve legacy serialization and receipts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub gender: Option<PokemonGender>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub medical: Option<crate::combat::items::completion::MedicalRecord>,
    pub id: String,
    pub owner_id: String,
    pub revision: u32,
    pub kind: String,
    pub name: String,
    pub trainer_id: Option<String>,
    pub species_id: Option<String>,
    pub rank: String,
    pub nature: String,
    pub ability: String,
    pub stats: BTreeMap<String, i32>,
    pub skills: BTreeMap<String, i32>,
    pub moves: Vec<String>,
    pub hp: i32,
    pub max_hp: i32,
    pub xp: i32,
    pub inventory: BTreeMap<String, i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub held_items: Option<Vec<crate::combat::items::HeldItem>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub stored_items: Option<Vec<crate::combat::items::HeldItem>>,
    pub notes: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub trainer_bio: Option<TrainerBio>,
    pub archived: bool,
    pub squad_order: i32,
    pub conditions: Vec<String>,
    #[serde(default)]
    pub workflow: Option<CharacterBuild>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, TS)]
#[ts(export, export_to = "../../../apps/desktop/src/bindings/")]
pub struct RulesProfile {
    pub version: u32,
    pub defenses: String,
    pub hp: String,
}
impl Default for RulesProfile {
    fn default() -> Self {
        Self {
            version: 1,
            defenses: "split".into(),
            hp: "vitality".into(),
        }
    }
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, TS)]
#[ts(export, export_to = "../../../apps/desktop/src/bindings/")]
pub struct CharacterBuild {
    pub version: u32,
    pub status: String,
    pub origin: String,
    pub age: String,
    pub allocations: BTreeMap<String, i32>,
    pub socials: BTreeMap<String, i32>,
    pub happiness: i32,
    pub loyalty: i32,
    pub training_points: i32,
    pub legacy_xp: i32,
    pub will: i32,
    pub max_will: i32,
    pub profile: RulesProfile,
    pub hp_attribute: String,
    pub available_abilities: Vec<String>,
    pub learned: BTreeMap<String, String>,
    pub forgotten: BTreeMap<String, String>,
    pub overranked: Option<String>,
    pub evolution_ready: Option<String>,
    pub ledger: Vec<WorkflowRecord>,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, TS)]
#[ts(export, export_to = "../../../apps/desktop/src/bindings/")]
pub struct WorkflowRecord {
    pub id: String,
    pub before_fingerprint: String,
    pub input_json: String,
    pub cost: i32,
    pub trainer_fingerprint: Option<String>,
    pub campaign_id: Option<String>,
    pub approved_by: Option<String>,
    #[serde(default)]
    pub adjudications: Vec<String>,
    #[serde(default)]
    pub approval_reason: Option<String>,
}
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../apps/desktop/src/bindings/")]
pub struct WorkflowRequest {
    pub operation_id: String,
    pub expected_revision: u32,
    pub trainer_revision: Option<u32>,
    pub rules_version: u32,
    pub catalog_hash: String,
    pub kind: String,
    pub sheet: Sheet,
    pub move_name: String,
    pub replacement: String,
    pub method: String,
    pub target_species: String,
    pub amount: i32,
    pub reason: String,
}
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../apps/desktop/src/bindings/")]
pub struct WorkflowPreview {
    pub sheet: Sheet,
    pub errors: Vec<String>,
    pub approvals: Vec<String>,
    pub warnings: Vec<String>,
    pub cost: i32,
    pub remaining: BTreeMap<String, i32>,
    pub baselines: BTreeMap<String, i32>,
    pub modifiers: BTreeMap<String, i32>,
    pub derived: BTreeMap<String, i32>,
}
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../apps/desktop/src/bindings/")]
pub struct WorkflowProposal {
    pub id: String,
    pub actor_id: String,
    pub request: WorkflowRequest,
}

/// A player's request to bring characters from their computer into the
/// campaign: a trainer with its squad, or Pokémon for a trainer already in
/// the campaign. The sheets are already owned by the requesting player. The
/// GM accepts them as they are or rejects them (`Action::ResolveMove`).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, TS)]
#[ts(export, export_to = "../../../apps/desktop/src/bindings/")]
pub struct CharacterMove {
    pub id: String,
    pub actor_id: String,
    pub reason: String,
    pub sheets: Vec<Sheet>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../apps/desktop/src/bindings/")]
pub struct Progression {
    pub id: String,
    pub sheet_id: String,
    pub revision: u32,
    pub description: String,
    pub xp_cost: i32,
    pub before: Sheet,
    pub after: Sheet,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../apps/desktop/src/bindings/")]
pub struct Library {
    pub player_id: String,
    pub sheets: Vec<Sheet>,
    pub history: Vec<Progression>,
}

/// Where a character of this computer's library stands now that characters
/// live in campaigns on the server.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, TS)]
#[ts(export, export_to = "../../../apps/desktop/src/bindings/")]
pub struct LocalCharacter {
    pub sheet_id: String,
    /// The campaign it was brought into with "Bring your sheets", if any.
    pub campaign_id: Option<String>,
    /// It has local changes that campaign has not received yet.
    pub changed: bool,
    /// The campaign it has moved into for good: this copy is a read-only
    /// leftover.
    pub moved_to: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../apps/desktop/src/bindings/")]
pub struct Combatant {
    #[serde(default)]
    pub runtime: crate::combat::CombatState,
    #[serde(default = "enabled")]
    pub deployed: bool,
    #[serde(default)]
    pub field_slot: Option<u32>,
    #[serde(default)]
    pub available_round: u32,
    pub id: String,
    pub sheet_id: String,
    pub owner_id: String,
    pub name: String,
    pub side: String,
    pub hp: i32,
    pub max_hp: i32,
    pub conditions: Vec<String>,
    pub actions: u32,
    pub reactions: u32,
    pub initiative: i32,
    #[serde(default)]
    pub used_moves: Vec<String>,
    #[serde(default)]
    pub initiative_rolled: bool,
    #[serde(default)]
    pub stat_overrides: BTreeMap<String, i32>,
    #[serde(default)]
    pub skill_overrides: BTreeMap<String, i32>,
    #[serde(default)]
    pub pending_damage: Option<PendingDamage>,
    #[serde(default)]
    pub rules_profile: RulesProfile,
    #[serde(default)]
    pub selected_ability: String,
}

impl Combatant {
    pub fn has_ability(&self, name: &str) -> bool {
        self.selected_ability == name
            || (!self.selected_ability.is_empty()
                && self
                    .runtime
                    .ability
                    .flags
                    .iter()
                    .any(|flag| flag.strip_prefix("as-one:") == Some(name)))
    }
    pub fn has_any_ability(&self, names: &[&str]) -> bool {
        names.iter().any(|name| self.has_ability(name))
    }
    pub fn ability_for<'a>(&'a self, names: &[&str]) -> &'a str {
        if self.selected_ability.is_empty() {
            return "";
        }
        if names.contains(&self.selected_ability.as_str()) {
            return &self.selected_ability;
        }
        self.runtime
            .ability
            .flags
            .iter()
            .filter_map(|flag| flag.strip_prefix("as-one:"))
            .find(|name| names.contains(name))
            .unwrap_or(&self.selected_ability)
    }
    pub fn ability_names(&self) -> Vec<String> {
        let mut names = vec![self.selected_ability.clone()];
        if !self.selected_ability.is_empty() {
            names.extend(
                self.runtime
                    .ability
                    .flags
                    .iter()
                    .filter_map(|flag| flag.strip_prefix("as-one:").map(str::to_owned)),
            );
        }
        names.sort();
        names.dedup();
        names
    }
}
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../apps/desktop/src/bindings/")]
pub struct PendingDamage {
    pub sequence: u32,
    pub target_id: String,
    pub move_name: String,
    pub critical: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../apps/desktop/src/bindings/")]
pub struct Battle {
    #[serde(default)]
    pub flow: Option<crate::combat::TurnFlow>,
    #[serde(default)]
    pub slots_per_side: u32,
    #[serde(default)]
    pub trainer_switches: BTreeMap<String, u32>,
    #[serde(default)]
    pub trainer_actions: BTreeMap<String, u32>,
    pub id: String,
    pub active: bool,
    pub round: u32,
    pub phase: String,
    pub combatants: Vec<Combatant>,
    #[serde(default = "enabled")]
    pub automatic_validation: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../apps/desktop/src/bindings/")]
pub struct BattleResources {
    #[serde(default)]
    pub equipment: Option<crate::combat::items::EquipmentResources>,
    #[serde(default)]
    pub will: Option<i32>,
    pub hp: i32,
    pub conditions: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../apps/desktop/src/bindings/")]
pub struct BattleCheckpoint {
    #[serde(default)]
    pub form_memory: BTreeMap<String, String>,
    #[serde(default)]
    pub ability_inheritance: Option<crate::combat::transfers::Inheritance>,
    pub event_sequence: u32,
    pub description: String,
    pub battle: Battle,
    pub resources: BTreeMap<String, BattleResources>,
    pub finished_count: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../apps/desktop/src/bindings/")]
pub struct TrainerRollInfo {
    pub trainer_id: String,
    pub secret: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../apps/desktop/src/bindings/")]
pub struct Event {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub trainer_roll: Option<TrainerRollInfo>,
    pub sequence: u32,
    pub command_id: String,
    pub actor_id: String,
    pub description: String,
    pub dice: Vec<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub dice_appearance: Option<DiceAppearance>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../apps/desktop/src/bindings/")]
pub struct DiceAppearance {
    pub design: String,
    pub color: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../apps/desktop/src/bindings/")]
pub struct PortraitRef {
    pub version: u32,
    pub width: u32,
    pub height: u32,
    pub crop: bool,
    pub x: u8,
    pub y: u8,
}
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../apps/desktop/src/bindings/")]
pub struct WalletEntry {
    pub balance: u32,
    pub actor: String,
    pub reason: String,
    pub revision: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../apps/desktop/src/bindings/")]
pub struct Campaign {
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    #[ts(optional, as = "Option<BTreeMap<String, PortraitRef>>")]
    pub portraits: BTreeMap<String, PortraitRef>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    #[ts(optional, as = "Option<BTreeMap<String, String>>")]
    pub backgrounds: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    #[ts(optional, as = "Option<BTreeMap<String, Vec<WalletEntry>>>")]
    pub wallets: BTreeMap<String, Vec<WalletEntry>>,
    #[serde(default)]
    pub form_memory: BTreeMap<String, String>,
    #[serde(default)]
    pub ability_inheritance: crate::combat::transfers::Inheritance,
    pub id: String,
    pub name: String,
    pub gm_id: String,
    #[serde(default)]
    pub host_id: String,
    pub revision: u32,
    pub catalog_hash: String,
    pub engine: String,
    pub sheets: BTreeMap<String, Sheet>,
    pub battle: Option<Battle>,
    #[serde(default)]
    pub finished_battles: Vec<Battle>,
    pub events: Vec<Event>,
    #[serde(default)]
    pub battle_undo: Vec<BattleCheckpoint>,
    #[serde(default)]
    pub rules_profile: RulesProfile,
    #[serde(default)]
    pub proposals: Vec<WorkflowProposal>,
    #[serde(default)]
    pub training_encounters: Vec<crate::encounter::TrainingEncounter>,
    /// Characters waiting for the GM to accept them into the campaign.
    #[serde(default)]
    pub moves: Vec<CharacterMove>,
    /// The battle's own revision: one more with every command that changes
    /// the battle (`battle::transition`). Stored with the battle's row.
    #[serde(default)]
    pub battle_revision: u32,
    /// In views sent to clients, which never receive the checkpoints
    /// themselves: the step the GM can roll back next. Empty on the server.
    #[serde(default)]
    pub rollback: Option<RollbackStep>,
    /// Position in the whole history of `events[0]`. Views and the server's
    /// working copy carry only the most recent events (`RECENT_EVENTS`);
    /// older ones are read page by page. Zero when `events` is complete.
    #[serde(default)]
    pub history_start: u32,
}

/// How many of the most recent history events a campaign view carries, and
/// the server loads to apply a command.
pub const RECENT_EVENTS: usize = 100;

/// One entry of a character's history, newest first when paged.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../apps/desktop/src/bindings/")]
pub struct CharacterHistoryEntry {
    /// Ask for entries before this one to page further back.
    #[ts(type = "number")]
    pub cursor: i64,
    pub actor_id: String,
    /// Seconds since the Unix epoch.
    #[ts(type = "number")]
    pub at: i64,
    pub entry: Progression,
}

/// The battle step a rollback would undo next, and how many are available.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, TS)]
#[ts(export, export_to = "../../../apps/desktop/src/bindings/")]
pub struct RollbackStep {
    pub event_sequence: u32,
    pub description: String,
    pub steps: u32,
}
impl Campaign {
    pub fn host_id(&self) -> &str {
        if self.host_id.is_empty() {
            &self.gm_id
        } else {
            &self.host_id
        }
    }
    pub fn new(name: String, gm_id: String, hash: String) -> Self {
        Self {
            id: id(),
            name,
            host_id: gm_id.clone(),
            gm_id,
            revision: 0,
            catalog_hash: hash,
            engine: ENGINE.into(),
            sheets: BTreeMap::new(),
            battle: None,
            finished_battles: vec![],
            events: vec![],
            battle_undo: vec![],
            rules_profile: RulesProfile::default(),
            proposals: vec![],
            training_encounters: vec![],
            moves: vec![],
            battle_revision: 0,
            rollback: None,
            history_start: 0,
            ability_inheritance: Default::default(),
            portraits: Default::default(),
            backgrounds: Default::default(),
            wallets: Default::default(),
            form_memory: Default::default(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../apps/desktop/src/bindings/")]
pub struct SyncSheet {
    pub sheet: Sheet,
    pub baseline: Option<Sheet>,
    pub resolutions: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
#[ts(export, export_to = "../../../apps/desktop/src/bindings/")]
pub enum Action {
    Standalone {
        command: crate::combat::standalone::StandaloneCommand,
        reason: String,
    },
    Form {
        command: crate::combat::forms::FormCommand,
        reason: String,
    },
    HeldItem {
        command: crate::combat::items::ItemCommand,
        reason: String,
    },
    AdjustWill {
        combatant_id: String,
        will: i32,
        reason: String,
    },
    AuthorizeWill {
        combatant_id: String,
        enabled: bool,
        reason: String,
    },
    AdjudicateStatus {
        combatant_id: String,
        damage: i32,
        reason: String,
    },
    BreakIce {
        combatant_id: String,
        target_id: String,
        move_name: String,
        reason: String,
    },
    TakeHeldTurn {
        combatant_id: String,
        reason: String,
    },
    StartTurns,
    AbilityTransfer {
        command: crate::combat::transfers::TransferCommand,
        reason: String,
    },
    ResolveAbility {
        event_id: String,
        choice: String,
        reason: String,
    },
    ChooseSheerForce {
        combatant_id: String,
        ignore_added_effects: bool,
        reason: String,
    },
    InflictStatus {
        combatant_id: String,
        source_id: String,
        kind: String,
        detail: String,
        rounds: Option<u32>,
        reason: String,
    },
    SetBattleRange {
        combatant_id: String,
        in_range_ids: Vec<String>,
        reason: String,
    },
    CoverAlly {
        combatant_id: String,
        ally_id: String,
        reason: String,
    },
    Tactics {
        command: crate::combat::tactics::TacticsCommand,
        reason: String,
    },
    RecurringMove {
        command: crate::combat::recurring::RecurringCommand,
        reason: String,
    },
    CompoundMove {
        command: crate::combat::compound::CompoundCommand,
        reason: String,
    },
    SpecialMove {
        command: crate::combat::special::SpecialCommand,
        reason: String,
    },
    BattleStat {
        source_id: String,
        combatant_id: String,
        stat: String,
        change: i32,
        reason: String,
    },
    Battlefield {
        command: crate::combat::field::FieldCommand,
        reason: String,
    },
    AdjudicateField {
        sequence: u32,
        rounds: Option<u32>,
        reason: String,
    },
    RemoveFieldEffect {
        sequence: u32,
        reason: String,
    },
    AccuracyTargets {
        combatant_id: String,
        target_ids: Vec<String>,
        move_name: String,
        pool_modifier: i32,
        success_modifier: i32,
        reason: String,
    },
    PassTurn {
        combatant_id: String,
        reason: String,
    },
    React {
        combatant_id: String,
        kind: String,
        move_name: String,
        reason: String,
    },
    PassReaction {
        combatant_id: String,
        reason: String,
    },
    ResolveEffect {
        sequence: u32,
        reason: String,
    },
    AdjudicateEffect {
        sequence: u32,
        reason: String,
    },
    SetStatus {
        combatant_id: String,
        kind: String,
        detail: String,
        rounds: Option<u32>,
        remove: bool,
        reason: String,
    },
    StatusCheck {
        combatant_id: String,
        kind: String,
        reason: String,
    },
    SpendWill {
        combatant_id: String,
        mode: String,
        reason: String,
    },

    StartTeamBattle {
        #[serde(default)]
        environment: Option<crate::combat::field::EncounterField>,
        sheet_ids: Vec<String>,
        sides: BTreeMap<String, String>,
        active_sheet_ids: Vec<String>,
        slots_per_side: u32,
    },
    SwitchPokemon {
        outgoing_id: String,
        incoming_id: String,
        gm_override: bool,
        reason: String,
    },
    AdoptCatalog,
    PublishTraining {
        encounter: crate::encounter::TrainingEncounter,
    },
    CancelTraining {
        encounter_id: String,
        reason: String,
    },
    ResolveTraining {
        resolution: crate::encounter::EncounterResolution,
    },
    ProposeWorkflow {
        request: Box<WorkflowRequest>,
    },
    /// Creation or progression of the actor's own character in the campaign
    /// (a new trainer or Pokémon, allocations, moves, evolution...). Changes
    /// that need the GM are refused with `approval_required`; propose them
    /// with `ProposeWorkflow` instead.
    CommitWorkflow {
        request: Box<WorkflowRequest>,
    },
    /// Narrative changes to the actor's own character: name, notes,
    /// archiving and squad order. Mechanical changes need `CommitWorkflow`.
    EditSheet {
        sheet: Box<Sheet>,
        reason: String,
    },
    SetPortrait {
        trainer_id: String,
        previous_version: u32,
        width: u32,
        height: u32,
        crop: bool,
        x: u8,
        y: u8,
        rgba: String,
    },
    SetBackground {
        trainer_id: String,
        region: String,
        previous: Option<String>,
    },
    TrainerRoll {
        trainer_id: String,
        revision: u32,
        keys: Vec<String>,
        secret: bool,
    },
    SetBalance {
        trainer_id: String,
        balance: u32,
        previous_revision: u32,
        reason: String,
    },
    ReorderSquad {
        trainer_id: String,
        ordered: Vec<(String, u32)>,
    },
    TransferItem {
        request: PointTransferRequest,
        give: Option<String>,
        take: Option<String>,
    },
    /// One-way distribution of accepted Training Points from the actor's
    /// trainer pool to one of that trainer's Pokémon. Both sheets change in
    /// the same command.
    TransferPoints {
        request: PointTransferRequest,
    },
    /// The GM applies, as its approver, a change that a player would have to
    /// propose (see `creation::GM_ADJUSTMENTS`): Training Point awards and
    /// corrections, inventory, healing, Will and conditions, Happiness and
    /// Loyalty. Works on any character of the campaign.
    GmAdjust {
        request: Box<WorkflowRequest>,
    },
    /// Asks the GM to accept characters from the actor's computer into the
    /// campaign. `move_id` is chosen by the client to follow the request.
    ProposeMove {
        move_id: String,
        sheets: Vec<Sheet>,
        reason: String,
    },
    /// The GM accepts (the characters join the campaign as they are) or
    /// rejects a move request.
    ResolveMove {
        move_id: String,
        accept: bool,
        reason: String,
    },
    ApproveWorkflow {
        proposal_id: String,
        accept: bool,
        reason: String,
    },
    SetRulesProfile {
        profile: RulesProfile,
        reason: String,
    },
    BattleConfig {
        automatic_validation: bool,
        reason: String,
    },
    RollbackBattle {
        event_sequence: u32,
        reason: String,
    },
    BattleStats {
        combatant_id: String,
        stats: BTreeMap<String, i32>,
        skills: BTreeMap<String, i32>,
        max_hp: i32,
        reason: String,
    },
    AssignGm {
        player_id: String,
    },
    UpgradeRules,
    Initiative {
        combatant_id: String,
    },
    Accuracy {
        combatant_id: String,
        #[serde(default)]
        target_id: Option<String>,
        move_name: String,
        pool_modifier: i32,
        success_modifier: i32,
        reason: String,
    },
    Damage {
        combatant_id: String,
        sequence: u32,
        pool_modifier: i32,
        success_modifier: i32,
        damage_modifier: i32,
        reason: String,
    },
    CancelDamage {
        combatant_id: String,
        sequence: u32,
        reason: String,
    },
    Sync {
        sheets: Vec<SyncSheet>,
    },
    StartBattle {
        #[serde(default)]
        environment: Option<crate::combat::field::EncounterField>,
        sheet_ids: Vec<String>,
        sides: BTreeMap<String, String>,
    },
    NextRound,
    SetPhase {
        phase: String,
    },
    EndBattle,
    Roll {
        combatant_id: String,
        dice: u32,
        reason: String,
        use_action: bool,
    },
    Resolve {
        combatant_id: String,
        target_id: String,
        move_name: String,
        dice: u32,
        hp_delta: i32,
        condition: Option<String>,
        use_action: bool,
        reason: String,
    },
    Override {
        combatant_id: String,
        hp: i32,
        conditions: Vec<String>,
        actions: u32,
        reactions: u32,
        initiative: i32,
        reason: String,
    },
    Reward {
        sheet_id: String,
        xp: i32,
        reason: String,
    },
}

impl Action {
    /// Accepted commands of these kinds record every character they change
    /// in that character's history (`store::record_character_changes`).
    /// Battle commands are not recorded: the battle becomes its own record
    /// in batch 4e.
    pub fn records_character_history(&self) -> bool {
        matches!(
            self,
            Action::CommitWorkflow { .. }
                | Action::EditSheet { .. }
                | Action::ApproveWorkflow { accept: true, .. }
                | Action::ReorderSquad { .. }
                | Action::TransferItem { .. }
                | Action::TransferPoints { .. }
                | Action::GmAdjust { .. }
                | Action::ResolveMove { accept: true, .. }
                | Action::Reward { .. }
                | Action::ResolveTraining { .. }
                | Action::Sync { .. }
        )
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../apps/desktop/src/bindings/")]
pub struct SaveRequest {
    pub operation_id: String,
    pub sheet: Sheet,
    pub expected_revision: u32,
    pub xp_cost: i32,
    pub description: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, TS)]
#[ts(export, export_to = "../../../apps/desktop/src/bindings/")]
pub struct PointTransferRequest {
    pub kind: String,
    pub operation_id: String,
    pub trainer_id: String,
    pub pokemon_id: String,
    pub trainer_revision: u32,
    pub pokemon_revision: u32,
    pub catalog_hash: String,
    pub amount: i32,
    pub reason: String,
}
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../apps/desktop/src/bindings/")]
pub struct PointTransferResult {
    pub trainer: Sheet,
    pub pokemon: Sheet,
}
