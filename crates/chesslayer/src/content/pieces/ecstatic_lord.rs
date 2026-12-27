use super::PieceDefinition;
use crate::content::pieces::PiecePresentation;
use crate::PieceType;

use crate::{AbilityDefinition, AbilityEffect};

pub const ECSTATIC_LORD: PieceType = 46;

pub const DEFINITION: PieceDefinition = PieceDefinition {
    presentation: PiecePresentation {
        quick_special_from_description: true,
        passive_abilities: &[
            super::presentation::INGREDIENT_AURA,
            super::presentation::ECSTATIC_LORD_TOAST,
        ],
        ..PiecePresentation::new("킹")
    },
    combat_profile: Some((crate::PieceClass::Other, 0)),
    passive_abilities: &[super::PassiveAbility::IngredientAura],
    follower_jump: Some(super::toast_lord::FOLLOWER_JUMP),
    abilities: &[AbilityDefinition {
        id: crate::AbilityId("royal_corpse_toast"),
        trigger: crate::AbilityTrigger::AfterAlliedCorpseCapture,
        condition: crate::AbilityCondition::WithinSourceRange(8),
        target: crate::AbilityTargeting::Actor,
        effects: &[AbilityEffect::PlayerResources { mana: 1 }],
        limit: crate::AbilityLimit::OncePerBattle,
        presentation: Some(super::presentation::ECSTATIC_LORD_TOAST),
    }],
    value: 100,
    description: "로얄. 양 진영의 모든 기물에 식재료를 부여합니다. 전투당 1회 아군의 시체 포획 시 마나 1을 얻습니다.",
    ..PieceDefinition::new(ECSTATIC_LORD, "ecstatic_lord", "환희의 군주", movement)
};

// Each piece keeps its complete movement script here. Coordinates are owner-relative.
fn movement() -> String {
    "take-move(1,0);\ntake-move(-1,0);\ntake-move(0,-1);\ntake-move(0,1);\ntake-move(1,1);\ntake-move(1,-1);\ntake-move(-1,1);\ntake-move(-1,-1)".into()
}
