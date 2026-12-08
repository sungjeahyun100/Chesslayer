use super::PieceDefinition;
use crate::content::pieces::PiecePresentation;
use crate::{ActiveAbilityDefinition, PieceType};

use crate::content::statuses::StatusId;
use crate::{AbilityDefinition, AbilityEffect, AbilityTargeting};

pub const SLAUGHTER_CART: PieceType = 53;

pub(super) const COLLECT_BAG: AbilityDefinition = AbilityDefinition::corpse(
    "cart_collect_bag",
    AbilityTargeting::Actor,
    &[AbilityEffect::GrantStatus(StatusId::CorpseBags, 1)],
)
.with_presentation(super::presentation::COLLECT_CORPSE_BAG);

pub const DEFINITION: PieceDefinition = PieceDefinition {
    presentation: PiecePresentation {
        quick_special_from_description: true,
        passive_abilities: &[
            super::presentation::BUTCHER_SUPPLIES,
            super::presentation::COLLECT_CORPSE_BAG,
        ],
        ..PiecePresentation::new("룩")
    },
    follower_jump: Some(super::funeral_cart::FOLLOWER_JUMP),
    abilities: &[super::butcher_cart::CORPSE_SUPPLIES, COLLECT_BAG],
    active_abilities: &[ActiveAbilityDefinition::CORPSE_THROW],
    value: 70,
    description: "운구 수레 능력 계승. 시체 포획 시 시체자루 1을 얻습니다. 시체 투척: 시체자루 1을 소모해 직선 경로의 한 칸에 2라운드 역병을 생성합니다.",
    ..PieceDefinition::new(SLAUGHTER_CART, "slaughter_cart", "살육의 수레", movement)
};

// Each piece keeps its complete movement script here. Coordinates are owner-relative.
fn movement() -> String {
    "label(1) piece-on(corpse,1,0) jne(2) {take(1,0)} anchor(1,0) jmp(1) label(2) take-move(1,0) jmp(1);\nlabel(1) piece-on(corpse,-1,0) jne(2) {take(-1,0)} anchor(-1,0) jmp(1) label(2) take-move(-1,0) jmp(1);\nlabel(1) piece-on(corpse,0,-1) jne(2) {take(0,-1)} anchor(0,-1) jmp(1) label(2) take-move(0,-1) jmp(1);\nlabel(1) piece-on(corpse,0,1) jne(2) {take(0,1)} anchor(0,1) jmp(1) label(2) take-move(0,1) jmp(1)".into()
}
