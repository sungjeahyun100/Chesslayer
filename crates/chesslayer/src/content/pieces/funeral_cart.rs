use super::PieceDefinition;
use crate::content::pieces::PiecePresentation;
use crate::PieceType;

pub const FUNERAL_CART: PieceType = 52;

pub(super) const FOLLOWER_JUMP: super::FollowerJump = super::FollowerJump {
    directions: super::movement::ORTHOGONAL,
    max_distance: None,
    passes_corpses: true,
};

pub const DEFINITION: PieceDefinition = PieceDefinition {
    presentation: PiecePresentation {
        movement_note: Some("룩 행마에 더해 직선 이동 경로 위의 시체를 통과할 수 있습니다."),
        quick_movement: Some("룩"),
        quick_special_from_description: true,
        passive_abilities: &[
            super::presentation::BUTCHER_SUPPLIES,
        ],
        ..PiecePresentation::new("룩 (시체 통과)")
    },
    follower_jump: Some(FOLLOWER_JUMP),
    abilities: &[super::butcher_cart::CORPSE_SUPPLIES],
    value: 60,
    description: "도살 수레 능력 계승. 직선 이동 경로의 시체를 통과할 수 있습니다.",
    ..PieceDefinition::new(FUNERAL_CART, "funeral_cart", "운구 수레", movement)
};

// Each piece keeps its complete movement script here. Coordinates are owner-relative.
fn movement() -> String {
    "label(1) piece-on(corpse,1,0) jne(2) {take(1,0)} anchor(1,0) jmp(1) label(2) take-move(1,0) jmp(1);\nlabel(1) piece-on(corpse,-1,0) jne(2) {take(-1,0)} anchor(-1,0) jmp(1) label(2) take-move(-1,0) jmp(1);\nlabel(1) piece-on(corpse,0,-1) jne(2) {take(0,-1)} anchor(0,-1) jmp(1) label(2) take-move(0,-1) jmp(1);\nlabel(1) piece-on(corpse,0,1) jne(2) {take(0,1)} anchor(0,1) jmp(1) label(2) take-move(0,1) jmp(1)".into()
}
