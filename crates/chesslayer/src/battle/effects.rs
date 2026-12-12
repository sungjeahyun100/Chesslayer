//! effects rules. The call sites retain their original ordering.
use super::*;

impl Battle {
    pub(in crate::battle) fn warded_victim(
        &self,
        action: &DefaultAction,
        owner: PlayerId,
    ) -> Result<Option<(Position, Piece)>, Error> {
        if action.continuation.is_empty() {
            let step = &action.first;
            return Ok(
                if matches!(step.effect, crate::Effect::Shift | crate::Effect::Move) {
                    None
                } else {
                    self.board
                        .piece_at(step.take)?
                        .filter(|p| p.owner != owner && self.wards.contains(&p.id))
                        .map(|piece| (step.take, piece))
                },
            );
        }
        let mut board = self.board.clone();
        for step in action.steps() {
            if !matches!(step.effect, crate::Effect::Shift | crate::Effect::Move) {
                if let Some(victim) = board
                    .piece_at(step.take)?
                    .filter(|p| p.owner != owner && self.wards.contains(&p.id))
                {
                    return Ok(Some((step.take, victim)));
                }
            }
            apply_default_action(&mut board, &DefaultAction::one(step.clone()))?;
        }
        Ok(None)
    }
    pub fn grant_limiter(&mut self, id: PieceId) -> Result<(), Error> {
        if self.phase != Phase::Active {
            return Err(Error::Finished);
        }
        if self.limiter.contains_key(&id) {
            return Err(Error::IllegalAction);
        }
        let piece = self
            .board
            .cells()
            .iter()
            .flatten()
            .find(|p| p.id == id)
            .ok_or(Error::IllegalAction)?;
        let owner = piece.owner;
        self.limiter.insert(
            id,
            LimiterState {
                owner,
                moves_left: 3,
            },
        );
        self.grant_death_threshold(id)?;
        if owner == self.turn {
            self.limiter_turn = true;
            self.actions_left = self.actions_left.saturating_add(3);
        }
        Ok(())
    }
    pub fn grant_death_threshold(&mut self, id: PieceId) -> Result<(), Error> {
        self.execute_effect(EffectCommand::ChangeStatus {
            target: id,
            change: StatusChange::Grant(StatusId::DeathThreshold, 1),
        })?;
        Ok(())
    }
    pub fn apply_resolved_card_effect(&mut self, action: &DefaultAction) -> Result<(), Error> {
        if self.phase != Phase::Active {
            return Err(Error::Finished);
        }
        if self.time_stop().is_some()
            || action.steps().any(|step| {
                [step.from, step.take, step.move_to]
                    .into_iter()
                    .any(|at| !self.board.contains_base(at))
            })
        {
            return Err(Error::IllegalAction);
        }
        let mut next = self.clone();
        next.apply_effect(action, ActionSource::ResolvedCardEffect)?;
        *self = next;
        Ok(())
    }
    pub fn has_ward(&self, id: PieceId) -> bool {
        self.wards.contains(&id)
    }
    pub fn has_self_defense(&self, id: PieceId) -> bool {
        self.self_defense_target == Some(id)
    }
    pub fn initiative_turns_left(&self) -> u8 {
        self.initiative_turns_left
    }
    pub fn enemy_initiative_turns_left(&self) -> u8 {
        self.enemy_initiative_turns_left
    }
    pub fn is_enemy_royal(&self, id: PieceId) -> bool {
        id == self.royal_id || self.additional_royal_ids.contains(&id)
    }
    pub fn grant_ward(&mut self, id: PieceId) -> Result<(), Error> {
        self.execute_effect(EffectCommand::ChangeStatus {
            target: id,
            change: StatusChange::Grant(StatusId::Ward, 1),
        })?;
        Ok(())
    }
    pub fn remove_nonroyals(&mut self, ids: &[PieceId]) -> Result<usize, Error> {
        let EffectOutcome::Removed(count) =
            self.transact(|battle| battle.execute_effect(EffectCommand::RemoveNonroyals { targets: ids }))?
        else {
            unreachable!("a removal command returns a removal count")
        };
        Ok(count)
    }
    pub(in crate::battle) fn remove_for_limiter(&mut self, ids: &[PieceId]) -> Result<(), Error> {
        self.remove_pieces(ids, true).map(|_| ())
    }
    pub(in crate::battle) fn remove_pieces(
        &mut self,
        ids: &[PieceId],
        include_royals: bool,
    ) -> Result<usize, Error> {
        if self.phase != Phase::Active {
            return Err(Error::Finished);
        }
        let had_boss = self.boss.is_some();
        let origin = self.capture_origin_or(CaptureCause::Other);
        let mut removed = 0;
        for rank in 0..8 {
            for file in 0..8 {
                let pos = Position::new(file, rank);
                if let Some(piece) = self.board.piece_at(pos)? {
                    if ids.contains(&piece.id)
                        && (include_royals
                            || (piece.id != self.king_id && !self.is_enemy_royal(piece.id))
                            || (self.boss.is_some() && piece.id == self.boss_id))
                    {
                        if !self.boss_hit(piece, pos, None, origin)? {
                            continue;
                        }
                        if self.remove_board_piece(pos, piece, origin)? {
                            self.limiter.remove(&piece.id);
                            removed += 1;
                        }
                    }
                }
            }
        }
        self.sync_players();
        if had_boss || include_royals {
            self.update_result(ResultReason::RoyalCaptured);
        }
        Ok(removed)
    }
    /// Cleanup shared by removal effects after their own protection checks.
    /// Each caller settles the roster and victory once the whole batch is gone.
    pub(super) fn remove_board_piece(
        &mut self,
        at: Position,
        piece: Piece,
        origin: CaptureOrigin,
    ) -> Result<bool, Error> {
        if !self.can_resolve_capture(at, piece, 0, false, origin)? {
            return Ok(false);
        }
        self.clear_defeated_board_piece(at, piece)?;
        self.record_capture(piece, at, origin)?;
        Ok(true)
    }

    pub(super) fn clear_defeated_board_piece(
        &mut self,
        at: Position,
        piece: Piece,
    ) -> Result<(), Error> {
        self.board.set_piece(at, None)?;
        self.boss_on_death(piece, at);
        if piece.id == self.boss_id {
            self.boss = None;
        }
        self.wards.remove(&piece.id);
        Ok(())
    }
    pub(in crate::battle) fn apply_effect(
        &mut self,
        action: &DefaultAction,
        source: ActionSource,
    ) -> Result<MoveResolution, Error> {
        if source == ActionSource::PieceMove
            && action
                .steps()
                .last()
                .is_some_and(|s| s.move_to != action.first.from)
        {
            if let Some(p) = self.board.piece_at(action.first.from)? {
                self.mechanics.turn_moved.insert(p.id);
            }
        }
        let mut movement =
            MoveResolution::new(self.record_action_events && source == ActionSource::PieceMove);
        if source == ActionSource::PieceMove
            && self.apply_mechanics_action(action, &mut movement)?
        {
            return Ok(movement);
        }
        let mut retaliation = None;
        let mut player_captured = false;
        let mut enemy_captured = false;
        let mut absorbed = vec![];
        let mut captures = vec![];
        let mut corpse_captured = false;
        let is_move = source == ActionSource::PieceMove;
        for step in action.steps() {
            let captor = self.board.piece_at(step.from)?;
            let victim = self.board.piece_at(step.take)?;
            if is_move {
                if let Some(victim) = victim {
                    let result = if step.effect == crate::Effect::Shift {
                        ActionResult::None
                    } else {
                        ActionResult::Hit
                    };
                    movement.contact(step.take, victim, result);
                }
            }
            let Some(victim) = victim.filter(|_| {
                !matches!(step.effect, crate::Effect::Move | crate::Effect::Shift)
            }) else {
                apply_default_action(&mut self.board, &DefaultAction::one(step.clone()))?;
                movement.landed(step.move_to);
                continue;
            };
            let captor = captor.ok_or(Error::IllegalAction)?;
            let origin = if is_move {
                self.movement_capture_origin(captor)
            } else {
                CaptureOrigin::from_piece(CaptureCause::Ability, captor)
            };
            let mut health_after = 0;
            if self.piece_catalog.has_boss_rules(victim.kind) {
                let attacker = (is_move || captor.owner == PLAYER).then_some(captor.id);
                let damage = if is_move { self.stats(captor.id).attack.max(0) } else { 1 };
                if !self.damage_boss(victim, step.take, attacker, damage, origin)? {
                    if is_move {
                        break;
                    }
                    continue;
                }
            } else if is_move && victim.kind != pieces::CORPSE {
                let damage = self.stats(captor.id).attack.max(0);
                let stats = self.combat_stats.entry(victim.id).or_default();
                let hp_before = stats.health;
                stats.health = hp_before.saturating_sub(damage);
                health_after = stats.health;
                if health_after < hp_before {
                    movement.record_stealth_hit(
                        self.piece_catalog,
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
            if self.board.piece_at(step.take)? != Some(victim)
                || self.board.piece_at(step.from)? != Some(captor)
            {
                break;
            }
            if !is_move && (self.layer_defeat_reaction(victim).is_some()
                || matches!(self.active_capture_condition(victim), CaptureCondition::Custom(_)))
            {
                // A condition or reaction may stop the step before Chesssembly validates it.
                apply_default_action(&mut self.board.clone(), &DefaultAction::one(step.clone()))?;
                // The resolved-card protocol protects royals before their layer may change.
                if !self.sandbox
                    && (victim.id == self.king_id || self.is_enemy_royal(victim.id))
                    && !(victim.id == self.royal_id && self.boss.as_ref().is_some_and(|b| b.hp <= 0))
                {
                    return Err(Error::ProtectedRoyal);
                }
            }
            if !self.can_resolve_capture(step.take, victim, health_after, false, origin)? {
                break;
            }
            apply_default_action(&mut self.board, &DefaultAction::one(step.clone()))?;
            movement.landed(step.move_to);
            self.record_capture(victim, step.take, origin)?;
            corpse_captured |= victim.kind == pieces::CORPSE;
            self.boss_on_death(victim, step.take);
            if !is_move {
                continue;
            }
            if captor.owner == ENEMY && victim.owner == PLAYER
                && self.piece_has_passive(captor, pieces::PassiveAbility::AbsorbCapturedMovement)
            {
                absorbed.push((captor.id, victim.kind));
            }
            player_captured |= captor.owner == PLAYER && victim.owner == ENEMY;
            enemy_captured |= captor.owner == ENEMY && victim.owner == PLAYER;
            if captor.owner < 2 && victim.owner < 2 && captor.owner != victim.owner {
                captures.push((captor, victim));
            }
            if captor.owner == ENEMY && victim.owner == PLAYER
                && self.self_defense_target == Some(victim.id)
            {
                let origin = CaptureOrigin::from_piece(CaptureCause::FollowUp, victim);
                if let Some((at, captor)) = self.piece_position(captor.id) {
                    if self.can_resolve_capture(at, captor, 0, false, origin)? {
                        self.board.set_piece(at, None)?;
                        self.record_capture(captor, at, origin)?;
                        retaliation = Some(captor);
                    }
                }
                break;
            }
            if self.piece_position(captor.id).is_none() {
                break;
            }
        }
        if !is_move && !self.sandbox {
            for id in std::iter::once(self.king_id)
                .chain(std::iter::once(self.royal_id))
                .chain(self.additional_royal_ids.iter().copied())
            {
                if self.piece_position(id).is_none()
                    && !(id == self.royal_id && self.boss.as_ref().is_some_and(|b| b.hp <= 0))
                {
                    return Err(Error::ProtectedRoyal);
                }
            }
        }
        self.forced_turn_end |= corpse_captured;
        for (id, kind) in absorbed {
            if self.board.cells().iter().flatten().any(|p| p.id == id) {
                self.absorbed.entry(id).or_default().insert(kind);
            }
        }
        if player_captured {
            self.mechanics.killed_this_turn = true;
        }
        if player_captured && self.initiative_turns_left > 0 {
            self.initiative_turns_left = 0;
            self.events
                .push("선공권: 아군의 포획이 성공해 보호가 끝났습니다.".into());
        }
        if enemy_captured && self.enemy_initiative_turns_left > 0 {
            self.enemy_initiative_turns_left = 0;
            self.events
                .push("선공권: 적의 포획이 성공해 보호가 끝났습니다.".into());
        }
        for (captor, victim) in captures {
            self.record_kill(captor, victim)?;
        }
        self.wards
            .retain(|id| self.board.cells().iter().flatten().any(|p| p.id == *id));
        self.limiter
            .retain(|id, _| self.board.cells().iter().flatten().any(|p| p.id == *id));
        self.sync_players();
        if let Some(captor) = retaliation {
            self.events.push(format!(
                "호신용품: 보호 대상을 포획한 적 {}도 사망했습니다.",
                self.piece_name(captor.kind)
            ));
        }
        if source == ActionSource::PieceMove || self.boss.is_some() {
            self.update_result(if retaliation.is_some() {
                ResultReason::SelfDefense
            } else {
                ResultReason::RoyalCaptured
            });
        }
        Ok(movement)
    }
    pub(in crate::battle) fn sync_players(&mut self) {
        self.refresh_ingredient_aura();
        if self.boss.is_some()
            && !self
                .board
                .cells()
                .iter()
                .flatten()
                .any(|p| p.id == self.boss_id)
        {
            self.boss = None;
        }
        self.mechanics.pending_agility.retain(|id, _| {
            self.board
                .cells()
                .iter()
                .flatten()
                .any(|p| p.id == *id && p.kind != pieces::CORPSE)
        });
        let previous: Vec<_> = self.players.iter().map(|p| p.position).collect();
        for p in &mut self.players {
            p.position = None;
        }
        for (index, piece) in self.board.cells().iter().enumerate() {
            if let Some(piece) = piece {
                if piece.owner == PLAYER && piece.kind != pieces::CORPSE {
                    if let Some(p) = self.players.iter_mut().find(|p| p.id == piece.id) {
                        p.position = self.board.position(index);
                    }
                }
            }
        }
        for (piece, before) in self.players.iter_mut().zip(previous) {
            if piece.position != before && piece.position.is_some() {
                piece.moved = true;
                self.moved_ids.insert(piece.id);
                if before.is_some() {
                    self.mechanics.turn_moved.insert(piece.id);
                }
            }
        }
    }
    pub(in crate::battle) fn update_result(&mut self, reason: ResultReason) {
        if self.sandbox {
            return;
        }
        let king_alive = if self.mechanics.player_artillery && !self.capture_duel {
            self.board
                .cells()
                .iter()
                .flatten()
                .any(|p| {
                    p.owner == PLAYER && p.kind == pieces::WAREHOUSE && self.is_royal_piece(p.id)
                })
        } else {
            self.players
                .iter()
                .any(|p| p.id == self.king_id && p.position.is_some())
        };
        let royal_alive = self
            .board
            .cells()
            .iter()
            .flatten()
            .any(|p| p.owner == ENEMY && self.is_enemy_royal(p.id));
        let racing_loss = self.enemy_racing_goal.is_some_and(|rank| {
            self.board.cells().iter().enumerate().any(|(i, p)| {
                self.board.position(i).is_some_and(|at| at.rank == rank)
                    && p.is_some_and(|p| p.owner == ENEMY && self.is_enemy_royal(p.id))
            })
        });
        self.result = if racing_loss {
            GameResult::Win {
                winner: ENEMY,
                reason: ResultReason::RacingGoal,
            }
        } else if !king_alive && self.enemy_racing_goal.is_none() {
            GameResult::Win {
                winner: ENEMY,
                reason,
            }
        } else if !royal_alive {
            GameResult::Win {
                winner: PLAYER,
                reason,
            }
        } else {
            GameResult::Ongoing
        };
        self.finalize_result();
    }
    pub(in crate::battle) fn check_king_goal(&mut self, actor: Piece, from: Position) {
        if self.sandbox
            || self.capture_duel
            || self.result != GameResult::Ongoing
            || (actor.owner == ENEMY && self.enemy_racing_goal.is_some())
        {
            return;
        }
        let Some((at, current)) = self.piece_position(actor.id) else {
            return;
        };
        if at == from || current.kind != actor.kind {
            return;
        }
        let reason = self
            .piece_definition(actor.kind)
            .and_then(|definition| definition.movement_goal)
            .and_then(|goal| goal(actor, at));
        if let Some(reason) = reason {
            if actor.owner == PLAYER && self.enemy_royal_objective_locked() {
                return;
            }
            self.result = GameResult::Win {
                winner: actor.owner,
                reason,
            };
            self.events.push(format!(
                "{}: 목표 칸에 도달했습니다.",
                self.piece_name(actor.kind)
            ));
            self.finalize_result();
        }
    }
    pub(in crate::battle) fn finalize_result(&mut self) {
        self.phase = if self.result == GameResult::Ongoing {
            Phase::Active
        } else {
            Phase::Finished
        };
        if self.phase == Phase::Finished {
            self.finish_persistent_statuses();
            self.self_defense_target = None;
            self.initiative_turns_left = 0;
            self.enemy_initiative_turns_left = 0;
            self.limiter.clear();
        }
    }
}
