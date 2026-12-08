use super::PieceDefinition;
use crate::content::pieces::{PassivePresentation, PiecePresentation};
use crate::PieceType;

pub const SCOUT: PieceType = 76;

pub const DEFINITION: PieceDefinition = PieceDefinition {
    presentation: PiecePresentation {
        quick_special: Some("전투 시작 시 민첩 1"),
        passive_abilities: &[
            PassivePresentation::new(
                "scout_opening",
                "➜",
                "선봉 정찰",
                "매 전투 시작 시 민첩 1을 얻습니다.",
                Some("전투 시작 시"),
            ),
        ],
        ..PiecePresentation::new("나이트")
    },
    monster_only: true,
    starting_bonuses: crate::battle::KindPassive {
        agility: 1,
        ward: false,
    },
    value: 40,
    description: "나이트 도약. 매 전투 시작 시 민첩 1을 얻습니다.",
    family: super::PieceFamily::Knight,
    ..PieceDefinition::new(SCOUT, "scout", "정찰병", movement)
};

// Each piece keeps its complete movement script here. Coordinates are owner-relative.
fn movement() -> String {
    "take-move(1,2);\ntake-move(2,1);\ntake-move(2,-1);\ntake-move(1,-2);\ntake-move(-1,-2);\ntake-move(-2,-1);\ntake-move(-2,1);\ntake-move(-1,2)".into()
}
