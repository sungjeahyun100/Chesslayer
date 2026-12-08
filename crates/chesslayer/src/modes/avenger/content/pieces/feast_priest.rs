use super::PieceDefinition;
use crate::PieceType;

use crate::{AbilityDefinition, AbilityEffect, AbilityTargeting};

pub const FEAST_PRIEST: PieceType = 56;

pub(super) const SHARE_MOVE_RIGHT: AbilityDefinition = AbilityDefinition::corpse(
    "priest_share_move_rights",
    AbilityTargeting::Ally {
        player_prompt: "사제: 행마권을 받을 아군 선택",
    },
    &[AbilityEffect::GrantMoveRights(1)],
);

pub const DEFINITION: PieceDefinition = PieceDefinition {
    passive_abilities: &[super::PassiveAbility::MealImmunity],
    follower_jump: Some(super::intoxicated_priest::FOLLOWER_JUMP),
    abilities: &[SHARE_MOVE_RIGHT],
    value: 45,
    description:
        "도취의 사제 능력 계승. 시체 포획 시 직접 선택한 아군 하나에 행마권 1을 부여합니다.",
    upgrades: &[
        super::UpgradeDefinition {
            target: super::LOCUST_HIGH_PRIEST,
            key: "locust_high_priest",
            effect: "황충의 대사제(으)로 영구 강화합니다.",
            requirement: "살아 있는 기물 · 쉼터 행동 1회",
        },
        super::UpgradeDefinition {
            target: super::HUNGER_PRIEST,
            key: "hunger_priest",
            effect: "허기의 사제(으)로 영구 강화합니다.",
            requirement: "살아 있는 기물 · 쉼터 행동 1회",
        },
    ],
    family: super::PieceFamily::Bishop,
    ..PieceDefinition::new(FEAST_PRIEST, "feast_priest", "향연의 사제", movement)
};

// Each piece keeps its complete movement script here. Coordinates are owner-relative.
fn movement() -> String {
    "take-move(1,1) repeat(1);\ntake-move(1,-1) repeat(1);\ntake-move(-1,1) repeat(1);\ntake-move(-1,-1) repeat(1)".into()
}
