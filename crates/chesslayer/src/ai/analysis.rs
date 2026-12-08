//! Board relationships obtained from battle candidates and bounded rule-engine probes.

use super::{
    evaluation::{base_value, health_loss},
    legal,
};
use crate::{
    battle::{GeneratedBattleAction, ENEMY, PLAYER},
    content::pieces,
    ActiveAbilityId, Battle, BattleAction, Error, GameResult, Phase, Piece, PlayerId, Position,
};

pub(super) const SCALE: i32 = 10_000;
const ATTACK_PROBES: usize = 3;

#[derive(Default)]
pub(super) struct PositionAnalysis {
    pub(super) tactical: i32,
    pub(super) access: i32,
    pub(super) mobility: i32,
    pub(super) space: i32,
    pub(super) risk: i32,
}

#[derive(Clone, Copy, Default)]
pub(super) struct ActionHint {
    pub(super) attack: bool,
    pub(super) priority: i32,
    targets: u128,
}

pub(super) fn action_hint(battle: &Battle, action: &BattleAction) -> ActionHint {
    let mut hint = impact_hint(battle, action);
    let from = action.from();
    let to = action.destination();
    if to != from {
        let gain = battle
            .board
            .piece_at(from)
            .ok()
            .flatten()
            .filter(|piece| piece.owner == ENEMY && battle.is_enemy_royal(piece.id))
            .and(battle.enemy_racing_goal)
            .map_or_else(
                || {
                    nearest_opponent(battle, battle.turn, from)
                        - nearest_opponent(battle, battle.turn, to)
                },
                |rank| (rank - from.rank).abs() - (rank - to.rank).abs(),
            );
        hint.priority += 6 * gain;
    }
    hint
}

fn impact_hint(battle: &Battle, action: &BattleAction) -> ActionHint {
    let mut hint = ActionHint::default();
    let from = action.from();
    let Some(actor) = battle.board.piece_at(from).ok().flatten() else {
        return hint;
    };
    let attack = match action {
        BattleAction::Move(_) => Some(battle.stats(actor.id).attack.max(0)),
        BattleAction::Ability(ability) if ability.id == ActiveAbilityId::Vampirism => Some(2),
        BattleAction::Ability(ability) if ability.id == ActiveAbilityId::UnequalExchange => Some(1),
        _ => None,
    };
    let mut add_target = |at, chance: Option<u8>| {
        let Some(index) = battle.board.index(at) else {
            return;
        };
        let mask = 1u128 << index;
        if hint.targets & mask != 0 {
            return;
        }
        let Some(victim) = battle.board.cells()[index]
            .filter(|p| p.owner != actor.owner && p.kind != pieces::CORPSE)
        else {
            return;
        };
        hint.targets |= mask;
        let value = if objective(battle, victim) {
            10_000
        } else {
            base_value(battle, victim.kind).max(1)
        };
        // Direct contact is a ranking hint. Actual damage, protections, and
        // secondary effects are determined by the projected engine transition.
        let effectiveness = if battle.has_ward(victim.id) {
            20
        } else if let Some(attack) = attack {
            let health = battle.stats(victim.id).health.max(1);
            (100i64 * i64::from(attack.min(health)) / i64::from(health)) as i32
        } else {
            100
        };
        hint.priority += value * effectiveness * i32::from(chance.unwrap_or(100)) / 10_000;
    };
    for (at, chance) in battle.action_target_chances(action) {
        add_target(at, chance);
    }
    match action {
        BattleAction::Ability(ability) if ability.id != ActiveAbilityId::Whirlwind => {
            let (chance, area, paths) = battle.ability_preview(ability);
            for at in area.into_iter().chain(paths.into_iter().flatten()) {
                add_target(at, chance);
            }
        }
        _ => {}
    }
    let destination = action.destination();
    let reaches_goal = destination != from
        && ((actor.owner == ENEMY
            && battle.is_enemy_royal(actor.id)
            && battle.enemy_racing_goal == Some(destination.rank))
            || battle
                .piece_definition(actor.kind)
                .and_then(|definition| definition.movement_goal)
                .is_some_and(|goal| goal(actor, destination).is_some()));
    hint.attack = hint.targets != 0 || reaches_goal;
    if reaches_goal {
        hint.priority += SCALE * 2;
    }

    if let BattleAction::Ability(_) = action {
        hint.priority += 12;
    }
    if let BattleAction::Move(movement) = action {
        if movement
            .steps()
            .last()
            .is_some_and(|s| s.transition.is_some())
        {
            hint.priority += 18;
        }
    }
    hint
}

impl PositionAnalysis {
    pub(super) fn new(
        battle: &Battle,
        current_candidates: Option<&[GeneratedBattleAction<'_>]>,
        legacy: bool,
    ) -> Result<Self, Error> {
        if battle.phase != Phase::Active || battle.pending_choice().is_some() {
            return Ok(Self::default());
        }
        let current = SideAnalysis::new(battle, current_candidates, legacy)?;
        let mut passed = battle.clone();
        passed.end_turn()?;
        let other = if passed.phase == Phase::Active && passed.turn != battle.turn {
            SideAnalysis::new(&passed, None, legacy)?
        } else {
            SideAnalysis::default()
        };
        let (enemy, player) = if battle.turn == ENEMY {
            (current, other)
        } else {
            (other, current)
        };

        // A real attack already reflects its damage and any contact retaliation.
        // Approach measures routes for pieces without a current attack.
        let passes_to_win = matches!(passed.result, GameResult::Win { winner: ENEMY, .. });
        let tactical = if passes_to_win {
            SCALE * 3 / 4
        } else if battle.turn == ENEMY {
            enemy.attack
        } else {
            enemy.attack * 3 / 4
        } + floor_one_pressure(battle, &enemy);
        let player_space = (player.movements | player.targets).count_ones() as i32;
        let exposure = if battle.turn == ENEMY {
            let can_evade = enemy
                .evasion
                .iter()
                .any(|&(from, to)| from & player.targets != 0 && to & player.movements == 0);
            let can_remove_attacker = enemy.targets & player.attackers != 0;
            player.attack
                * if can_evade || can_remove_attacker {
                    1
                } else {
                    3
                }
                / 4
        } else {
            player.attack
        };
        let passes_to_loss = matches!(passed.result, GameResult::Win { winner: PLAYER, .. });
        Ok(Self {
            tactical,
            access: enemy.access,
            mobility: (enemy.movements.count_ones() as i32).min(12) * SCALE / 12,
            space: (32 - player_space.min(32)) * SCALE / 32,
            risk: exposure.max(if passes_to_loss { SCALE } else { 0 }),
        })
    }
}

fn floor_one_pressure(battle: &Battle, enemy: &SideAnalysis) -> i32 {
    let stopped_turns = battle.time_stop().map_or(0, |effect| i32::from(effect.remaining));
    let time = stopped_turns * (SCALE / 40 + enemy.attack.max(enemy.access) / 32);
    let cells = battle.board.base_cells();
    let has_ghost = cells.iter().flatten()
        .any(|piece| piece.owner == ENEMY && piece.kind == pieces::PREGNANT_GHOST);
    let corpses = if has_ghost {
        let corpses = cells.iter().flatten().filter(|piece| piece.kind == pieces::CORPSE).count();
        let targets = cells.iter().flatten()
            .filter(|piece| piece.owner == PLAYER && !battle.is_royal_piece(piece.id)).count();
        corpses.min(targets).min(4) as i32 * SCALE / 100
    } else {
        0
    };
    time + corpses
}

#[derive(Default)]
struct SideAnalysis {
    attack: i32,
    access: i32,
    movements: u128,
    targets: u128,
    attackers: u128,
    evasion: Vec<(u128, u128)>,
}

impl SideAnalysis {
    fn new(
        battle: &Battle,
        known: Option<&[GeneratedBattleAction<'_>]>,
        legacy: bool,
    ) -> Result<Self, Error> {
        if battle.pending_choice().is_some() {
            return Ok(Self::default());
        }
        let prospective_cards = prospective_player_moves(battle)?;
        let position = prospective_cards.as_ref().unwrap_or(battle);
        let generated;
        let actions = match (known, &prospective_cards) {
            (Some(known), None) => known,
            _ => {
                generated = legal_actions(position, legacy)?;
                &generated
            }
        };

        let hints: Vec<_> = actions
            .iter()
            .map(|candidate| impact_hint(position, candidate.action()))
            .collect();
        let mut summary = Self::default();
        for (candidate, hint) in actions.iter().zip(&hints) {
            let action = candidate.action();
            if hint.attack {
                summary.attackers |= bit(position, action.from());
                summary.targets |= hint.targets;
            }
            let destination = action.destination();
            if destination != action.from() {
                let to = bit(position, destination);
                summary.movements |= to;
                if position
                    .board
                    .piece_at(action.from())
                    .ok()
                    .flatten()
                    .is_some_and(|p| objective(position, p))
                {
                    summary.evasion.push((bit(position, action.from()), to));
                }
            }
        }

        let mut approach = 0;
        let mut distances = vec![None; position.board.cells().len()];
        for (candidate, hint) in actions.iter().zip(&hints) {
            let action = candidate.action();
            let from = action.from();
            let to = action.destination();
            if to == from || hint.attack || summary.attackers & bit(position, from) != 0 {
                continue;
            }
            let mut distance = |at| {
                *distances[position
                    .board
                    .index(at)
                    .expect("candidate square is on the board")]
                .get_or_insert_with(|| nearest_opponent(position, position.turn, at))
            };
            let before = distance(from);
            let after = distance(to).max(1);
            if after < before {
                // Approaching to one square is valuable when a legal move
                // gets there. Long walks towards an unreachable target are not.
                approach = approach.max(SCALE / (after + 1));
            }
        }
        if position.turn == ENEMY {
            if let Some(goal) = position.enemy_racing_goal {
                let race = position
                    .board
                    .cells()
                    .iter()
                    .enumerate()
                    .filter(|(_, p)| {
                        p.is_some_and(|p| p.owner == ENEMY && position.is_enemy_royal(p.id))
                    })
                    .filter_map(|(index, _)| position.board.position(index))
                    .map(|at| (7 - (goal - at.rank).abs()).clamp(0, 7))
                    .max()
                    .unwrap_or(0);
                approach = approach.max(race * SCALE / 7);
            }
        }
        summary.access = approach;
        summary.attack = best_probes(
            position,
            actions,
            &hints,
            legacy,
            prospective_cards.is_none(),
        )?;
        if prospective_cards.is_some() {
            summary.attack = summary.attack * 3 / 4;
        }

        Ok(summary)
    }
}

/// A player may gain a right from their next card. Probe each prospective
/// response independently through the engine, without expanding card plays or
/// summing the granted rights as a multi-move line.
fn prospective_player_moves(battle: &Battle) -> Result<Option<Battle>, Error> {
    if battle.turn != PLAYER || !battle.uses_move_rights() || battle.time_stop().is_some() {
        return Ok(None);
    }
    let mut projected = None;
    for piece in battle.board.cells().iter().flatten() {
        if piece.owner == PLAYER && battle.stats(piece.id).move_rights == 0 {
            projected
                .get_or_insert_with(|| battle.clone())
                .grant_move_rights(piece.id, 1)?;
        }
    }
    Ok(projected)
}

fn best_probes(
    battle: &Battle,
    actions: &[GeneratedBattleAction<'_>],
    hints: &[ActionHint],
    legacy: bool,
    follow_up: bool,
) -> Result<i32, Error> {
    let ranked = best_targets(actions, hints);
    if ranked.is_empty() {
        return Ok(0);
    }
    let original = CombatPosition::new(battle);
    let mut best = 0;
    let mut alternatives = Vec::with_capacity(ATTACK_PROBES);
    let mut tested_follow_up = false;
    let mut tested_counter = false;
    for (index, _) in ranked {
        let candidate = &actions[index];
        let (next, chance) = projection(candidate)?;
        let first = original.attack_result(&next, battle.turn);
        let mut attack = first;
        if follow_up
            && !tested_follow_up
            && next.phase == Phase::Active
            && next.turn == battle.turn
            && next.pending_choice().is_none()
        {
            tested_follow_up = true;
            let replies = legal_actions(&next, legacy)?;
            let reply = replies
                .iter()
                .filter_map(|action| {
                    let hint = impact_hint(&next, action.action());
                    hint.attack.then_some((action, hint.priority))
                })
                .max_by_key(|(_, priority)| *priority);
            if let Some((reply, _)) = reply {
                let (after, follow_chance) = projection(reply)?;
                let two = original.attack_result(&after, battle.turn);
                attack = attack.max(first + (two - first) * follow_chance / 100);
            }
        } else if !tested_counter
            && first > 0
            && battle.turn == ENEMY
            && next.turn == PLAYER
            && next.phase == Phase::Active
            && next.pending_choice().is_none()
        {
            tested_counter = true;
            let action = candidate.action();
            let actor = battle
                .board
                .piece_at(action.from())?
                .expect("generated action has an actor");
            if let Some((landed, _)) = next.piece_position(actor.id) {
                attack = countered_value(&original, &next, landed, first, legacy)?;
            }
        }
        attack = attack * chance / 100;
        let from = candidate.action().from();
        if hints[index].targets.count_ones() == 1 && attack > 0 {
            alternatives.push((from, hints[index].targets, attack));
        }
        best = best.max(attack);
    }
    // Two useful attacks by one piece are options, not two scheduled hits.
    // Reward the stronger fallback line when the opponent can cover one target.
    let fork = alternatives
        .iter()
        .enumerate()
        .flat_map(|(i, a)| alternatives[i + 1..].iter().map(move |b| (a, b)))
        .filter(|(a, b)| a.0 == b.0 && a.1 != b.1)
        .map(|(a, b)| a.2.min(b.2) / 8)
        .max()
        .unwrap_or(0);
    Ok(best + (SCALE - best) * fork / SCALE)
}

fn countered_value(
    original: &CombatPosition,
    next: &Battle,
    landed: Position,
    initial: i32,
    legacy: bool,
) -> Result<i32, Error> {
    let card_position = prospective_player_moves(next)?;
    let next = card_position.as_ref().unwrap_or(next);
    let target = bit(next, landed);
    let actions = legal_actions(next, legacy)?;
    let reply = actions
        .iter()
        .filter_map(|candidate| {
            let hint = impact_hint(next, candidate.action());
            (hint.targets & target != 0).then_some((candidate, hint.priority))
        })
        .max_by_key(|(_, priority)| *priority);
    if let Some((reply, _)) = reply {
        let (after, chance) = projection(reply)?;
        let remaining = original.attack_result(&after, ENEMY);
        let risk = (initial - remaining).max(0) * chance / 100;
        let risk = if card_position.is_some() {
            risk * 3 / 4
        } else {
            risk
        };
        Ok(initial - risk)
    } else {
        Ok(initial)
    }
}

fn legal_actions(battle: &Battle, legacy: bool) -> Result<Vec<GeneratedBattleAction<'_>>, Error> {
    let mut actions = legal(battle)?;
    if legacy {
        actions.retain(|a| a.action().legacy_action().is_some());
    }
    Ok(actions)
}

fn best_targets(actions: &[GeneratedBattleAction<'_>], hints: &[ActionHint]) -> Vec<(usize, i32)> {
    let mut ranked = Vec::new();
    for (index, hint) in hints.iter().enumerate().filter(|(_, hint)| hint.attack) {
        let from = actions[index].action().from();
        let same = ranked.iter().position(|&(previous, _): &(usize, i32)| {
            hints[previous].targets == hint.targets
                && actions[previous].action().from() == from
                && matches!(actions[previous].action(), BattleAction::Move(_))
                    == matches!(actions[index].action(), BattleAction::Move(_))
        });
        if let Some(same) = same {
            if ranked[same].1 >= hint.priority {
                continue;
            }
            ranked.remove(same);
        }
        let at = ranked.partition_point(|&(previous, priority)| {
            priority > hint.priority || (priority == hint.priority && previous < index)
        });
        if at < ATTACK_PROBES {
            ranked.insert(at, (index, hint.priority));
            ranked.truncate(ATTACK_PROBES);
        }
    }
    ranked
}

/// One contact branch per sampled action. The real chance branches remain in
/// standard search; a preview cannot make an uncertain hit a certain threat.
fn projection(candidate: &GeneratedBattleAction<'_>) -> Result<(Battle, i32), Error> {
    let chance = candidate
        .battle()
        .battle_action_hit_chance(candidate.action())
        .unwrap_or(100);
    let forced = (chance < 100).then_some(chance > 0);
    let mut next = candidate.project(forced, None, 0)?;
    let arity = next.take_search_random_arity().unwrap_or(1).min(3) as i32;
    Ok((next, i32::from(chance) / arity.max(1)))
}

struct CombatPosition {
    pieces: Vec<ObservedPiece>,
    totals: [i32; 2],
}

struct ObservedPiece {
    piece: Piece,
    layer: pieces::LayerId,
    value: i32,
    missing_health: i32,
    attack: i32,
    ward: bool,
}

impl CombatPosition {
    fn new(battle: &Battle) -> Self {
        let mut totals = [0i32; 2];
        let mut royals = [0i32; 2];
        let living: Vec<_> = battle
            .board
            .cells()
            .iter()
            .flatten()
            .copied()
            .filter(|p| p.owner <= ENEMY && p.kind != pieces::CORPSE)
            .collect();
        for &piece in &living {
            let side = usize::from(piece.owner);
            totals[side] += base_value(battle, piece.kind);
            royals[side] += i32::from(objective(battle, piece));
        }
        let pieces = living
            .into_iter()
            .map(|piece| {
                let stats = battle.stats(piece.id);
                let side = usize::from(piece.owner);
                let value = if objective(battle, piece) {
                    base_value(battle, piece.kind).max(totals[side] / royals[side].max(1))
                } else {
                    base_value(battle, piece.kind)
                };
                ObservedPiece {
                    piece,
                    layer: battle.active_layer(piece),
                    value,
                    missing_health: health_loss(value, stats.health, stats.max_health),
                    attack: stats.attack,
                    ward: battle.has_ward(piece.id),
                }
            })
            .collect::<Vec<_>>();
        let mut totals = [0i32; 2];
        for unit in &pieces {
            totals[usize::from(unit.piece.owner)] += unit.value;
        }
        Self { pieces, totals }
    }

    fn attack_result(&self, next: &Battle, side: PlayerId) -> i32 {
        if matches!(next.result, GameResult::Win { winner, .. } if winner == side) {
            return SCALE;
        }
        let mut loss = [0i32; 2];
        for &ObservedPiece {
            piece,
            layer,
            value,
            missing_health,
            attack,
            ward,
        } in &self.pieces
        {
            let change = match next
                .piece_position(piece.id)
                .filter(|(_, p)| p.owner == piece.owner && p.kind != pieces::CORPSE)
            {
                Some((_, after)) => {
                    let stats = next.stats(piece.id);
                    let damage =
                        health_loss(value, stats.health, stats.max_health) - missing_health;
                    // Same-identity replacement can still be a tactical gain
                    // through lost unit power, without declaring royal death.
                    let form_loss = if after.kind == piece.kind && next.active_layer(after) == layer {
                        0
                    } else {
                        let change =
                            (base_value(next, piece.kind) - base_value(next, after.kind)).max(0);
                        change.max(if attack > 0 && stats.attack == 0 {
                            value / 3
                        } else {
                            0
                        }) / 2
                    };
                    damage
                        .max(form_loss)
                        .max(if ward && !next.has_ward(piece.id) {
                            value / 12
                        } else {
                            0
                        })
                }
                None => value - missing_health,
            };
            loss[usize::from(piece.owner)] += change.max(0);
        }
        let own = usize::from(side);
        let other = usize::from(1 - side);
        let inflicted = SCALE * loss[other] / self.totals[other].max(1);
        let cost = SCALE * loss[own] / self.totals[own].max(1);
        let cost = if matches!(next.result, GameResult::Win { winner, .. } if winner != side) {
            cost.max(SCALE)
        } else {
            cost
        };
        (inflicted - cost / 2).clamp(0, SCALE)
    }
}

fn objective(battle: &Battle, piece: Piece) -> bool {
    if piece.owner == ENEMY {
        battle.is_enemy_royal(piece.id)
    } else {
        battle.enemy_racing_goal.is_none() && battle.is_royal_piece(piece.id)
    }
}

fn bit(battle: &Battle, at: Position) -> u128 {
    battle.board.index(at).map_or(0, |index| 1u128 << index)
}

fn nearest_opponent(battle: &Battle, owner: PlayerId, at: Position) -> i32 {
    battle
        .board
        .cells()
        .iter()
        .enumerate()
        .filter(|(_, piece)| {
            piece.is_some_and(|p| p.owner == 1 - owner && p.kind != pieces::CORPSE)
        })
        .filter_map(|(index, _)| battle.board.position(index))
        .map(|opponent| {
            (at.file - opponent.file)
                .abs()
                .max((at.rank - opponent.rank).abs())
        })
        .min()
        .unwrap_or(8)
}
