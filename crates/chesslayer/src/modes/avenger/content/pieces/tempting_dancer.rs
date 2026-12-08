use super::PieceDefinition;
use crate::PieceType;

use crate::content::statuses::StatusId;
use crate::{AbilityDefinition, AbilityEffect, AbilityTargeting};

pub const TEMPTING_DANCER: PieceType = 62;

pub const DEFINITION: PieceDefinition = PieceDefinition {
    passive_abilities: &[super::PassiveAbility::MealImmunity],
    abilities: &[AbilityDefinition::corpse(
        "dancer_temptation",
        AbilityTargeting::EnemyNonroyal {
            range: None,
            player_prompt: "광기 2를 받을 적 선택",
            enemy_order: crate::AutomaticTargetOrder::Board,
            recheck_on_choice: false,
        },
        &[AbilityEffect::GrantStatus(StatusId::Madness, 2)],
    )],
    value: 55,
    description: "광란의 무희 능력 계승. 시체 포획 시 적 비로얄 하나를 선택해 광기 2를 부여합니다.",
    family: super::PieceFamily::Knight,
    ..PieceDefinition::new(TEMPTING_DANCER, "tempting_dancer", "유혹의 무희", movement)
};

// Each piece keeps its complete movement script here. Coordinates are owner-relative.
fn movement() -> String {
    "take-move(1,2);\ntake-move(2,1);\ntake-move(2,-1);\ntake-move(1,-2);\ntake-move(-1,-2);\ntake-move(-2,-1);\ntake-move(-2,1);\ntake-move(-1,2);\npiece-on(corpse,1,0) take(1,0);\npiece-on(corpse,-1,0) take(-1,0);\npiece-on(corpse,0,-1) take(0,-1);\npiece-on(corpse,0,1) take(0,1)".into()
}
