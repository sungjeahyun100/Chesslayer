//! Authored movement mana costs for expedition play.
use crate::battle::{BattleRules, ManaPolicy, ManaRecovery, PlayerMovement};
use crate::content::pieces::*;
use crate::PieceType;
use std::collections::BTreeMap;
use std::sync::LazyLock;

pub const TURN_MANA: u32 = 4;

const COSTS: &[(PieceType, u32)] = &[
    (PAWN, 1),
    (KNIGHT, 2),
    (BISHOP, 2),
    (ROOK, 3),
    (QUEEN, 3),
    (KING, 3),
    (RACING_KING, 3),
    (GAMBLER, 3),
    (JOCKEY, 3),
    (HILL_KING, 3),
    (ROYAL_KNIGHT, 3),
    (DOUBLE_KING, 3),
    (TRIPLE_KING, 3),
    (TYPHOON_KING, 3),
    (AMAZON, 3),
    (TEMPEST_PAWN, 1),
    (TEMPEST_ROOK, 3),
    (TEMPEST_BISHOP, 2),
    (TEMPEST_KNIGHT, 2),
    (TEMPEST_QUEEN, 3),
    (BOUNCING_PAWN, 1),
    (BOUNCING_ROOK, 3),
    (BOUNCING_BISHOP, 2),
    (BOUNCING_QUEEN, 3),
    (HOOK, 3),
    (KNIGHTRIDER, 2),
    (UNICORN, 3),
    (BOUNCING_KNIGHTRIDER, 2),
    (TENGU, 2),
    (CARDINAL, 3),
    (MOVEMENT_GOD, 3),
    (BOUNCING_TEMPEST_QUEEN, 3),
    (BOUNCING_TEMPEST_ROOK, 3),
    (BOUNCING_TEMPEST_BISHOP, 2),
    (TYPHOON_QUEEN, 3),
    (TYPHOON_ROOK, 3),
    (TYPHOON_BISHOP, 2),
    (TYPHOON_KNIGHT, 2),
    (EMPEROR, 3),
    (CENTAUR, 3),
    (LOBSTER, 2),
    (TEMPEST_KING, 3),
    (AXE_INFANTRY, 2),
    (SPEAR_INFANTRY, 2),
    (SWORD_INFANTRY, 3),
    (HALBERD_INFANTRY, 3),
    (PISTOL_INFANTRY, 3),
    (VANGUARD_OFFICER, 3),
    (MOUNTED_OFFICER, 3),
    (VANGUARD_COMMANDER, 3),
    (MOUNTED_COMMANDER, 3),
    (SMILING_KING, 3),
    (TOAST_LORD, 3),
    (ECSTATIC_LORD, 3),
    (MASKED_LADY, 3),
    (RED_LADY, 3),
    (BANQUET_LADY, 3),
    (INVITING_LADY, 3),
    (BUTCHER_CART, 3),
    (FUNERAL_CART, 3),
    (SLAUGHTER_CART, 3),
    (FEAST_CART, 3),
    (INTOXICATED_PRIEST, 2),
    (FEAST_PRIEST, 3),
    (LOCUST_HIGH_PRIEST, 3),
    (HUNGER_PRIEST, 3),
    (FRENZIED_DANCER, 2),
    (MASKED_DANCER, 3),
    (ECSTATIC_DANCER, 3),
    (TEMPTING_DANCER, 3),
    (PROCESSION_FOLLOWER, 1),
    (HUNGRY_FOLLOWER, 2),
    (GLUTTON_FOLLOWER, 2),
    (INVITING_FOLLOWER, 2),
    (CORPSE, 1),
    (ETERNAL_GUEST, 3),
    (WAREHOUSE, 3),
    (RIFLEMAN, 2),
    (MORTAR, 3),
    (DRONE, 3),
    (C4_DRONE, 3),
    (MACHINE_GUN_DRONE, 3),
    (TACTICAL_NUKE_DRONE, 3),
    (GRENADE_LAUNCHER_DRONE, 3),
    (TANK, 3),
    (HE_TANK, 3),
    (AP_TANK, 3),
    (DOUBLE_BARREL, 3),
    (FRAGMENT_TANK, 3),
    (COMMANDO, 3),
    (ELITE_COMMANDO, 3),
    (SCOUT, 3),
    (PHANTOM_SCOUT, 3),
    (SNIPER, 3),
    (MARKSMAN, 3),
    (SPECIAL_COMMANDER, 3),
    (SHADOW_COMMANDER, 3),
    (TRIBAL_DICTATOR, 3),
    (TYPHOON_PAWN, 1),
    (ELASTIC_BODY, 1),
    // Monopiece encounter definitions.
    (KILLER_QUEEN, 3),
    (NOVA_PHOENIX, 3),
    (DIVINE_EGG, 3),
    (TELEPORTER, 3),
    (PREGNANT_GHOST, 3),
    (VAMPIRE, 3),
    (STEALTH_BISHOP, 3),
    (TYPHOON, 3),
    (DIMENSIONAL_GUERRILLA, 3),
    (THE_WORLD, 3),
    (THE_HAND, 3),
    (PRIME_MINISTER, 3),
    (GUARDSMAN, 3),
    (BARRIER, 3),
    (SLIME, 3),
    (MONSTER, 3),
];

static COST_BY_KIND: LazyLock<BTreeMap<PieceType, u32>> = LazyLock::new(|| {
    let catalog = registry();
    let mut costs = BTreeMap::new();
    for &(kind, cost) in COSTS {
        assert!(
            catalog.definition(kind).is_some(),
            "unknown movement cost kind {kind}"
        );
        assert!(
            costs.insert(kind, cost).is_none(),
            "duplicate movement cost for kind {kind}"
        );
    }
    for piece in catalog.battle_definitions() {
        assert!(
            costs.contains_key(&piece.kind),
            "missing movement cost for {}",
            piece.key
        );
    }
    costs
});

pub fn cost(kind: PieceType) -> u32 {
    *COST_BY_KIND
        .get(&kind)
        .unwrap_or_else(|| panic!("missing movement cost for kind {kind}"))
}

pub fn expedition_rules() -> BattleRules {
    BattleRules {
        player_movement: PlayerMovement::ManaByKind(cost),
        mana: Some(ManaPolicy {
            initial: TURN_MANA,
            turn_start: ManaRecovery::Reset(TURN_MANA),
        }),
        ability_mana_cost: None,
    }
}
