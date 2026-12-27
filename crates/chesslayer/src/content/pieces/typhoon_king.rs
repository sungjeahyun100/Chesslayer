use super::{movement, PieceDefinition};
use crate::content::pieces::PiecePresentation;
use crate::{ActiveAbilityDefinition, PieceType};

pub const TYPHOON_KING: PieceType = 98;
pub const DEFINITION: PieceDefinition = PieceDefinition {
    presentation: PiecePresentation {
        quick_special: Some("적 기물 2~6기의 위치 뒤섞기"),
        ..PiecePresentation::new("킹")
    },
    combat_profile: Some((crate::PieceClass::Other, 0)),
    active_abilities: &[ActiveAbilityDefinition::reposition(true)],
    value: 10,
    description:
        "킹의 기본 행마를 사용합니다. 특수 능력으로 적 기물 2~6기의 위치를 무작위로 뒤섞습니다.",
    ..PieceDefinition::new(TYPHOON_KING, "typhoon_king", "태풍 킹", movement)
};

fn movement() -> String {
    movement::steps(&movement::all_directions())
}
