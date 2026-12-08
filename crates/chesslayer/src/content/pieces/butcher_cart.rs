use super::PieceDefinition;
use crate::content::pieces::PiecePresentation;
use crate::PieceType;

use crate::{AbilityDefinition, AbilityEffect, AbilityTargeting};

pub const BUTCHER_CART: PieceType = 51;

pub(super) const CORPSE_SUPPLIES: AbilityDefinition = AbilityDefinition::corpse(
    "cart_corpse_supplies",
    AbilityTargeting::Actor,
    &[AbilityEffect::PlayerResources { draw: 1, mana: 1 }],
)
.with_presentation(super::presentation::BUTCHER_SUPPLIES);

pub const DEFINITION: PieceDefinition = PieceDefinition {
    presentation: PiecePresentation {
        quick_special_from_description: true,
        passive_abilities: &[
            super::presentation::BUTCHER_SUPPLIES,
        ],
        ..PiecePresentation::new("룩")
    },
    follower_jump: Some(super::FollowerJump {
        directions: super::movement::ORTHOGONAL,
        max_distance: None,
        passes_corpses: false,
    }),
    abilities: &[CORPSE_SUPPLIES],
    value: 50,
    description: "룩 행마. 시체 포획 시 카드 1장을 뽑고 마나 1을 얻습니다.",
    ..PieceDefinition::new(BUTCHER_CART, "butcher_cart", "도살 수레", movement)
};

// Each piece keeps its complete movement script here. Coordinates are owner-relative.
fn movement() -> String {
    "take-move(1,0) repeat(1);\ntake-move(-1,0) repeat(1);\ntake-move(0,-1) repeat(1);\ntake-move(0,1) repeat(1)".into()
}
