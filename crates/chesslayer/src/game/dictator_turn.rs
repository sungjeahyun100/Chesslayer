//! Fixed telegraphs, slot forfeits and historical replay of the dictator's announced turn.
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
            self.plan_enemy_turn();
        }
    }

    pub(super) fn announce_dictator_turn(&self) -> Vec<BossPlan> {
        ai::dictator_plan(&self.battle)
            .unwrap_or_default()
            .into_iter()
            .map(|(before, action)| Self::describe_boss_action(&before, action))
            .collect()
    }
    pub(super) fn describe_boss_action(battle: &Battle, action: BattleAction) -> BossPlan {
        let from = action.from();
        let to = action.destination();
        let target = action.target();
        let occupied = |at| battle.board.piece_at(at).ok().flatten();
        let (name, area, target_positions) = match &action {
            BattleAction::Ability(ability) => {
                let (_, blast, paths) = battle.ability_preview(ability);
                match ability.id {
                    ActiveAbilityId::BossReload => {
                        ("샷건 재장전 · 행동 1회".into(), vec![], vec![])
                    }
                    ActiveAbilityId::BossShot => {
                        let (area, targets) = battle.boss_battle_shot_area(&action);
                        (
                            format!("3갈래 샷건 · {} 방향 · 탄도별 첫 기물 공격", square(target)),
                            area,
                            targets,
                        )
                    }
                    _ => {
                        let name = format!(
                            "습득 능력 · {} · {}",
                            piece_name(
                                ability
                                    .copied_kind
                                    .unwrap_or(content::pieces::TRIBAL_DICTATOR)
                            ),
                            if ability.id == ActiveAbilityId::SelfDestruct {
                                "자폭".into()
                            } else {
                                square(target)
                            },
                        );
                        let (area, targets) = if ability.id == ActiveAbilityId::SelfDestruct {
                            let targets = blast
                                .iter()
                                .copied()
                                .filter(|&at| occupied(at).is_some())
                                .collect();
                            (blast, targets)
                        } else if ability.id == ActiveAbilityId::KingReposition {
                            (ability.targets.clone(), ability.targets.clone())
                        } else {
                            let mut area = vec![target];
                            area.extend(blast);
                            area.extend(paths.into_iter().flatten());
                            (area, vec![target])
                        };
                        (name, area, targets)
                    }
                }
            }
            BattleAction::Move(movement) => {
                let take = movement.first.take;
                let copied = movement
                    .first
                    .transition
                    .as_deref()
                    .and_then(|tag| tag.strip_prefix("boss_copy:"))
                    .and_then(|tag| tag.split_once(':'))
                    .and_then(|(kind, _)| kind.parse::<PieceType>().ok());
                let name = if let Some(kind) = copied {
                    format!("습득 행마 · {} · {}", piece_name(kind), square(to))
                } else if occupied(take).is_some_and(|p| p.owner == PLAYER) {
                    format!("포획 · {}", square(take))
                } else {
                    format!("이동 · {}", square(to))
                };
                (
                    name,
                    vec![to],
                    occupied(take).map(|_| vec![take]).unwrap_or_default(),
                )
            }
        };
        let targets = target_positions
            .into_iter()
            .filter_map(|at| {
                occupied(at).map(|p| BossTargetView {
                    cell: cell(at),
                    chance: match &action {
                        BattleAction::Ability(ability) if ability.id == ActiveAbilityId::Shoot => {
                            battle.battle_action_hit_chance(&action)
                        }
                        _ => battle.hit_chance(from, at),
                    }
                    .unwrap_or(100),
                    name: piece_name(p.kind).into(),
                })
            })
            .collect();
        BossPlan {
            action,
            name,
            area: area.into_iter().map(cell).collect(),
            targets,
        }
    }
    pub(super) fn committed_recommendation(&self, legacy: bool) -> Option<BattleAction> {
        let plan = self.boss_plans.get(usize::from(self.boss_sequence_step))?;
        if legacy && plan.action.legacy_action().is_none() {
            return None;
        }
        committed_candidate(&self.battle, &plan.action).map(GeneratedBattleAction::into_action)
    }
    pub(super) fn perform_dictator_selection(
        &mut self,
        selected: Option<EnemySelection>,
    ) -> Result<(), String> {
        let replaying = self.replaying_command;
        let planned = self
            .boss_plans
            .get(usize::from(self.boss_sequence_step))
            .map(|p| p.action.clone());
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
