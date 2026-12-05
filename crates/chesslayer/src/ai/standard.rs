//! Common attrition policy and chance handling for standard enemy turns.
use super::{analysis, evaluation, ActionRank, Policy};
use crate::{
    battle::{GeneratedBattleAction, PLAYER},
    ActiveAbilityId, Battle, BattleAction, Error, GameResult, Phase,
};

pub(super) const CERTAIN_WIN_FLOOR: i32 = evaluation::VICTORY_BONUS - analysis::SCALE;
const UNCERTAIN_WIN_BONUS: i32 = analysis::SCALE * 3 / 10;
const ROOT_REPLY_PROBES: usize = 8;

#[derive(Clone, Copy)]
pub(super) struct Standard<'a> {
    evaluation: &'a evaluation::Evaluation,
}

impl<'a> Standard<'a> {
    pub(super) fn new(evaluation: &'a evaluation::Evaluation) -> Self {
        Self { evaluation }
    }

    pub(super) fn breakdown(
        self,
        battle: &Battle,
        candidates: Option<&[GeneratedBattleAction<'_>]>,
    ) -> Result<evaluation::ScoreBreakdown, Error> {
        if let Some(terminal) = self.evaluation.terminal(battle) {
            return Ok(terminal);
        }
        let position = analysis::PositionAnalysis::new(battle, candidates, false)?;
        Ok(self.evaluation.evaluate(battle, position))
    }

    fn root_ranks(self, actions: &[GeneratedBattleAction<'_>]) -> Result<Vec<ActionRank>, Error> {
        let battle = actions[0].battle();
        let perspective = if battle.turn == PLAYER { -1 } else { 1 };
        let before = self.evaluation.player_loss(battle);
        let before_power = self.evaluation.enemy_power(battle);
        let mut ranks = Vec::with_capacity(actions.len());
        for candidate in actions {
            let hint = analysis::action_hint(battle, candidate.action());
            let mut win = true;
            let mut defeat = true;
            let mut power_delta = 0;
            let loss = score_branches(candidate, false, |next, branch| {
                win &= branch.exact && matches!(next.result, GameResult::Win { winner, .. } if winner == battle.turn);
                defeat &= branch.exact && matches!(next.result, GameResult::Win { winner, .. } if winner != battle.turn);
                let retained = if next.phase == Phase::Active { self.evaluation.enemy_power(next) } else { 0 };
                power_delta += branch.weight * (retained - before_power) * perspective;
                Ok(Some(perspective * (self.evaluation.player_loss(next) - before)))
            })?.expect("ordering visits every chance outcome");
            power_delta /= CHANCE_WEIGHT;
            let priority = if win {
                ActionRank::WIN
            } else if defeat && loss <= 0 {
                0
            } else if loss >= analysis::SCALE / 20 {
                5
            } else if loss > 0 && loss + power_delta > 0 {
                3
            } else if hint.attack || matches!(candidate.action(), BattleAction::Ability(_)) {
                2
            } else {
                1
            };
            let score = if win {
                loss
            } else {
                4 * (loss + power_delta) + hint.priority.clamp(-999, 999)
            };
            ranks.push(ActionRank { priority, score });
        }

        // A few promising transitions get an engine-based reply/approach check.
        // Quiet moves get slots too, so saving the final attacker can beat a weak capture.
        let mut ranked: Vec<_> = (0..actions.len())
            .filter(|&i| (1..ActionRank::WIN).contains(&ranks[i].priority))
            .collect();
        ranked.sort_by_key(|&i| std::cmp::Reverse(ranks[i]));
        let mut probes: Vec<_> = ranked.iter().copied().take(ROOT_REPLY_PROBES / 2).collect();
        probes.extend(
            ranked
                .into_iter()
                .skip(ROOT_REPLY_PROBES / 2)
                .filter(|&i| ranks[i].priority <= 2)
                .take(ROOT_REPLY_PROBES / 2),
        );
        if !probes.is_empty() {
            let baseline = self.breakdown(battle, Some(actions))?;
            for i in probes {
                let mut saves_attack = true;
                let revised = score_branches(&actions[i], true, |next, _| {
                    let after = self.breakdown(next, None)?;
                    saves_attack &= next.phase == Phase::Active
                        && (baseline.risk - after.risk) * perspective >= analysis::SCALE / 50;
                    Ok(Some(after.total() * perspective))
                })?
                .expect("ordering visits every chance outcome");
                let revised = revised - baseline.total() * perspective;
                if saves_attack && ranks[i].priority < 4 {
                    ranks[i].priority = 4;
                }
                if revised < -analysis::SCALE / 10 && ranks[i].priority < 5 {
                    ranks[i].priority = 1;
                }
                ranks[i].score = revised * 4 + ranks[i].score / 4;
            }
        }
        Ok(ranks)
    }
}

impl Policy for Standard<'_> {
    fn evaluate(self, battle: &Battle) -> i32 {
        self.evaluation
            .terminal(battle)
            .expect("standard active positions use position analysis")
            .for_turn(battle.turn)
    }
    fn uses_classic_quiescence(self) -> bool {
        false
    }
    fn stand_pat(self, battle: &Battle) -> Result<i32, Error> {
        Ok(self.breakdown(battle, None)?.for_turn(battle.turn))
    }
    fn pass_if_empty(self) -> bool {
        true
    }
    fn can_pass(self, battle: &Battle) -> bool {
        battle.turn == PLAYER && battle.pending_choice().is_none()
    }
    fn stop_after_depth(self, score: i32) -> bool {
        score >= evaluation::VICTORY_BONUS + analysis::SCALE
    }
    fn rank_root(
        self,
        actions: &[GeneratedBattleAction<'_>],
    ) -> Result<Option<Vec<ActionRank>>, Error> {
        self.root_ranks(actions).map(Some)
    }
    fn ordering_score(self, battle: &Battle, action: &BattleAction) -> i32 {
        analysis::action_hint(battle, action).priority
    }
    fn score_outcomes(
        self,
        candidate: &GeneratedBattleAction,
        _legacy: bool,
        score: impl FnMut(&Battle, bool) -> Result<Option<i32>, Error>,
    ) -> Result<Option<i32>, Error> {
        let mut score = score;
        score_branches(candidate, true, |next, branch| score(next, branch.chance))
    }
}

/// Compatibility policy for historical commands that omitted their selection.
#[derive(Clone, Copy)]
pub(super) struct Classic {
    pub(super) guarded: bool,
}
impl Policy for Classic {
    fn evaluate(self, battle: &Battle) -> i32 {
        evaluation::evaluate_classic(battle, self.guarded, |_| 0)
    }
    fn score_outcomes(
        self,
        candidate: &GeneratedBattleAction,
        _legacy: bool,
        score: impl FnMut(&Battle, bool) -> Result<Option<i32>, Error>,
    ) -> Result<Option<i32>, Error> {
        let mut score = score;
        score_branches(candidate, false, |next, branch| score(next, branch.chance))
    }
}

// A shot percentage can be split evenly among one, two, or three samples.
const CHANCE_WEIGHT: i32 = 600;

struct Branch {
    chance: bool,
    exact: bool,
    weight: i32,
}

fn score_branches(
    candidate: &GeneratedBattleAction,
    temper_chance: bool,
    mut score: impl FnMut(&Battle, Branch) -> Result<Option<i32>, Error>,
) -> Result<Option<i32>, Error> {
    if matches!(candidate.action(), BattleAction::Ability(ability) if ability.id == ActiveAbilityId::BossShot) {
        return score_shotgun(candidate, temper_chance, score);
    }
    let battle = candidate.battle();
    let shot = battle
        .battle_action_hit_chance(candidate.action())
        .filter(|&p| p < 100);
    let outcomes: &[(Option<bool>, i32)] = match shot {
        Some(0) => &[(Some(false), 100)],
        Some(_) => &[(Some(true), 0), (Some(false), 0)],
        None => &[(None, 100)],
    };
    let mut weighted = 0i64;
    let mut tempered = 0i64;
    let mut min = i32::MAX;
    let mut max = i32::MIN;
    let mut exact = true;
    for (forced, fixed_weight) in outcomes {
        let weight = if let Some(chance) = shot {
            if *fixed_weight == 0 {
                if *forced == Some(true) {
                    chance as i32
                } else {
                    100 - chance as i32
                }
            } else {
                *fixed_weight
            }
        } else {
            *fixed_weight
        };
        if weight == 0 {
            continue;
        }
        let mut first = candidate.project(*forced, None, 0)?;
        let arity = first.take_search_random_arity().unwrap_or(1);
        exact &= arity <= 3;
        // Bell targets and corpse effects are exact for up to three results;
        // larger target sets use three evenly spaced samples.
        let indices = [0, arity / 2, arity - 1];
        let samples = &indices[..arity.min(3)];
        let mut branch_sum = 0i64;
        let mut tempered_sum = 0i64;
        let mut first = Some(first);
        for sample in samples {
            let next = if *sample == 0 {
                first.take().unwrap()
            } else {
                let mut branch = candidate.project(*forced, None, *sample)?;
                branch.take_search_random_arity();
                branch
            };
            let branch = Branch {
                chance: shot.is_some() || arity > 1,
                exact: arity <= 3,
                weight: weight * (CHANCE_WEIGHT / 100) / samples.len() as i32,
            };
            let Some(value) = score(&next, branch)? else {
                return Ok(None);
            };
            branch_sum += i64::from(value);
            if temper_chance {
                min = min.min(value);
                max = max.max(value);
                let limited = if value.abs() >= CERTAIN_WIN_FLOOR {
                    value - value.signum() * (evaluation::VICTORY_BONUS - UNCERTAIN_WIN_BONUS)
                } else {
                    value
                };
                tempered_sum += i64::from(limited);
            }
        }
        weighted += branch_sum * i64::from(weight) / samples.len() as i64;
        tempered += tempered_sum * i64::from(weight) / samples.len() as i64;
    }
    // Keep the full bonus only if all outcomes were verified and force a win (or loss).
    // The sampled arithmetic mean remains meaningful inside either score band.
    let sum = if temper_chance && (!exact || (min < CERTAIN_WIN_FLOOR && max > -CERTAIN_WIN_FLOOR))
    {
        tempered
    } else {
        weighted
    };
    Ok(Some((sum / 100) as i32))
}

fn score_shotgun(
    candidate: &GeneratedBattleAction,
    temper_chance: bool,
    mut score: impl FnMut(&Battle, Branch) -> Result<Option<i32>, Error>,
) -> Result<Option<i32>, Error> {
    let (outcomes, exact) = super::dictator::action_outcomes(candidate, None)?;
    let chance = outcomes.len() > 1 || !exact;
    let mut weighted = 0.0;
    let mut tempered = 0.0;
    let mut min = i32::MAX;
    let mut max = i32::MIN;
    for (next, probability) in outcomes {
        let branch = Branch {
            chance,
            exact,
            weight: (probability * f64::from(CHANCE_WEIGHT)).round() as i32,
        };
        let Some(value) = score(&next, branch)? else {
            return Ok(None);
        };
        min = min.min(value);
        max = max.max(value);
        weighted += f64::from(value) * probability;
        let limited = if value.abs() >= CERTAIN_WIN_FLOOR {
            value - value.signum() * (evaluation::VICTORY_BONUS - UNCERTAIN_WIN_BONUS)
        } else {
            value
        };
        tempered += f64::from(limited) * probability;
    }
    let value = if temper_chance && (!exact || (min < CERTAIN_WIN_FLOOR && max > -CERTAIN_WIN_FLOOR)) {
        tempered
    } else {
        weighted
    };
    Ok(Some(value.round() as i32))
}
