//! Iterative deepening, alpha-beta windows and a node-limited transposition table.
use super::{candidates, Budget, Policy, WIN};
use crate::{battle::GeneratedBattleAction, Battle, BattleAction, Error, Phase};
use std::collections::HashMap;
const INF: i32 = WIN + 100_000;

#[derive(Clone)]
struct Entry {
    depth: u8,
    actions: u8,
    score: i32,
    bound: Bound,
    best: BattleAction,
}
#[derive(Clone, Copy)]
enum Bound {
    Exact,
    Lower,
    Upper,
}

pub(super) struct Search<P> {
    nodes: usize,
    budget: Budget,
    policy: P,
    legacy: bool,
    table: HashMap<u64, Entry>,
}

impl<P: Policy> Search<P> {
    pub(super) fn new(budget: Budget, policy: P, legacy: bool) -> Self {
        Self {
            nodes: 0,
            budget,
            policy,
            legacy,
            table: HashMap::new(),
        }
    }
    pub(super) fn choose<'a>(
        &mut self,
        battle: &'a Battle,
    ) -> Result<Option<GeneratedBattleAction<'a>>, Error> {
        let actions = candidates(self.policy, battle, self.legacy)?;
        if actions.is_empty() {
            return Ok(None);
        }
        let mut fallback = actions.clone();
        self.order(battle, &mut fallback, None);
        let can_pass = self.policy.can_pass(battle);
        let mut best = self.policy.fallback(battle, fallback, self.legacy)?;
        for depth in 1..=self.budget.turns {
            let mut ordered = actions.clone();
            self.order(
                battle,
                &mut ordered,
                best.as_ref().map(GeneratedBattleAction::action),
            );
            let mut candidate = None;
            let mut alpha = -INF;
            let action_cap = depth.saturating_mul(2).saturating_add(2);
            if can_pass {
                let Some(score) = self.pass_score(battle, depth, action_cap, alpha, INF)? else {
                    return Ok(best);
                };
                alpha = score;
            }
            for action in ordered {
                let Some(score) = self.move_score(&action, depth, action_cap, alpha, INF, false)?
                else {
                    return Ok(best);
                };
                if score > alpha {
                    alpha = score;
                    candidate = Some(action);
                }
            }
            if can_pass || candidate.is_some() {
                best = candidate;
            }
            if alpha >= WIN - 100 {
                break;
            }
        }
        Ok(best)
    }

    fn tick(&mut self) -> bool {
        if self.nodes >= self.budget.nodes {
            false
        } else {
            self.nodes += 1;
            true
        }
    }
    fn pass_score(
        &mut self,
        battle: &Battle,
        depth: u8,
        actions: u8,
        alpha: i32,
        beta: i32,
    ) -> Result<Option<i32>, Error> {
        let mut next = battle.clone();
        next.end_turn()?;
        let changed = next.turn != battle.turn;
        let (a, b) = if changed {
            (-beta, -alpha)
        } else {
            (alpha, beta)
        };
        Ok(self
            .score(
                &next,
                depth.saturating_sub(u8::from(changed)),
                actions.saturating_sub(1),
                a,
                b,
            )?
            .map(|score| if changed { -score } else { score }))
    }
    fn score(
        &mut self,
        battle: &Battle,
        depth: u8,
        actions: u8,
        mut alpha: i32,
        mut beta: i32,
    ) -> Result<Option<i32>, Error> {
        if !self.tick() {
            return Ok(None);
        }
        if battle.phase != Phase::Active {
            return Ok(Some(self.policy.evaluate(battle)));
        }
        if depth == 0 || actions == 0 || battle.pending_choice().is_some() {
            return self.quiesce(battle, 2, alpha, beta);
        }
        let key = battle.search_hash();
        let tt = self.table.get(&key).cloned();
        if let Some(entry) = &tt {
            if entry.depth >= depth && entry.actions >= actions {
                match entry.bound {
                    Bound::Exact => return Ok(Some(entry.score)),
                    Bound::Lower => alpha = alpha.max(entry.score),
                    Bound::Upper => beta = beta.min(entry.score),
                }
                if alpha >= beta {
                    return Ok(Some(entry.score));
                }
            }
        }
        let original_alpha = alpha;
        let mut best_score = -INF;
        if self.policy.can_pass(battle) {
            let Some(score) = self.pass_score(battle, depth, actions, alpha, beta)? else {
                return Ok(None);
            };
            best_score = score;
            alpha = alpha.max(score);
            if alpha >= beta {
                return Ok(Some(score));
            }
        }
        let mut moves = candidates(self.policy, battle, self.legacy)?;
        if moves.is_empty() {
            return Ok(Some(if best_score > -INF {
                best_score
            } else {
                self.policy.evaluate(battle)
            }));
        }
        self.order(battle, &mut moves, tt.as_ref().map(|e| &e.best));
        let mut best_move = moves[0].action().clone();
        for (i, action) in moves.iter().enumerate() {
            let probe = i > 0 && alpha > -INF + 1;
            let Some(mut value) = self.move_score(
                action,
                depth,
                actions,
                alpha,
                if probe { alpha + 1 } else { beta },
                false,
            )?
            else {
                return Ok(None);
            };
            if probe && value > alpha && value < beta {
                let Some(full) = self.move_score(action, depth, actions, alpha, beta, false)?
                else {
                    return Ok(None);
                };
                value = full;
            }
            if value > best_score {
                best_score = value;
                best_move = action.action().clone();
            }
            alpha = alpha.max(value);
            if alpha >= beta {
                break;
            }
        }
        let bound = if best_score <= original_alpha {
            Bound::Upper
        } else if best_score >= beta {
            Bound::Lower
        } else {
            Bound::Exact
        };
        if self.table.len() < self.budget.nodes {
            self.table.insert(
                key,
                Entry {
                    depth,
                    actions,
                    score: best_score,
                    bound,
                    best: best_move,
                },
            );
        }
        Ok(Some(best_score))
    }
    fn move_score(
        &mut self,
        action: &GeneratedBattleAction,
        depth: u8,
        actions: u8,
        alpha: i32,
        beta: i32,
        quiet: bool,
    ) -> Result<Option<i32>, Error> {
        let acting_side = action.battle().turn;
        self.policy
            .score_outcomes(action, self.legacy, |next, chance_node| {
                let changed = next.turn != acting_side;
                let (a, b) = if chance_node {
                    (-INF, INF)
                } else {
                    (alpha, beta)
                };
                let (a, b) = if changed { (-b, -a) } else { (a, b) };
                let value = if quiet {
                    self.quiesce(next, actions.saturating_sub(1), a, b)?
                } else {
                    self.score(
                        next,
                        depth.saturating_sub(u8::from(changed)),
                        actions.saturating_sub(1),
                        a,
                        b,
                    )?
                };
                Ok(value.map(|score| if changed { -score } else { score }))
            })
    }
    fn quiesce(
        &mut self,
        battle: &Battle,
        remaining: u8,
        mut alpha: i32,
        beta: i32,
    ) -> Result<Option<i32>, Error> {
        if !self.tick() {
            return Ok(None);
        }
        let stand = self.policy.stand_pat(battle)?;
        if battle.phase != Phase::Active || remaining == 0 || stand >= beta {
            return Ok(Some(stand));
        }
        alpha = alpha.max(stand);
        let mut captures: Vec<_> = candidates(self.policy, battle, self.legacy)?
            .into_iter()
            .filter(|a| self.policy.tactical_value(battle, a.action()) > 0)
            .collect();
        self.order(battle, &mut captures, None);
        for action in captures.into_iter().take(8) {
            let Some(value) = self.move_score(&action, 0, remaining, alpha, beta, true)? else {
                return Ok(None);
            };
            alpha = alpha.max(value);
            if alpha >= beta {
                break;
            }
        }
        Ok(Some(alpha))
    }
    fn order(
        &self,
        battle: &Battle,
        actions: &mut [GeneratedBattleAction],
        previous: Option<&BattleAction>,
    ) {
        actions.sort_by_cached_key(|a| {
            let tt = i32::from(previous.is_some_and(|p| p == a.action())) * 100_000;
            -(tt + self.policy.ordering_score(battle, a.action()))
        });
    }
}
