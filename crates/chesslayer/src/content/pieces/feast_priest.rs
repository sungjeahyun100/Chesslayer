use super::PieceDefinition;
use crate::content::pieces::PiecePresentation;
use crate::PieceType;

use crate::{AbilityDefinition, AbilityEffect, AbilityTargeting};

pub const FEAST_PRIEST: PieceType = 56;

pub(super) const SHARE_MOVE_RIGHT: AbilityDefinition = AbilityDefinition::corpse(
    "priest_share_move_rights",
    AbilityTargeting::Ally {
        player_prompt: "사제: 이번 턴 무료 이동을 받을 아군 선택",
    },
    &[AbilityEffect::GrantFreeMoves(1)],
)
.with_presentation(super::presentation::FEAST_PRIEST_SHARE);

pub const DEFINITION: PieceDefinition = PieceDefinition {
    presentation: PiecePresentation {
        quick_special_from_description: true,
        passive_abilities: &[
            super::presentation::MEAL_IMMUNITY,
            super::presentation::FEAST_PRIEST_SHARE,
        ],
        ..PiecePresentation::new("비숍")
    },
    passive_abilities: &[super::PassiveAbility::MealImmunity],
    follower_jump: Some(super::intoxicated_priest::FOLLOWER_JUMP),
    abilities: &[SHARE_MOVE_RIGHT],
    value: 45,
    description:
        "도취의 사제 능력 계승. 시체 포획 시 직접 선택한 아군 하나에 이번 턴 무료 이동 1회를 부여합니다.",
    family: super::PieceFamily::Bishop,
    ..PieceDefinition::new(FEAST_PRIEST, "feast_priest", "향연의 사제", movement)
};

// Each piece keeps its complete movement script here. Coordinates are owner-relative.
fn movement() -> String {
    "take-move(1,1) repeat(1);\ntake-move(1,-1) repeat(1);\ntake-move(-1,1) repeat(1);\ntake-move(-1,-1) repeat(1)".into()
}
