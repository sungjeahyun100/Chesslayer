//! Policy selection and validated execution of enemy commands.
use super::*;
use std::borrow::Cow;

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
                .filter(|candidate| candidate.action().indexed_action().is_some())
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
        self.enemy_intents.clear();
        self.enemy_intent_step = 0;
        if self.phase != RunPhase::Combat {
            return;
        }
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
        self.enemy_intents = ai::announce(
            &self.battle,
            self.enemy_intent_policy,
            seed,
            &self.enemy_ability_rounds,
        )
        .unwrap_or_default();
        if self.enemy_intents.is_empty() && self.battle.enemy_bonus_moves() == 0 {
            self.enemy_intents.push(EnemyIntent::Wait.into());
        }
    }

    pub fn enemy_battle_recommendation(&self) -> Result<Option<Command>, String> {
        let Some(action) = self.enemy_choice()? else {
            return Ok(None);
        };
        Ok(Some(enemy_selection_command(&self.battle, action)?))
    }

    /// Inspect the current recommendation without applying it.
    pub fn debug_enemy_search(&self) -> Result<serde_json::Value, String> {
        if self.phase != RunPhase::Combat
            || self.battle.turn != ENEMY
            || self.battle.pending_choice().is_some()
        {
            return Err("적 AI가 행동을 선택할 수 있는 턴이 아닙니다.".into());
        }
        self.enemy_policy
            .tier()
            .diagnose(
                &self.battle,
                self.victory_revives_roster(),
                &self.remaining_enemy_intents(),
            )
            .map_err(engine_error)
    }
    fn enemy_choice(&self) -> Result<Option<BattleAction>, String> {
        if self.phase != RunPhase::Combat || self.battle.turn != ENEMY {
            return Err("적의 턴이 아닙니다.".into());
        }
        if self.battle.is_time_stopped(ENEMY) {
            return Ok(None);
        }
        self.enemy_policy
            .tier()
            .choose_intended(
                &self.battle,
                self.victory_revives_roster(),
                &self.remaining_enemy_intents(),
            )
            .map_err(engine_error)
    }

    fn victory_revives_roster(&self) -> bool {
        // Boss rewards lead to finish_boss, which revives the roster unless a custom map overrides it.
        !self.simulator
            && self.custom_boss_policy().is_none()
            && self
                .current_node
                .is_some_and(|id| self.map.nodes[id].kind == NodeKind::Boss)
    }
    pub(super) fn enemy_step(&mut self) -> Result<(), String> {
        let action = self.enemy_choice()?;
        self.enemy_battle_step_selected(action)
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
        if self.battle.is_time_stopped(ENEMY) {
            if selected.is_some() {
                return Err(engine_error(Error::IllegalAction));
            }
            self.battle.end_turn().map_err(engine_error)?;
            return self.finish_enemy_turn_transition();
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

        self.enemy_intent_step += usize::from(self.enemy_intent_step < self.enemy_intents.len());
        if !acted {
            if slot.is_some_and(|slot| slot.intent != EnemyIntent::Wait) {
                self.log("예고된 적 행동이 불가능해져 실패했습니다.");
            }
            if let Some(slot) = slot {
                self.battle
                    .forfeit_enemy_action(slot.boss_movement)
                    .map_err(engine_error)?;
                self.finish_enemy_turn_transition()?;
            }
        }
        self.finish_enemy_intent_turn()
    }

    pub(super) fn remaining_enemy_intents(&self) -> Cow<'_, [IntentSlot]> {
        if self.battle.is_time_stopped(ENEMY) {
            return Cow::Borrowed(&[IntentSlot { intent: EnemyIntent::Wait, boss_movement: None }]);
        }
        let base = &self.enemy_intents[self.enemy_intent_step..];
        let bonus = usize::from(self.battle.enemy_bonus_moves());
        if bonus == 0 {
            return Cow::Borrowed(base);
        }
        let mut remaining = base.to_vec();
        remaining.resize(remaining.len() + bonus, EnemyIntent::Move.into());
        Cow::Owned(remaining)
    }

    pub(super) fn finish_enemy_intent_turn(&mut self) -> Result<(), String> {
        if self.phase == RunPhase::Combat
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

}

pub(crate) mod state;

pub(crate) fn enemy_selection_command(battle: &Battle, action: BattleAction) -> Result<Command, String> {
        let command = match action {
            BattleAction::Move(_) => {
                let (from, index) = indexed_enemy_choice(battle, &action)?;
                match battle.board.piece_at(action.from()).ok().flatten() {
                    Some(piece) if battle.is_stealth_enemy(piece) => {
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
        Ok(command)
    }

fn indexed_enemy_choice(battle: &Battle, action: &BattleAction) -> Result<(usize, usize), String> {
        let from = action.from();
        let index = battle
            .battle_actions(from)
            .map_err(engine_error)?
            .into_iter()
            .filter(|candidate| candidate.indexed_action().is_some())
            .position(|candidate| &candidate == action)
            .ok_or("AI가 선택한 행동이 현재 전투에서 유효하지 않습니다.")?;
        Ok((cell(from), index))
    }
