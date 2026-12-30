use crate::battle::{BattleSetup, ENEMY, PLAYER};
use crate::content::{pieces, upgrades::upgrade_tree, Rng};
use crate::profile::StartingPosition;
use crate::save::BattleRulesSave;
use crate::{Battle, BattleOptions, BattleStart, Encounter, GameResult, Phase, PieceId};

pub(super) fn opening_is_safe(encounter: &Encounter, seed: u32) -> bool {
    let Ok(players) = StartingPosition::default_formation().materialize_roster() else {
        return false;
    };
    let [queen, king] = players.as_slice() else {
        return false;
    };
    let protected = [queen.id, king.id];
    let start = BattleStart {
        players,
        encounter: encounter.clone(),
    };
    let Ok(mut battle) = Battle::with_registered_rules(
        start,
        BattleOptions::default(),
        &mut Rng::new(seed),
        pieces::registry(),
        upgrade_tree(),
        BattleRulesSave::expedition(false),
        BattleSetup::Combat,
    ) else {
        return false;
    };
    protected_alive(&battle, protected)
        && battle.end_turn().is_ok()
        && safe_after_actions(&battle, protected, 2)
}

fn protected_alive(battle: &Battle, protected: [PieceId; 2]) -> bool {
    !matches!(battle.result(), GameResult::Win { winner: ENEMY, .. })
        && protected.into_iter().all(|id| {
            battle
                .piece_position(id)
                .is_some_and(|(_, piece)| piece.owner == PLAYER)
        })
}

// Leave the standard opening position in place and probe enemy actions through the
// combat rules, including automatic effects and any second opening action.
fn safe_after_actions(battle: &Battle, protected: [PieceId; 2], actions_left: u8) -> bool {
    if !protected_alive(battle, protected) {
        return false;
    }
    if battle.phase != Phase::Active || battle.turn != ENEMY {
        return true;
    }
    if let Some(choice) = battle.pending_choice() {
        return choice
            .targets
            .into_iter()
            .chain(choice.can_finish.then_some(0))
            .all(|id| {
                let mut next = battle.clone();
                next.resolve_choice(id).is_err()
                    || safe_after_actions(&next, protected, actions_left)
            });
    }
    if actions_left == 0 {
        return true;
    }
    for (index, piece) in battle.board.cells().iter().enumerate() {
        if !piece.is_some_and(|piece| piece.owner == ENEMY) {
            continue;
        }
        let Some(at) = battle.board.position(index) else {
            continue;
        };
        let Ok(candidates) = battle.generated_battle_actions(at) else {
            return false;
        };
        for candidate in candidates {
            let hit = battle
                .battle_action_hit_chance(candidate.action())
                .map(|chance| chance > 0);
            if let Ok(next) = candidate.project(hit, None, 0) {
                if !safe_after_actions(&next, protected, actions_left - 1) {
                    return false;
                }
            }
        }
    }
    true
}
