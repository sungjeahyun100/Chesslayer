use super::PieceDefinition;
use crate::content::pieces::PiecePresentation;
use crate::{ActiveAbilityDefinition, PieceType};

pub const MASKED_LADY: PieceType = 47;

pub(super) const FOLLOWER_JUMP: super::FollowerJump = super::FollowerJump {
    directions: super::movement::ALL_DIRECTIONS,
    max_distance: None,
    passes_corpses: false,
};

pub const DEFINITION: PieceDefinition = PieceDefinition {
    presentation: PiecePresentation {
        quick_special_from_description: true,
        ..PiecePresentation::new("퀸")
    },
    follower_jump: Some(FOLLOWER_JUMP),
    active_abilities: &[ActiveAbilityDefinition::sacrifice(true, false, false)],
    value: 90,
    description:
        "퀸 행마. 턴당 1회 약자 살해로 주변 8칸의 양측 폰 하나를 제자리에서 시체로 만듭니다.",
    ..PieceDefinition::new(MASKED_LADY, "masked_lady", "가면의 귀부인", movement)
};

// Each piece keeps its complete movement script here. Coordinates are owner-relative.
fn movement() -> String {
    "take-move(1,0) repeat(1);\ntake-move(-1,0) repeat(1);\ntake-move(0,-1) repeat(1);\ntake-move(0,1) repeat(1);\ntake-move(1,1) repeat(1);\ntake-move(1,-1) repeat(1);\ntake-move(-1,1) repeat(1);\ntake-move(-1,-1) repeat(1)".into()
}
