use super::{movement, PieceDefinition};
use crate::content::pieces::{PassivePresentation, PiecePresentation};
use crate::PieceType;

pub const RACING_KING: PieceType = 91;
pub const DEFINITION: PieceDefinition = PieceDefinition {
    presentation: PiecePresentation {
        quick_special: Some("상대 진영의 끝 랭크에 도달하면 승리"),
        passive_abilities: &[
            PassivePresentation::new(
                "racing_goal",
                "⚑",
                "레이싱 승리",
                "상대 진영의 끝 랭크에 도달하면 전투에서 즉시 승리합니다.",
                Some("목표 달성"),
            ),
        ],
        ..PiecePresentation::new("킹")
    },
    combat_profile: Some((crate::PieceClass::Other, 0)),
    movement_goal: Some(finish_line),
    value: 10,
    description: "킹의 기본 행마를 사용합니다. 상대 진영의 끝 랭크에 도달하면 승리합니다.",
    ..PieceDefinition::new(RACING_KING, "racing_king", "레이싱 킹", movement)
};

pub(super) fn finish_line(actor: crate::Piece, at: crate::Position) -> Option<crate::ResultReason> {
    (at.rank == if actor.owner == crate::PLAYER { 0 } else { 7 })
        .then_some(crate::ResultReason::RacingGoal)
}

fn movement() -> String {
    movement::steps(&movement::all_directions())
}
