use super::{movement, PieceDefinition};
use crate::content::pieces::{PassivePresentation, PiecePresentation};
use crate::PieceType;

pub const EMPEROR: PieceType = 31;

pub const DEFINITION: PieceDefinition = PieceDefinition {
    presentation: PiecePresentation {
        quick_special: Some("직접 포획한 기물의 행마 흡수"),
        passive_abilities: &[
            PassivePresentation::new(
                "absorb_captured_movement",
                "♛",
                "행마 흡수 · 선공권",
                "직접 포획한 기물의 행마법을 해당 전투 동안 흡수하며 선공권을 가집니다.",
                Some("직접 포획 시"),
            ),
        ],
        ..PiecePresentation::new("킹")
    },
    monster_only: true,
    passive_abilities: &[super::PassiveAbility::AbsorbCapturedMovement, super::PassiveAbility::Initiative],
    value: 100,
    description:
        "킹처럼 움직입니다. 직접 포획한 기물의 행마법을 전투 동안 흡수하며 선공권을 가집니다.",
    ..PieceDefinition::new(EMPEROR, "emperor", "제왕", movement)
};

fn movement() -> String {
    movement::steps(&movement::all_directions())
}
