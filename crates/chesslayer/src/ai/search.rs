//! Iterative deepening, alpha-beta windows and a node-limited transposition table.
use super::{candidates, Budget, EnemyIntent, IntentSlot, Policy, WIN};
use crate::{battle::GeneratedBattleAction, Battle, BattleAction, Error, Phase};
use serde::Serialize;
use std::collections::HashMap;
const INF: i32 = WIN + 100_000;

#[derive(Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub(super) struct ActionRank {
    pub(super) priority: u8,
    pub(super) score: i32,
}
impl ActionRank {
    pub(super) const WIN: u8 = 6;
}

#[derive(Serialize)]
struct CandidateDiagnostic {
    action: serde_json::Value,
    ordering: ActionRank,
    score: Option<i32>,
    upper_bound: bool,
}

#[derive(Default, Serialize)]
pub(super) struct SearchDiagnostics {
    depth: u8,
    nodes: usize,
    node_budget: usize,
    budget_exhausted: bool,
    used_fallback: bool,
    candidates: Vec<CandidateDiagnostic>,
}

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
    table: HashMap<(u64, Option<usize>), Entry>,
    horizon_scores: HashMap<u64, i32>,
    diagnostics: Option<SearchDiagnostics>,
    intents: Vec<IntentSlot>,
}

impl<P: Policy> Search<P> {
    pub(super) fn new(budget: Budget, policy: P, legacy: bool) -> Self {
        Self {
            nodes: 0,
            budget,
            policy,
            legacy,
            table: HashMap::new(),
            horizon_scores: HashMap::new(),
            diagnostics: None,
            intents: vec![],
        }
    }

    pub(super) fn enable_diagnostics(&mut self) {
        self.diagnostics = Some(SearchDiagnostics {
            node_budget: self.budget.nodes,
            ..SearchDiagnostics::default()
        });
    }

    pub(super) fn diagnostics(&self) -> Option<&SearchDiagnostics> {
        self.diagnostics.as_ref()
    }

    pub(super) fn choose<'a>(
        &mut self,
        battle: &'a Battle,
    ) -> Result<Option<GeneratedBattleAction<'a>>, Error> {
        self.choose_at(battle, None)
    }

    pub(super) fn choose_intended<'a>(
        &mut self,
        battle: &'a Battle,
        intents: &[IntentSlot],
    ) -> Result<Option<GeneratedBattleAction<'a>>, Error> {
        self.intents = intents.to_vec();
        self.choose_at(battle, Some(0))
    }

    fn actions<'a>(
        &self,
        battle: &'a Battle,
        intent: Option<usize>,
    ) -> Result<Vec<GeneratedBattleAction<'a>>, Error> {
        if let Some(index) = intent {
            let Some(slot) = self
                .intents
                .get(index)
                .filter(|slot| slot.intent != EnemyIntent::Wait)
            else {
                return Ok(vec![]);
            };
            let mut actions = candidates(self.policy, battle, self.legacy)?;
            actions.retain(|a| slot.accepts(battle, a.action()));
            if slot.intent == EnemyIntent::Move {
                if let Some(prefer) = battle
                    .piece_position(battle.royal_id)
                    .and_then(|(_, royal)| battle.piece_definition(royal.kind))
                    .and_then(|definition| definition.preferred_enemy_move)
                {
                    // Preferences never invalidate an announcement or change move indices.
                    if actions.iter().any(|a| prefer(battle, a.action())) {
                        actions.retain(|a| prefer(battle, a.action()));
                    }
                }
            }
            return Ok(actions);
        }
        candidates(self.policy, battle, self.legacy)
    }

    fn choose_at<'a>(
        &mut self,
        battle: &'a Battle,
        intent: Option<usize>,
    ) -> Result<Option<GeneratedBattleAction<'a>>, Error> {
        let actions = self.actions(battle, intent)?;
        if actions.is_empty() {
            return Ok(None);
        }
        let ranks = self.policy.rank_root(&actions)?;
        let mut ranked: Vec<_> = (0..actions.len()).collect();
        let fallback = if let Some(ranks) = &ranks {
            ranked.sort_by_key(|&index| std::cmp::Reverse(ranks[index]));
            if let Some(diagnostics) = &mut self.diagnostics {
                diagnostics.candidates = ranked
                    .iter()
                    .take(8)
                    .map(|&index| CandidateDiagnostic {
                        action: super::diagnostic_action(actions[index].action()),
                        ordering: ranks[index],
                        score: None,
                        upper_bound: false,
                    })
                    .collect();
            }
            ranked.iter().map(|&index| actions[index].clone()).collect()
        } else {
            let mut fallback = actions.clone();
            self.order(battle, &mut fallback, None);
            fallback
        };
        let can_pass = self.policy.can_pass(battle);
        let mut best = self.policy.fallback(battle, fallback, self.legacy)?;
        if let Some(diagnostics) = &mut self.diagnostics {
            diagnostics.used_fallback = best.is_some();
        }
        for depth in 1..=self.budget.turns {
            let previous = best.as_ref().map(GeneratedBattleAction::action);
            let ordered = if let Some(ranks) = &ranks {
                // Keep known immediate wins ahead of last iteration's principal move.
                ranked.sort_by_key(|&index| {
                    std::cmp::Reverse((
                        ranks[index].priority == ActionRank::WIN,
                        previous == Some(actions[index].action()),
                        ranks[index],
                    ))
                });
                ranked
                    .iter()
                    .map(|&index| (actions[index].clone(), ranks[index]))
                    .collect::<Vec<_>>()
            } else {
                let mut ordered = actions.clone();
                self.order(battle, &mut ordered, previous);
                ordered
                    .into_iter()
                    .map(|action| (action, ActionRank::default()))
                    .collect()
            };
            let mut candidate = None;
            let mut alpha = -INF;
            let action_cap = depth.saturating_mul(2).saturating_add(2);
            let mut scores = Vec::new();
            if can_pass {
                let Some(score) = self.pass_score(battle, depth, action_cap, alpha, INF, intent)?
                else {
                    return Ok(best);
                };
                alpha = score;
            }
            for (action, ordering) in ordered {
                let Some(score) =
                    self.move_score(&action, depth, action_cap, alpha, INF, intent, false)?
                else {
                    return Ok(best);
                };
                if self.diagnostics.is_some() {
                    scores.push(CandidateDiagnostic {
                        action: super::diagnostic_action(action.action()),
                        ordering,
                        score: Some(score),
                        upper_bound: score <= alpha,
                    });
                }
                if score > alpha {
                    alpha = score;
                    candidate = Some(action);
                }
            }
            if can_pass || candidate.is_some() {
                best = candidate;
            }
            if let Some(diagnostics) = &mut self.diagnostics {
                scores.sort_by_key(|entry| std::cmp::Reverse((entry.score, !entry.upper_bound)));
                scores.truncate(8);
                diagnostics.candidates = scores;
                diagnostics.depth = depth;
                diagnostics.used_fallback = false;
            }
            if self.policy.stop_after_depth(alpha) {
                break;
            }
        }
        Ok(best)
    }

    fn tick(&mut self) -> bool {
        if self.nodes >= self.budget.nodes {
            if let Some(diagnostics) = &mut self.diagnostics {
                diagnostics.budget_exhausted = true;
            }
            false
        } else {
            self.nodes += 1;
            if let Some(diagnostics) = &mut self.diagnostics {
                diagnostics.nodes = self.nodes;
            }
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
        intent: Option<usize>,
    ) -> Result<Option<i32>, Error> {
        let mut next = battle.clone();
        if let Some(slot) = intent.and_then(|index| {
            self.intents
                .get(index)
                .filter(|slot| slot.boss_movement.is_some() || index + 1 < self.intents.len())
        }) {
            next.forfeit_enemy_action(slot.boss_movement)?;
            if intent.is_some_and(|index| index + 1 == self.intents.len())
                && next.turn == battle.turn
                && next.phase == Phase::Active
            {
                next.end_turn()?;
            }
        } else {
            next.end_turn()?;
        }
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
                intent.filter(|_| !changed).map(|index| index + 1),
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
        intent: Option<usize>,
    ) -> Result<Option<i32>, Error> {
        if !self.tick() {
            return Ok(None);
        }
        if battle.phase != Phase::Active {
            return Ok(Some(self.policy.evaluate(battle)));
        }
        if depth == 0 || actions == 0 || battle.pending_choice().is_some() {
            if self.policy.uses_classic_quiescence() {
                return self.quiesce(battle, 2, alpha, beta);
            }
            let key = battle.search_hash();
            if let Some(&score) = self.horizon_scores.get(&key) {
                return Ok(Some(score));
            }
            let score = self.policy.stand_pat(battle)?;
            self.horizon_scores.insert(key, score);
            return Ok(Some(score));
        }
        let key = (battle.search_hash(), intent);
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
            let Some(score) = self.pass_score(battle, depth, actions, alpha, beta, intent)? else {
                return Ok(None);
            };
            best_score = score;
            alpha = alpha.max(score);
            if alpha >= beta {
                return Ok(Some(score));
            }
        }
        let mut moves = self.actions(battle, intent)?;
        if moves.is_empty() {
            if best_score == -INF && self.policy.pass_if_empty() {
                return self.pass_score(battle, depth, actions, alpha, beta, intent);
            }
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
                intent,
                false,
            )?
            else {
                return Ok(None);
            };
            if probe && value > alpha && value < beta {
                let Some(full) =
                    self.move_score(action, depth, actions, alpha, beta, intent, false)?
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
    #[allow(clippy::too_many_arguments)]
    fn move_score(
        &mut self,
        action: &GeneratedBattleAction,
        depth: u8,
        actions: u8,
        alpha: i32,
        beta: i32,
        intent: Option<usize>,
        quiet: bool,
    ) -> Result<Option<i32>, Error> {
        let acting_side = action.battle().turn;
        self.policy
            .score_outcomes(action, self.legacy, |next, chance_node| {
                let mut finished_turn;
                let next = if intent.is_some_and(|index| index + 1 == self.intents.len())
                    && next.turn == acting_side
                    && next.phase == Phase::Active
                    && next.pending_choice().is_none()
                {
                    finished_turn = next.clone();
                    finished_turn.end_turn()?;
                    &finished_turn
                } else {
                    next
                };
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
                        intent.filter(|_| !changed).map(|index| index + 1),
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
            let Some(value) = self.move_score(&action, 0, remaining, alpha, beta, None, true)?
            else {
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
