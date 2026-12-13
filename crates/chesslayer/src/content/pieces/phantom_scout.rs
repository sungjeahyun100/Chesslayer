use super::PieceDefinition;
use crate::content::pieces::{PassivePresentation, PiecePresentation};
use crate::PieceType;

pub const PHANTOM_SCOUT: PieceType = 77;

pub const DEFINITION: PieceDefinition = PieceDefinition {
    presentation: PiecePresentation {
        quick_special: Some("은신"),
        passive_abilities: &[
            PassivePresentation::new(
                "stealth",
                "◌",
                "은신",
                "적 진영에 있으면 아군의 시야에 들어올 때만 위치가 드러납니다.",
                Some("전투 중 지속"),
            ),
        ],
        ..PiecePresentation::new("나이트 + 대각 2칸 도약")
    },
    monster_only: true,
    conceals_position: true,
    value: 60,
    description: "나이트 및 대각선 두 칸 도약. 적 진영에 있으면 아군의 시야에 들어올 때만 위치가 드러납니다.",
    family: super::PieceFamily::Knight,
    ..PieceDefinition::new(PHANTOM_SCOUT, "phantom_scout", "유령 정찰병", movement)
};

// Each piece keeps its complete movement script here. Coordinates are owner-relative.
fn movement() -> String {
    "take-move(1,2);\ntake-move(2,1);\ntake-move(2,-1);\ntake-move(1,-2);\ntake-move(-1,-2);\ntake-move(-2,-1);\ntake-move(-2,1);\ntake-move(-1,2);\ntake-move(2,2);\ntake-move(2,-2);\ntake-move(-2,2);\ntake-move(-2,-2)".into()
}
