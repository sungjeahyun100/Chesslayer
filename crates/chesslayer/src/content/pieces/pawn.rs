use super::PieceDefinition;
use crate::content::pieces::PiecePresentation;
use crate::PieceType;

pub const PAWN: PieceType = 1;
pub(super) const PAWN_MOVEMENT: &str = "move(0,1); enemy(-1,1) take(-1,1); enemy(1,1) take(1,1)";

pub const DEFINITION: PieceDefinition = PieceDefinition {
    presentation: PiecePresentation {
        movement_only: true,
        ..PiecePresentation::new("폰")
    },
    pawn: true,
    combat_profile: Some((crate::PieceClass::Pawn, 1)),
    value: 10,
    description: "앞으로 한 칸 이동하고 앞 대각선 한 칸의 적을 포획합니다. 이동하지 않은 폰은 초기 랭크에서 두 칸 전진할 수 있습니다.",
    initial_double_step: true,
    promotions: &[super::QUEEN, super::ROOK, super::BISHOP, super::KNIGHT],
    ..PieceDefinition::new(PAWN, "pawn", "폰", movement)
};

fn movement() -> String {
    PAWN_MOVEMENT.into()
}
