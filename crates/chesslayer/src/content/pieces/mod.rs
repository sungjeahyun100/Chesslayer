//! Stable piece IDs and definitions for the standard catalog and campaign monsters.

pub(crate) fn expansion_upgrade_allowed(target: crate::PieceType, legacy_expansion: bool) -> bool {
    !legacy_expansion || !matches!(target, TYPHOON_PAWN | ELASTIC_BODY)
}

mod amazon;
mod bishop;
mod bouncing_bishop;
mod bouncing_knightrider;
mod bouncing_pawn;
mod bouncing_queen;
mod bouncing_rook;
mod bouncing_tempest_bishop;
mod bouncing_tempest_queen;
mod bouncing_tempest_rook;
mod cardinal;
mod centaur;
pub(crate) mod divine_egg;
mod double_king;
mod elastic_body;
mod emperor;
mod monopiece;
mod gambler;
mod hill_king;
mod hook;
mod jockey;
pub(crate) mod killer_queen;
mod king;
mod knight;
mod knightrider;
mod lobster;
pub mod movement;
mod movement_god;
pub(crate) mod nova_phoenix;
mod pawn;
mod queen;
mod racing_king;
mod rook;
mod royal_knight;
mod tempest_bishop;
mod tempest_king;
mod tempest_knight;
mod tempest_pawn;
mod tempest_queen;
mod tempest_rook;
mod tengu;
mod triple_king;
mod typhoon_bishop;
mod typhoon_king;
mod typhoon_knight;
mod typhoon_pawn;
mod typhoon_queen;
mod typhoon_rook;
mod unicorn;

mod axe_infantry;
pub use axe_infantry::AXE_INFANTRY;
mod spear_infantry;
pub use spear_infantry::SPEAR_INFANTRY;
mod sword_infantry;
pub use sword_infantry::SWORD_INFANTRY;
mod halberd_infantry;
pub use halberd_infantry::HALBERD_INFANTRY;
mod pistol_infantry;
pub use pistol_infantry::PISTOL_INFANTRY;
mod vanguard_officer;
pub use vanguard_officer::VANGUARD_OFFICER;
mod mounted_officer;
pub use mounted_officer::MOUNTED_OFFICER;
mod vanguard_commander;
pub use vanguard_commander::VANGUARD_COMMANDER;
mod mounted_commander;
pub use mounted_commander::MOUNTED_COMMANDER;
mod smiling_king;
pub use smiling_king::SMILING_KING;
mod toast_lord;
pub use toast_lord::TOAST_LORD;
mod ecstatic_lord;
pub use ecstatic_lord::ECSTATIC_LORD;
mod masked_lady;
pub use masked_lady::MASKED_LADY;
mod red_lady;
pub use red_lady::RED_LADY;
mod banquet_lady;
pub use banquet_lady::BANQUET_LADY;
mod inviting_lady;
pub use inviting_lady::INVITING_LADY;
mod butcher_cart;
pub use butcher_cart::BUTCHER_CART;
mod funeral_cart;
pub use funeral_cart::FUNERAL_CART;
mod slaughter_cart;
pub use slaughter_cart::SLAUGHTER_CART;
mod feast_cart;
pub use feast_cart::FEAST_CART;
mod intoxicated_priest;
pub use intoxicated_priest::INTOXICATED_PRIEST;
mod feast_priest;
pub use feast_priest::FEAST_PRIEST;
mod locust_high_priest;
pub use locust_high_priest::LOCUST_HIGH_PRIEST;
mod hunger_priest;
pub use hunger_priest::HUNGER_PRIEST;
mod frenzied_dancer;
pub use frenzied_dancer::FRENZIED_DANCER;
mod masked_dancer;
pub use masked_dancer::MASKED_DANCER;
mod ecstatic_dancer;
pub use ecstatic_dancer::ECSTATIC_DANCER;
mod tempting_dancer;
pub use tempting_dancer::TEMPTING_DANCER;
mod procession_follower;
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
mod rifleman;
pub use rifleman::RIFLEMAN;
mod mortar;
pub use mortar::MORTAR;
mod drone;
pub use drone::{C4_DRONE, DRONE, GRENADE_LAUNCHER_DRONE, MACHINE_GUN_DRONE, TACTICAL_NUKE_DRONE};
mod tank;
pub use tank::{AP_TANK, DOUBLE_BARREL, FRAGMENT_TANK, HE_TANK, TANK};
mod commando;
pub use commando::COMMANDO;
mod elite_commando;
pub use elite_commando::ELITE_COMMANDO;
mod scout;
pub use scout::SCOUT;
mod phantom_scout;
pub use phantom_scout::PHANTOM_SCOUT;
mod sniper;
pub use sniper::SNIPER;
mod marksman;
pub use marksman::MARKSMAN;
mod special_commander;
pub use special_commander::SPECIAL_COMMANDER;
mod shadow_commander;
pub use shadow_commander::SHADOW_COMMANDER;
pub(crate) mod tribal_dictator;
pub use tribal_dictator::TRIBAL_DICTATOR;

use crate::{Board, DefaultAction, PieceType, Position};
use chessembly::Error as MovementError;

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
pub use centaur::CENTAUR;
pub use divine_egg::DIVINE_EGG;
pub use double_king::DOUBLE_KING;
pub use elastic_body::ELASTIC_BODY;
pub use emperor::EMPEROR;
pub use monopiece::{
    DIMENSIONAL_GUERRILLA, PREGNANT_GHOST, STEALTH_BISHOP, TELEPORTER, THE_HAND, THE_WORLD,
    TYPHOON, VAMPIRE,
};
pub use gambler::GAMBLER;
pub use hill_king::HILL_KING;
pub use hook::HOOK;
pub use jockey::JOCKEY;
pub use killer_queen::KILLER_QUEEN;
pub use king::KING;
pub use knight::KNIGHT;
pub use knightrider::KNIGHTRIDER;
pub use lobster::LOBSTER;
pub use movement_god::MOVEMENT_GOD;
pub use nova_phoenix::NOVA_PHOENIX;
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

pub(crate) fn has_boss_rules(kind: PieceType) -> bool {
    definition(kind).is_some_and(|p| p.boss.is_some())
}

pub fn has_passive(kind: PieceType, ability: PassiveAbility) -> bool {
    definition(kind).is_some_and(|piece| piece.passive_abilities.contains(&ability))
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
/// The exact upgrade path recorded on a permanent player piece, newest first.
/// Invalid legacy paths stop at the last verifiable edge.
pub fn upgrade_lineage(kind: PieceType, upgrades: &[String]) -> Vec<PieceType> {
    let mut lineage = vec![kind];
    let mut current = kind;
    for key in upgrades.iter().rev() {
        let Some(parent) = ALL.iter().find(|definition| {
            definition.upgrades.iter().any(|edge| {
                edge.target == current
                    && (edge.key == key || self::definition(current).is_some_and(|d| d.key == key))
            })
        }) else {
            break;
        };
        current = parent.kind;
        lineage.push(current);
    }
    lineage
}

pub fn owned_matches_kind(piece: &crate::battle::PlayerPiece, kind: PieceType) -> bool {
    upgrade_lineage(piece.kind, &piece.upgrades).contains(&kind)
}
/// Pieces outside the player roster stay available to encounters and the compendium.
pub fn is_monster_only(kind: PieceType) -> bool {
    is_monopiece(kind) || matches!(
        kind,
        VANGUARD_COMMANDER
            | MOUNTED_COMMANDER
            | VANGUARD_OFFICER
            | MOUNTED_OFFICER
            | SCOUT
            | PHANTOM_SCOUT
            | WAREHOUSE
            | AMAZON
            | EMPEROR
            | CENTAUR
            | LOBSTER
            | TRIBAL_DICTATOR
            | CORPSE
    )
}
impl PieceDefinition {
    pub const fn new(
        kind: PieceType,
        key: &'static str,
        name: &'static str,
        movement: fn() -> String,
    ) -> Self {
        Self {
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
    centaur::DEFINITION,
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
];

/// Permanent-roster prerequisites. The source piece still has to be alive at rest.
pub fn required_owned(target: PieceType) -> &'static [PieceType] {
    definition(target).map_or(&[], |piece| piece.required_owned)
}

pub(crate) fn shot_profile(kind: PieceType) -> Option<crate::ShotProfile> {
    definition(kind)?.active_abilities.iter().find_map(crate::ActiveAbilityDefinition::shot_profile)
}

// Monopiece enemies can fight in encounters and have no permanent roster upgrades.
pub const MONOPIECE: &[PieceDefinition] = &[
    killer_queen::DEFINITION,
    nova_phoenix::DEFINITION,
    divine_egg::DEFINITION,
    monopiece::TELEPORTER_DEFINITION,
    monopiece::PREGNANT_GHOST_DEFINITION,
    monopiece::VAMPIRE_DEFINITION,
    monopiece::STEALTH_BISHOP_DEFINITION,
    monopiece::TYPHOON_DEFINITION,
    monopiece::DIMENSIONAL_GUERRILLA_DEFINITION,
    monopiece::THE_WORLD_DEFINITION,
    monopiece::THE_HAND_DEFINITION,
];

pub(crate) fn battle_definitions() -> impl Iterator<Item = &'static PieceDefinition> {
    ALL.iter().chain(MONOPIECE)
}

pub fn is_monopiece(kind: PieceType) -> bool {
    MONOPIECE.iter().any(|piece| piece.kind == kind)
}

// Combat and AI inspect living pieces' rules at every checkpoint. Keep registration
// order in ALL, and address the same definitions by their stable numeric IDs on the hot path.
static BY_KIND: std::sync::LazyLock<Vec<Option<&'static PieceDefinition>>> =
    std::sync::LazyLock::new(|| {
        let max = battle_definitions()
            .map(|piece| piece.kind)
            .max()
            .unwrap_or(0);
        let mut by_kind = vec![None; usize::from(max) + 1];
        for definition in battle_definitions() {
            by_kind[usize::from(definition.kind)] = Some(definition);
        }
        by_kind
    });

pub fn definition(kind: PieceType) -> Option<&'static PieceDefinition> {
    BY_KIND.get(usize::from(kind)).copied().flatten()
}

/// Board and Chesssembly index catalog names by numeric kind; zero is reserved.
pub(crate) fn catalog() -> Vec<String> {
    BY_KIND
        .iter()
        .map(|entry| entry.map_or("", |piece| piece.key).into())
        .collect()
}

pub fn piece_name(kind: PieceType) -> &'static str {
    definition(kind).map_or("기물", |d| d.name)
}

/// Royal kinds used by playable rosters; artillery tracks warehouses separately.
pub fn is_royal(kind: PieceType) -> bool {
    matches!(
        kind,
        KING | TEMPEST_KING
            | RACING_KING
            | GAMBLER
            | JOCKEY
            | HILL_KING
            | ROYAL_KNIGHT
            | DOUBLE_KING
            | TRIPLE_KING
            | TYPHOON_KING
            | VANGUARD_COMMANDER
            | MOUNTED_COMMANDER
            | SMILING_KING
            | TOAST_LORD
            | ECSTATIC_LORD
            | ETERNAL_GUEST
            | TRIBAL_DICTATOR
    )
}

pub fn is_pawn(kind: PieceType) -> bool {
    matches!(
        kind,
        PAWN | TEMPEST_PAWN
            | TYPHOON_PAWN
            | BOUNCING_PAWN
            | ELASTIC_BODY
            | PROCESSION_FOLLOWER
            | HUNGRY_FOLLOWER
            | GLUTTON_FOLLOWER
            | INVITING_FOLLOWER
    )
}

/// One permanent step down for shared weakening; branches return to their parent.
pub fn previous_upgrade(kind: PieceType) -> Option<PieceType> {
    ALL.iter()
        .find(|definition| {
            definition.kind != kind
                && definition
                    .upgrades
                    .iter()
                    .any(|upgrade| upgrade.target == kind)
        })
        .map(|definition| definition.kind)
}

pub fn is_infantry(kind: PieceType) -> bool {
    let mut current = kind;
    loop {
        if matches!(current, AXE_INFANTRY | RIFLEMAN) {
            return true;
        }
        let Some(parent) = previous_upgrade(current) else {
            break;
        };
        current = parent;
    }
    false
}
