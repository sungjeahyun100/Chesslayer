//! Costs and placement constraints for procedurally generated enemy formations.

use super::{
    definition, registry, PieceDefinition, BARRIER, CORPSE, DIMENSIONAL_GUERRILLA, DOUBLE_BARREL,
    DOUBLE_KING, GAMBLER, GUARDSMAN, HILL_KING, JOCKEY, KILLER_QUEEN, KNIGHTRIDER, MONSTER, MORTAR,
    MOUNTED_COMMANDER, NOVA_PHOENIX, PHANTOM_SCOUT, PREGNANT_GHOST, RACING_KING, ROYAL_KNIGHT,
    SLIME, STEALTH_BISHOP, TELEPORTER, TEMPEST_KING, THE_HAND, THE_WORLD, TRIBAL_DICTATOR,
    TRIPLE_KING, TYPHOON_KING, UNICORN, VAMPIRE, WAREHOUSE,
};
use crate::PieceType;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SpawnMetadata {
    pub spawn_cost: u16,
    pub back_rank_only: bool,
    pub max_duplicates: Option<u8>,
}

/// Returns `None` for pieces outside the random spawn pool.
pub fn metadata(kind: PieceType) -> Option<SpawnMetadata> {
    for_definition(definition(kind)?)
}

/// The catalog order gives the generator a stable candidate order across runs.
pub fn pool() -> impl Iterator<Item = (PieceType, SpawnMetadata)> {
    registry()
        .battle_definitions()
        .filter_map(|piece| for_definition(piece).map(|metadata| (piece.kind, metadata)))
}

fn for_definition(piece: &PieceDefinition) -> Option<SpawnMetadata> {
    let kind = piece.kind;
    if matches!(kind, CORPSE | BARRIER | WAREHOUSE | TRIBAL_DICTATOR)
        || !piece.can_act_on_layer(piece.initial_layer)
        || piece.boss.is_some()
    {
        return None;
    }

    let spawn_cost = match kind {
        GUARDSMAN | GAMBLER => 45,
        RACING_KING => 50,
        ROYAL_KNIGHT | TEMPEST_KING => 55,
        STEALTH_BISHOP => 60,
        TELEPORTER | DOUBLE_KING | HILL_KING => 65,
        PREGNANT_GHOST | TYPHOON_KING => 75,
        VAMPIRE | JOCKEY => 80,
        TRIPLE_KING => 85,
        MONSTER => 90,
        SLIME => 100,
        KILLER_QUEEN => 110,
        DIMENSIONAL_GUERRILLA => 115,
        THE_HAND => 125,
        THE_WORLD => 140,
        NOVA_PHOENIX => 150,
        _ => u16::try_from(piece.value).ok()?,
    };
    let back_rank_only = matches!(
        kind,
        RACING_KING
            | HILL_KING
            | JOCKEY
            | UNICORN
            | KNIGHTRIDER
            | MOUNTED_COMMANDER
            | PHANTOM_SCOUT
            | VAMPIRE
            | MONSTER
            | SLIME
            | DIMENSIONAL_GUERRILLA
            | MORTAR
            | DOUBLE_BARREL
    );
    // Movement goals end the battle immediately. Space Expansion uses the shared subspace.
    let unique = piece.movement_goal.is_some()
        || matches!(
            kind,
            TEMPEST_KING | TYPHOON_KING | THE_WORLD | NOVA_PHOENIX | DIMENSIONAL_GUERRILLA
        );
    Some(SpawnMetadata {
        spawn_cost,
        back_rank_only,
        max_duplicates: unique.then_some(1),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::pieces::{BISHOP, KNIGHT, PAWN, QUEEN, ROOK};

    #[test]
    fn procedural_costs_override_ai_values_for_the_named_kinds() {
        for (kind, expected) in [
            (GUARDSMAN, 45),
            (STEALTH_BISHOP, 60),
            (TELEPORTER, 65),
            (PREGNANT_GHOST, 75),
            (VAMPIRE, 80),
            (MONSTER, 90),
            (SLIME, 100),
            (KILLER_QUEEN, 110),
            (DIMENSIONAL_GUERRILLA, 115),
            (THE_HAND, 125),
            (THE_WORLD, 140),
            (NOVA_PHOENIX, 150),
            (GAMBLER, 45),
            (RACING_KING, 50),
            (ROYAL_KNIGHT, 55),
            (TEMPEST_KING, 55),
            (DOUBLE_KING, 65),
            (HILL_KING, 65),
            (TYPHOON_KING, 75),
            (JOCKEY, 80),
            (TRIPLE_KING, 85),
        ] {
            let piece = definition(kind).unwrap();
            assert_eq!(
                metadata(kind).unwrap().spawn_cost,
                expected,
                "{}",
                piece.key
            );
        }
        for kind in [PAWN, KNIGHT, BISHOP, ROOK, QUEEN] {
            assert_eq!(
                i32::from(metadata(kind).unwrap().spawn_cost),
                definition(kind).unwrap().value
            );
        }
    }

    #[test]
    fn pool_applies_placement_limits_and_exclusions() {
        let pool: Vec<_> = pool().collect();
        for kind in [CORPSE, BARRIER, WAREHOUSE, TRIBAL_DICTATOR] {
            assert_eq!(metadata(kind), None);
            assert!(pool.iter().all(|(candidate, _)| *candidate != kind));
        }
        for kind in [
            RACING_KING,
            HILL_KING,
            JOCKEY,
            UNICORN,
            KNIGHTRIDER,
            MOUNTED_COMMANDER,
            PHANTOM_SCOUT,
            VAMPIRE,
            MONSTER,
            SLIME,
            DIMENSIONAL_GUERRILLA,
            MORTAR,
            DOUBLE_BARREL,
        ] {
            assert!(metadata(kind).unwrap().back_rank_only);
        }
        for kind in [TEMPEST_KING, TYPHOON_KING, THE_WORLD, NOVA_PHOENIX] {
            let entry = metadata(kind).unwrap();
            assert_eq!(entry.max_duplicates, Some(1));
            assert!(pool.contains(&(kind, entry)));
        }
    }
}
