use super::{movement, PieceDefinition};
use crate::content::pieces::PiecePresentation;
use crate::PieceType;

pub const KNIGHTRIDER: PieceType = 18;

pub const DEFINITION: PieceDefinition = PieceDefinition {
    presentation: PiecePresentation {
        movement_only: true,
        ..PiecePresentation::new("나이트 연속 도약")
    },
    combat_profile: Some((crate::PieceClass::Minor, 3)),
    family: super::PieceFamily::Knight,
    value: 55,
    description: "나이트의 여덟 방향 중 하나를 골라 같은 점프를 보드 안에서 반복합니다. 각 착지 칸에서 멈추거나 포획할 수 있습니다.",
    ..PieceDefinition::new(KNIGHTRIDER, "knightrider", "나이트라이더", movement)
};

fn movement() -> String {
    movement::slides(movement::KNIGHT)
}
