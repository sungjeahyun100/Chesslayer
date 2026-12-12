//! Chance branches for the Dictator’s shotgun, using actual battle transitions.
use crate::{battle::GeneratedBattleAction, ActiveAbilityId, Battle, BattleAction, Error};

pub(super) fn action_outcomes(
    candidate: &GeneratedBattleAction,
) -> Result<(Vec<(Battle, f64)>, bool), Error> {
    #[allow(clippy::too_many_arguments)]
    fn visit(
        candidate: &GeneratedBattleAction,
        shotgun: bool,
        hits: Vec<bool>,
        single_hit: Option<bool>,
        random: Option<usize>,
        probability: f64,
        outcomes: &mut Vec<(Battle, f64)>,
        exact: &mut bool,
    ) -> Result<(), Error> {
        let mut next = candidate.project(
            single_hit,
            shotgun.then(|| hits.clone()),
            random.unwrap_or(0),
        )?;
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
