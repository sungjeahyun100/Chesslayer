use super::PieceDefinition;
use crate::content::pieces::PiecePresentation;
use crate::PieceType;

pub const SPEAR_INFANTRY: PieceType = 36;

pub const DEFINITION: PieceDefinition = PieceDefinition {
    infantry: true,
    presentation: PiecePresentation {
        movement_only: true,
        ..PiecePresentation::new("직교 1칸 + 전방 나이트")
    },
    value: 30,
    description: "상하좌우 한 칸 또는 전방 나이트 네 방향으로 이동·포획합니다.",
    ..PieceDefinition::new(
        SPEAR_INFANTRY,
        "spear_infantry",
        "장창으로 무장된 보병",
        movement,
    )
};

// Each piece keeps its complete movement script here. Coordinates are owner-relative.
fn movement() -> String {
    "take-move(1,0);\ntake-move(-1,0);\ntake-move(0,-1);\ntake-move(0,1);\ntake-move(1,2);\ntake-move(2,1);\ntake-move(-1,2);\ntake-move(-2,1)".into()
}
