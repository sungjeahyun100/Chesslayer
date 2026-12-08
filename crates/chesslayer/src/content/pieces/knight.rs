use super::{movement, PieceDefinition};
use crate::content::pieces::PiecePresentation;
use crate::PieceType;

pub const KNIGHT: PieceType = 2;

pub const DEFINITION: PieceDefinition = PieceDefinition {
    presentation: PiecePresentation {
        movement_only: true,
        ..PiecePresentation::new("나이트")
    },
    combat_profile: Some((crate::PieceClass::Minor, 3)),
    family: super::PieceFamily::Knight,
    value: 30,
    description:
        "가로 두 칸·세로 한 칸 또는 가로 한 칸·세로 두 칸을 뜁니다. 중간 기물을 뛰어넘습니다.",
    ..PieceDefinition::new(KNIGHT, "knight", "나이트", movement)
};

fn movement() -> String {
    movement::steps(movement::KNIGHT)
}
