//! choices rules. The call sites retain their original ordering.
use super::*;

impl Battle {
    pub(in crate::battle) fn prune_expired_summon_choices(
        &mut self,
        summons: &BTreeMap<PieceId, bool>,
    ) {
        for queue in [
            &mut self.mechanics.choices,
            &mut self.mechanics.time_stop_choices,
        ] {
            queue.retain_mut(|choice| {
                choice
                    .view
                    .targets
                    .retain(|id| summons.get(id) != Some(&false));
                !choice.view.targets.is_empty()
            });
        }
    }

    pub fn pending_choice(&self) -> Option<EffectChoice> {
        self.mechanics.choices.front().map(|c| c.view.clone())
    }
    pub(in crate::battle) fn enqueue(
        &mut self,
        name: &str,
        targets: Vec<PieceId>,
        effect: ChoiceEffect,
        can_finish: bool,
    ) {
        if !targets.is_empty() {
            let queue = if self.time_stop().is_some() {
                &mut self.mechanics.time_stop_choices
            } else {
                &mut self.mechanics.choices
            };
            queue.push_back(PendingChoice {
                view: EffectChoice {
                    name: name.into(),
                    targets,
                    can_finish,
                },
                effect,
            });
        }
    }
    pub(in crate::battle) fn restore_choices_after_time_stop(&mut self) {
        if self.turn != PLAYER || self.time_stop().is_some() {
            return;
        }
        let deferred = std::mem::take(&mut self.mechanics.time_stop_choices);
        for mut choice in deferred {
            choice.view.targets = match choice.effect {
                ChoiceEffect::ReservePawn => self.friendly_empty_cells(false),
                ChoiceEffect::Revenge(enemy) => self.counterattack_candidates(enemy, false),
                ChoiceEffect::LastDefense(enemy) => self.counterattack_candidates(enemy, true),
                _ => choice.view.targets,
            };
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
    pub(in crate::battle) fn choose_ally(
        &mut self,
        at: Position,
        owner: PlayerId,
        except: PieceId,
        range: i32,
        n: u8,
        label: &str,
    ) {
        if owner == PLAYER {
            let targets = self
                .living(owner)
                .into_iter()
                .filter(|(pos, p)| p.id != except && distance(*pos, at) <= range)
                .map(|(_, p)| p.id)
                .collect();
            self.enqueue(
                label,
                targets,
                ChoiceEffect::Status(StatusChange::Grant(StatusId::Agility, n)),
                false,
            );
        } else if let Some(id) = self.ally_near(at, owner, except, range) {
            self.grant_agility(id, n);
        }
    }
    pub(in crate::battle) fn queue_formation(&mut self) {
        let targets = self.living(PLAYER).into_iter().map(|(_, p)| p.id).collect();
        self.enqueue(
            "전선잡기: 재배치할 기물 선택 (완료 가능)",
            targets,
            ChoiceEffect::Formation,
            true,
        );
    }
    pub fn resolve_choice(&mut self, target: PieceId) -> Result<(), String> {
        self.transact(|battle| battle.apply_choice(target))
    }

    fn apply_choice(&mut self, target: PieceId) -> Result<(), String> {
        if self.time_stop().is_some() {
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
                ChoiceEffect::Ability { actor, source, ability } => {
                    self.resolve_queued_ability_target(actor, source, ability, target)
                        .map_err(|e| format!("{e:?}"))?;
                }
                ChoiceEffect::Relocate(id) => {
                    let (from, _) = self.piece_position(id).ok_or("기물이 없습니다.")?;
                    let cell = target.checked_sub(10000).ok_or("빈 칸을 선택하세요.")?;
                    let to = Position::new((cell % 8) as i32, (cell / 8) as i32);
                    if self.board.piece_at(to).ok().flatten().is_some() {
                        return Err("빈 칸을 선택하세요.".into());
                    }
                    self.relocate_pieces_with_cell_effects(&[(from, to)])
                        .map_err(|e| format!("{e:?}"))?;
                    if matches!(choice.effect, ChoiceEffect::Relocate(_)) {
                        self.queue_formation();
                    }
                }
                ChoiceEffect::Formation => {
                    let targets = self
                        .board
                        .base_cells()
                        .iter()
                        .enumerate()
                        .filter(|(_, p)| p.is_none())
                        .map(|(i, _)| 10000 + i as u32)
                        .collect();
                    self.enqueue(
                        "전선잡기: 이동할 빈 칸 선택",
                        targets,
                        ChoiceEffect::Relocate(target),
                        false,
                    );
                }
                ChoiceEffect::ReservePawn => {
                    let cell = target.checked_sub(10000).ok_or("빈 칸을 선택하세요.")?;
                    let at = Position::new((cell % 8) as i32, (cell / 8) as i32);
                    self.execute_effect(EffectCommand::SummonReservePawn { at })
                        .map_err(|e| match e {
                            Error::IllegalAction => "아군 진영의 빈칸을 선택하세요.".into(),
                            Error::Board(e) => format!("{e:?}"),
                            e => format!("{e:?}"),
                        })?;
                }
                ChoiceEffect::Revenge(enemy_id) => {
                    self.free_counterattack(target, enemy_id, false)?;
                }
                ChoiceEffect::LastDefense(enemy_id) => {
                    self.free_counterattack(target, enemy_id, true)?;
                }
                ChoiceEffect::ExtraMove => {
                    let (from, _) = self.piece_position(target).ok_or("기물이 없습니다.")?;
                    let destinations: Vec<_> = self
                        .battle_actions_from(from, false)
                        .map_err(|e| format!("{e:?}"))?
                        .into_iter()
                        .filter(BattleAction::starts_with_movement)
                        .filter_map(|action| {
                            self.board
                                .index(action.destination())
                                .map(|i| 10000 + i as u32)
                        })
                        .collect();
                    self.enqueue(
                        "인해전술: 이동할 칸 선택",
                        destinations,
                        ChoiceEffect::ExtraMoveDestination(target),
                        false,
                    );
                }
                ChoiceEffect::ExtraMoveDestination(id) => {
                    let (from, _) = self.piece_position(id).ok_or("기물이 없습니다.")?;
                    let cell = target.checked_sub(10000).ok_or("이동할 칸을 선택하세요.")?;
                    let at = Position::new((cell % 8) as i32, (cell / 8) as i32);
                    let action = self
                        .battle_actions_from(from, false)
                        .map_err(|e| format!("{e:?}"))?
                        .into_iter()
                        .find(|action| at != from && action.destination() == at)
                        .ok_or("합법적인 이동을 선택하세요.")?;
                    self.mechanics.wave_movers.insert(id);
                    self.apply_battle_action_effect_only(&action)
                        .map_err(|e| format!("{e:?}"))?;
                    self.moved_ids.insert(id);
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
