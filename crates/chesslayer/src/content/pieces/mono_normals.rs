use super::{
    centaur, corpse, king, vanguard_commander, PassivePresentation, PieceDefinition, PieceLayer,
    PiecePresentation,
};
use crate::ai::{intent::WeightedIntent, EnemyIntent, IntentPolicy};
use crate::{
    AbilityCondition, AbilityDefinition, AbilityEffect, AbilityId, AbilityLimit, AbilityTargeting,
    AbilityTrigger, ActiveAbilityDefinition, ActiveAbilityId, Battle, PieceType,
};
use std::collections::BTreeMap;

pub const PRIME_MINISTER: PieceType = 112;
pub const GUARDSMAN: PieceType = 113;
pub const BARRIER: PieceType = 114;
pub const SLIME: PieceType = 115;
pub const MONSTER: PieceType = 116;

pub const PRIME_MINISTER_DEFINITION: PieceDefinition = PieceDefinition {
    presentation: PiecePresentation {
        public_codex: true,
        movement_only: true,
        movement_archetype: vanguard_commander::DEFINITION.presentation.movement_archetype,
        quick_movement: vanguard_commander::DEFINITION.presentation.quick_movement,
        ..PiecePresentation::EMPTY
    },
    starting_stats: Some((1, 1)),
    description: "한 행동에 킹처럼 최대 두 칸 이동합니다. 두 번째 걸음은 직진하거나 좌우 45도로 꺾으며 포획하면 멈춥니다.",
    ..PieceDefinition::new(
        PRIME_MINISTER, "prime_minister", "국무총리", vanguard_commander::DEFINITION.movement,
    )
};

pub const GUARDSMAN_DEFINITION: PieceDefinition = PieceDefinition {
    presentation: PiecePresentation {
        public_codex: true,
        quick_special_from_description: true,
        ..PiecePresentation::new("킹")
    },
    starting_stats: Some((2, 1)),
    active_abilities: &[ActiveAbilityDefinition::BUILD_BARRIER],
    enemy_intents: Some(IntentPolicy::Random(&[
        WeightedIntent {
            intent: EnemyIntent::Move,
            weight: 1,
            condition: Some(|b, round, used| !should_build(b, round, used)),
        },
        WeightedIntent {
            intent: EnemyIntent::Ability {
                ability: ActiveAbilityId::BuildBarrier,
            },
            weight: 1,
            condition: Some(should_build),
        },
    ])),
    description: "이동 대신 주변 8칸 중 빈 칸 하나에 파괴할 수 없는 방벽을 설치하고 턴을 마칩니다.",
    ..PieceDefinition::new(GUARDSMAN, "guardsman", "가드맨", king::DEFINITION.movement)
};

// Only the AI waits two rounds between builds. Keep a way out and take adjacent fights.
fn should_build(battle: &Battle, round: u32, used: &BTreeMap<ActiveAbilityId, u32>) -> bool {
    if used
        .get(&ActiveAbilityId::BuildBarrier)
        .is_some_and(|last| round.saturating_sub(*last) < 3)
    {
        return false;
    }
    let Some((from, guard)) = battle.piece_position(battle.royal_id) else {
        return false;
    };
    let mut empty = 0;
    for &(dx, dy) in super::movement::ALL_DIRECTIONS {
        let at = crate::Position::new(from.file + dx, from.rank + dy);
        if !battle.board.contains_base(at) {
            continue;
        }
        match battle.board.piece_at(at) {
            Ok(Some(piece)) if piece.owner == 1 - guard.owner => return false,
            Ok(None) => empty += 1,
            _ => {}
        }
    }
    empty >= 2
}

const WALL: &str =
    "이동·포획·피해·파괴가 불가능합니다. 일반 이동 경로를 막으며 도약으로 넘을 수 있습니다.";

pub const BARRIER_DEFINITION: PieceDefinition = PieceDefinition {
    presentation: PiecePresentation {
        public_codex: true,
        quick_special_from_description: true,
        passive_abilities: &[
            PassivePresentation::new("barrier", "▦", "불괴", WALL, Some("상시")).in_compendium(),
        ],
        ..PiecePresentation::new("이동 불가")
    },
    can_act: false,
    capture_condition: crate::battle::CaptureCondition::Custom(|_| false),
    starting_stats: Some((1, 0)),
    value: 0,
    description: WALL,
    ..PieceDefinition::new(BARRIER, "barrier", "방벽", corpse::DEFINITION.movement)
};

const SPLIT: &str = "피해를 받고 살아남으면 다음 자기 턴 시작에 인접한 빈 칸 하나에 현재 체력과 공격력이 같은 슬라임을 소환합니다. 여러 번 맞아도 한 번만 분열하며 빈 칸이 없으면 건너뜁니다.";
const PENDING_SPLIT: super::LayerId = 1;

pub const SLIME_DEFINITION: PieceDefinition = PieceDefinition {
    presentation: PiecePresentation {
        public_codex: true,
        quick_special_from_description: true,
        passive_abilities: &[PassivePresentation::new("slime_split", "◉", "분열", SPLIT, Some("피격 후 다음 자기 턴 시작")).in_compendium()],
        ..PiecePresentation::new("킹 + 나이트")
    },
    starting_stats: Some((8, 1)),
    abilities: &[AbilityDefinition {
        id: AbilityId("prepare_split"),
        trigger: AbilityTrigger::OnDamaged,
        condition: AbilityCondition::Always,
        target: AbilityTargeting::Actor,
        effects: &[AbilityEffect::TransitionLayer(PENDING_SPLIT)],
        limit: AbilityLimit::Unlimited,
        presentation: None,
    }],
    // This layer is the saved, per-piece pending flag. Further hits cannot stack it.
    layers: &[PieceLayer {
        description: Some("분열 대기 중입니다. 다음 자기 턴 시작에 인접한 빈 칸에 현재 체력과 공격력이 같은 슬라임을 한 기 소환합니다."),
        abilities: Some(&[AbilityDefinition {
            id: AbilityId("slime_split"),
            trigger: AbilityTrigger::OnTurnStart,
            condition: AbilityCondition::Always,
            target: AbilityTargeting::Actor,
            // Turn-start reactions do not spend an action. Consume the flag even if surrounded.
            effects: &[AbilityEffect::TransitionLayer(0), AbilityEffect::DuplicateAdjacent],
            limit: AbilityLimit::Unlimited,
            presentation: None,
        }]),
        ..PieceLayer::new(PENDING_SPLIT)
    }],
    description: SPLIT,
    ..PieceDefinition::new(SLIME, "slime", "슬라임", centaur::DEFINITION.movement)
};

const SHOCK: &str =
    "포획한 뒤 자신의 주변 8칸에 있는 모든 기물에 아군과 적군을 가리지 않고 피해를 1 줍니다.";

const SHOCKWAVE: AbilityDefinition = AbilityDefinition {
    id: AbilityId("monster_shockwave"),
    trigger: AbilityTrigger::OnCapture,
    condition: AbilityCondition::Always,
    target: AbilityTargeting::Actor,
    effects: &[AbilityEffect::DamageAdjacent(1)],
    limit: AbilityLimit::Unlimited,
    presentation: None,
};

pub const MONSTER_DEFINITION: PieceDefinition = PieceDefinition {
    presentation: PiecePresentation {
        public_codex: true,
        quick_special_from_description: true,
        passive_abilities: &[PassivePresentation::new(
            "monster_shockwave",
            "✷",
            "충격파",
            SHOCK,
            Some("포획 시"),
        )
        .in_compendium()],
        ..PiecePresentation::new("킹 + 나이트")
    },
    starting_stats: Some((3, 3)),
    abilities: &[
        SHOCKWAVE,
        AbilityDefinition {
            trigger: AbilityTrigger::AfterCorpseCapture,
            ..SHOCKWAVE
        },
    ],
    description: SHOCK,
    ..PieceDefinition::new(MONSTER, "monster", "괴물", centaur::DEFINITION.movement)
};
