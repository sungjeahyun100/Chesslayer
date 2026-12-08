use super::PieceDefinition;
use crate::content::pieces::PiecePresentation;
use crate::PieceType;

use crate::content::statuses::StatusId;
use crate::AbilityEffect;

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
            super::presentation::TOAST_LORD_TOAST,
        ],
        ..PiecePresentation::new("킹")
    },
    royal: true,
    passive_abilities: &[super::PassiveAbility::IngredientAura],
    follower_jump: Some(FOLLOWER_JUMP),
    abilities: &[super::smiling_king::toast(3, &[AbilityEffect::PlayerResources { draw: 1, mana: 0 }, AbilityEffect::GrantStatus(StatusId::Agility, 1)])
        .with_presentation(super::presentation::TOAST_LORD_TOAST)],
    value: 90,
    description: "로얄. 양 진영의 모든 기물에 식재료를 부여합니다. 전투당 1회 세 칸 이내 아군의 시체 포획 시 카드 1장과 민첩 1을 얻습니다.",
    ..PieceDefinition::new(TOAST_LORD, "toast_lord", "축배의 군주", movement)
};

// Each piece keeps its complete movement script here. Coordinates are owner-relative.
fn movement() -> String {
    "take-move(1,0);\ntake-move(-1,0);\ntake-move(0,-1);\ntake-move(0,1);\ntake-move(1,1);\ntake-move(1,-1);\ntake-move(-1,1);\ntake-move(-1,-1)".into()
}
