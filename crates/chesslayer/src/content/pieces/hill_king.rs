use super::{movement, PieceDefinition};
use crate::content::pieces::{PassivePresentation, PiecePresentation};
use crate::PieceType;

pub const HILL_KING: PieceType = 94;
pub const DEFINITION: PieceDefinition = PieceDefinition {
    presentation: PiecePresentation {
        quick_special: Some("중앙 네 칸 도달 시 승리"),
        passive_abilities: &[
            PassivePresentation::new(
                "hill_goal",
                "⚑",
                "중앙 점령",
                "중앙 네 칸(d4·e4·d5·e5) 중 하나에 도달하면 전투에서 즉시 승리합니다.",
                Some("목표 달성"),
            ),
        ],
        ..PiecePresentation::new("킹")
    },
    combat_profile: Some((crate::PieceClass::Other, 0)),
    movement_goal: Some(|_, at| {
        ((3..=4).contains(&at.file) && (3..=4).contains(&at.rank))
            .then_some(crate::ResultReason::HillGoal)
    }),
    value: 10,
    description: "킹의 기본 행마를 사용합니다. 중앙 네 칸에 도달하면 승리합니다.",
    ..PieceDefinition::new(HILL_KING, "hill_king", "언덕의 왕", movement)
};

fn movement() -> String {
    movement::steps(&movement::all_directions())
}
