use super::{bouncing_pawn, PieceDefinition};
use crate::content::pieces::{PassivePresentation, PiecePresentation};
use crate::PieceType;

pub const ELASTIC_BODY: PieceType = 100;

pub const DEFINITION: PieceDefinition = PieceDefinition {
    presentation: PiecePresentation {
        movement_note: Some("바운싱 폰처럼 움직이며 초기 랭크 첫 이동에서는 두 칸 전진할 수 있습니다."),
        quick_special: Some("이 기물에 반사하는 아군의 이동 마나 면제"),
        passive_abilities: &[
            PassivePresentation::new(
                "elastic_bounce",
                "↺",
                "완전탄성 반사",
                "아군 기물이 이 기물에 반사해 이동할 때 이동 마나를 소비하지 않습니다.",
                Some("아군 반사 시"),
            ),
        ],
        ..PiecePresentation::new("바운싱 폰")
    },
    pawn: true,
    value: 30,
    description: "바운싱 폰처럼 움직입니다. 아군 기물이 이 기물에 반사해 이동할 때 이동 마나를 소비하지 않습니다.",
    combat_profile: Some((crate::battle::PieceClass::Pawn, 1)),
    initial_double_step: true,
    promotions: bouncing_pawn::PROMOTIONS,
    ..PieceDefinition::new(ELASTIC_BODY, "elastic_body", "완전탄성체", bouncing_pawn::movement)
};
