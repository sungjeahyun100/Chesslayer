use super::PieceDefinition;
use crate::content::pieces::PiecePresentation;
use crate::PieceType;

use crate::content::statuses::StatusId;
use crate::{AbilityDefinition, AbilityEffect, AbilityTargeting};

pub const HUNGER_PRIEST: PieceType = 58;

pub const DEFINITION: PieceDefinition = PieceDefinition {
    presentation: PiecePresentation {
        quick_special_from_description: true,
        passive_abilities: &[
            super::presentation::MEAL_IMMUNITY,
            super::presentation::FEAST_PRIEST_SHARE,
            super::presentation::HUNGER_PRIEST_WEAKEN,
        ],
        ..PiecePresentation::new("비숍")
    },
    passive_abilities: &[super::PassiveAbility::MealImmunity],
    follower_jump: Some(super::intoxicated_priest::FOLLOWER_JUMP),
    abilities: &[
        super::feast_priest::SHARE_MOVE_RIGHT,
        AbilityDefinition::corpse(
            "priest_relieve_hunger",
            AbilityTargeting::EnemyNonroyal {
                range: None,
                player_prompt: "허기를 약화시킬 적 선택",
                enemy_order: crate::AutomaticTargetOrder::Board,
                recheck_on_choice: false,
            },
            &[AbilityEffect::ReduceStatus(StatusId::Hunger, 1)],
        ).with_presentation(super::presentation::HUNGER_PRIEST_WEAKEN),
    ],
    value: 55,
    description: "향연의 사제 능력 계승. 시체 포획 시 적 비로얄 하나의 허기를 한 단계 약화합니다.",
    family: super::PieceFamily::Bishop,
    ..PieceDefinition::new(HUNGER_PRIEST, "hunger_priest", "허기의 사제", movement)
};

// Each piece keeps its complete movement script here. Coordinates are owner-relative.
fn movement() -> String {
    "take-move(1,1) repeat(1);\ntake-move(1,-1) repeat(1);\ntake-move(-1,1) repeat(1);\ntake-move(-1,-1) repeat(1)".into()
}
