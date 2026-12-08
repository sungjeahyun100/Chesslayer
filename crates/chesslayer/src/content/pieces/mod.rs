//! Piece definitions and per-battle catalogs shared by the game systems.
use crate::{Board, DefaultAction, PieceType, Position};
use chessembly::Error as MovementError;
mod catalog;
pub use catalog::PieceCatalog;

pub mod movement;

// The six base definitions can be reused with a mode's own upgrades and effects.
pub mod bishop;
pub mod king;
pub mod knight;
pub mod pawn;
pub mod queen;
pub mod rook;

// Compatibility for the original Avenger content API.
pub use crate::modes::avenger::content::pieces::*;

pub(crate) fn default_catalog() -> &'static PieceCatalog {
    &CATALOG
}

pub fn definition(kind: PieceType) -> Option<&'static PieceDefinition> {
    default_catalog().definition(kind)
}

pub(crate) fn battle_definitions() -> impl Iterator<Item = &'static PieceDefinition> {
    default_catalog().battle_definitions()
}

pub(crate) fn catalog() -> Vec<String> {
    default_catalog().catalog()
}

pub fn piece_name(kind: PieceType) -> &'static str {
    default_catalog().piece_name(kind)
}

pub fn has_passive(kind: PieceType, ability: PassiveAbility) -> bool {
    default_catalog().has_passive(kind, ability)
}

pub(crate) fn shot_profile(kind: PieceType) -> Option<crate::ShotProfile> {
    default_catalog().shot_profile(kind)
}

pub fn is_royal(kind: PieceType) -> bool {
    default_catalog().is_royal(kind)
}

pub fn is_pawn(kind: PieceType) -> bool {
    default_catalog().is_pawn(kind)
}

pub fn is_monster_only(kind: PieceType) -> bool {
    default_catalog().is_monster_only(kind)
}

pub fn is_monopiece(kind: PieceType) -> bool {
    default_catalog().is_monopiece(kind)
}

pub fn required_owned(target: PieceType) -> &'static [PieceType] {
    default_catalog().required_owned(target)
}

pub fn upgrade_lineage(kind: PieceType, upgrades: &[String]) -> Vec<PieceType> {
    default_catalog().upgrade_lineage(kind, upgrades)
}

pub fn owned_matches_kind(piece: &crate::PlayerPiece, kind: PieceType) -> bool {
    default_catalog().owned_matches_kind(piece, kind)
}

pub fn previous_upgrade(kind: PieceType) -> Option<PieceType> {
    default_catalog().previous_upgrade(kind)
}

pub fn is_infantry(kind: PieceType) -> bool {
    default_catalog().is_infantry(kind)
}

pub struct UpgradeDefinition {
    pub target: PieceType,
    pub key: &'static str,
    pub effect: &'static str,
    pub requirement: &'static str,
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
    SecondEnemyAction,
    AbsorbCapturedMovement,
}

#[derive(Clone, Copy)]
pub struct FollowerJump {
    pub directions: &'static [(i32, i32)],
    pub max_distance: Option<i32>,
    pub passes_corpses: bool,
}

pub type DefeatReaction =
    fn(&mut crate::Battle, crate::Piece, Position) -> Result<(), crate::Error>;
pub type MovementGoal = fn(crate::Piece, Position) -> Option<crate::ResultReason>;

#[derive(Clone, Copy)]
pub struct RolledMovement {
    pub faces: &'static [PieceType; 6],
    pub additional: Option<PieceType>,
}

pub struct PieceDefinition {
    /// Role flags are specific to the definition selected for this battle.
    pub royal: bool,
    pub pawn: bool,
    pub infantry_root: bool,
    pub monster_only: bool,
    pub can_act: bool,
    /// Explicit HP and attack for pieces that do not start with ordinary combat stats.
    pub starting_stats: Option<(i32, i32)>,
    pub on_defeat: Option<DefeatReaction>,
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
    pub upgrades: &'static [UpgradeDefinition],
    pub promotions: &'static [PieceType],
    /// Permanent-roster prerequisites for entering this upgrade.
    pub required_owned: &'static [PieceType],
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
            royal: false,
            pawn: false,
            infantry_root: false,
            monster_only: false,
            can_act: true,
            starting_stats: None,
            passive_abilities: &[],
            follower_jump: None,
            starting_bonuses: crate::battle::KindPassive::NONE,
            boss: None,
            enemy_policy: None,
            enemy_intents: None,
            on_defeat: None,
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
            upgrades: &[],
            promotions: &[],
            required_owned: &[],
            initial_double_step: false,
            family: PieceFamily::Other,
        }
    }
}
