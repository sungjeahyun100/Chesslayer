//! Search-based announcements for the original v30 command history.
use super::{enemy_opening, legal, EnemyIntent, IntentSlot};
use crate::{
    ai::{
        dictator_plan, evaluation::Evaluation, search::Search, standard::Standard, EnemyPolicy,
        Policy, StandardTier,
    },
    content::pieces,
    Battle, Error, Phase, ENEMY,
};
use std::cmp::Reverse;

impl EnemyPolicy {
    pub(crate) fn announce_search_history(
        self,
        battle: &Battle,
        revive_after_player_win: bool,
    ) -> Result<Vec<IntentSlot>, Error> {
        let Some(projected) = enemy_opening(battle)? else {
            return Ok(vec![EnemyIntent::Wait.into()]);
        };
        let dictator = projected
            .piece_position(projected.royal_id)
            .is_some_and(|(_, royal)| royal.kind == pieces::TRIBAL_DICTATOR);
        if dictator {
            Ok(dictator_plan(&projected)?
                .into_iter()
                .map(|(_, action)| IntentSlot::from_action(&action, true))
                .collect())
        } else if self == Self::TribalDictator {
            Ok(vec![])
        } else {
            standard_intents(projected, self.tier(), revive_after_player_win)
        }
    }
}

fn standard_intents(
    mut projected: Battle,
    tier: StandardTier,
    revive_after_player_win: bool,
) -> Result<Vec<IntentSlot>, Error> {
    let evaluation = Evaluation::new(&projected, revive_after_player_win);
    let policy = Standard::new(&evaluation);
    let slots = usize::from(projected.actions_left);
    let mut plan = Vec::with_capacity(slots);
    for _ in 0..slots {
        let candidates = legal(&projected)?;
        let Some(first) = candidates.first() else {
            break;
        };
        let first = IntentSlot::from_action(first.action(), false);
        let mixed = candidates
            .iter()
            .any(|action| !first.matches(action.action()));
        let has_follow_up = projected.actions_left > 1;
        if !mixed && !has_follow_up {
            plan.push(first);
            break;
        }

        // Keep strategies that need setup actions when judging mixed types. With
        // one type, a cheaply ordered sample is enough to forecast a later slot.
        let best = if mixed {
            Search::new(tier.budget(), policy, false)
                .choose(&projected)?
                .expect("standard enemy search selects a legal action")
        } else {
            candidates
                .into_iter()
                .enumerate()
                .max_by_key(|(index, action)| {
                    (
                        policy.ordering_score(&projected, action.action()),
                        Reverse(*index),
                    )
                })
                .map(|(_, action)| action)
                .expect("the forecast has a legal action")
        };
        let selected = IntentSlot::from_action(best.action(), false);
        plan.push(selected);
        if !has_follow_up {
            break;
        }
        let chance = projected.battle_action_hit_chance(best.action());
        let mut next = best.project(chance.map(|chance| chance >= 50), None, 0)?;
        if next.phase != Phase::Active || next.pending_choice().is_some() {
            if let Some(chance @ 1..=99) = chance {
                let alternate = best.project(Some(chance < 50), None, 0)?;
                if alternate.phase == Phase::Active
                    && alternate.turn == ENEMY
                    && alternate.pending_choice().is_none()
                {
                    next = alternate;
                }
            }
        }
        if next.turn != ENEMY {
            break;
        }
        if next.phase != Phase::Active || next.pending_choice().is_some() {
            // Keep remaining slots if the player prevents the projected finish or choice.
            let following = usize::from(projected.actions_left - 1).min(slots - plan.len());
            plan.resize(plan.len() + following, selected);
            break;
        }
        projected = next;
    }
    Ok(plan)
}
