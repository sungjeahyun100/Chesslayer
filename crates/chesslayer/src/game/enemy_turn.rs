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
    pub(super) fn plan_enemy_turn(&mut self) {
        self.boss_plans.clear();
        self.boss_sequence_step = 0;
        if self.phase != RunPhase::Combat {
            return;
        }
        if self.enemy_policy == EnemyPolicy::TribalDictator {
            self.boss_plans = self.announce_dictator_turn();
        }
    }

    /// Execute the submitted live command and return the exact selection to append to replay history.
    pub fn dispatch_for_history(&mut self, submitted: Command) -> Result<Command, String> {
        let automatic = matches!(submitted, Command::EnemyStep);
        let committed = self.enemy_policy == EnemyPolicy::TribalDictator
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
                    Some(piece) if conceals_enemy_position(piece) => {
                        Command::EnemyPieceStepSelected { piece_id: piece.id, index }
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
        match self.enemy_policy {
            EnemyPolicy::Standard(tier) => tier
                .diagnose(&self.battle, self.victory_revives_roster())
                .map_err(engine_error),
            EnemyPolicy::TribalDictator => Ok(serde_json::json!({
                "policy": "tribal_dictator",
                "selected": self.committed_recommendation(false).as_ref().map(ai::diagnostic_action),
            })),
        }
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
        match self.enemy_policy {
            EnemyPolicy::Standard(tier) => tier
                .choose(&self.battle, legacy, self.victory_revives_roster())
                .map_err(engine_error),
            EnemyPolicy::TribalDictator => Ok(self.committed_recommendation(legacy)),
        }
    }

    fn victory_revives_roster(&self) -> bool {
        // Campaign/endless boss rewards lead to finish_boss, which revives the roster.
        !self.simulator
            && self.mode != RunMode::FloorOneBeta
            && self
                .current_node
                .is_some_and(|id| self.map.nodes[id].kind == NodeKind::Boss)
    }
    pub(super) fn enemy_step(&mut self) -> Result<(), String> {
        // Historical commands without a recorded selection used the indexed action list.
        if self.replaying_command {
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
                from: enemy_pos(from)?,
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
        let (from, _) = self.battle.piece_position(piece_id)
            .filter(|&(_, piece)| conceals_enemy_position(piece))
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
                    let from = enemy_pos(i).map_err(|_| Error::IllegalAction)?;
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
