use super::PieceDefinition;
use crate::content::pieces::PiecePresentation;
use crate::{ActiveAbilityDefinition, PieceType};

pub const RED_LADY: PieceType = 48;

pub const DEFINITION: PieceDefinition = PieceDefinition {
    presentation: PiecePresentation {
        quick_special_from_description: true,
        ..PiecePresentation::new("퀸")
    },
    follower_jump: Some(super::masked_lady::FOLLOWER_JUMP),
    active_abilities: &[ActiveAbilityDefinition::sacrifice(false, false, false)],
    value: 100,
    description:
        "퀸 행마. 턴당 1회 묻지마 살해로 주변 8칸의 양측 비로얄 하나를 제자리에서 시체로 만듭니다.",
    ..PieceDefinition::new(RED_LADY, "red_lady", "붉은 귀부인", movement)
};

// Each piece keeps its complete movement script here. Coordinates are owner-relative.
fn movement() -> String {
    "take-move(1,0) repeat(1);\ntake-move(-1,0) repeat(1);\ntake-move(0,-1) repeat(1);\ntake-move(0,1) repeat(1);\ntake-move(1,1) repeat(1);\ntake-move(1,-1) repeat(1);\ntake-move(-1,1) repeat(1);\ntake-move(-1,-1) repeat(1)".into()
}
