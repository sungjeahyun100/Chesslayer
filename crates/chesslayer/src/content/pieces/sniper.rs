use super::PieceDefinition;
use crate::content::pieces::{PassivePresentation, PiecePresentation};
use crate::battle::{ActiveAbilityDefinition, ShotPath, ShotProfile};
use crate::PieceType;

pub const SNIPER: PieceType = 78;

pub const DEFINITION: PieceDefinition = PieceDefinition {
    infantry: true,
    presentation: PiecePresentation {
        quick_special: Some("8방향 7칸 사격"),
        passive_abilities: &[
            PassivePresentation::new(
                "sniper_profile",
                "⌖",
                "정밀 저격",
                "여덟 방향 7칸 이내 사격(기본 명중 95%, 거리당 3%p 감소).",
                Some("사격 시"),
            ),
        ],
        ..PiecePresentation::new("대각 1칸")
    },
    active_abilities: &[ActiveAbilityDefinition::shot(ShotProfile::new(
        95,
        3,
        7,
        ShotPath::Queen,
    ))],
    value: 70,
    description:
        "대각선 한 칸 이동·포획. 여덟 방향으로 일곱 칸 이내 사격, 기본 명중률 95%, 거리당 3%p 감소.",
    ..PieceDefinition::new(SNIPER, "sniper", "저격수", movement)
};

// Each piece keeps its complete movement script here. Coordinates are owner-relative.
fn movement() -> String {
    "take-move(1,1);\ntake-move(1,-1);\ntake-move(-1,1);\ntake-move(-1,-1)".into()
}
