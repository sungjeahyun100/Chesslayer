use super::PieceDefinition;
use crate::content::pieces::PiecePresentation;
use crate::PieceType;

use crate::{AbilityDefinition, AbilityEffect};

pub const SMILING_KING: PieceType = 44;

pub(super) const fn toast(range: i32, effects: &'static [AbilityEffect]) -> AbilityDefinition {
    AbilityDefinition {
        id: crate::AbilityId("royal_corpse_toast"),
        trigger: crate::AbilityTrigger::AfterAlliedCorpseCapture,
        condition: crate::AbilityCondition::WithinSourceRange(range),
        target: crate::AbilityTargeting::Actor,
        effects,
        limit: crate::AbilityLimit::OncePerBattle,
        presentation: None,
    }
}

pub const DEFINITION: PieceDefinition = PieceDefinition {
    presentation: PiecePresentation {
        quick_special_from_description: true,
        passive_abilities: &[
            super::presentation::INGREDIENT_AURA,
            super::presentation::SMILING_KING_TOAST,
        ],
        ..PiecePresentation::new("킹")
    },
    royal: true,
    passive_abilities: &[super::PassiveAbility::IngredientAura],
    abilities: &[toast(2, &[AbilityEffect::PlayerResources { draw: 1, mana: 0 }])
        .with_presentation(super::presentation::SMILING_KING_TOAST)],
    value: 80,
    description: "로얄. 양 진영의 모든 기물에 식재료를 부여합니다. 전투당 1회 두 칸 이내 아군의 시체 포획 시 카드 1장을 뽑습니다.",
    ..PieceDefinition::new(SMILING_KING, "smiling_king", "웃는 왕", movement)
};

// Each piece keeps its complete movement script here. Coordinates are owner-relative.
fn movement() -> String {
    "take-move(1,0);\ntake-move(-1,0);\ntake-move(0,-1);\ntake-move(0,1);\ntake-move(1,1);\ntake-move(1,-1);\ntake-move(-1,1);\ntake-move(-1,-1)".into()
}
