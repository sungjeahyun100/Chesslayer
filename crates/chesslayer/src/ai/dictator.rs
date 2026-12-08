//! The dictator announces up to two slots using one budget and exact independent shotgun outcomes.
use super::{candidates, evaluation, legal, Budget, Policy, Search};
use crate::{
    battle::{GeneratedBattleAction, ENEMY, PLAYER},
    ActiveAbilityId, Battle, BattleAction, Error, Phase,
};
use std::collections::HashMap;

#[derive(Clone, Copy)]
pub(super) struct Dictator;
impl Policy for Dictator {
    fn legal(self, battle: &Battle) -> Result<Vec<GeneratedBattleAction<'_>>, Error> {
        if battle.turn == ENEMY {
            battle
                .piece_position(battle.royal_id)
                .map_or(Ok(vec![]), |(at, _)| battle.generated_battle_actions(at))
        } else {
            legal(battle)
        }
    }
    fn can_pass(self, battle: &Battle) -> bool {
        battle.turn == ENEMY
    }
    fn stand_pat(self, battle: &Battle) -> Result<i32, Error> {
        if self.can_pass(battle)
            && battle.phase == Phase::Active
            && battle.pending_choice().is_none()
        {
            Ok(dictator_pass_value(battle)? as i32)
        } else {
            Ok(self.evaluate(battle))
        }
    }
    fn evaluate(self, battle: &Battle) -> i32 {
        evaluation::evaluate_classic(battle, true, |player_royal_cells| {
            let mut score = 0;
            if let Some(boss) = battle.boss() {
                // Damage and adjacent-death healing leave the same piece on the
                // board. Material alone cannot distinguish any of these outcomes.
                score +=
                    boss.hp.max(0) * 240 + i32::from(boss.hp > 1) * 180 + i32::from(boss.ammo) * 35;
                score += battle
                    .absorbed_kinds(battle.royal_id)
                    .iter()
                    .map(|&kind| {
                        battle
                            .piece_definition(kind)
                            .map_or(10, |d| (d.value / 2).clamp(10, 70))
                    })
                    .sum::<i32>()
                    .min(280);
                if let Some((at, _)) = battle.piece_position(battle.royal_id) {
                    // The boss is itself the attacker. The generic royal heuristic
                    // excludes it from all pressure and otherwise rewards staying central.
                    let distance = |target: usize| {
                        (at.file - (target % 8) as i32)
                            .abs()
                            .max((at.rank - (target / 8) as i32).abs())
                    };
                    score += player_royal_cells
                        .iter()
                        .map(|&target| 7 - distance(target))
                        .max()
                        .unwrap_or(0)
                        * 18;
                    score += battle
                        .board
                        .cells()
                        .iter()
                        .enumerate()
                        .filter(|(_, piece)| piece.is_some_and(|p| p.owner == PLAYER))
                        .map(|(target, _)| 7 - distance(target))
                        .max()
                        .unwrap_or(0)
                        * 8;
                }
            }

            score
        })
    }
    fn tactical_value(self, battle: &Battle, action: &BattleAction) -> i32 {
        evaluation::tactical_value(battle, action, true, |id| {
            if id == battle.royal_id && battle.boss().is_some_and(|boss| boss.hp > 1) {
                300
            } else {
                10_000
            }
        })
    }
    fn fallback<'a>(
        self,
        battle: &Battle,
        fallback: Vec<GeneratedBattleAction<'a>>,
        legacy: bool,
    ) -> Result<Option<GeneratedBattleAction<'a>>, Error> {
        let mut ranked = Vec::with_capacity(fallback.len());
        let mut finishes = HashMap::new();
        for action in fallback {
            let outcomes = outcomes(&action, legacy)?;
            let mut value = 0.0;
            for (next, probability) in outcomes {
                // A move may be valuable only because it puts the royal in the
                // following shot's range. Finish both slots even in the fallback
                // pass, before the deeper chance search can run out of budget.
                let score = dictator_turn_finish(&next, &mut finishes, legacy)?;
                value += if next.turn == battle.turn {
                    score
                } else {
                    -score
                } * probability;
            }
            ranked.push((action, value));
        }
        ranked.sort_by(|a, b| b.1.total_cmp(&a.1));
        Ok(
            if self.can_pass(battle) && ranked[0].1 <= dictator_pass_value(battle)? {
                None
            } else {
                Some(ranked.remove(0).0)
            },
        )
    }
    fn score_outcomes(
        self,
        action: &GeneratedBattleAction,
        legacy: bool,
        mut score: impl FnMut(&Battle, bool) -> Result<Option<i32>, Error>,
    ) -> Result<Option<i32>, Error> {
        let outcomes = outcomes(action, legacy)?;
        let chance_node = outcomes.len() > 1;
        let mut weighted = 0.0;
        for (next, probability) in outcomes {
            let Some(value) = score(&next, chance_node)? else {
                return Ok(None);
            };
            weighted += f64::from(value) * probability;
        }
        Ok(Some(weighted.round() as i32))
    }
}

/// Select the already-announced actions using the next real enemy-turn state.
/// The live battle and its RNG are untouched; Game still keeps this plan fixed
/// throughout the player's turn, including when the player makes it impossible.
#[cfg(test)]
pub(super) fn choose_dictator(battle: &Battle) -> Result<Option<BattleAction>, Error> {
    Ok(plan(battle)?.into_iter().next().map(|(_, action)| action))
}

pub(crate) fn plan(battle: &Battle) -> Result<Vec<(Battle, BattleAction)>, Error> {
    let mut projected = battle.clone();
    if projected.turn == PLAYER {
        projected.end_turn()?;
    }
    if projected.phase != Phase::Active || projected.turn != ENEMY {
        return Ok(vec![]);
    }
    // Both announced actions share the existing 800-node search allowance.
    let mut search = Search::new(Budget::BOSS, Dictator, false);
    let mut plan = vec![];
    for _ in 0..2 {
        let Some(candidate) = search.choose(&projected)? else {
            break;
        };
        let outcomes = outcomes(&candidate, false)?;
        plan.push((projected.clone(), candidate.into_action()));
        // Announce a useful follow-up even if the first shot is likely to win:
        // it is still needed on a miss. Use a fixed most-probable continuing
        // outcome, never the live random generator's future result.
        let Some((next, _)) = outcomes
            .into_iter()
            .filter(|(next, _)| {
                next.phase == Phase::Active && next.turn == ENEMY && next.pending_choice().is_none()
            })
            .max_by(|a, b| a.1.total_cmp(&b.1))
        else {
            break;
        };
        projected = next;
    }
    Ok(plan)
}

/// Expected static value after using or declining the other enemy-turn slot.
/// Identical miss branches share a cached value so three-ray chance trees do
/// not repeatedly enumerate the same follow-up movements.
fn dictator_turn_finish(
    battle: &Battle,
    finishes: &mut HashMap<u64, f64>,
    legacy: bool,
) -> Result<f64, Error> {
    if battle.turn != ENEMY || battle.phase != Phase::Active || battle.pending_choice().is_some() {
        return Ok(f64::from(Dictator.evaluate(battle)));
    }
    let key = battle.search_hash();
    if let Some(score) = finishes.get(&key) {
        return Ok(*score);
    }
    let mut best = dictator_pass_value(battle)?;
    for action in candidates(Dictator, battle, legacy)? {
        let score = outcomes(&action, legacy)?
            .into_iter()
            .map(|(next, probability)| {
                let score = f64::from(Dictator.evaluate(&next));
                (if next.turn == battle.turn {
                    score
                } else {
                    -score
                }) * probability
            })
            .sum::<f64>();
        best = best.max(score);
    }
    finishes.insert(key, best);
    Ok(best)
}

fn dictator_pass_value(battle: &Battle) -> Result<f64, Error> {
    let mut next = battle.clone();
    next.end_turn()?;
    let score = f64::from(Dictator.evaluate(&next));
    Ok(if next.turn == battle.turn {
        score
    } else {
        -score
    })
}

/// Replay engine transitions, branching at the engine's next unresolved shot.
/// Later rays can acquire different targets after an earlier explosion, so their
/// probabilities must be read during execution, not from the initial preview.
pub(super) fn outcomes(
    candidate: &GeneratedBattleAction,
    legacy: bool,
) -> Result<Vec<(Battle, f64)>, Error> {
    action_outcomes(candidate, Some(legacy)).map(|(outcomes, _)| outcomes)
}

pub(super) fn action_outcomes(
    candidate: &GeneratedBattleAction,
    historical: Option<bool>,
) -> Result<(Vec<(Battle, f64)>, bool), Error> {
    #[allow(clippy::too_many_arguments)]
    fn visit(
        candidate: &GeneratedBattleAction,
        historical: Option<bool>,
        shotgun: bool,
        hits: Vec<bool>,
        single_hit: Option<bool>,
        random: Option<usize>,
        probability: f64,
        outcomes: &mut Vec<(Battle, f64)>,
        exact: &mut bool,
    ) -> Result<(), Error> {
        let battle = candidate.battle();
        let mut next = candidate.project(
            single_hit,
            shotgun.then(|| hits.clone()),
            random.unwrap_or(0),
        )?;
        // The engine preserves the unused movement/special slot. An unusable
        // remaining slot is passed by Game, so search advances it likewise.
        if let Some(legacy) = historical {
            if battle.turn == ENEMY
                && next.turn == ENEMY
                && next.phase == Phase::Active
                && next.pending_choice().is_none()
                && candidates(Dictator, &next, legacy)?.is_empty()
            {
                next.end_turn()?;
            }
        }
        let chance = next.take_search_boss_shot_chance();
        let arity = next.take_search_random_arity().unwrap_or(1);
        if random.is_none() && arity > 1 {
            *exact &= arity <= 3;
            let samples: Vec<_> = if arity <= 3 {
                (0..arity).collect()
            } else {
                vec![0, arity / 2, arity - 1]
            };
            for sample in &samples {
                visit(
                    candidate,
                    historical,
                    shotgun,
                    hits.clone(),
                    single_hit,
                    Some(*sample),
                    probability / samples.len() as f64,
                    outcomes,
                    exact,
                )?;
            }
        } else if let Some(chance) = chance {
            for (hit, weight) in [(true, chance), (false, 100 - chance)] {
                if weight > 0 {
                    let mut branch = hits.clone();
                    branch.push(hit);
                    visit(
                        candidate,
                        historical,
                        shotgun,
                        branch,
                        single_hit,
                        random,
                        probability * f64::from(weight) / 100.0,
                        outcomes,
                        exact,
                    )?;
                }
            }
        } else {
            outcomes.push((next, probability));
        }
        Ok(())
    }
    let battle = candidate.battle();
    let action = candidate.action();
    let shotgun =
        matches!(action, BattleAction::Ability(ability) if ability.id == ActiveAbilityId::BossShot);
    let mut outcomes = Vec::new();
    let mut exact = true;
    if let Some(chance) = (!shotgun)
        .then(|| battle.battle_action_hit_chance(action))
        .flatten()
    {
        for (hit, weight) in [(true, chance), (false, 100 - chance)] {
            if weight > 0 {
                visit(
                    candidate,
                    historical,
                    false,
                    vec![],
                    Some(hit),
                    None,
                    f64::from(weight) / 100.0,
                    &mut outcomes,
                    &mut exact,
                )?;
            }
        }
    } else {
        visit(
            candidate,
            historical,
            shotgun,
            vec![],
            None,
            None,
            1.0,
            &mut outcomes,
            &mut exact,
        )?;
    }
    Ok((outcomes, exact))
}
