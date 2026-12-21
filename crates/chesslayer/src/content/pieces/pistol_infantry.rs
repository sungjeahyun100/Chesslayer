use super::PieceDefinition;
use crate::content::pieces::PiecePresentation;
use crate::battle::{ActiveAbilityDefinition, ShotPath, ShotProfile};
use crate::PieceType;

pub const PISTOL_INFANTRY: PieceType = 39;

pub const DEFINITION: PieceDefinition = PieceDefinition {
    infantry: true,
    presentation: PiecePresentation {
        quick_special: Some("전방 사격"),
        ..PiecePresentation::new("검 보병")
    },
    active_abilities: &[ActiveAbilityDefinition::named_shot(
        ShotProfile::new(100, 5, 7, ShotPath::Forward),
        "권총 사격",
        "전방 직선·대각선으로 7칸 이내를 사격합니다. 1칸 명중률은 100%이며, 멀어질수록 1칸당 5%p 감소합니다. 경로의 첫 기물이 탄환을 막습니다.",
    )],
    value: 65,
    description: "검 보병 행마. 전방 직선·대각선으로 제자리 사격할 수 있습니다.",
    ..PieceDefinition::new(PISTOL_INFANTRY, "pistol_infantry", "권총과 냉병기로 무장된 보병", movement)
};

// Each piece keeps its complete movement script here. Coordinates are owner-relative.
fn movement() -> String {
    "take-move(1,0);\ntake-move(-1,0);\ntake-move(0,-1);\ntake-move(0,1);\ntake-move(1,2);\ntake-move(2,1);\ntake-move(-1,2);\ntake-move(-2,1);\ntake-move(1,1);\ntake-move(-1,1)".into()
}
