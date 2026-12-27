//! choices rules. The call sites retain their original ordering.
use super::*;

impl Battle {
    pub fn pending_choice(&self) -> Option<EffectChoice> {
        self.mechanics.choices.front().map(|c| c.view.clone())
    }
    pub(in crate::battle) fn enqueue(
        &mut self,
        prompt: ChoicePrompt,
        targets: Vec<PieceId>,
        effect: ChoiceEffect,
        can_finish: bool,
    ) {
        if !targets.is_empty() {
            let queue = if self.is_time_stopped(PLAYER) {
                &mut self.mechanics.time_stop_choices
            } else {
                &mut self.mechanics.choices
            };
            queue.push_back(PendingChoice {
                prompt,
                view: EffectChoice {
                    name: prompt.text(&effect).expect("prompt matches its effect").into(),
                    targets,
                    can_finish,
                },
                effect,
            });
        }
    }
    pub(in crate::battle) fn restore_choices_after_time_stop(&mut self) {
        if self.turn != PLAYER || self.is_time_stopped(PLAYER) {
            return;
        }
        let deferred = std::mem::take(&mut self.mechanics.time_stop_choices);
        for mut choice in deferred {
            if !choice.view.targets.is_empty() {
                // An earlier choice can still change targets queued before a
                // freeze, so the player must be able to dismiss a stale choice.
                choice.view.can_finish = true;
                self.mechanics.choices.push_back(choice);
            }
        }
    }
    pub(in crate::battle) fn clear_time_stop_choices(&mut self) {
        self.mechanics.time_stop_choices.clear();
    }
    pub fn abandon_battle(&mut self) {
        self.phase = Phase::Finished;
        self.dismiss_reinforcements();
        self.mechanics.choices.clear();
        self.mechanics.time_stop_choices.clear();
        self.combat_events.clear();
    }
    #[cfg(test)]
    pub(crate) fn enqueue_test_choice(&mut self, target: PieceId) {
        self.enqueue(
            ChoicePrompt::Hunger,
            vec![target],
            ChoiceEffect::Status(StatusChange::Grant(crate::StatusId::Hunger, 1)),
            false,
        );
    }
    pub fn resolve_choice(&mut self, target: PieceId) -> Result<(), String> {
        self.transact(|battle| battle.apply_choice(target))
    }

    fn apply_choice(&mut self, target: PieceId) -> Result<(), String> {
        if self.is_time_stopped(PLAYER) {
            return Err("시간정지 중에는 턴 종료만 할 수 있습니다.".into());
        }
        let choice = self
            .mechanics
            .choices
            .front()
            .cloned()
            .ok_or("해결할 능력이 없습니다.")?;
        if target == 0 && choice.view.can_finish {
            self.mechanics.choices.pop_front();
        } else {
            if !choice.view.targets.contains(&target) {
                return Err("강조된 대상을 선택하세요.".into());
            }
            self.mechanics.choices.pop_front();
            match choice.effect {
                ChoiceEffect::Status(change) => {
                    // Choices are captured when queued; their recipient may already have left the board.
                    self.execute_effect_follow_up(EffectCommand::ChangeSelectedStatus {
                        target,
                        change,
                    })
                    .map_err(|e| format!("{e:?}"))?;
                }
                ChoiceEffect::Ability { actor, source, ability, .. } => {
                    self.resolve_queued_ability_target(actor, source, ability, target)
                        .map_err(|e| format!("{e:?}"))?;
                }
            }
        }
        self.sync_players();
        self.update_result(ResultReason::RoyalCaptured);
        if self.mechanics.choices.is_empty() && self.phase == Phase::Active {
            let side = self.turn;
            self.finish_forced_turn().map_err(|e| format!("{e:?}"))?;
            if self.turn == side
                && self.phase == Phase::Active
                && !self.player_uses_mana_movement()
                && self.actions_left == 0
            {
                self.advance_turn().map_err(|e| format!("{e:?}"))?;
            }
        }
        if self.uses_mana_movement() {
            self.settle_mana();
        }
        Ok(())
    }
}

pub(crate) mod state;
