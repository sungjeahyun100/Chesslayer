//! Gold and prices shared by expedition locations.
use super::Game;
use crate::content::pieces::{BISHOP, KING, KNIGHT, PAWN, QUEEN, ROOK};
use crate::map::NodeKind;
use crate::PieceType;

pub const STARTING_GOLD: u32 = 0;

const BATTLE_GOLD: &[(NodeKind, u32)] = &[
    (NodeKind::Combat, 14),
    (NodeKind::Elite, 50),
    (NodeKind::Boss, 100),
];
// The floor multiplier is expressed in halves.
const GOLD_SCALE: u64 = 2;
const GOLD_GROWTH_PER_FLOOR: u64 = 1;

const BASE_PIECE_PRICE: u32 = 30;
const PIECE_ADJUSTMENTS: &[(PieceType, i32)] = &[
    (PAWN, -10),
    (KNIGHT, 5),
    (BISHOP, 5),
    (ROOK, 7),
    (QUEEN, 10),
    (KING, 20),
];
const IRREGULAR_ADJUSTMENT: i32 = 10;
const UPGRADE_STEP_PRICE: u64 = 40;
const REVIVE_PERCENT: u32 = 35;
const INCINERATE_PERCENT: u32 = 40;
const REROLL_PRICE_PER_FLOOR: u32 = 10;
const REROLL_PRICE_INCREASE: u32 = 5;

pub(crate) const IMPERFECT_EVOLUTION: &str = "imperfect_evolution_stone";
pub(crate) const PERFECT_EVOLUTION: &str = "perfect_evolution_stone";
pub(crate) const IMPERFECT_EXTRACTION: &str = "imperfect_extraction_stone";
pub(crate) const PHILOSOPHERS: &str = "philosophers_stone";
pub(crate) const EXTRACTION: &str = "extraction_stone";

const ITEM_PRICES: &[(&str, u32)] = &[
    (IMPERFECT_EVOLUTION, 50),
    (PERFECT_EVOLUTION, 120),
    (IMPERFECT_EXTRACTION, 140),
    (PHILOSOPHERS, 220),
    (EXTRACTION, 250),
];

/// The base kind of a piece's mode-specific upgrade line and its current level.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PiecePricing {
    pub base_kind: PieceType,
    pub upgrade_level: u32,
}

impl Game {
    /// Resolve the base kind and depth from the mode's permanent upgrade tree.
    pub fn piece_pricing(&self, kind: PieceType) -> Option<PiecePricing> {
        self.battle.piece_definition(kind)?;
        let tree = self.mode_definition().upgrades();
        let mut base_kind = kind;
        let mut upgrade_level = 0;
        while let Some(previous) = tree.previous_permanent_upgrade(base_kind) {
            base_kind = previous;
            upgrade_level += 1;
        }
        Some(PiecePricing {
            base_kind,
            upgrade_level,
        })
    }
}

pub fn get_battle_gold(kind: NodeKind, floor: u32) -> u32 {
    let base = BATTLE_GOLD
        .iter()
        .find(|&&(tier, _)| tier == kind)
        .map_or(0, |&(_, price)| price);
    let multiplier = GOLD_SCALE + GOLD_GROWTH_PER_FLOOR * u64::from(floor.saturating_sub(1));
    (u64::from(base) * multiplier / GOLD_SCALE).min(u64::from(u32::MAX)) as u32
}

pub fn get_piece_price(piece: PiecePricing) -> u32 {
    let adjustment = PIECE_ADJUSTMENTS
        .iter()
        .find(|&&(kind, _)| kind == piece.base_kind)
        .map_or(IRREGULAR_ADJUSTMENT, |&(_, adjustment)| adjustment);
    let base = BASE_PIECE_PRICE.saturating_add_signed(adjustment);
    let level = u64::from(piece.upgrade_level);
    let sum_of_levels = level * (level + 1) / 2;
    let upgrade_price = UPGRADE_STEP_PRICE.saturating_mul(sum_of_levels);
    u64::from(base)
        .saturating_add(upgrade_price)
        .min(u64::from(u32::MAX)) as u32
}

pub fn get_item_price(id: &str) -> Option<u32> {
    ITEM_PRICES
        .iter()
        .find(|&&(item, _)| item == id)
        .map(|&(_, price)| price)
}

pub fn get_revive_cost(piece: PiecePricing) -> u32 {
    rounded_percent(get_piece_price(piece), REVIVE_PERCENT)
}

pub fn get_incinerate_refund(piece: PiecePricing) -> u32 {
    rounded_percent(get_piece_price(piece), INCINERATE_PERCENT)
}

pub fn get_shop_reroll_cost(floor: u32, rerolls: u32) -> u32 {
    floor
        .saturating_mul(REROLL_PRICE_PER_FLOOR)
        .saturating_add(rerolls.saturating_mul(REROLL_PRICE_INCREASE))
}

fn rounded_percent(price: u32, percent: u32) -> u32 {
    ((u64::from(price) * u64::from(percent) + 50) / 100) as u32
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::pieces::KILLER_QUEEN;

    #[test]
    fn piece_prices_and_costs_by_upgrade_level() {
        for (base_kind, prices, revives, refunds) in [
            (PAWN, [20, 60, 140, 260], [7, 21, 49, 91], [8, 24, 56, 104]),
            (
                KNIGHT,
                [35, 75, 155, 275],
                [12, 26, 54, 96],
                [14, 30, 62, 110],
            ),
            (
                BISHOP,
                [35, 75, 155, 275],
                [12, 26, 54, 96],
                [14, 30, 62, 110],
            ),
            (
                ROOK,
                [37, 77, 157, 277],
                [13, 27, 55, 97],
                [15, 31, 63, 111],
            ),
            (
                QUEEN,
                [40, 80, 160, 280],
                [14, 28, 56, 98],
                [16, 32, 64, 112],
            ),
            (
                KILLER_QUEEN,
                [40, 80, 160, 280],
                [14, 28, 56, 98],
                [16, 32, 64, 112],
            ),
            (
                KING,
                [50, 90, 170, 290],
                [18, 32, 60, 102],
                [20, 36, 68, 116],
            ),
        ] {
            for (index, ((price, revive), refund)) in
                prices.into_iter().zip(revives).zip(refunds).enumerate()
            {
                let piece = PiecePricing {
                    base_kind,
                    upgrade_level: index as u32,
                };
                assert_eq!(
                    (
                        get_piece_price(piece),
                        get_revive_cost(piece),
                        get_incinerate_refund(piece)
                    ),
                    (price, revive, refund),
                    "kind {base_kind}, level {index}"
                );
            }
        }
    }
}
