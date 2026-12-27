use super::{movement, PieceDefinition};
use crate::content::pieces::PiecePresentation;
use crate::{ActiveAbilityDefinition, PieceType};

pub const TEMPEST_KING: PieceType = 34;

pub const DEFINITION: PieceDefinition = PieceDefinition {
    presentation: PiecePresentation {
        quick_special: Some("적 기물 2기의 위치 교환"),
        ..PiecePresentation::new("킹")
    },
    combat_profile: Some((crate::PieceClass::Other, 0)),
    active_abilities: &[ActiveAbilityDefinition::reposition(false)],
    value: 10,
    description: "킹의 기본 행마를 사용합니다. 특수 능력으로 적 기물 2기의 위치를 교환합니다.",
    ..PieceDefinition::new(TEMPEST_KING, "tempest_king", "템페스트 킹", movement)
};

fn movement() -> String {
    movement::steps(&movement::all_directions())
}
