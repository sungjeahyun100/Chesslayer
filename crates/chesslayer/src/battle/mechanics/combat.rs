//! combat rules. The call sites retain their original ordering.
use super::*;

impl Battle {
    pub(in crate::battle) fn counterattack_candidates(
        &self,
        enemy_id: PieceId,
        shooting: bool,
    ) -> Vec<PieceId> {
        let Some((enemy_at, _)) = self.piece_position(enemy_id) else {
            return vec![];
        };
        self.living(PLAYER)
            .into_iter()
            .filter(|(from, actor)| {
                self.can_act(*actor)
                    && if shooting {
                        self.raw_battle_abilities(*actor, *from).any(|action| {
                            action.id == ActiveAbilityId::Shoot && action.targets == [enemy_at]
                        })
                    } else {
                        self.battle_actions_from(*from, false)
                            .ok()
                            .is_some_and(|actions| {
                                actions.iter().any(|action| match action {
                                    BattleAction::Move(action) => action.steps().any(|step| {
                                        step.take == enemy_at
                                            && step.move_to != *from
                                            && !matches!(step.effect, Effect::Move | Effect::Shift)
                                    }),
                                    BattleAction::Ability(ability) => {
                                        ability.moves_on_board()
                                            && ability.affected_square() == Some(enemy_at)
                                    }
                                })
                            })
                    }
            })
            .map(|(_, p)| p.id)
            .collect()
    }
    pub(in crate::battle) fn free_counterattack(
        &mut self,
        ally_id: PieceId,
        enemy_id: PieceId,
        shooting: bool,
    ) -> Result<(), String> {
        let (from, p) = self
            .piece_position(ally_id)
            .ok_or("반격할 아군이 없습니다.")?;
        let (at, _) = self
            .piece_position(enemy_id)
            .ok_or("포획한 적이 없습니다.")?;
        let actions = if shooting {
            self.raw_battle_abilities(p, from)
                .map(BattleAction::Ability)
                .collect()
        } else {
            self.battle_actions_from(from, false)
                .map_err(|e| format!("{e:?}"))?
        };
        let action = actions
            .into_iter()
            .find(|action| {
                self.action_capture_squares(action)
                    .any(|target| target == at)
            })
            .ok_or("반격 가능한 행마가 없습니다.")?;
        self.apply_battle_action_effect_only(&action)
            .map_err(|e| format!("{e:?}"))?;
        self.forced_turn_end |= shooting;
        self.events
            .push(format!("{} 반격.", self.piece_name(p.kind)));
        Ok(())
    }
    pub(in crate::battle) fn apply_mechanics_action(
        &mut self,
        action: &DefaultAction,
        movement: &mut MoveResolution,
    ) -> Result<bool, Error> {
        if self.boss_copied_action(action, movement)? {
            return Ok(true);
        }
        let special = action.steps().any(|s| {
            let q = self.board.piece_at(s.take).ok().flatten();
            s.effect == Effect::Catch
                || q.is_some_and(|p| {
                    p.kind == pieces::CORPSE
                        || self.layer_defeat_reaction(p).is_some()
                        || (self.self_defense_target == Some(p.id)
                            && self.board.piece_at(s.from).ok().flatten()
                                .is_some_and(|actor| self.layer_defeat_reaction(actor).is_some()))
                        || self
                            .piece_definition(p.kind)
                            .is_some_and(|d| d.on_defeat.is_some())
                        || self.status(p.id).ingredient
                })
        });
        if !special {
            return Ok(false);
        }
        for step in action.steps() {
            let Some(captor) = self.board.piece_at(step.from)? else {
                break;
            };
            let victim = self.board.piece_at(step.take)?;
            let capture = !matches!(step.effect, Effect::Move | Effect::Shift) && victim.is_some();
            if capture {
                let victim = victim.unwrap();
                if victim.kind == pieces::CORPSE {
                    movement.contact(step.take, victim, ActionResult::Hit);
                    apply_default_action(&mut self.board, &DefaultAction::one(step.clone()))?;
                    self.boss_on_death(victim, step.take);
                    self.eat_corpse(captor.id)?;
                    self.forced_turn_end = true;
                } else {
                    let origin = self.movement_capture_origin(captor);
                    let mut health_after = 0;
                    if !self.bosses.contains_key(&victim.id) {
                        let damage = self.stats(captor.id).attack.max(0);
                        let catalog = self.piece_catalog;
                        let stats = self.stats_mut(victim.id);
                        let hp_before = stats.health;
                        stats.health = hp_before.saturating_sub(damage);
                        health_after = stats.health;
                        if health_after < hp_before {
                            movement.record_stealth_hit(
                                catalog,
                                captor,
                                EffectHit {
                                    at: step.take,
                                    piece_id: victim.id,
                                    hp_before,
                                    hp_after: health_after.max(0),
                                },
                            );
                        }
                        health_after = self.resolve_piece_damage(victim, step.take, hp_before, origin.id)?;
                    }
                    let leaves_corpse =
                        self.status(victim.id).ingredient && !self.is_royal_piece(victim.id);
                    if !self.boss_hit(victim, step.take, Some(captor.id), origin)?
                        || self.board.piece_at(step.take)? != Some(victim)
                        || self.board.piece_at(step.from)? != Some(captor)
                        || !self.can_resolve_capture(
                            step.take, victim, health_after, leaves_corpse && health_after <= 0, origin,
                        )?
                    {
                        movement.contact(step.take, victim, ActionResult::Hit);
                        break;
                    }
                    if leaves_corpse {
                        self.make_corpse(step.take)?;
                        self.record_capture(victim, step.take, origin)?;
                        movement.contact(step.take, victim, ActionResult::Corpse);
                    } else {
                        movement.contact(step.take, victim, ActionResult::Hit);
                        apply_default_action(&mut self.board, &DefaultAction::one(step.clone()))?;
                        self.record_capture(victim, step.take, origin)?;
                        self.boss_on_death(victim, step.take);
                    }
                    self.record_kill(captor, victim)?;
                    if self.absorbs_captured_movement(captor, victim) {
                        self.absorbed.entry(captor.id).or_default().insert(victim.kind);
                    }
                    if !leaves_corpse {
                        self.resolve_defeat_reaction(victim, step.take)?;
                    }
                    if victim.owner == PLAYER && self.self_defense_target == Some(victim.id) {
                        self.resolve_capture_retaliation(captor.id, victim)?;
                    }
                    // A live ingredient capture ends here. The new corpse needs its own action.
                    if leaves_corpse {
                        break;
                    }
                }
            } else {
                if let Some(swapped) = victim {
                    movement.contact(step.take, swapped, ActionResult::None);
                }
                apply_default_action(&mut self.board, &DefaultAction::one(step.clone()))?;
            }
            movement.landed(step.move_to);
        }
        self.sync_players();
        self.update_result(ResultReason::RoyalCaptured);
        Ok(true)
    }
    pub(in crate::battle) fn absorbs_captured_movement(&self, captor: Piece, victim: Piece) -> bool {
        captor.owner <= ENEMY && victim.owner <= ENEMY && victim.owner != captor.owner
            && self.piece_has_passive(captor, pieces::PassiveAbility::AbsorbCapturedMovement)
    }

    pub(in crate::battle) fn record_kill(
        &mut self,
        captor: Piece,
        victim: Piece,
    ) -> Result<(), Error> {
        if captor.owner == PLAYER && victim.owner == ENEMY {
            self.mechanics.killed_this_turn = true;
            self.initiative_turns_left = 0;
        }
        if captor.owner == ENEMY && victim.owner == PLAYER {
            self.enemy_initiative_turns_left = 0;
        }
        if captor.owner == ENEMY
            && victim.owner == PLAYER
            && !self.mechanics.temporary_pieces.contains(&victim.id)
        {
            if self.mechanics.mobilization_left > 0 {
                self.mechanics.mobilization_left -= 1;
                self.mechanics.pending_mana += 1;
            }
            self.mechanics.regular_losses = self.mechanics.regular_losses.saturating_add(1);
            self.resolve_relic_event(RelicEvent::RegularLoss {
                count: self.mechanics.regular_losses,
                victim: victim.id,
            })?;
            if self.turn == ENEMY && self.mechanics.reckless.remove(&victim.id) {
                self.mechanics.pending_mana -= 1;
            }
            if self.mechanics.relief_ready {
                self.mechanics.relief_ready = false;
                let cells = self.friendly_empty_cells(false);
                self.enqueue(
                    ChoicePrompt::ReservePawn,
                    cells,
                    ChoiceEffect::ReservePawn,
                    false,
                );
            }
            if self.mechanics.revenge_ready {
                self.mechanics.revenge_ready = false;
                let targets = self.counterattack_candidates(captor.id, false);
                self.enqueue(
                    ChoicePrompt::Revenge,
                    targets,
                    ChoiceEffect::Revenge(captor.id),
                    false,
                );
            }
            if self.mechanics.last_defense_ready {
                self.mechanics.last_defense_ready = false;
                let targets = self.counterattack_candidates(captor.id, true);
                self.enqueue(
                    ChoicePrompt::LastDefense,
                    targets,
                    ChoiceEffect::LastDefense(captor.id),
                    false,
                );
            }
        }
        if captor.owner == PLAYER && victim.owner == ENEMY && self.mechanics.human_wave_left > 0 {
            self.mechanics.human_wave_left -= 1;
            let targets = self
                .living(PLAYER)
                .into_iter()
                .filter(|(from, p)| {
                    p.id != captor.id
                        && !self.mechanics.wave_movers.contains(&p.id)
                        && self
                            .battle_actions_from(*from, false)
                            .ok()
                            .is_some_and(|actions| {
                                actions.iter().any(BattleAction::starts_with_movement)
                            })
                })
                .map(|(_, p)| p.id)
                .collect();
            self.enqueue(
                ChoicePrompt::ExtraMove,
                targets,
                ChoiceEffect::ExtraMove,
                false,
            );
        }
        Ok(())
    }
    pub(in crate::battle) fn kill_at(
        &mut self,
        at: Position,
        ingredient: bool,
    ) -> Result<(), Error> {
        let origin = self.capture_origin_or(CaptureCause::Other);
        self.kill_at_by(at, ingredient, None, origin).map(|_| ())
    }

    pub(in crate::battle) fn resolve_capture_retaliation(
        &mut self,
        target: PieceId,
        defender: Piece,
    ) -> Result<(), Error> {
        if let Some((at, _)) = self.piece_position(target) {
            self.kill_at_by(at, false, None, CaptureOrigin::from_piece(CaptureCause::FollowUp, defender))?;
        }
        Ok(())
    }

    pub(in crate::battle) fn kill_at_by(
        &mut self,
        at: Position,
        ingredient: bool,
        attacker: Option<PieceId>,
        origin: CaptureOrigin,
    ) -> Result<bool, Error> {
        let Some(p) = self.board.piece_at(at)? else {
            return Ok(false);
        };
        let leaves_corpse = ingredient
            && self.status(p.id).ingredient
            && p.kind != pieces::CORPSE
            && !self.is_royal_piece(p.id);
        if !self.boss_hit(p, at, attacker, origin)?
            || self.board.piece_at(at)? != Some(p)
            || !self.can_resolve_capture(at, p, 0, leaves_corpse, origin)?
        {
            return Ok(false);
        }
        if leaves_corpse {
            self.make_corpse(at)?;
        } else {
            self.boss_on_death(p, at);
            self.board.set_piece(at, None)?;
        }
        self.record_capture(p, at, origin)?;
        if p.kind == pieces::CORPSE {
            self.forced_turn_end = true;
        }
        self.wards.remove(&p.id);
        self.limiter.remove(&p.id);
        self.resolve_defeat_reaction(p, at)?;
        Ok(true)
    }
    pub(in crate::battle) fn resolve_defeat_reaction(
        &mut self,
        piece: Piece,
        at: Position,
    ) -> Result<(), Error> {
        if let Some(react) = self.piece_definition(piece.kind).and_then(|d| d.on_defeat) {
            let origin = CaptureOrigin::from_piece(CaptureCause::FollowUp, piece);
            self.with_capture_origin(origin, |battle| react(battle, piece, at))?;
        }
        Ok(())
    }
}

impl BattleAction {
    pub(super) fn starts_with_movement(&self) -> bool {
        match self {
            Self::Move(action) => action.first.move_to != action.first.from,
            Self::Ability(action) => action.moves_on_board(),
        }
    }
}
