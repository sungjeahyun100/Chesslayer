use super::PieceDefinition;
use crate::content::pieces::PiecePresentation;
use crate::PieceType;


pub const TOAST_LORD: PieceType = 45;

pub(super) const FOLLOWER_JUMP: super::FollowerJump = super::FollowerJump {
    directions: super::movement::ALL_DIRECTIONS,
    max_distance: Some(2),
    passes_corpses: false,
};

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
    follower_jump: Some(FOLLOWER_JUMP),
    value: 90,
    description: "로얄. 양 진영의 모든 기물에 식재료를 부여합니다.",
    ..PieceDefinition::new(TOAST_LORD, "toast_lord", "축배의 군주", movement)
};

// Each piece keeps its complete movement script here. Coordinates are owner-relative.
fn movement() -> String {
    "take-move(1,0);\ntake-move(-1,0);\ntake-move(0,-1);\ntake-move(0,1);\ntake-move(1,1);\ntake-move(1,-1);\ntake-move(-1,1);\ntake-move(-1,-1)".into()
}
