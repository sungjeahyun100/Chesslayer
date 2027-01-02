use super::PieceDefinition;
use crate::content::pieces::PiecePresentation;
use crate::PieceType;

use crate::{AbilityDefinition, AbilityEffect, AbilityTargeting};

pub const INTOXICATED_PRIEST: PieceType = 55;

pub(super) const FOLLOWER_JUMP: super::FollowerJump = super::FollowerJump {
    directions: super::movement::DIAGONAL,
    max_distance: None,
    passes_corpses: false,
};

pub const DEFINITION: PieceDefinition = PieceDefinition {
    presentation: PiecePresentation {
        quick_special_from_description: true,
        passive_abilities: &[
            super::presentation::MEAL_IMMUNITY,
            super::presentation::INTOXICATED_PRIEST_SHARE,
        ],
        ..PiecePresentation::new("비숍")
    },
    passive_abilities: &[super::PassiveAbility::MealImmunity],
    follower_jump: Some(FOLLOWER_JUMP),
    abilities: &[AbilityDefinition::corpse(
        "priest_random_move_right",
        AbilityTargeting::RandomAlly,
        &[AbilityEffect::GrantFreeMoves(1)],
    ).with_presentation(super::presentation::INTOXICATED_PRIEST_SHARE)],
    value: 35,
    description: "비숍 행마. 시체 섭취의 부정적 효과를 받지 않고 시체 포획 시 무작위 아군 하나에 이번 턴 무료 이동 1회를 부여합니다.",
    family: super::PieceFamily::Bishop,
    ..PieceDefinition::new(
        INTOXICATED_PRIEST,
        "intoxicated_priest",
        "도취의 사제",
        movement,
    )
};

// Each piece keeps its complete movement script here. Coordinates are owner-relative.
fn movement() -> String {
    "take-move(1,1) repeat(1);\ntake-move(1,-1) repeat(1);\ntake-move(-1,1) repeat(1);\ntake-move(-1,-1) repeat(1)".into()
}
