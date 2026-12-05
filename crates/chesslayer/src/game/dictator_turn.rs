//! Replay compatibility for historical dictator telegraphs and slot execution.
use super::{enemy_turn::EnemySelection, *};

/// Recheck the fixed actor and targets against the live board after the player's turn.
fn committed_candidate<'a>(
    battle: &'a Battle,
    action: &BattleAction,
) -> Option<GeneratedBattleAction<'a>> {
    if battle.board.piece_at(action.from()).ok().flatten()?.id != battle.boss_id {
        return None;
    }
    EnemySelection::Typed(action.clone()).resolve(battle).ok()
}

impl Game {
    /// Version 19 histories finished the boss turn after one recorded action.
    /// Keep that boundary only while replaying the migrated history prefix.
    pub fn replay_legacy_command(&mut self, command: Command) -> Result<(), String> {
        self.legacy_boss_turn = true;
        let result = self.replay_command(command);
        self.legacy_boss_turn = false;
        result
    }

    pub fn finish_legacy_replay(&mut self) {
        // A save may stop between a legacy action and its target selection.
        // Keep that action's sequence until the final choice resolves; planning
        // cannot advance a projected turn while a choice is still pending.
        self.legacy_boss_choice = self.battle.pending_choice().is_some();
        if !self.legacy_boss_choice {
            self.plan_enemy_turn();
        }
    }

    /// A migrated command may stop while a target choice still owns the old one-action slot.
    pub(super) fn finish_legacy_enemy_slot(&mut self, acting_side: PlayerId) -> Result<(), String> {
        if (self.legacy_boss_turn || self.legacy_boss_choice)
            && acting_side == ENEMY
            && self.battle.turn == ENEMY
            && self.enemy_policy == EnemyPolicy::TribalDictator
            && self.boss_sequence_step >= 1
            && self.battle.phase == Phase::Active
            && self.battle.pending_choice().is_none()
        {
            self.battle.end_turn().map_err(engine_error)?;
        }
        Ok(())
    }

    pub(super) fn resume_plan_after_legacy_choice(&mut self) {
        if self.legacy_boss_choice && self.battle.pending_choice().is_none() {
            self.legacy_boss_choice = false;
            if self.legacy_enemy_intent {
                self.plan_enemy_turn();
            }
        }
    }

    pub(super) fn announce_dictator_turn(&self) -> Vec<BattleAction> {
        ai::dictator_plan(&self.battle)
            .unwrap_or_default()
            .into_iter()
            .map(|(_, action)| action)
            .collect()
    }
    pub(super) fn committed_recommendation(&self, legacy: bool) -> Option<BattleAction> {
        let plan = self.boss_plans.get(usize::from(self.boss_sequence_step))?;
        if legacy && plan.legacy_action().is_none() {
            return None;
        }
        committed_candidate(&self.battle, plan).map(GeneratedBattleAction::into_action)
    }
    pub(super) fn perform_dictator_selection(
        &mut self,
        selected: Option<EnemySelection>,
    ) -> Result<(), String> {
        let replaying = self.replaying_command;
        let planned = self
            .boss_plans
            .get(usize::from(self.boss_sequence_step))
            .cloned();
        let acted = self.perform_action(|battle| {
            if replaying {
                return selected
                    .map(|selection| selection.resolve(battle))
                    .transpose();
            }
            let Some(plan) = planned.as_ref() else {
                return Ok(None);
            };
            let candidate = committed_candidate(battle, plan);
            match selected {
                None if candidate.is_some() => Err(Error::IllegalAction),
                Some(selection)
                    if selection.from() != plan.from()
                        || matches!(&selection, EnemySelection::Typed(action) if action != plan) =>
                {
                    Err(Error::IllegalAction)
                }
                _ => Ok(candidate),
            }
        })?;
        if !acted {
            if let Some(action) = &planned {
                self.battle
                    .forfeit_boss_battle_action(action)
                    .map_err(engine_error)?;
            } else {
                self.battle.end_turn().map_err(engine_error)?;
            }
            self.boss_sequence_step = self.boss_sequence_step.saturating_add(1);
            self.events();
            self.check_finish()?;
            if planned.is_some() && self.phase == RunPhase::Combat {
                self.log("예고된 적 행동이 불가능해져 실패했습니다.");
            }
            if self.phase == RunPhase::Combat && self.battle.turn == PLAYER {
                self.begin_player_turn();
            }
        } else if self.phase == RunPhase::Combat && self.battle.turn == ENEMY {
            self.boss_sequence_step = self.boss_sequence_step.saturating_add(1);
        }
        if self.phase == RunPhase::Combat
            && self.battle.turn == ENEMY
            && (self.legacy_boss_turn
                || usize::from(self.boss_sequence_step) >= self.boss_plans.len())
            && self.battle.pending_choice().is_none()
        {
            self.battle.end_turn().map_err(engine_error)?;
            self.events();
            self.check_finish()?;
            if self.phase == RunPhase::Combat {
                self.begin_player_turn();
            }
        }
        Ok(())
    }
}
