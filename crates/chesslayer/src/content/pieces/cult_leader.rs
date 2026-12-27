use super::{movement as directions, PieceDefinition, PiecePresentation};
use crate::{Board, DefaultAction, PieceClass, PieceType, Position};
use chessembly::Error as MovementError;

pub const CULT_LEADER: PieceType = 117;

pub const DEFINITION: PieceDefinition = PieceDefinition {
    presentation: PiecePresentation {
        movement_only: true,
        quick_movement: Some("연속 반사 퀸"),
        ..PiecePresentation::new("무한 반사 퀸")
    },
    combat_profile: Some((PieceClass::Major, 9)),
    value: 130,
    description: "직선과 대각선으로 이동하며 보드 경계와 아군 바운싱 폰·탄성체에서 횟수 제한 없이 반사합니다. 직선은 직각으로, 대각선은 가로·세로 성분 중 하나를 반전해 꺾이며 적을 포획하면 멈춥니다.",
    native_movement: Some(actions),
    ..PieceDefinition::new(CULT_LEADER, "cult_leader", "교주", movement)
};

fn movement() -> String {
    String::new()
}

fn actions(board: &Board, origin: Position) -> Result<Vec<DefaultAction>, MovementError> {
    directions::unlimited_reflections(board, origin, directions::ALL_DIRECTIONS)
}
