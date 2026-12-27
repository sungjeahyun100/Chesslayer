use super::PieceDefinition;
use crate::content::pieces::PiecePresentation;
use crate::{Board, DefaultAction, PieceType, Position};
use chessembly::Error as MovementError;

pub const CARDINAL: PieceType = 22;

pub const DEFINITION: PieceDefinition = PieceDefinition {
    presentation: PiecePresentation {
        movement_only: true,
        quick_movement: Some("연속 반사 비숍"),
        ..PiecePresentation::new("무한 반사 비숍")
    },
    family: super::PieceFamily::Bishop,
    value: 100,
    description: "대각선으로 이동하며 보드 경계와 아군 바운싱 폰에서 가로·세로 성분 중 하나를 반전해 횟수 제한 없이 반사합니다. 적을 포획하면 멈춥니다.",
    native_movement: Some(actions),
    ..PieceDefinition::new(CARDINAL, "cardinal", "추기경", movement)
};

fn movement() -> String {
    String::new()
}

fn actions(board: &Board, origin: Position) -> Result<Vec<DefaultAction>, MovementError> {
    super::movement::unlimited_reflections(board, origin, super::movement::DIAGONAL)
}
