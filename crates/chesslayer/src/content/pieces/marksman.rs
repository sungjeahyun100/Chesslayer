use super::PieceDefinition;
use crate::content::pieces::PiecePresentation;
use crate::battle::{ActiveAbilityDefinition, ShotPath, ShotProfile};
use crate::PieceType;

pub const MARKSMAN: PieceType = 79;

pub const DEFINITION: PieceDefinition = PieceDefinition {
    infantry: true,
    presentation: PiecePresentation {
        quick_special: Some("8방향 7칸 사격"),
        ..PiecePresentation::new("킹")
    },
    active_abilities: &[ActiveAbilityDefinition::named_shot(
        ShotProfile::new(100, 2, 7, ShotPath::Queen),
        "정밀 사격",
        "여덟 방향으로 7칸 이내를 사격합니다. 1칸 명중률은 100%이며, 멀어질수록 1칸당 2%p 감소합니다.",
    )],
    value: 90,
    description: "킹 행마. 여덟 방향으로 정밀 사격할 수 있습니다.",
    ..PieceDefinition::new(MARKSMAN, "marksman", "명사수", movement)
};

// Each piece keeps its complete movement script here. Coordinates are owner-relative.
fn movement() -> String {
    "take-move(1,0);\ntake-move(-1,0);\ntake-move(0,-1);\ntake-move(0,1);\ntake-move(1,1);\ntake-move(1,-1);\ntake-move(-1,1);\ntake-move(-1,-1)".into()
}
