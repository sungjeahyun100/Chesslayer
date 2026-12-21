use super::PieceDefinition;
use crate::content::pieces::PiecePresentation;
use crate::battle::{ActiveAbilityDefinition, ShotObstacles, ShotPath, ShotProfile};
use crate::PieceType;

pub const MORTAR: PieceType = 71;

pub const DEFINITION: PieceDefinition = PieceDefinition {
    presentation: PiecePresentation {
        quick_special: Some("장애물 너머 2~5칸 포격"),
        ..PiecePresentation::new("직교 1칸")
    },
    active_abilities: &[ActiveAbilityDefinition::named_shot(
        ShotProfile {
            min_range: 2,
            obstacles: ShotObstacles::Ignore,
            ..ShotProfile::new(80, 0, 5, ShotPath::Lobbed)
        },
        "박격포 곡사",
        "2~5칸 거리의 대상을 중간 기물 너머로 포격합니다. 명중률은 80%입니다.",
    )
    .with_cooldown(3)],
    value: 60,
    description: "상하좌우 한 칸 이동·포획. 중간 기물 너머로 포격할 수 있습니다.",
    ..PieceDefinition::new(MORTAR, "mortar", "박격포병", movement)
};

// Each piece keeps its complete movement script here. Coordinates are owner-relative.
fn movement() -> String {
    "take-move(1,0);\ntake-move(-1,0);\ntake-move(0,-1);\ntake-move(0,1)".into()
}
