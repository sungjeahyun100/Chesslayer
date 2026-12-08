use super::PieceDefinition;
use crate::content::pieces::PiecePresentation;
use crate::PieceType;

pub const FRENZIED_DANCER: PieceType = 59;

pub const DEFINITION: PieceDefinition = PieceDefinition {
    presentation: PiecePresentation {
        movement_note: Some("나이트 행마에 더해 직교 인접 칸의 시체를 포획할 수 있습니다."),
        quick_movement: Some("나이트"),
        quick_special_from_description: true,
        passive_abilities: &[
            super::presentation::MEAL_IMMUNITY,
        ],
        ..PiecePresentation::new("나이트 + 인접 시체 포획")
    },
    passive_abilities: &[super::PassiveAbility::MealImmunity],
    value: 35,
    description: "나이트 행마와 직교 인접 시체 포획. 시체 섭취의 부정적 효과를 받지 않습니다.",
    family: super::PieceFamily::Knight,
    ..PieceDefinition::new(FRENZIED_DANCER, "frenzied_dancer", "광란의 무희", movement)
};

// Each piece keeps its complete movement script here. Coordinates are owner-relative.
pub(super) fn movement() -> String {
    "take-move(1,2);\ntake-move(2,1);\ntake-move(2,-1);\ntake-move(1,-2);\ntake-move(-1,-2);\ntake-move(-2,-1);\ntake-move(-2,1);\ntake-move(-1,2);\npiece-on(corpse,1,0) take(1,0);\npiece-on(corpse,-1,0) take(-1,0);\npiece-on(corpse,0,-1) take(0,-1);\npiece-on(corpse,0,1) take(0,1)".into()
}
