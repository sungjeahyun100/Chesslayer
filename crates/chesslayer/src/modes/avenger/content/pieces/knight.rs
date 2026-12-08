use crate::content::pieces::knight as base;
use super::PieceDefinition;

pub use base::KNIGHT;

pub const DEFINITION: PieceDefinition = PieceDefinition {
    upgrades: &[
        super::UpgradeDefinition {
            target: super::TEMPEST_KNIGHT,
            key: "tempest",
            effect: super::tempest_knight::DEFINITION.description,
            requirement: "살아 있는 일반 나이트 · 쉼터 행동 1회 · 추가 비용 없음",
        },
        super::UpgradeDefinition {
            target: super::KNIGHTRIDER,
            key: "knightrider",
            effect: super::knightrider::DEFINITION.description,
            requirement: "살아 있는 일반 나이트 · 쉼터 행동 1회 · 추가 비용 없음",
        },
        super::UpgradeDefinition {
            target: super::DRONE,
            key: "drone",
            effect: super::drone::DEFINITION.description,
            requirement: "살아 있는 나이트 · 쉼터 행동 1회",
        },
        super::UpgradeDefinition {
            target: super::FRENZIED_DANCER,
            key: "frenzied_dancer",
            effect: super::frenzied_dancer::DEFINITION.description,
            requirement: "살아 있는 나이트 · 쉼터 행동 1회",
        },
        super::UpgradeDefinition {
            target: super::COMMANDO,
            key: "commando",
            effect: super::commando::DEFINITION.description,
            requirement: "살아 있는 나이트 · 쉼터 행동 1회",
        },
    ],
    ..base::DEFINITION
};
