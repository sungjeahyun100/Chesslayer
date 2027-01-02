//! The global piece registry and shared piece definitions.
use crate::{Board, CaptureCondition, DefaultAction, PieceType, Position};
use chessembly::Error as MovementError;
mod catalog;
pub use catalog::PieceCatalog;
mod presentation;
pub use presentation::{PassivePresentation, PiecePresentation, PiecePresentationView};

pub mod movement;
pub mod spawn;

pub mod bishop;
pub mod king;
pub mod knight;
pub mod pawn;
pub mod queen;
pub mod rook;

pub(super) mod amazon;
pub(crate) mod bouncing_bishop;
pub(crate) mod bouncing_knightrider;
mod bouncing_pawn;
pub(crate) mod bouncing_queen;
pub(crate) mod bouncing_rook;
pub(crate) mod bouncing_tempest_bishop;
pub(crate) mod bouncing_tempest_queen;
pub(crate) mod bouncing_tempest_rook;
pub(crate) mod cardinal;
pub(super) mod cult_leader;
pub(crate) mod divine_egg;
pub(crate) mod double_king;
pub(crate) mod elastic_body;
pub(super) mod emperor;
pub(crate) mod gambler;
pub(crate) mod hill_king;
pub(crate) mod hook;
pub(crate) mod jockey;
pub(crate) mod killer_queen;
pub(crate) mod knightrider;
pub(super) mod lobster;
pub(super) mod mono_normals;
pub(super) mod monopiece;
pub(crate) mod movement_god;
pub(crate) mod nova_phoenix;
pub(crate) mod racing_king;
pub(crate) mod royal_knight;
pub(crate) mod tempest_bishop;
pub(crate) mod tempest_king;
pub(crate) mod tempest_knight;
mod tempest_pawn;
pub(crate) mod tempest_queen;
pub(crate) mod tempest_rook;
pub(crate) mod tengu;
pub(crate) mod triple_king;
pub(crate) mod typhoon_bishop;
pub(crate) mod typhoon_king;
pub(crate) mod typhoon_knight;
pub(crate) mod typhoon_pawn;
pub(crate) mod typhoon_queen;
pub(crate) mod typhoon_rook;
pub(crate) mod unicorn;

pub(crate) mod axe_infantry;
pub use axe_infantry::AXE_INFANTRY;
mod spear_infantry;
pub use spear_infantry::SPEAR_INFANTRY;
mod sword_infantry;
pub use sword_infantry::SWORD_INFANTRY;
mod halberd_infantry;
pub use halberd_infantry::HALBERD_INFANTRY;
mod pistol_infantry;
pub use pistol_infantry::PISTOL_INFANTRY;
pub(super) mod vanguard_officer;
pub use vanguard_officer::VANGUARD_OFFICER;
pub(super) mod mounted_officer;
pub use mounted_officer::MOUNTED_OFFICER;
pub(super) mod vanguard_commander;
pub use vanguard_commander::VANGUARD_COMMANDER;
pub(super) mod mounted_commander;
pub use mounted_commander::MOUNTED_COMMANDER;
pub(crate) mod smiling_king;
pub use smiling_king::SMILING_KING;
mod toast_lord;
pub use toast_lord::TOAST_LORD;
mod ecstatic_lord;
pub use ecstatic_lord::ECSTATIC_LORD;
pub(crate) mod masked_lady;
pub use masked_lady::MASKED_LADY;
mod red_lady;
pub use red_lady::RED_LADY;
mod banquet_lady;
pub use banquet_lady::BANQUET_LADY;
mod inviting_lady;
pub use inviting_lady::INVITING_LADY;
pub(crate) mod butcher_cart;
pub use butcher_cart::BUTCHER_CART;
mod funeral_cart;
pub use funeral_cart::FUNERAL_CART;
mod slaughter_cart;
pub use slaughter_cart::SLAUGHTER_CART;
mod feast_cart;
pub use feast_cart::FEAST_CART;
pub(crate) mod intoxicated_priest;
pub use intoxicated_priest::INTOXICATED_PRIEST;
mod feast_priest;
pub use feast_priest::FEAST_PRIEST;
mod locust_high_priest;
pub use locust_high_priest::LOCUST_HIGH_PRIEST;
mod hunger_priest;
pub use hunger_priest::HUNGER_PRIEST;
pub(crate) mod frenzied_dancer;
pub use frenzied_dancer::FRENZIED_DANCER;
mod masked_dancer;
pub use masked_dancer::MASKED_DANCER;
mod ecstatic_dancer;
pub use ecstatic_dancer::ECSTATIC_DANCER;
mod tempting_dancer;
pub use tempting_dancer::TEMPTING_DANCER;
pub(crate) mod procession_follower;
pub use procession_follower::PROCESSION_FOLLOWER;
mod hungry_follower;
pub use hungry_follower::HUNGRY_FOLLOWER;
mod glutton_follower;
pub use glutton_follower::GLUTTON_FOLLOWER;
mod inviting_follower;
pub use inviting_follower::INVITING_FOLLOWER;
mod corpse;
pub use corpse::CORPSE;
pub(crate) mod eternal_guest;
pub use eternal_guest::ETERNAL_GUEST;
mod warehouse;
pub use warehouse::WAREHOUSE;
pub(crate) mod rifleman;
pub use rifleman::RIFLEMAN;
pub(crate) mod mortar;
pub use mortar::MORTAR;
pub(crate) mod drone;
pub use drone::{C4_DRONE, DRONE, GRENADE_LAUNCHER_DRONE, MACHINE_GUN_DRONE, TACTICAL_NUKE_DRONE};
pub(crate) mod tank;
pub use tank::{AP_TANK, DOUBLE_BARREL, FRAGMENT_TANK, HE_TANK, TANK};
pub(crate) mod commando;
pub use commando::COMMANDO;
mod elite_commando;
pub use elite_commando::ELITE_COMMANDO;
pub(super) mod scout;
pub use scout::SCOUT;
pub(super) mod phantom_scout;
pub use phantom_scout::PHANTOM_SCOUT;
pub(crate) mod sniper;
pub use sniper::SNIPER;
mod marksman;
pub use marksman::MARKSMAN;
pub(crate) mod special_commander;
pub use special_commander::SPECIAL_COMMANDER;
mod shadow_commander;
pub use shadow_commander::SHADOW_COMMANDER;
pub(crate) mod tribal_dictator;
pub use tribal_dictator::TRIBAL_DICTATOR;

use std::sync::LazyLock;

const BOUNCING_WALLS: &str = "wall-piece(bouncing_pawn) free-wall-piece(elastic_body)";

pub use amazon::AMAZON;
pub use bishop::BISHOP;
pub use bouncing_bishop::BOUNCING_BISHOP;
pub use bouncing_knightrider::BOUNCING_KNIGHTRIDER;
pub use bouncing_pawn::BOUNCING_PAWN;
pub use bouncing_queen::BOUNCING_QUEEN;
pub use bouncing_rook::BOUNCING_ROOK;
pub use bouncing_tempest_bishop::BOUNCING_TEMPEST_BISHOP;
pub use bouncing_tempest_queen::BOUNCING_TEMPEST_QUEEN;
pub use bouncing_tempest_rook::BOUNCING_TEMPEST_ROOK;
pub use cardinal::CARDINAL;
pub use cult_leader::CULT_LEADER;
pub use double_king::DOUBLE_KING;
pub use elastic_body::ELASTIC_BODY;
pub use emperor::EMPEROR;
pub use gambler::GAMBLER;
pub use hill_king::HILL_KING;
pub use hook::HOOK;
pub use jockey::JOCKEY;
pub use killer_queen::KILLER_QUEEN;
pub use king::KING;
pub use knight::KNIGHT;
pub use knightrider::KNIGHTRIDER;
pub use lobster::LOBSTER;
pub use mono_normals::{BARRIER, GUARDSMAN, MONSTER, SLIME};
pub use monopiece::{
    DIMENSIONAL_GUERRILLA, PREGNANT_GHOST, STEALTH_BISHOP, TELEPORTER, THE_HAND, THE_WORLD,
    VAMPIRE,
};
pub use movement_god::MOVEMENT_GOD;
pub use nova_phoenix::{NOVA_PHOENIX, NOVA_PHOENIX_BODY_LAYER, NOVA_PHOENIX_EGG_LAYER};
pub use pawn::PAWN;
pub use queen::QUEEN;
pub use racing_king::RACING_KING;
pub use rook::ROOK;
pub use royal_knight::ROYAL_KNIGHT;
pub use tempest_bishop::TEMPEST_BISHOP;
pub use tempest_king::TEMPEST_KING;
pub use tempest_knight::TEMPEST_KNIGHT;
pub use tempest_pawn::TEMPEST_PAWN;
pub use tempest_queen::TEMPEST_QUEEN;
pub use tempest_rook::TEMPEST_ROOK;
pub use tengu::TENGU;
pub use triple_king::TRIPLE_KING;
pub use typhoon_bishop::TYPHOON_BISHOP;
pub use typhoon_king::TYPHOON_KING;
pub use typhoon_knight::TYPHOON_KNIGHT;
pub use typhoon_pawn::TYPHOON_PAWN;
pub use typhoon_queen::TYPHOON_QUEEN;
pub use typhoon_rook::TYPHOON_ROOK;
pub use unicorn::UNICORN;

pub const ALL: &[PieceDefinition] = &[
    pawn::DEFINITION,
    knight::DEFINITION,
    bishop::DEFINITION,
    rook::DEFINITION,
    queen::DEFINITION,
    king::DEFINITION,
    racing_king::DEFINITION,
    gambler::DEFINITION,
    jockey::DEFINITION,
    hill_king::DEFINITION,
    royal_knight::DEFINITION,
    double_king::DEFINITION,
    triple_king::DEFINITION,
    typhoon_king::DEFINITION,
    amazon::DEFINITION,
    tempest_pawn::DEFINITION,
    tempest_rook::DEFINITION,
    tempest_bishop::DEFINITION,
    tempest_knight::DEFINITION,
    tempest_queen::DEFINITION,
    bouncing_pawn::DEFINITION,
    bouncing_rook::DEFINITION,
    bouncing_bishop::DEFINITION,
    bouncing_queen::DEFINITION,
    cult_leader::DEFINITION,
    hook::DEFINITION,
    knightrider::DEFINITION,
    unicorn::DEFINITION,
    bouncing_knightrider::DEFINITION,
    tengu::DEFINITION,
    cardinal::DEFINITION,
    movement_god::DEFINITION,
    bouncing_tempest_queen::DEFINITION,
    bouncing_tempest_rook::DEFINITION,
    bouncing_tempest_bishop::DEFINITION,
    typhoon_queen::DEFINITION,
    typhoon_rook::DEFINITION,
    typhoon_bishop::DEFINITION,
    typhoon_knight::DEFINITION,
    emperor::DEFINITION,
    lobster::DEFINITION,
    tempest_king::DEFINITION,
    axe_infantry::DEFINITION,
    spear_infantry::DEFINITION,
    sword_infantry::DEFINITION,
    halberd_infantry::DEFINITION,
    pistol_infantry::DEFINITION,
    vanguard_officer::DEFINITION,
    mounted_officer::DEFINITION,
    vanguard_commander::DEFINITION,
    mounted_commander::DEFINITION,
    smiling_king::DEFINITION,
    toast_lord::DEFINITION,
    ecstatic_lord::DEFINITION,
    masked_lady::DEFINITION,
    red_lady::DEFINITION,
    banquet_lady::DEFINITION,
    inviting_lady::DEFINITION,
    butcher_cart::DEFINITION,
    funeral_cart::DEFINITION,
    slaughter_cart::DEFINITION,
    feast_cart::DEFINITION,
    intoxicated_priest::DEFINITION,
    feast_priest::DEFINITION,
    locust_high_priest::DEFINITION,
    hunger_priest::DEFINITION,
    frenzied_dancer::DEFINITION,
    masked_dancer::DEFINITION,
    ecstatic_dancer::DEFINITION,
    tempting_dancer::DEFINITION,
    procession_follower::DEFINITION,
    hungry_follower::DEFINITION,
    glutton_follower::DEFINITION,
    inviting_follower::DEFINITION,
    corpse::DEFINITION,
    eternal_guest::DEFINITION,
    warehouse::DEFINITION,
    rifleman::DEFINITION,
    mortar::DEFINITION,
    drone::DEFINITION,
    drone::C4_DEFINITION,
    drone::MACHINE_GUN_DEFINITION,
    drone::TACTICAL_NUKE_DEFINITION,
    drone::GRENADE_LAUNCHER_DEFINITION,
    tank::DEFINITION,
    tank::HE_DEFINITION,
    tank::AP_DEFINITION,
    tank::DOUBLE_BARREL_DEFINITION,
    tank::FRAGMENT_DEFINITION,
    commando::DEFINITION,
    elite_commando::DEFINITION,
    scout::DEFINITION,
    phantom_scout::DEFINITION,
    sniper::DEFINITION,
    marksman::DEFINITION,
    special_commander::DEFINITION,
    shadow_commander::DEFINITION,
    tribal_dictator::DEFINITION,
    typhoon_pawn::DEFINITION,
    elastic_body::DEFINITION,
    killer_queen::DEFINITION,
    monopiece::TELEPORTER_DEFINITION,
    monopiece::PREGNANT_GHOST_DEFINITION,
    monopiece::VAMPIRE_DEFINITION,
    monopiece::STEALTH_BISHOP_DEFINITION,
    monopiece::DIMENSIONAL_GUERRILLA_DEFINITION,
    monopiece::THE_WORLD_DEFINITION,
    monopiece::THE_HAND_DEFINITION,
    mono_normals::GUARDSMAN_DEFINITION,
    mono_normals::SLIME_DEFINITION,
    mono_normals::MONSTER_DEFINITION,
];

// These encounter-only kinds are outside the roster upgrade tree and sandbox.
pub const MONOPIECE: &[PieceDefinition] = &[
    nova_phoenix::DEFINITION,
    mono_normals::BARRIER_DEFINITION,
];

pub(crate) static CATALOG: LazyLock<PieceCatalog> =
    LazyLock::new(|| PieceCatalog::new(ALL, MONOPIECE));

pub fn registry() -> &'static PieceCatalog {
    &CATALOG
}

pub fn definition(kind: PieceType) -> Option<&'static PieceDefinition> {
    registry().definition(kind)
}

pub fn piece_name(kind: PieceType) -> &'static str {
    registry().piece_name(kind)
}

pub fn has_passive(kind: PieceType, ability: PassiveAbility) -> bool {
    registry().has_passive(kind, ability)
}

pub fn is_pawn(kind: PieceType) -> bool {
    registry().is_pawn(kind)
}

pub fn is_monster_only(kind: PieceType) -> bool {
    registry().is_monster_only(kind)
}

pub fn is_monopiece(kind: PieceType) -> bool {
    registry().is_monopiece(kind)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PieceFamily {
    Other,
    Knight,
    Bishop,
}

pub type NativeMovement = fn(&Board, Position) -> Result<Vec<DefaultAction>, MovementError>;

/// Board rules supplied by a living piece. Presence checks never multiply a side-wide rule.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PassiveAbility {
    IngredientAura,
    MealImmunity,
    BlessAlliesAtStart,
    EternalBanquet,
    SecondSideAction,
    AbsorbCapturedMovement,
    Initiative,
}

#[derive(Clone, Copy)]
pub struct FollowerJump {
    pub directions: &'static [(i32, i32)],
    pub max_distance: Option<i32>,
    pub passes_corpses: bool,
}

pub type DefeatReaction =
    fn(&mut crate::Battle, crate::Piece, Position) -> Result<(), crate::Error>;
/// Runs while a defeated piece still occupies its cell and can change layers in place.
pub type LayerDefeatReaction =
    fn(&mut crate::Battle, crate::Piece, Position) -> Result<(), crate::Error>;
pub type PieceTurnEndReaction =
    fn(&mut crate::Battle, crate::Piece, Position) -> Result<(), crate::Error>;
pub type MovementGoal = fn(crate::Piece, Position) -> Option<crate::ResultReason>;

pub type LayerId = u16;

#[derive(Clone, Copy)]
pub enum LayerMovement {
    Program(fn() -> String),
    Native(NativeMovement),
}

/// Optional overrides for a form of one piece kind. Layer zero exists by default.
pub struct PieceLayer {
    pub id: LayerId,
    pub image_key: Option<&'static str>,
    pub name: Option<&'static str>,
    pub description: Option<&'static str>,
    pub presentation: Option<PiecePresentation>,
    pub movement: Option<LayerMovement>,
    pub can_act: Option<bool>,
    /// HP and attack applied on entry. The definition's spawn stats take priority at setup.
    pub starting_stats: Option<(i32, i32)>,
    pub capture_condition: Option<CaptureCondition>,
    pub on_defeat: Option<LayerDefeatReaction>,
    /// Runs when the piece's side ends its turn.
    pub on_turn_end: Option<PieceTurnEndReaction>,
    /// An empty override removes the base definition's abilities for this form.
    pub active_abilities: Option<&'static [crate::ActiveAbilityDefinition]>,
    pub abilities: Option<&'static [crate::AbilityDefinition]>,
    pub passive_abilities: Option<&'static [PassiveAbility]>,
}

impl PieceLayer {
    pub const fn new(id: LayerId) -> Self {
        Self {
            id,
            image_key: None,
            name: None,
            description: None,
            presentation: None,
            movement: None,
            can_act: None,
            starting_stats: None,
            capture_condition: None,
            on_defeat: None,
            on_turn_end: None,
            active_abilities: None,
            abilities: None,
            passive_abilities: None,
        }
    }
}

#[derive(Clone, Copy)]
pub struct RolledMovement {
    pub faces: &'static [PieceType; 6],
    pub additional: Option<PieceType>,
}

pub struct PieceDefinition {
    /// Role flags are specific to the definition selected for this battle.
    pub pawn: bool,
    pub infantry: bool,
    pub monster_only: bool,
    pub can_act: bool,
    pub initial_layer: LayerId,
    pub layers: &'static [PieceLayer],
    pub capture_condition: CaptureCondition,
    /// Explicit HP and attack for pieces that do not start with ordinary combat stats.
    pub starting_stats: Option<(i32, i32)>,
    pub on_defeat: Option<DefeatReaction>,
    /// Runs when the piece's side ends its turn.
    pub on_turn_end: Option<PieceTurnEndReaction>,
    pub(crate) locks_royal_objective: bool,
    pub(crate) resolves_zero_health_immediately: bool,
    pub movement_goal: Option<MovementGoal>,
    pub rolled_movement: Option<RolledMovement>,
    pub passive_abilities: &'static [PassiveAbility],
    pub follower_jump: Option<FollowerJump>,
    pub(crate) starting_bonuses: crate::battle::KindPassive,
    pub(crate) boss: Option<fn() -> crate::BossState>,
    /// Overrides the encounter tier when this piece is the designated enemy royal.
    pub(crate) enemy_policy: Option<crate::ai::EnemyPolicy>,
    /// Supplies the action table when this piece is the designated enemy royal.
    pub(crate) enemy_intents: Option<crate::ai::IntentPolicy>,
    /// Optional royal policy for choosing among legal moves in an announced slot.
    pub(crate) preferred_enemy_move: Option<fn(&crate::Battle, &crate::BattleAction) -> bool>,
    pub active_abilities: &'static [crate::ActiveAbilityDefinition],
    pub abilities: &'static [crate::AbilityDefinition],
    /// Optional variant-specific class and game score, independent of royal status and AI value.
    pub combat_profile: Option<(crate::battle::PieceClass, i32)>,
    pub kind: PieceType,
    pub key: &'static str,
    pub name: &'static str,
    pub movement: fn() -> String,
    pub native_movement: Option<NativeMovement>,
    pub leaves_corpse_on_move: bool,
    /// Enables player-facing fog and the position-free enemy move command.
    pub conceals_position: bool,
    /// Eligible allied pieces can pass through this piece with their jump moves.
    pub allows_ally_jump_over: bool,
    pub value: i32,
    pub description: &'static str,
    pub presentation: PiecePresentation,
    pub promotions: &'static [PieceType],
    pub initial_double_step: bool,
    pub family: PieceFamily,
}
impl PieceDefinition {
    pub const fn new(
        kind: PieceType,
        key: &'static str,
        name: &'static str,
        movement: fn() -> String,
    ) -> Self {
        Self {
            pawn: false,
            infantry: false,
            monster_only: false,
            can_act: true,
            initial_layer: 0,
            layers: &[],
            capture_condition: CaptureCondition::Default,
            starting_stats: None,
            passive_abilities: &[],
            follower_jump: None,
            starting_bonuses: crate::battle::KindPassive::NONE,
            boss: None,
            enemy_policy: None,
            enemy_intents: None,
            preferred_enemy_move: None,
            on_defeat: None,
            on_turn_end: None,
            locks_royal_objective: false,
            resolves_zero_health_immediately: false,
            movement_goal: None,
            rolled_movement: None,
            active_abilities: &[],
            abilities: &[],
            kind,
            key,
            name,
            movement,
            native_movement: None,
            leaves_corpse_on_move: false,
            conceals_position: false,
            allows_ally_jump_over: false,
            combat_profile: None,
            value: 10,
            description: "",
            presentation: PiecePresentation::EMPTY,
            promotions: &[],
            initial_double_step: false,
            family: PieceFamily::Other,
        }
    }

    /// Includes private battle hooks and layer overrides, even on non-initial forms.
    pub fn has_special_rules(&self) -> bool {
        !self.active_abilities.is_empty()
            || !self.abilities.is_empty()
            || !self.passive_abilities.is_empty()
            // Reflection walls declare their passive in the catalog and act via movement scripts.
            || !self.presentation.passive_abilities.is_empty()
            || !self.layers.is_empty()
            || self.on_defeat.is_some()
            || self.on_turn_end.is_some()
            || self.boss.is_some()
            || self.leaves_corpse_on_move
            || self.conceals_position
            || self.rolled_movement.is_some()
            || self.starting_bonuses.ward
            || !matches!(self.capture_condition, CaptureCondition::Default)
            || self.movement_goal.is_some()
            || self.follower_jump.is_some()
            || self.allows_ally_jump_over
            || self.locks_royal_objective
            || self.resolves_zero_health_immediately
            || !self.can_act
            || self.starting_stats.is_some()
    }

    pub fn layer(&self, id: LayerId) -> Option<&PieceLayer> {
        self.layers.iter().find(|layer| layer.id == id)
    }

    /// Layer zero inherits the base definition if it has no explicit override.
    pub fn has_layer(&self, id: LayerId) -> bool {
        id == 0 || self.layer(id).is_some()
    }

    pub fn image_key(&self, id: LayerId) -> &'static str {
        self.layer(id)
            .and_then(|layer| layer.image_key)
            .unwrap_or(self.key)
    }

    pub fn display_name(&self, id: LayerId) -> &'static str {
        self.layer(id)
            .and_then(|layer| layer.name)
            .unwrap_or(self.name)
    }

    pub fn description(&self, id: LayerId) -> &'static str {
        self.layer(id)
            .and_then(|layer| layer.description)
            .unwrap_or(self.description)
    }

    pub fn presentation(&self, id: LayerId) -> PiecePresentation {
        self.layer(id)
            .and_then(|layer| layer.presentation)
            .unwrap_or(self.presentation)
    }

    pub fn presentation_view(&self, id: LayerId) -> PiecePresentationView {
        let base = self.presentation(id);
        let declared = self
            .abilities_on_layer(id)
            .iter()
            .filter_map(|ability| ability.presentation);
        let mut passive_abilities = Vec::new();
        for &listed in base.passive_abilities {
            if let Some(current) = declared.clone().find(|ability| ability.id == listed.id) {
                passive_abilities.push(current);
            } else if !self
                .abilities
                .iter()
                .filter_map(|ability| ability.presentation)
                .any(|ability| ability.id == listed.id)
            {
                passive_abilities.push(listed);
            }
        }
        for ability in declared {
            if !passive_abilities.iter().any(|listed| listed.id == ability.id) {
                passive_abilities.push(ability);
            }
        }
        PiecePresentationView { base, passive_abilities }
    }

    pub fn movement_source(&self, id: LayerId) -> Option<String> {
        match self.layer(id).and_then(|layer| layer.movement) {
            Some(LayerMovement::Native(_)) => None,
            Some(LayerMovement::Program(source)) => Some(source()),
            None => Some((self.movement)()),
        }
    }

    pub fn can_act_on_layer(&self, id: LayerId) -> bool {
        self.layer(id)
            .and_then(|layer| layer.can_act)
            .unwrap_or(self.can_act)
    }

    pub(crate) fn active_abilities_on_layer(
        &self,
        id: LayerId,
    ) -> &'static [crate::ActiveAbilityDefinition] {
        self.layer(id)
            .and_then(|layer| layer.active_abilities)
            .unwrap_or(self.active_abilities)
    }

    pub(crate) fn abilities_on_layer(&self, id: LayerId) -> &'static [crate::AbilityDefinition] {
        self.layer(id)
            .and_then(|layer| layer.abilities)
            .unwrap_or(self.abilities)
    }

    pub(crate) fn passive_abilities_on_layer(&self, id: LayerId) -> &'static [PassiveAbility] {
        self.layer(id)
            .and_then(|layer| layer.passive_abilities)
            .unwrap_or(self.passive_abilities)
    }

    pub(crate) fn initial_stats(&self) -> Option<(i32, i32)> {
        self.starting_stats
            .or_else(|| self.layer(self.initial_layer)?.starting_stats)
    }
}
