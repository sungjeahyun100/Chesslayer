use super::PieceDefinition;
use crate::content::pieces::PiecePresentation;
use crate::battle::{ActiveAbilityDefinition, ShotPath, ShotProfile};
use crate::PieceType;

pub const RIFLEMAN: PieceType = 70;

pub const DEFINITION: PieceDefinition = PieceDefinition {
    presentation: PiecePresentation {
        quick_special: Some("전방 3방향 사격"),
        ..PiecePresentation::new("직교 1칸")
    },
    infantry: true,
    active_abilities: &[ActiveAbilityDefinition::named_shot(
        ShotProfile {
            falloff_start: 0,
            ..ShotProfile::new(100, 5, 6, ShotPath::Forward)
        },
        "전열 소총 사격",
        "전방 세 방향으로 6칸 이내를 사격합니다. 1칸 명중률은 95%이며, 멀어질수록 1칸당 5%p 감소합니다.",
    )
    .with_cooldown(1)],
    value: 25,
    description: "상하좌우 한 칸 이동·포획. 전방 세 방향으로 제자리 사격할 수 있습니다.",
    ..PieceDefinition::new(RIFLEMAN, "rifleman", "소총수", movement)
};

// Each piece keeps its complete movement script here. Coordinates are owner-relative.
fn movement() -> String {
    "take-move(1,0);\ntake-move(-1,0);\ntake-move(0,-1);\ntake-move(0,1)".into()
}
