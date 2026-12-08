use super::PieceDefinition;
use crate::content::pieces::PiecePresentation;
use crate::PieceType;

pub const TYPHOON_KNIGHT: PieceType = 30;

pub const DEFINITION: PieceDefinition = PieceDefinition {
    presentation: PiecePresentation {
        movement_only: true,
        ..PiecePresentation::new("템페스트 나이트 + 나이트")
    },
    combat_profile: Some((crate::PieceClass::Minor, 3)),
    value: 65,
    description: "템페스트 나이트의 경유 도약·직교 세 칸 이동에 일반 나이트의 점프를 더합니다.",
    ..PieceDefinition::new(TYPHOON_KNIGHT, "typhoon_knight", "태풍 나이트", movement)
};

pub(super) fn movement() -> String {
    let mut chains: Vec<_> = super::movement::DIAGONAL
        .iter()
        .map(|&(x, y)| {
            format!(
                "take-move({x},{y}) {{ take-move({},{y}) }} {{ take-move({x},{}) }}",
                2 * x,
                2 * y
            )
        })
        .collect();
    chains.extend(
        super::movement::ORTHOGONAL
            .iter()
            .map(|&(x, y)| format!("take-move({},{})", 3 * x, 3 * y)),
    );
    chains.extend(
        super::movement::KNIGHT
            .iter()
            .map(|&(x, y)| format!("take-move({x},{y})")),
    );
    chains.join("; ")
}
