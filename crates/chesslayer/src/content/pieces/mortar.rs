use super::PieceDefinition;
use crate::content::pieces::{PassivePresentation, PiecePresentation};
use crate::battle::{ActiveAbilityDefinition, ShotObstacles, ShotPath, ShotProfile};
use crate::PieceType;

pub const MORTAR: PieceType = 71;

pub const DEFINITION: PieceDefinition = PieceDefinition {
    presentation: PiecePresentation {
        quick_special: Some("장애물 너머 2~5칸 포격 · 탄약 2"),
        passive_abilities: &[
            PassivePresentation::new(
                "mortar_profile",
                "⌖",
                "박격포 곡사",
                "2~5칸 거리에서 중간 기물을 뛰어넘어 포격합니다(명중 80%, 탄약 2 소모).",
                Some("사격 시"),
            ),
        ],
        ..PiecePresentation::new("직교 1칸")
    },
    active_abilities: &[ActiveAbilityDefinition::shot(ShotProfile {
        min_range: 2,
        ammo_cost: 2,
        obstacles: ShotObstacles::Ignore,
        ..ShotProfile::new(80, 0, 5, ShotPath::Lobbed)
    })],
    value: 60,
    description: "상하좌우 한 칸 이동·포획. 2~5칸 거리 포격은 중간 기물을 뛰어넘으며 명중률 80%, 탄약 2 소모.",
    ..PieceDefinition::new(MORTAR, "mortar", "박격포병", movement)
};

// Each piece keeps its complete movement script here. Coordinates are owner-relative.
fn movement() -> String {
    "take-move(1,0);\ntake-move(-1,0);\ntake-move(0,-1);\ntake-move(0,1)".into()
}
