use super::{tempest_pawn, PieceDefinition};
use crate::content::pieces::PiecePresentation;
use crate::{ActiveAbilityDefinition, PieceType};

pub const TYPHOON_PAWN: PieceType = 99;

pub const DEFINITION: PieceDefinition = PieceDefinition {
    presentation: PiecePresentation {
        quick_special: Some("태풍 조정 · 태풍 폰을 제외한 템페스트·태풍 기물과 위치 교환"),
        ..PiecePresentation::new("템페스트 폰")
    },
    pawn: true,
    combat_profile: Some((crate::PieceClass::Pawn, 1)),
    active_abilities: &[ActiveAbilityDefinition::TYPHOON_SHIFT],
    value: 30,
    description: "템페스트 폰처럼 움직입니다. 태풍 조정으로 템페스트나 태풍 이름이 붙은 기물과 위치를 교환합니다. 태풍 폰끼리는 교환할 수 없습니다.",
    promotions: tempest_pawn::PROMOTIONS,
    ..PieceDefinition::new(TYPHOON_PAWN, "typhoon_pawn", "태풍 폰", tempest_pawn::movement)
};
