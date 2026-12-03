//! Material, position and tactical move ordering shared by the encounter policies.
use super::WIN;
use crate::{
    battle::{ENEMY, PLAYER},
    content::pieces,
    Battle, BattleAction, GameResult,
};

pub(super) fn tactical_value(
    battle: &Battle,
    action: &BattleAction,
    include_friendly: bool,
    royal_value: impl Fn(crate::PieceId) -> i32,
) -> i32 {
    battle
        .action_target_chances(action)
        .into_iter()
        .filter_map(|(at, chance)| {
            let victim = battle.board.piece_at(at).ok().flatten()?;
            if !include_friendly && victim.owner == battle.turn {
                return None;
            }
            let mut value = if battle.is_royal_piece(victim.id) {
                royal_value(victim.id)
            } else {
                pieces::definition(victim.kind).map_or(10, |d| d.value) * 10
            };
            if battle.has_ward(victim.id) {
                value /= 4;
            }
            value = value * i32::from(chance.unwrap_or(100)) / 100;
            Some(if victim.owner == battle.turn {
                -value
            } else {
                value
            })
        })
        .sum()
}

pub(super) fn evaluate(
    battle: &Battle,
    guarded: bool,
    enemy_bonus: impl FnOnce(&[usize]) -> i32,
) -> i32 {
    if let GameResult::Win { winner, .. } = battle.result {
        return if winner == battle.turn { WIN } else { -WIN };
    }
    let mut enemy = 0;
    let mut player = 0;
    let mut enemy_royals = 0;
    let mut enemy_royal_cells = Vec::new();
    let mut player_royal_cells = Vec::new();
    for (i, piece) in battle.board.cells().iter().enumerate() {
        if let Some(p) = piece {
            if battle.is_royal_piece(p.id) {
                if p.owner == ENEMY {
                    enemy_royal_cells.push(i);
                } else if p.owner == PLAYER && battle.enemy_racing_goal.is_none() {
                    player_royal_cells.push(i);
                }
            }
        }
    }
    for (i, piece) in battle.board.cells().iter().enumerate() {
        let Some(p) = piece else {
            continue;
        };
        let status = battle.status(p.id);
        let is_royal = battle.is_royal_piece(p.id);
        let base =
            pieces::definition(p.kind).map_or(10, |d| d.value) * if guarded { 12 } else { 9 };
        let activity = 7 - ((i % 8) as i32 - 3).abs() - ((i / 8) as i32 - 3).abs();
        let opposing_royals = if p.owner == ENEMY {
            &player_royal_cells
        } else {
            &enemy_royal_cells
        };
        let pressure = if is_royal {
            0
        } else {
            opposing_royals
                .iter()
                .map(|&target| {
                    ((i % 8) as i32 - (target % 8) as i32).abs()
                        + ((i / 8) as i32 - (target / 8) as i32).abs()
                })
                .min()
                .map_or(0, |distance| (10 - distance).max(0))
        };
        let support = if !is_royal {
            0
        } else {
            battle
                .board
                .cells()
                .iter()
                .enumerate()
                .filter(|(j, ally)| {
                    ally.is_some_and(|other| other.owner == p.owner && other.id != p.id)
                        && ((i % 8) as i32 - (j % 8) as i32).abs() <= 1
                        && ((i / 8) as i32 - (j / 8) as i32).abs() <= 1
                })
                .count() as i32
        };
        let stats = battle.stats(p.id);
        // A planted mark threatens the bearer even after it moves. Discount its
        // potential HP loss until the Queen actually spends a turn igniting it.
        let ignition_risk = if status.explosive {
            stats.health.clamp(0, pieces::killer_queen::IGNITION_DAMAGE) * 30
        } else {
            0
        };
        let value = base
            + (stats.health.clamp(1, 10_000) - 1) * 60
            + (stats.attack.clamp(1, 10_000) - 1) * 40
            + activity * if guarded { 2 } else { 5 }
            + pressure * if guarded { 1 } else { 4 }
            + support * if guarded { 16 } else { 6 }
            + i32::from(status.agility) * 25
            + i32::from(status.blessing) * 30
            - i32::from(status.incapacitated) * 60
            - i32::from(status.weakness) * 15
            + i32::from(battle.has_ward(p.id)) * 25
            - ignition_risk;
        if p.owner == ENEMY {
            enemy += value;
            if battle.is_enemy_royal(p.id) {
                enemy_royals += 1;
            }
        } else if p.owner == PLAYER {
            player += value;
        }
    }
    // Every remaining enemy royal is a separate victory objective.
    // Non-boss royals already decide the game on capture. A survival bonus here
    // made their guardians avoid useful trades; bosses retain that positional bias.
    let mut score = enemy - player + enemy_royals * if guarded { 300 } else { 0 };
    if let Some(goal) = battle.enemy_racing_goal {
        score += enemy_royal_cells
            .iter()
            .map(|&cell| (7 - (goal - (cell / 8) as i32).abs()) * 180)
            .max()
            .unwrap_or(0);
    }
    score += enemy_bonus(&player_royal_cells);
    if battle.turn == ENEMY {
        score
    } else {
        -score
    }
}
