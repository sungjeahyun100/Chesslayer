use super::PieceDefinition;
use crate::content::pieces::{PassivePresentation, PiecePresentation};
use crate::{ActiveAbilityDefinition, PieceType};

pub const INVITING_LADY: PieceType = 50;

pub const DEFINITION: PieceDefinition = PieceDefinition {
    presentation: PiecePresentation {
        quick_special_from_description: true,
        passive_abilities: &[
            PassivePresentation::new(
                "inviting_lady_hunger",
                "◔",
                "갈망의 초대",
                "묻지마 살해 사용 시 임의의 적 비로얄 하나의 허기를 한 단계 악화합니다.",
                Some("능력 사용 시"),
            ),
        ],
        ..PiecePresentation::new("퀸")
    },
    follower_jump: Some(super::masked_lady::FOLLOWER_JUMP),
    active_abilities: &[ActiveAbilityDefinition::sacrifice(false, false, true)],
    value: 110,
    description: "붉은 귀부인 능력 계승. 묻지마 살해 사용 시 임의의 적 비로얄 하나의 허기를 한 단계 악화합니다.",
    ..PieceDefinition::new(INVITING_LADY, "inviting_lady", "초대의 귀부인", movement)
};

// Each piece keeps its complete movement script here. Coordinates are owner-relative.
fn movement() -> String {
    "take-move(1,0) repeat(1);\ntake-move(-1,0) repeat(1);\ntake-move(0,-1) repeat(1);\ntake-move(0,1) repeat(1);\ntake-move(1,1) repeat(1);\ntake-move(1,-1) repeat(1);\ntake-move(-1,1) repeat(1);\ntake-move(-1,-1) repeat(1)".into()
}
