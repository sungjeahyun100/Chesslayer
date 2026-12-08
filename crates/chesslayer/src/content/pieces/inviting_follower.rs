use super::PieceDefinition;
use crate::content::pieces::PiecePresentation;
use crate::{
    AbilityCondition, AbilityDefinition, AbilityEffect, AbilityId, AbilityLimit, AbilityTargeting,
    AbilityTrigger, AutomaticTargetOrder, PieceType,
};

pub const INVITING_FOLLOWER: PieceType = 66;

const CORPSE_INVITATION: AbilityDefinition = AbilityDefinition {
    id: AbilityId("inviting_corpse_hunger"),
    trigger: AbilityTrigger::AfterCorpseCapture,
    condition: AbilityCondition::Always,
    target: AbilityTargeting::EnemyNonroyal {
        range: Some(2),
        player_prompt: "허기를 악화시킬 적 선택",
        enemy_order: AutomaticTargetOrder::Nearest,
        recheck_on_choice: true,
    },
    effects: &[AbilityEffect::GrantStatus(
        crate::content::statuses::StatusId::Hunger,
        1,
    )],
    limit: AbilityLimit::OncePerBattle,
    presentation: Some(super::presentation::INVITING_HUNGER),
};

pub const DEFINITION: PieceDefinition = PieceDefinition {
    presentation: PiecePresentation {
        movement_note: Some("폰 행마에 더해 전방 시체를 포획합니다."),
        quick_movement: Some("폰"),
        quick_special_from_description: true,
        passive_abilities: &[
            super::presentation::LAST_RANK_REMOVAL,
            super::presentation::FOLLOWER_JUMP_OVER,
            super::presentation::INVITING_HUNGER,
        ],
        ..PiecePresentation::new("폰 + 전방 시체 포획")
    },
    pawn: true,
    abilities: &[
        super::procession_follower::LAST_RANK_REMOVAL,
        CORPSE_INVITATION,
    ],
    value: 30,
    description: "굶주린 신도 능력 계승. 전투당 1회 시체 포획 후 2칸 이내 적 비로얄 하나의 허기를 한 단계 악화합니다.",
    initial_double_step: true,
    allows_ally_jump_over: true,
    ..PieceDefinition::new(INVITING_FOLLOWER, "inviting_follower", "초대의 신도", movement)
};

// Each piece keeps its complete movement script here. Coordinates are owner-relative.
fn movement() -> String {
    "move(0,1); enemy(-1,1) take(-1,1); enemy(1,1) take(1,1); piece-on(corpse,0,1) take(0,1)".into()
}
