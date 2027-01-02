use super::PieceDefinition;
use crate::content::pieces::PiecePresentation;
use crate::PieceType;

use crate::{AbilityDefinition, AbilityEffect, AbilityTargeting};

pub const MASKED_DANCER: PieceType = 60;

pub const DEFINITION: PieceDefinition = PieceDefinition {
    presentation: PiecePresentation {
        movement_note: Some("나이트 행마에 더해 주변 8칸의 시체를 포획할 수 있습니다."),
        quick_movement: Some("나이트"),
        quick_special_from_description: true,
        passive_abilities: &[
            super::presentation::MEAL_IMMUNITY,
            super::presentation::MASKED_DANCER_MOVE_RIGHT,
        ],
        ..PiecePresentation::new("나이트 + 주변 8칸 시체 포획")
    },
    passive_abilities: &[super::PassiveAbility::MealImmunity],
    abilities: &[AbilityDefinition::corpse(
        "dancer_move_rights",
        AbilityTargeting::Actor,
        &[AbilityEffect::GrantFreeMoves(1)],
    ).with_presentation(super::presentation::MASKED_DANCER_MOVE_RIGHT)],
    value: 45,
    description: "나이트 행마와 주변 8칸 시체 포획. 시체 섭취의 부정적 효과를 받지 않고 포획 시 이번 턴 무료 이동 1회를 얻습니다.",
    family: super::PieceFamily::Knight,
    ..PieceDefinition::new(MASKED_DANCER, "masked_dancer", "가면의 무희", movement)
};

// Each piece keeps its complete movement script here. Coordinates are owner-relative.
fn movement() -> String {
    "take-move(1,2);\ntake-move(2,1);\ntake-move(2,-1);\ntake-move(1,-2);\ntake-move(-1,-2);\ntake-move(-2,-1);\ntake-move(-2,1);\ntake-move(-1,2);\npiece-on(corpse,1,0) take(1,0);\npiece-on(corpse,-1,0) take(-1,0);\npiece-on(corpse,0,-1) take(0,-1);\npiece-on(corpse,0,1) take(0,1);\npiece-on(corpse,1,1) take(1,1);\npiece-on(corpse,1,-1) take(1,-1);\npiece-on(corpse,-1,1) take(-1,1);\npiece-on(corpse,-1,-1) take(-1,-1)".into()
}
