use super::PieceDefinition;
use crate::content::pieces::{PassivePresentation, PiecePresentation};
use super as pieces;
use crate::content::pieces::piece_name;
use crate::{
    ai::IntentPolicy, ActiveAbilityDefinition, Board, BossState, Piece, PieceId, PieceType,
    Position,
};
use std::collections::{HashMap, HashSet};

pub const TRIBAL_DICTATOR: PieceType = 82;

pub const DEFINITION: PieceDefinition = PieceDefinition {
    presentation: PiecePresentation {
        quick_special: Some("주변 사망 시 HP·행마 흡수 · 갈고리 반격 · 샷건"),
        passive_abilities: &[
            PassivePresentation::new(
                "dictator_dual_action",
                "⚔",
                "독재자의 이중 행동",
                "한 턴에 이동·포획 1회와 사격·재장전·제자리 능력 1회를 순서에 관계없이 사용합니다.",
                Some("매 턴"),
            ),
            PassivePresentation::new(
                "dictator_rip_and_tear",
                "♥",
                "찢고 죽여라",
                "제거 판정마다 HP가 1 감소(시작 5)하며, 주변 8칸에서 기물이 죽을 때마다 HP +1을 얻습니다.",
                Some("피격 / 주변 사망 시"),
            ),
            PassivePresentation::new(
                "dictator_imperial_learning",
                "♛",
                "제왕학",
                "주변 8칸에서 쓰러진 기물(시체 제외)의 행마법과 능력을 습득합니다.",
                Some("주변 사망 시"),
            ),
            PassivePresentation::new(
                "dictator_hook_counter",
                "⛓",
                "갈고리 반격",
                "피해를 입힌 공격자를 갈고리 대상으로 지정해 다음 적 턴에 자신의 곁으로 끌어옵니다.",
                Some("피격 시"),
            ),
        ],
        ..PiecePresentation::new("킹")
    },
    royal: true,
    monster_only: true,
    boss: Some(initial_state),
    enemy_policy: Some(crate::ai::EnemyPolicy::TribalDictator),
    enemy_intents: Some(IntentPolicy::Uniform),
    active_abilities: &[ActiveAbilityDefinition::boss_shot(crate::battle::shooting_profile::DICTATOR_PROFILE), ActiveAbilityDefinition::BOSS_RELOAD],
    value: 150,
    description: "최종 보스 전용 로얄. 킹 행마. 한 턴에 이동·포획 1회와 사격·재장전·제자리 능력 1회를 순서에 관계없이 사용합니다. 제거 판정마다 HP -1(시작 5), 주변 8칸의 죽음마다 HP +1과 행마 습득. 공격자를 갈고리로 지정해 다음 턴에 끌어옵니다. 3갈래 샷건은 2발 장전됩니다.",
    ..PieceDefinition::new(TRIBAL_DICTATOR, "tribal_dictator", "부족의 독재자", movement)
};

pub(crate) const MAGAZINE: u8 = 2;

fn initial_state() -> BossState {
    BossState {
        hp: 5,
        max_health: 5,
        ammo: MAGAZINE,
        hook: None,
        movement_used: false,
        special_used: false,
    }
}

pub(crate) fn hit_boss(
    boss: &mut Option<BossState>,
    events: &mut Vec<String>,
    board: &Board,
    victim: Piece,
    attacker: Option<PieceId>,
    damage: i32,
) -> bool {
    let Some(state) = boss.as_mut() else {
        return true;
    };
    state.max_health = state.max_health.max(state.hp);
    state.hp = state.hp.saturating_sub(damage.max(0));
    events.push(format!(
        "부족의 독재자 HP -{damage} · 현재 {}.",
        state.hp.max(0)
    ));
    if state.hp <= 0 {
        state.hook = None;
        return true;
    }
    if let Some(id) = attacker.filter(|id| *id != victim.id) {
        if board.cells().iter().flatten().any(|p| p.id == id) {
            state.hook = Some(id);
            events.push(format!(
                "갈고리 반격: 기물 #{id}에 갈고리가 박혔습니다. 다음 적 턴에 끌어옵니다."
            ));
        }
    }
    false
}

pub(crate) fn death_near_boss(
    boss: &mut Option<BossState>,
    absorbed: &mut HashMap<PieceId, HashSet<PieceType>>,
    events: &mut Vec<String>,
    boss_id: PieceId,
    board: &Board,
    victim: Piece,
    at: Position,
) {
    if victim.id == boss_id {
        return;
    }
    let Some(state) = boss.as_mut() else { return };
    if state.hp <= 0 {
        return;
    }
    let Some((index, _)) = board
        .cells()
        .iter()
        .enumerate()
        .find(|(_, p)| p.is_some_and(|p| p.id == boss_id))
    else {
        return;
    };
    let boss_at = Position::new(
        (index % board.width()) as i32,
        (index / board.width()) as i32,
    );
    if (boss_at.file - at.file)
        .abs()
        .max((boss_at.rank - at.rank).abs())
        != 1
    {
        return;
    }
    state.hp = state.hp.saturating_add(1);
    state.max_health = state.max_health.max(state.hp);
    events.push(format!(
        "찢고 죽여라: {}의 죽음으로 HP +1 · 현재 {}.",
        piece_name(victim.kind),
        state.hp
    ));
    if victim.kind != pieces::CORPSE && absorbed.entry(boss_id).or_default().insert(victim.kind) {
        events.push(format!(
            "제왕학: {}의 행마를 습득했습니다.",
            piece_name(victim.kind)
        ));
    }
}

// Each piece keeps its complete movement script here. Coordinates are owner-relative.
fn movement() -> String {
    "take-move(1,0);\ntake-move(-1,0);\ntake-move(0,-1);\ntake-move(0,1);\ntake-move(1,1);\ntake-move(1,-1);\ntake-move(-1,1);\ntake-move(-1,-1);".into()
}
