use super::{movement, PieceDefinition};
use crate::content::pieces::{PassivePresentation, PiecePresentation};
use crate::PieceType;

pub const KING: PieceType = 6;

pub const DEFINITION: PieceDefinition = PieceDefinition {
    presentation: PiecePresentation {
        movement_note: Some("모든 방향으로 한 칸 이동·포획합니다."),
        passive_abilities: &[
            PassivePresentation {
                allied_only: true,
                ..PassivePresentation::new(
                    "king_royal_anchor",
                    "★",
                    "로얄 수호",
                    "아군 킹을 잃으면 원정이 즉시 패배로 종료됩니다.",
                    Some("아군 로얄"),
                )
            },
        ],
        ..PiecePresentation::new("킹")
    },
    royal: true,
    value: 10,
    description: "모든 방향으로 한 칸 이동·포획합니다. 아군 킹을 잃으면 원정이 끝납니다.",
    ..PieceDefinition::new(KING, "king", "킹", movement)
};

fn movement() -> String {
    movement::steps(&movement::all_directions())
}
