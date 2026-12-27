use super::{movement, PieceDefinition};
use crate::content::pieces::PiecePresentation;
use crate::PieceType;

pub const KING: PieceType = 6;

pub const DEFINITION: PieceDefinition = PieceDefinition {
    presentation: PiecePresentation {
        movement_note: Some("모든 방향으로 한 칸 이동·포획합니다."),
        ..PiecePresentation::new("킹")
    },
    combat_profile: Some((crate::PieceClass::Other, 0)),
    value: 10,
    description: "모든 방향으로 한 칸 이동·포획합니다.",
    ..PieceDefinition::new(KING, "king", "킹", movement)
};

fn movement() -> String {
    movement::steps(&movement::all_directions())
}
