use super::{movement as directions, PieceDefinition, BOUNCING_WALLS};
use crate::content::pieces::PiecePresentation;
use crate::PieceType;

pub const BOUNCING_QUEEN: PieceType = 16;

pub const DEFINITION: PieceDefinition = PieceDefinition {
    presentation: PiecePresentation {
        movement_only: true,
        ..PiecePresentation::new("반사 룩 + 비숍")
    },
    combat_profile: Some((crate::PieceClass::Major, 9)),
    value: 130,
    description: "바운싱 룩과 바운싱 비숍의 반사 행마를 모두 사용합니다. 아군 바운싱 폰에서 반사하고 적군 바운싱 폰은 포획합니다.",
    ..PieceDefinition::new(BOUNCING_QUEEN, "bouncing_queen", "바운싱 퀸", movement)
};

pub(super) fn movement() -> String {
    let mut chains = Vec::new();
    for group in [directions::ORTHOGONAL, directions::DIAGONAL] {
        for &(x, y) in group {
            let [a, b] = directions::reflection_directions(x, y);
            chains.push(format!("{BOUNCING_WALLS} do take-move({x},{y}) while enemy(0,0) not barrier({x},{y}) {{ take-move({},{}) repeat(1) }} {{ take-move({},{}) repeat(1) }}", a.0, a.1, b.0, b.1));
        }
    }
    chains.join("; ")
}
