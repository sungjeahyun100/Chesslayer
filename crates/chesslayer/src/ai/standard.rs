//! Guarded or aggressive search with the original integer chance averaging.
use super::{evaluation, Policy};
use crate::{battle::GeneratedBattleAction, Battle, Error};

#[derive(Clone, Copy)]
pub(super) enum Standard {
    Guarded,
    Aggressive,
}
impl Policy for Standard {
    fn evaluate(self, battle: &Battle) -> i32 {
        evaluation::evaluate(battle, matches!(self, Self::Guarded), |_| 0)
    }
    fn score_outcomes(
        self,
        candidate: &GeneratedBattleAction,
        _legacy: bool,
        mut score: impl FnMut(&Battle, bool) -> Result<Option<i32>, Error>,
    ) -> Result<Option<i32>, Error> {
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
            // Bell targets and corpse effects are exact for up to three results;
            // larger target sets use three evenly spaced samples.
            let samples: Vec<_> = if arity <= 3 {
                (0..arity).collect()
            } else {
                vec![0, arity / 2, arity - 1]
            };
            let mut branch_sum = 0i64;
            let mut first = Some(first);
            for sample in &samples {
                let next = if *sample == 0 {
                    first.take().unwrap()
                } else {
                    let mut branch = candidate.project(*forced, None, *sample)?;
                    branch.take_search_random_arity();
                    branch
                };
                let Some(value) = score(&next, shot.is_some() || arity > 1)? else {
                    return Ok(None);
                };
                branch_sum += i64::from(value);
            }
            weighted += branch_sum * i64::from(weight) / samples.len() as i64;
        }
        Ok(Some((weighted / 100) as i32))
    }
}
