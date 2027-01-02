use super::PieceDefinition;
use crate::content::pieces::PiecePresentation;
use crate::PieceType;

pub const LOCUST_HIGH_PRIEST: PieceType = 57;

pub const DEFINITION: PieceDefinition = PieceDefinition {
    presentation: PiecePresentation {
        quick_special_from_description: true,
        passive_abilities: &[
            super::presentation::MEAL_IMMUNITY,
            super::presentation::LOCUST_HIGH_PRIEST_SHARE,
        ],
        ..PiecePresentation::new("비숍")
    },
    passive_abilities: &[super::PassiveAbility::MealImmunity],
    follower_jump: Some(super::intoxicated_priest::FOLLOWER_JUMP),
    abilities: &[crate::AbilityDefinition {
        effects: &[crate::AbilityEffect::GrantFreeMoves(2)],
        presentation: Some(super::presentation::LOCUST_HIGH_PRIEST_SHARE),
        ..super::feast_priest::SHARE_MOVE_RIGHT
    }],
    value: 55,
    description: "향연의 사제 능력 계승. 시체 포획 시 선택한 아군에 이번 턴 무료 이동 2회를 부여합니다.",
    family: super::PieceFamily::Bishop,
    ..PieceDefinition::new(
        LOCUST_HIGH_PRIEST,
        "locust_high_priest",
        "황충의 대사제",
        movement,
    )
};

// Each piece keeps its complete movement script here. Coordinates are owner-relative.
fn movement() -> String {
    "take-move(1,1) repeat(1);\ntake-move(1,-1) repeat(1);\ntake-move(-1,1) repeat(1);\ntake-move(-1,-1) repeat(1)".into()
}
