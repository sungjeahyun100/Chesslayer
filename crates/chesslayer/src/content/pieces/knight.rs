use super::{movement, PieceDefinition};
use crate::PieceType;

pub const KNIGHT: PieceType = 2;

pub const DEFINITION: PieceDefinition = PieceDefinition {
    combat_profile: Some((crate::PieceClass::Minor, 3)),
    family: super::PieceFamily::Knight,
    value: 30,
    description:
        "가로 두 칸·세로 한 칸 또는 가로 한 칸·세로 두 칸을 뜁니다. 중간 기물을 뛰어넘습니다.",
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
    ..PieceDefinition::new(KNIGHT, "knight", "나이트", movement)
};

fn movement() -> String {
    movement::steps(movement::KNIGHT)
}
