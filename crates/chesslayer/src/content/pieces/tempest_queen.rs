use super::PieceDefinition;
use crate::content::pieces::PiecePresentation;
use crate::PieceType;

pub const TEMPEST_QUEEN: PieceType = 12;

pub const DEFINITION: PieceDefinition = PieceDefinition {
    presentation: PiecePresentation {
        movement_only: true,
        quick_movement: Some("템페스트 룩 + 비숍"),
        ..PiecePresentation::new("템페스트 룩 + 템페스트 비숍")
    },
    combat_profile: Some((crate::PieceClass::Major, 9)),
    value: 100,
    description: "템페스트 룩과 템페스트 비숍의 복합 행마를 모두 사용합니다. 경유 칸이 막히거나 적을 포획하면 이후 경로는 멈춥니다.",
    ..PieceDefinition::new(TEMPEST_QUEEN, "tempest_queen", "템페스트 퀸", movement)
};

pub(super) fn movement() -> String {
    let mut chains: Vec<_> = super::movement::DIAGONAL.iter().map(|&(x, y)| {
        let (a, b) = ((x, 0), (0, y));
        format!("take-move({x},{y}) {{ take-move({},{}) repeat(1) }} {{ take-move({},{}) repeat(1) }}", a.0, a.1, b.0, b.1)
    }).collect();
    chains.extend(super::movement::ORTHOGONAL.iter().map(|&(x, y)| {
        let (a, b) = if x == 0 {
            ((-1, y), (1, y))
        } else {
            ((x, -1), (x, 1))
        };
        format!(
            "take-move({x},{y}) {{ take-move({},{}) repeat(1) }} {{ take-move({},{}) repeat(1) }}",
            a.0, a.1, b.0, b.1
        )
    }));
    chains.join("; ")
}
