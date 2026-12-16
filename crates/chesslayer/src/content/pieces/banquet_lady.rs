use super::PieceDefinition;
use crate::content::pieces::PiecePresentation;
use crate::{ActiveAbilityDefinition, PieceType};

pub const BANQUET_LADY: PieceType = 49;

pub const DEFINITION: PieceDefinition = PieceDefinition {
    presentation: PiecePresentation {
        quick_special_from_description: true,
        ..PiecePresentation::new("퀸")
    },
    follower_jump: Some(super::masked_lady::FOLLOWER_JUMP),
    active_abilities: &[ActiveAbilityDefinition::sacrifice(false, false)],
    value: 110,
    description: "붉은 귀부인의 묻지마 살해 능력을 계승합니다.",
    ..PieceDefinition::new(BANQUET_LADY, "banquet_lady", "만찬의 귀부인", movement)
};

// Each piece keeps its complete movement script here. Coordinates are owner-relative.
fn movement() -> String {
    "take-move(1,0) repeat(1);\ntake-move(-1,0) repeat(1);\ntake-move(0,-1) repeat(1);\ntake-move(0,1) repeat(1);\ntake-move(1,1) repeat(1);\ntake-move(1,-1) repeat(1);\ntake-move(-1,1) repeat(1);\ntake-move(-1,-1) repeat(1)".into()
}
