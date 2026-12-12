//! Policy selection and validated execution of worker and replay commands.
use super::*;

pub(super) enum EnemySelection {
    Indexed { from: Position, index: usize },
    Typed(BattleAction),
}

impl EnemySelection {
    pub(super) fn from(&self) -> Position {
        match self {
            Self::Indexed { from, .. } => *from,
            Self::Typed(action) => action.from(),
        }
    }
    pub(super) fn resolve(self, battle: &Battle) -> Result<GeneratedBattleAction<'_>, Error> {
        let from = self.from();
        let result = match self {
            EnemySelection::Indexed { index, .. } => battle
                .generated_battle_actions(from)?
                .into_iter()
                .filter(|candidate| candidate.action().legacy_action().is_some())
                .nth(index),
            EnemySelection::Typed(BattleAction::Ability(action)) => {
                return battle.generated_ability_action(action);
            }
            EnemySelection::Typed(action) => battle
                .generated_battle_actions(from)?
                .into_iter()
                .find(|candidate| candidate.action() == &action),
        };
        result.ok_or(Error::IllegalAction)
    }
}

impl Game {
    /// Restore the historical planner before replaying a pre-intent save prefix.
    pub fn begin_legacy_enemy_intent_replay(&mut self) {
        self.legacy_enemy_intent = true;
        self.plan_enemy_turn();
    }

    /// Start using intent rules after the last historical command.
    pub fn finish_legacy_enemy_intent_replay(&mut self) {
        self.legacy_enemy_intent = false;
        if self.phase == RunPhase::Combat && self.enemy_policy == EnemyPolicy::TribalDictator {
            self.enemy_intents = self
                .boss_plans
                .iter()
                .skip(usize::from(self.boss_sequence_step))
                .map(|action| IntentSlot::from_action(action, true))
                .filter(|slot| {
                    self.battle.turn != ENEMY
                        || self
                            .battle
                            .boss()
                            .is_some_and(|boss| match slot.boss_movement {
                                Some(true) => !boss.movement_used,
                                Some(false) => !boss.special_used,
                                None => true,
                            })
                })
                .collect();
            if self.enemy_intents.is_empty() && self.battle.pending_choice().is_none() {
                self.enemy_intents.push(EnemyIntent::Wait.into());
            }
            self.boss_plans.clear();
            if !self.legacy_boss_choice {
                self.boss_sequence_step = 0;
            }
        } else {
            self.plan_enemy_turn();
        }
    }

    /// Reconstruct the intents used to validate commands in an original v30 save.
    pub fn begin_search_intent_replay(&mut self) {
        self.replay_search_intents = true;
        if !self.legacy_enemy_intent {
            self.plan_enemy_turn();
        }
    }

    /// Carry any already-announced slots into play and use tables at the next planning boundary.
    pub fn finish_search_intent_replay(&mut self) {
        self.replay_search_intents = false;
    }

    pub(super) fn plan_enemy_turn(&mut self) {
        self.boss_plans.clear();
        self.boss_sequence_step = 0;
        self.enemy_intents.clear();
        self.enemy_intent_step = 0;
        if self.phase != RunPhase::Combat {
            return;
        }
        if self.legacy_enemy_intent {
            if self.enemy_policy == EnemyPolicy::TribalDictator {
                self.boss_plans = self.announce_dictator_turn();
            }
        } else {
            let plan = if self.replay_search_intents {
                self.enemy_policy
                    .announce_search_history(&self.battle, self.victory_revives_roster())
            } else {
                let node = self.current_node.and_then(|id| self.map.nodes.get(id));
                let seed = ai::IntentSeed {
                    run_seed: self.seed,
                    battle_id: [
                        u64::from(self.floor),
                        node.map_or(u64::MAX, |node| node.id as u64),
                        node.and_then(|node| node.encounter)
                            .map_or(u64::MAX, |index| index as u64),
                        self.cleared_stages,
                    ],
                    round: self.round,
                };
                ai::announce(
                    &self.battle,
                    self.enemy_intent_policy,
                    seed,
                    &self.enemy_ability_rounds,
                )
            };
            self.enemy_intents = plan.unwrap_or_default();
            if self.enemy_intents.is_empty() {
                self.enemy_intents.push(EnemyIntent::Wait.into());
            }
        }
    }

    /// Execute the submitted live command and return the exact selection to append to replay history.
    pub fn dispatch_for_history(&mut self, submitted: Command) -> Result<Command, String> {
        let automatic = matches!(submitted, Command::EnemyStep);
        let committed = self.legacy_enemy_intent
            && self.enemy_policy == EnemyPolicy::TribalDictator
            && self.phase == RunPhase::Combat
            && self.battle.turn == ENEMY
            && self.battle.pending_choice().is_none()
            && matches!(
                submitted,
                Command::EnemyStepSelected { .. } | Command::EnemyAbilitySelected { .. }
            );
        let recorded = if automatic || committed {
            self.enemy_battle_recommendation()?
                .unwrap_or(Command::EnemyStepSelected {
                    from: None,
                    index: None,
                })
        } else {
            submitted.clone()
        };
        // Stale indices still execute the commitment. Typed or empty submissions must pass live validation.
        self.dispatch(if automatic {
            recorded.clone()
        } else {
            submitted
        })?;
        Ok(recorded)
    }

    pub(super) fn enemy_recommendation(&self) -> Result<Option<(usize, usize)>, String> {
        self.enemy_choice(true)?
            .as_ref()
            .map(|action| self.indexed_enemy_choice(action))
            .transpose()
    }
    pub fn enemy_battle_recommendation(&self) -> Result<Option<Command>, String> {
        let Some(action) = self.enemy_choice(false)? else {
            return Ok(None);
        };
        let command = match action {
            BattleAction::Move(_) => {
                let (from, index) = self.indexed_enemy_choice(&action)?;
                match self.battle.board.piece_at(action.from()).ok().flatten() {
                    Some(piece) if self.battle.is_stealth_enemy(piece) => {
                        Command::EnemyPieceStepSelected {
                            piece_id: piece.id,
                            index,
                        }
                    }
                    _ => Command::EnemyStepSelected {
                        from: Some(from),
                        index: Some(index),
                    },
                }
            }
            BattleAction::Ability(ability) => Command::EnemyAbilitySelected {
                from: cell(ability.from),
                ability: ability.id,
                targets: ability.targets.into_iter().map(cell).collect(),
                copied_kind: ability.copied_kind,
            },
        };
        Ok(Some(command))
    }

    /// Inspect the current recommendation without applying it or changing replay history.
    pub fn debug_enemy_search(&self) -> Result<serde_json::Value, String> {
        if self.phase != RunPhase::Combat
            || self.battle.turn != ENEMY
            || self.battle.pending_choice().is_some()
        {
            return Err("적 AI가 행동을 선택할 수 있는 턴이 아닙니다.".into());
        }
        if self.legacy_enemy_intent && self.enemy_policy == EnemyPolicy::TribalDictator {
            return Ok(serde_json::json!({
                "policy": "tribal_dictator",
                "selected": self.committed_recommendation(false).as_ref().map(ai::diagnostic_action),
            }));
        }
        self.enemy_policy
            .tier()
            .diagnose(
                &self.battle,
                self.victory_revives_roster(),
                self.remaining_enemy_intents(),
            )
            .map_err(engine_error)
    }
    fn indexed_enemy_choice(&self, action: &BattleAction) -> Result<(usize, usize), String> {
        let from = action.from();
        let index = self
            .battle
            .battle_actions(from)
            .map_err(engine_error)?
            .into_iter()
            .filter(|candidate| candidate.legacy_action().is_some())
            .position(|candidate| &candidate == action)
            .ok_or("AI가 선택한 행동이 현재 전투에서 유효하지 않습니다.")?;
        Ok((cell(from), index))
    }
    fn enemy_choice(&self, legacy: bool) -> Result<Option<BattleAction>, String> {
        if self.phase != RunPhase::Combat || self.battle.turn != ENEMY {
            return Err("적의 턴이 아닙니다.".into());
        }
        if self.legacy_enemy_intent {
            return match self.enemy_policy {
                EnemyPolicy::Standard(tier) => tier
                    .choose(&self.battle, legacy, self.victory_revives_roster())
                    .map_err(engine_error),
                EnemyPolicy::TribalDictator => Ok(self.committed_recommendation(legacy)),
            };
        }
        self.enemy_policy
            .tier()
            .choose_intended(
                &self.battle,
                self.victory_revives_roster(),
                self.remaining_enemy_intents(),
            )
            .map_err(engine_error)
    }

    fn victory_revives_roster(&self) -> bool {
        // Boss rewards lead to finish_boss, which revives the roster.
        !self.simulator
            && self
                .current_node
                .is_some_and(|id| self.map.nodes[id].kind == NodeKind::Boss)
    }
    pub(super) fn enemy_step(&mut self) -> Result<(), String> {
        // Historical commands without a recorded selection used the indexed action list.
        if self.legacy_enemy_intent && self.replaying_command {
            let selected = self.enemy_recommendation()?;
            self.enemy_step_selected(selected.map(|s| s.0), selected.map(|s| s.1))
        } else {
            let action = self.enemy_choice(false)?;
            self.enemy_battle_step_selected(action)
        }
    }
    pub(super) fn enemy_step_selected(
        &mut self,
        from: Option<usize>,
        index: Option<usize>,
    ) -> Result<(), String> {
        let selected = match (from, index) {
            (Some(from), Some(index)) => Some(EnemySelection::Indexed {
                from: battle_pos(from)?,
                index,
            }),
            (None, None) => None,
            _ => return Err("적의 턴이 아닙니다.".into()),
        };
        self.perform_enemy_selection(selected)
    }
    pub(super) fn enemy_battle_step_selected(
        &mut self,
        action: Option<BattleAction>,
    ) -> Result<(), String> {
        self.perform_enemy_selection(action.map(EnemySelection::Typed))
    }
    pub(super) fn enemy_piece_step_selected(
        &mut self,
        piece_id: PieceId,
        index: usize,
    ) -> Result<(), String> {
        let (from, _) = self
            .battle
            .piece_position(piece_id)
            .filter(|&(_, piece)| self.battle.is_stealth_enemy(piece))
            .ok_or("요청한 적 기물이 없습니다.")?;
        self.perform_enemy_selection(Some(EnemySelection::Indexed { from, index }))
    }
    fn perform_enemy_selection(&mut self, selected: Option<EnemySelection>) -> Result<(), String> {
        if self.phase != RunPhase::Combat
            || self.battle.turn != ENEMY
            || self.battle.pending_choice().is_some()
        {
            return Err("적의 턴이 아닙니다.".into());
        }
        if self.legacy_enemy_intent {
            return self.perform_legacy_enemy_selection(selected);
        }
        let slot = self.remaining_enemy_intents().first().copied();
        let acted = self.perform_action(|battle| {
            if let Some(selection) = selected {
                let candidate = selection.resolve(battle)?;
                if slot.is_some_and(|slot| slot.accepts(battle, candidate.action())) {
                    return Ok(Some(candidate));
                }
                return Err(Error::IllegalAction);
            }
            if let Some(slot) = slot.filter(|slot| slot.intent != EnemyIntent::Wait) {
                if ai::legal(battle)?
                    .iter()
                    .any(|a| slot.accepts(battle, a.action()))
                {
                    return Err(Error::IllegalAction);
                }
            }
            Ok(None)
        })?;
        if self.phase != RunPhase::Combat || self.battle.turn != ENEMY {
            return Ok(());
        }

        self.enemy_intent_step += usize::from(slot.is_some());
        if !acted {
            if slot.is_some_and(|slot| slot.intent != EnemyIntent::Wait) {
                self.log("예고된 적 행동이 불가능해져 실패했습니다.");
            }
            if let Some(slot) = slot.filter(|slot| {
                slot.boss_movement.is_some() || !self.remaining_enemy_intents().is_empty()
            }) {
                self.battle
                    .forfeit_enemy_action(slot.boss_movement)
                    .map_err(engine_error)?;
                self.finish_enemy_turn_transition()?;
            }
        }
        self.finish_enemy_intent_turn()
    }

    pub(super) fn remaining_enemy_intents(&self) -> &[IntentSlot] {
        &self.enemy_intents[self.enemy_intent_step..]
    }

    pub(super) fn finish_enemy_intent_turn(&mut self) -> Result<(), String> {
        if !self.legacy_enemy_intent
            && self.phase == RunPhase::Combat
            && self.battle.turn == ENEMY
            && self.remaining_enemy_intents().is_empty()
            && self.battle.pending_choice().is_none()
        {
            self.battle.end_turn().map_err(engine_error)?;
            self.finish_enemy_turn_transition()?;
        }
        Ok(())
    }

    fn finish_enemy_turn_transition(&mut self) -> Result<(), String> {
        self.events();
        self.check_finish()?;
        if self.phase == RunPhase::Combat && self.battle.turn == PLAYER {
            self.begin_player_turn();
        }
        Ok(())
    }

    fn perform_legacy_enemy_selection(
        &mut self,
        selected: Option<EnemySelection>,
    ) -> Result<(), String> {
        if self.enemy_policy == EnemyPolicy::TribalDictator {
            return self.perform_dictator_selection(selected);
        }
        let replaying = self.replaying_command;
        let acted = self.perform_action(|battle| {
            let Some(selection) = selected else {
                for (i, piece) in battle.board.cells().iter().enumerate() {
                    if !piece.is_some_and(|p| p.owner == ENEMY) {
                        continue;
                    }
                    let from = battle_pos(i).map_err(|_| Error::IllegalAction)?;
                    let has_actions = if replaying {
                        !battle.legal_actions(from)?.is_empty()
                    } else {
                        !battle.battle_actions(from)?.is_empty()
                    };
                    if has_actions {
                        return Err(Error::IllegalAction);
                    }
                }
                return Ok(None);
            };
            selection.resolve(battle).map(Some)
        })?;
        if !acted {
            self.battle.end_turn().map_err(engine_error)?;
            self.events();
            self.check_finish()?;
            if self.phase == RunPhase::Combat && self.battle.turn == PLAYER {
                self.begin_player_turn();
                self.log("적에게 합법적인 수가 없어 턴을 넘겼습니다. 전투는 계속됩니다.");
            }
        }
        Ok(())
    }
}
