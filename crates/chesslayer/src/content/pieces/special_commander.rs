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
                "special_commander_ward",
                "✝",
                "전투 개시 가호",
                "매 전투 시작 시 가호를 얻습니다.",
                Some("전투 시작 시"),
            ),
        ],
        ..PiecePresentation::new("킹")
    },
    starting_bonuses: crate::battle::KindPassive { ward: true },
    active_abilities: &[ActiveAbilityDefinition::named_shot(
        SHOT_PROFILE,
        "특수전 사격",
        SHOT_DESCRIPTION,
    )],
    value: 80,
    description: "킹 행마. 제자리에서 사격할 수 있으며 매 전투 시작 시 가호를 얻습니다.",
    ..PieceDefinition::new(SPECIAL_COMMANDER, "special_commander", "특수부대 지휘관", movement)
};

pub(super) const SHOT_DESCRIPTION: &str = "여덟 방향으로 5칸 이내를 사격합니다. 1칸 명중률은 95%이며, 멀어질수록 1칸당 4%p 감소합니다.";

// Each piece keeps its complete movement script here. Coordinates are owner-relative.
fn movement() -> String {
    "take-move(1,0);\ntake-move(-1,0);\ntake-move(0,-1);\ntake-move(0,1);\ntake-move(1,1);\ntake-move(1,-1);\ntake-move(-1,1);\ntake-move(-1,-1)".into()
}
