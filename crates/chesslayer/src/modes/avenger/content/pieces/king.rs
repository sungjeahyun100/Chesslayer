use crate::content::pieces::king as base;
use super::{PieceDefinition, UpgradeDefinition};

pub use base::KING;

pub const DEFINITION: PieceDefinition = PieceDefinition {
    upgrades: &[
        UpgradeDefinition {
            target: super::RACING_KING,
            key: "racing_king",
            effect: super::racing_king::DEFINITION.description,
            requirement: "살아 있는 킹 · 쉼터 행동 1회",
        },
        UpgradeDefinition {
            target: super::ROYAL_KNIGHT,
            key: "royal_knight",
            effect: super::royal_knight::DEFINITION.description,
            requirement: "살아 있는 킹 · 쉼터 행동 1회",
        },
        UpgradeDefinition {
            target: super::SMILING_KING,
            key: "smiling_king",
            effect: super::smiling_king::DEFINITION.description,
            requirement: "살아 있는 킹 · 쉼터 행동 1회",
        },
    ],
    ..base::DEFINITION
};
