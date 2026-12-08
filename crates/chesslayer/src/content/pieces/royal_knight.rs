use super::{movement, PieceDefinition};
use crate::content::pieces::PiecePresentation;
use crate::PieceType;

pub const ROYAL_KNIGHT: PieceType = 95;
pub const DEFINITION: PieceDefinition = PieceDefinition {
    presentation: PiecePresentation {
        movement_only: true,
        ..PiecePresentation::new("킹 + 나이트")
    },
    royal: true,
    combat_profile: Some((crate::PieceClass::Minor, 3)),
    value: 10,
    description: "킹의 기본 행마와 나이트 도약을 함께 사용합니다.",
    ..PieceDefinition::new(ROYAL_KNIGHT, "royal_knight", "로열나이트", movement)
};

fn movement() -> String {
    format!(
        "{};{}",
        movement::steps(&movement::all_directions()),
        movement::steps(movement::KNIGHT)
    )
}
