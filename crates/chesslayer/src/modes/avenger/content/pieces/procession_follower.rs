use super::PieceDefinition;
use crate::{
    AbilityCondition, AbilityDefinition, AbilityEffect, AbilityId, AbilityLimit, AbilityTargeting,
    AbilityTrigger, AutomaticTargetOrder, PieceType,
};

pub const PROCESSION_FOLLOWER: PieceType = 63;

pub(super) const LAST_RANK_REMOVAL: AbilityDefinition = AbilityDefinition {
    id: AbilityId("procession_last_rank_removal"),
    trigger: AbilityTrigger::AfterPieceAction,
    condition: AbilityCondition::AtLastRank,
    target: AbilityTargeting::EnemyNonroyal {
        range: None,
        player_prompt: "행렬의 신도: 제거할 적 비로얄 기물 선택",
        enemy_order: AutomaticTargetOrder::Board,
        recheck_on_choice: true,
    },
    effects: &[AbilityEffect::RemovePiece],
    limit: AbilityLimit::Unlimited,
};

pub const DEFINITION: PieceDefinition = PieceDefinition {
    pawn: true,
    abilities: &[LAST_RANK_REMOVAL],
    value: 10,
    description: "폰 행마. 마지막 랭크에서 승격하지 않고 적 비로얄 기물 하나를 선택해 제거합니다.",
    upgrades: &[super::UpgradeDefinition {
        target: super::HUNGRY_FOLLOWER,
        key: "hungry_follower",
        effect: "굶주린 신도(으)로 영구 강화합니다.",
        requirement: "살아 있는 기물 · 쉼터 행동 1회",
    }],
    initial_double_step: true,
    ..PieceDefinition::new(
        PROCESSION_FOLLOWER,
        "procession_follower",
        "행렬의 신도",
        movement,
    )
};

// Each piece keeps its complete movement script here. Coordinates are owner-relative.
fn movement() -> String {
    "move(0,1); enemy(-1,1) take(-1,1); enemy(1,1) take(1,1)".into()
}
