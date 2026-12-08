use super::PieceDefinition;
use crate::content::pieces::{PassivePresentation, PiecePresentation};
use crate::battle::{ActiveAbilityDefinition, ShotPath, ShotProfile};
use crate::PieceType;

pub const SPECIAL_COMMANDER: PieceType = 80;

pub(super) const SHOT_PROFILE: ShotProfile = ShotProfile::new(95, 4, 5, ShotPath::Queen);

pub const DEFINITION: PieceDefinition = PieceDefinition {
    presentation: PiecePresentation {
        quick_special: Some("8방향 5칸 사격 · 전투 시작 시 가호"),
        passive_abilities: &[
            PassivePresentation::new(
                "special_commander_shot",
                "⌖",
                "특수전 사격 지침",
                "여덟 방향 다섯 칸 이내를 사격합니다(기본 명중 95%, 거리당 4%p 감소).",
                Some("사격 시"),
            ),
            PassivePresentation::new(
                "special_commander_ward",
                "✝",
                "전투 개시 가호",
                "매 전투 시작 시 가호를 얻습니다.",
                Some("전투 시작 시"),
            ),
        ],
        ..PiecePresentation::new("킹")
    },
    starting_bonuses: crate::battle::KindPassive { agility: 0, ward: true },
    active_abilities: &[ActiveAbilityDefinition::shot(SHOT_PROFILE)],
    value: 80,
    description: "킹 행마. 여덟 방향 다섯 칸 이내 사격, 명중률 95%에서 거리당 4%p 감소. 매 전투 시작 시 가호를 얻습니다.",
    ..PieceDefinition::new(SPECIAL_COMMANDER, "special_commander", "특수부대 지휘관", movement)
};

// Each piece keeps its complete movement script here. Coordinates are owner-relative.
fn movement() -> String {
    "take-move(1,0);\ntake-move(-1,0);\ntake-move(0,-1);\ntake-move(0,1);\ntake-move(1,1);\ntake-move(1,-1);\ntake-move(-1,1);\ntake-move(-1,-1)".into()
}
