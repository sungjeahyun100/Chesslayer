use super::{bouncing_pawn, PieceDefinition};
use crate::PieceType;

pub const ELASTIC_BODY: PieceType = 100;

pub const DEFINITION: PieceDefinition = PieceDefinition {
    pawn: true,
    value: 30,
    description: "바운싱 폰처럼 움직입니다. 아군 기물이 이 기물에 반사해 이동할 때 행마권을 소비하지 않습니다.",
    combat_profile: Some((crate::battle::PieceClass::Pawn, 1)),
    initial_double_step: true,
    promotions: bouncing_pawn::PROMOTIONS,
    ..PieceDefinition::new(ELASTIC_BODY, "elastic_body", "완전탄성체", bouncing_pawn::movement)
};
