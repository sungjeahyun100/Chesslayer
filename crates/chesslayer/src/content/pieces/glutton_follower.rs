use super::PieceDefinition;
use crate::content::pieces::PiecePresentation;
use crate::{
    AbilityCondition, AbilityDefinition, AbilityEffect, AbilityId, AbilityLimit, AbilityTargeting,
    AbilityTrigger, PieceType,
};

pub const GLUTTON_FOLLOWER: PieceType = 65;

const CORPSE_REWARD: AbilityDefinition = AbilityDefinition {
    id: AbilityId("glutton_corpse_reward"),
    trigger: AbilityTrigger::AfterCorpseCapture,
    condition: AbilityCondition::Always,
    target: AbilityTargeting::Actor,
    effects: &[AbilityEffect::GrantFreeMoves(1)],
    limit: AbilityLimit::Unlimited,
    presentation: Some(super::presentation::GLUTTON_REWARD),
};

pub const DEFINITION: PieceDefinition = PieceDefinition {
    presentation: PiecePresentation {
        movement_note: Some("폰 행마에 더해 전방 시체를 포획합니다."),
        quick_movement: Some("폰"),
        quick_special_from_description: true,
        passive_abilities: &[
            super::presentation::LAST_RANK_REMOVAL,
            super::presentation::FOLLOWER_JUMP_OVER,
            super::presentation::GLUTTON_REWARD,
        ],
        ..PiecePresentation::new("폰 + 전방 시체 포획")
    },
    pawn: true,
    abilities: &[super::procession_follower::LAST_RANK_REMOVAL, CORPSE_REWARD],
    value: 30,
    description: "굶주린 신도 능력 계승. 시체를 포획할 때마다 이번 턴 무료 이동 1회를 얻습니다.",
    initial_double_step: true,
    allows_ally_jump_over: true,
    ..PieceDefinition::new(
        GLUTTON_FOLLOWER,
        "glutton_follower",
        "탐식의 신도",
        movement,
    )
};

// Each piece keeps its complete movement script here. Coordinates are owner-relative.
fn movement() -> String {
    "move(0,1); enemy(-1,1) take(-1,1); enemy(1,1) take(1,1); piece-on(corpse,0,1) take(0,1)".into()
}
