use super::PieceDefinition;
use crate::content::pieces::{PassivePresentation, PiecePresentation};
use crate::PieceType;

pub const CORPSE: PieceType = 67;

pub const DEFINITION: PieceDefinition = PieceDefinition {
    presentation: PiecePresentation {
        movement_note: Some("이동 및 공격할 수 없는 중립 시체입니다."),
        quick_special: Some("양 진영 모두 포획 가능"),
        passive_abilities: &[
            PassivePresentation::new(
                "corpse_consume",
                "☠",
                "포식의 대상",
                "양 진영 모두 포획할 수 있습니다. 축복받은 포획자는 민첩 3, 나머지는 광기 또는 죄책감 1을 얻고 허기를 해소합니다.",
                Some("포획될 때"),
            ),
        ],
        ..PiecePresentation::new("이동 불가")
    },
    monster_only: true,
    can_act: false,
    value: 1,
    description: "이동 불가. 양 진영 모두 포획할 수 있습니다. 축복받은 포획자는 민첩 3, 나머지는 광기 또는 죄책감 1을 얻으며 허기를 해소합니다.",
    ..PieceDefinition::new(CORPSE, "corpse", "시체", movement)
};

// Each piece keeps its complete movement script here. Coordinates are owner-relative.
fn movement() -> String {
    "false".into()
}
