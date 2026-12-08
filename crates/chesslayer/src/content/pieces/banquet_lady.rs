use super::PieceDefinition;
use crate::content::pieces::{PassivePresentation, PiecePresentation};
use crate::{ActiveAbilityDefinition, PieceType};

pub const BANQUET_LADY: PieceType = 49;

pub const DEFINITION: PieceDefinition = PieceDefinition {
    presentation: PiecePresentation {
        quick_special_from_description: true,
        passive_abilities: &[
            PassivePresentation::new(
                "banquet_lady_draw",
                "▤",
                "연회의 여흥",
                "묻지마 살해 사용 시 카드 1장을 뽑습니다.",
                Some("능력 사용 시"),
            ),
        ],
        ..PiecePresentation::new("퀸")
    },
    follower_jump: Some(super::masked_lady::FOLLOWER_JUMP),
    active_abilities: &[ActiveAbilityDefinition::sacrifice(false, true, false)],
    value: 110,
    description: "붉은 귀부인 능력 계승. 묻지마 살해 사용 시 카드 1장을 뽑습니다.",
    ..PieceDefinition::new(BANQUET_LADY, "banquet_lady", "만찬의 귀부인", movement)
};

// Each piece keeps its complete movement script here. Coordinates are owner-relative.
fn movement() -> String {
    "take-move(1,0) repeat(1);\ntake-move(-1,0) repeat(1);\ntake-move(0,-1) repeat(1);\ntake-move(0,1) repeat(1);\ntake-move(1,1) repeat(1);\ntake-move(1,-1) repeat(1);\ntake-move(-1,1) repeat(1);\ntake-move(-1,-1) repeat(1)".into()
}
