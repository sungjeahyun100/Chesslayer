use super::PieceDefinition;
use crate::content::pieces::PiecePresentation;
use crate::battle::{ActiveAbilityDefinition, ShotPath, ShotProfile};
use crate::PieceType;

pub const SNIPER: PieceType = 78;

pub const DEFINITION: PieceDefinition = PieceDefinition {
    infantry: true,
    presentation: PiecePresentation {
        quick_special: Some("8방향 7칸 사격"),
        ..PiecePresentation::new("대각 1칸")
    },
    active_abilities: &[ActiveAbilityDefinition::named_shot(
        ShotProfile::new(95, 3, 7, ShotPath::Queen),
        "정밀 저격",
        "여덟 방향으로 7칸 이내를 사격합니다. 1칸 명중률은 95%이며, 멀어질수록 1칸당 3%p 감소합니다.",
    )],
    value: 70,
    description: "대각선 한 칸 이동·포획. 여덟 방향으로 저격할 수 있습니다.",
    ..PieceDefinition::new(SNIPER, "sniper", "저격수", movement)
};

// Each piece keeps its complete movement script here. Coordinates are owner-relative.
fn movement() -> String {
    "take-move(1,1);\ntake-move(1,-1);\ntake-move(-1,1);\ntake-move(-1,-1)".into()
}
