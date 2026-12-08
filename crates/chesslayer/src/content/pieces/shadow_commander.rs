use super::PieceDefinition;
use crate::content::pieces::{PassivePresentation, PiecePresentation};
use crate::battle::ActiveAbilityDefinition;
use crate::PieceType;

pub const SHADOW_COMMANDER: PieceType = 81;

pub const DEFINITION: PieceDefinition = PieceDefinition {
    presentation: PiecePresentation {
        quick_special: Some("8방향 5칸 사격 · 전투 시작 시 가호·민첩 1"),
        passive_abilities: &[
            PassivePresentation::new(
                "shadow_commander_shot",
                "⌖",
                "그림자 사격 지침",
                "여덟 방향 다섯 칸 이내를 사격합니다(기본 명중 95%, 거리당 4%p 감소).",
                Some("사격 시"),
            ),
            PassivePresentation::new(
                "shadow_commander_opening",
                "✝",
                "전투 개시 가호 · 민첩",
                "매 전투 시작 시 가호와 민첩 1을 얻습니다.",
                Some("전투 시작 시"),
            ),
        ],
        ..PiecePresentation::new("킹 + 나이트")
    },
    starting_bonuses: crate::battle::KindPassive { agility: 1, ward: true },
    active_abilities: &[ActiveAbilityDefinition::shot(super::special_commander::SHOT_PROFILE)],
    value: 100,
    description: "킹·나이트 행마. 여덟 방향 다섯 칸 이내 사격, 명중률 95%에서 거리당 4%p 감소. 매 전투 시작 시 가호와 민첩 1을 얻습니다.",
    ..PieceDefinition::new(SHADOW_COMMANDER, "shadow_commander", "그림자 지휘관", movement)
};

// Each piece keeps its complete movement script here. Coordinates are owner-relative.
fn movement() -> String {
    "take-move(1,0);\ntake-move(-1,0);\ntake-move(0,-1);\ntake-move(0,1);\ntake-move(1,1);\ntake-move(1,-1);\ntake-move(-1,1);\ntake-move(-1,-1);\ntake-move(1,2);\ntake-move(2,1);\ntake-move(2,-1);\ntake-move(1,-2);\ntake-move(-1,-2);\ntake-move(-2,-1);\ntake-move(-2,1);\ntake-move(-1,2)".into()
}
