use super::PieceDefinition;
use crate::content::pieces::PiecePresentation;
use crate::PieceType;

pub const VANGUARD_OFFICER: PieceType = 40;

pub const DEFINITION: PieceDefinition = PieceDefinition {
    presentation: PiecePresentation {
        movement_only: true,
        ..PiecePresentation::new("킹")
    },
    monster_only: true,
    value: 40,
    description: "모든 방향 한 칸 이동·포획합니다.",
    ..PieceDefinition::new(
        VANGUARD_OFFICER,
        "vanguard_officer",
        "선봉 부대장",
        movement,
    )
};

// Each piece keeps its complete movement script here. Coordinates are owner-relative.
fn movement() -> String {
    "take-move(1,0);\ntake-move(-1,0);\ntake-move(0,-1);\ntake-move(0,1);\ntake-move(1,1);\ntake-move(1,-1);\ntake-move(-1,1);\ntake-move(-1,-1)".into()
}
