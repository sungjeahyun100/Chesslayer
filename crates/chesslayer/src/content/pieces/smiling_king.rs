use super::PieceDefinition;
use crate::content::pieces::PiecePresentation;
use crate::PieceType;


pub const SMILING_KING: PieceType = 44;

pub const DEFINITION: PieceDefinition = PieceDefinition {
    presentation: PiecePresentation {
        quick_special_from_description: true,
        passive_abilities: &[
            super::presentation::INGREDIENT_AURA,
        ],
        ..PiecePresentation::new("킹")
    },
    combat_profile: Some((crate::PieceClass::Other, 0)),
    passive_abilities: &[super::PassiveAbility::IngredientAura],
    value: 80,
    description: "로얄. 양 진영의 모든 기물에 식재료를 부여합니다.",
    ..PieceDefinition::new(SMILING_KING, "smiling_king", "웃는 왕", movement)
};

// Each piece keeps its complete movement script here. Coordinates are owner-relative.
fn movement() -> String {
    "take-move(1,0);\ntake-move(-1,0);\ntake-move(0,-1);\ntake-move(0,1);\ntake-move(1,1);\ntake-move(1,-1);\ntake-move(-1,1);\ntake-move(-1,-1)".into()
}
