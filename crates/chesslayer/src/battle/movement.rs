//! movement rules. The call sites retain their original ordering.
use super::*;

pub(super) struct CellTransitionProbe {
    at: Position,
    before: Option<Piece>,
    effects: Vec<CellEffectId>,
    trigger: CellEffectTrigger,
}

impl Battle {
    pub(super) fn cell_transition_probes(&self) -> Result<Vec<CellTransitionProbe>, Error> {
        [CellEffectTrigger::Exit, CellEffectTrigger::Enter]
            .into_iter()
            .flat_map(|trigger| {
                self.cell_effect_positions(trigger)
                    .into_iter()
                    .map(move |(at, effects)| (at, effects, trigger))
            })
            .map(|(at, effects, trigger)| {
                Ok(CellTransitionProbe {
                    at,
                    before: self.board.piece_at(at)?,
                    effects,
                    trigger,
                })
            })
            .collect()
    }

    /// Compare the board at the action boundary. Intermediate steps in a
    /// compound action and effects created during the action are ineligible.
    pub(super) fn resolve_cell_transitions(
        &mut self,
        probes: Vec<CellTransitionProbe>,
    ) -> Result<(), Error> {
        let mut events = Vec::new();
        for CellTransitionProbe {
            at,
            before,
            effects,
            trigger,
        } in probes
        {
            let after = self.board.piece_at(at)?;
            if before.map(|piece| piece.id) == after.map(|piece| piece.id) {
                continue;
            }
            let event = match trigger {
                CellEffectTrigger::Exit => {
                    before.map(|piece| BattleEvent::CellExited { piece, at })
                }
                CellEffectTrigger::Enter => {
                    after.map(|piece| BattleEvent::CellEntered { piece, at })
                }
                CellEffectTrigger::OccupantTurnEnd => unreachable!(),
            };
            if let Some(event) = event {
                events.push((event, effects));
            }
        }
        for (event, effects) in events {
            self.resolve_cell_event_for(event, &effects)?;
        }
        Ok(())
    }

    pub(super) fn relocate_pieces_atomically(
        &mut self,
        moves: &[(Position, Position)],
    ) -> Result<(), Error> {
        let mut origins = HashSet::new();
        let mut destinations = HashSet::new();
        if moves
            .iter()
            .any(|&(from, to)| !origins.insert(from) || !destinations.insert(to))
        {
            return Err(Error::IllegalAction);
        }
        let mut arrivals = Vec::with_capacity(moves.len());
        for &(from, to) in moves {
            let piece = self.board.piece_at(from)?.ok_or(Error::IllegalAction)?;
            if self.board.piece_at(to)?.is_some() && !origins.contains(&to) {
                return Err(Error::IllegalAction);
            }
            arrivals.push((to, piece));
        }
        // Vacate every origin before placing any arrival, including permutations.
        let mut next = self.board.clone();
        for &(from, _) in moves {
            next.set_piece(from, None)?;
        }
        for (to, piece) in arrivals {
            next.set_piece(to, Some(piece))?;
        }
        self.board = next;
        Ok(())
    }

    pub(super) fn relocate_pieces_with_cell_effects(
        &mut self,
        moves: &[(Position, Position)],
    ) -> Result<(), Error> {
        let mut probes = self.cell_transition_probes()?;
        // Keep the caller's entry order, with all exits resolved before the entries.
        probes.sort_by_key(|probe| {
            let entering = probe.trigger == CellEffectTrigger::Enter;
            let order = moves.iter().position(|&(from, to)| {
                let at = if entering { to } else { from };
                at == probe.at
            });
            (entering, order.unwrap_or(moves.len()))
        });
        self.relocate_pieces_atomically(moves)?;
        self.resolve_cell_transitions(probes)
    }

    /// Empty-square movement from a rule effect, independent of a piece's legal actions.
    pub(super) fn relocate_for_effect(
        &mut self,
        target: PieceId,
        to: Position,
    ) -> Result<(), Error> {
        let (from, _) = self.piece_position(target).ok_or(Error::IllegalAction)?;
        if self.board.piece_at(to)?.is_some() {
            return Err(Error::IllegalAction);
        }
        self.relocate_pieces_with_cell_effects(&[(from, to)])?;
        self.sync_players();
        self.update_result(ResultReason::RoyalCaptured);
        Ok(())
    }

    /// Targets for the king board manipulation action.
    pub fn king_reposition_targets(&self, from: Position) -> Result<Vec<Position>, Error> {
        Ok(self
            .ability_candidates(from)?
            .into_iter()
            .find(|candidate| candidate.id == ActiveAbilityId::KingReposition)
            .map_or_else(Vec::new, |candidate| candidate.targets))
    }

    pub fn reposition_enemies(
        &mut self,
        from: Position,
        targets: &[Position],
    ) -> Result<(), Error> {
        let action = AbilityAction {
            from,
            id: ActiveAbilityId::KingReposition,
            targets: targets.to_vec(),
            copied_kind: None,
        };
        self.apply_battle_action(&BattleAction::Ability(action))
    }

    /// Permute whole enemy identities while preserving status and royal IDs.
    pub(super) fn execute_reposition(
        &mut self,
        actor: Piece,
        targets: &[Position],
        shuffle: bool,
    ) -> Result<(), Error> {
        let mut sources = targets.to_vec();
        if !shuffle {
            sources.swap(0, 1);
        } else {
            self.mechanics.rng.shuffle(&mut sources);
            if sources == targets {
                sources.rotate_left(1);
            }
        }
        let moves: Vec<_> = sources.into_iter().zip(targets.iter().copied()).collect();
        if self.legacy_cell_effects {
            self.relocate_pieces_atomically(&moves)?;
            for (index, &(from, to)) in moves.iter().enumerate() {
                // Reproduce the first matching square in historical replay. The
                // old write order left the original slot occupied until its turn.
                let first = if self.board.index(from) < self.board.index(to)
                    && moves[index + 1..]
                        .iter()
                        .any(|&(_, position)| position == from)
                {
                    from
                } else {
                    to
                };
                let piece = self.board.piece_at(to)?.ok_or(Error::IllegalAction)?;
                self.resolve_legacy_cell_entry(piece, first)?;
            }
        } else {
            self.relocate_pieces_with_cell_effects(&moves)?;
        }
        self.events.push(format!(
            "{}: 적 기물 {}기의 위치를 바꾸었습니다.",
            self.piece_name(actor.kind),
            targets.len()
        ));
        Ok(())
    }
    pub(crate) fn generated_battle_actions(
        &self,
        from: Position,
    ) -> Result<Vec<GeneratedBattleAction<'_>>, Error> {
        Ok(self
            .battle_actions(from)?
            .into_iter()
            .map(|action| GeneratedBattleAction {
                battle: self,
                action,
            })
            .collect())
    }
    pub(crate) fn generated_ability_action(
        &self,
        action: AbilityAction,
    ) -> Result<GeneratedBattleAction<'_>, Error> {
        self.validate_ability_action(&action)?;
        Ok(GeneratedBattleAction {
            battle: self,
            action: BattleAction::Ability(action),
        })
    }

    /// Generate and apply using one exclusive borrow.
    pub(crate) fn select_and_apply_battle_action<F>(
        &mut self,
        select: F,
    ) -> Result<Option<(BattleAction, Piece, Option<CaptureRecord>)>, Error>
    where
        F: for<'a> FnOnce(&'a Battle) -> Result<Option<GeneratedBattleAction<'a>>, Error>,
    {
        let Some(selected) = select(self)? else {
            return Ok(None);
        };
        if !std::ptr::eq(selected.battle, self) {
            return Err(Error::IllegalAction);
        }
        let action = selected.action;
        let piece = self
            .board
            .piece_at(action.from())?
            .ok_or(Error::IllegalAction)?;
        let before = self.capture_records.len();
        self.apply_battle_action_unchecked(&action)?;
        let captured = self.capture_records[before..].iter().copied().find(|record| {
            record.captor_id == Some(piece.id)
                && record.victim_owner != piece.owner
                && matches!(record.cause, CaptureCause::Movement | CaptureCause::Ability)
        });
        Ok(Some((action, piece, captured)))
    }
    pub fn preview_actions(&self, from: Position) -> Result<Vec<ActionPreview>, Error> {
        let actions = self.actions_from(from, false)?;
        let owner = self
            .board
            .piece_at(from)?
            .ok_or(Error::IllegalAction)?
            .owner;
        actions
            .into_iter()
            .map(|action| {
                let destination = action.steps().last().unwrap().move_to;
                let mut captures = Vec::new();
                if action.continuation.is_empty() {
                    let step = &action.first;
                    if !matches!(step.effect, crate::Effect::Move | crate::Effect::Shift)
                        && self
                            .board
                            .piece_at(step.take)?
                            .is_some_and(|p| p.owner != owner)
                    {
                        captures.push(step.take);
                    }
                } else {
                    let mut board = self.board.clone();
                    for step in action.steps() {
                        if !matches!(step.effect, crate::Effect::Move | crate::Effect::Shift)
                            && board.piece_at(step.take)?.is_some_and(|p| p.owner != owner)
                        {
                            captures.push(step.take);
                        }
                        apply_default_action(&mut board, &DefaultAction::one(step.clone()))?;
                    }
                }
                Ok(ActionPreview {
                    destination,
                    captures,
                    route: action.route,
                })
            })
            .collect()
    }
    pub(in crate::battle) fn battle_actions_from(
        &self,
        from: Position,
        enforce_turn: bool,
    ) -> Result<Vec<BattleAction>, Error> {
        if self.phase != Phase::Active {
            return Err(Error::Finished);
        }
        let piece = self.board.piece_at(from)?.ok_or(Error::IllegalAction)?;
        if enforce_turn
            && piece.owner != self.turn
            && !(self.uses_move_rights() && self.turn == PLAYER && self.player_controls(piece))
        {
            return Err(Error::WrongTurn);
        }
        if (enforce_turn
            && (self.pending_choice().is_some()
                || (self.turn == PLAYER && self.time_stop().is_some())))
            || !self.can_act(piece)
        {
            return Ok(vec![]);
        }
        let action_budget_exhausted = self.normal_actions_used >= self.side_actions(piece.owner)
            && self.agility(piece.id) == 0
            && !self.limiter.contains_key(&piece.id);
        if enforce_turn
            && !(self.uses_move_rights() && self.turn == PLAYER)
            && !self.player_uses_mana_movement()
            && action_budget_exhausted
        {
            return Ok(vec![]);
        }
        if self
            .limiter
            .get(&piece.id)
            .is_some_and(|s| s.moves_left == 0)
        {
            return Ok(vec![]);
        }
        if enforce_turn
            && !(self.uses_move_rights() && self.turn == PLAYER)
            && self.limiter_turn
            && !self.limiter.contains_key(&piece.id)
            && self.agility(piece.id) == 0
            && self.normal_actions_used >= self.actions_per_turn
        {
            return Ok(vec![]);
        }
        let movement_override = self.uses_movement_god(piece);
        let definition = self
            .piece_definition(piece.kind)
            .ok_or(Error::InvalidSetup)?;
        let layer_movement = self.layer_definition(piece).and_then(|layer| layer.movement);
        let rolled = definition
            .rolled_movement
            .filter(|_| !movement_override && layer_movement.is_none())
            .zip(self.gambler_dice.get(&piece.id));
        let rolled_kind = rolled.map(|(movement, &face)| movement.faces[usize::from(face - 1)]);
        let movement_kind = if movement_override {
            pieces::MOVEMENT_GOD
        } else {
            rolled_kind.unwrap_or(piece.kind)
        };
        let mut actions = self.piece_actions(movement_kind, from)?;
        if !movement_override
            && self.uses_move_rights()
            && self.turn == PLAYER
            && self.stats(piece.id).move_rights > 0
        {
            if let Some(action) = self.en_passant_action(piece.id) {
                actions.push(action);
            }
        }
        if let Some(extra) = rolled
            .and_then(|(movement, _)| movement.additional)
            .filter(|extra| Some(*extra) != rolled_kind)
        {
            actions.extend(self.piece_actions(extra, from)?);
        }
        let abilities_index = actions.len();
        if !movement_override
            && piece.owner == PLAYER
            && self.turn == PLAYER
            && self.mechanics.reckless.contains(&piece.id)
        {
            let extra: Vec<_> = actions
                .iter()
                .filter_map(|a| {
                    if !a.continuation.is_empty() || a.first.effect != crate::Effect::Move {
                        return None;
                    }
                    let one = a.first.move_to;
                    let dx = one.file - from.file;
                    let dy = one.rank - from.rank;
                    if dx.abs().max(dy.abs()) != 1 {
                        return None;
                    }
                    let to = Position::new(one.file + dx, one.rank + dy);
                    if !self.board.contains_base(to)
                        || self.board.piece_at(to).ok().flatten().is_some()
                        || self.board.piece_at(one).ok().flatten().is_some()
                    {
                        return None;
                    }
                    Some(DefaultAction::one(crate::ActionStep::new(
                        from,
                        to,
                        to,
                        crate::Effect::Move,
                    )))
                })
                .collect();
            actions.extend(extra);
        }
        if !movement_override
            && (definition
                .passive_abilities
                .contains(&pieces::PassiveAbility::AbsorbCapturedMovement)
                || definition.boss.is_some())
        {
            if let Some(absorbed) = self.absorbed.get(&piece.id) {
                let mut kinds: Vec<_> = absorbed.iter().copied().collect();
                kinds.sort_unstable();
                for kind in kinds {
                    if definition.boss.is_some() {
                        for mut action in self.boss_copied_movement_actions(kind, from)? {
                            let original = action.first.transition.take().unwrap_or_default();
                            action.first.transition = Some(format!("boss_copy:{kind}:{original}"));
                            actions.push(action);
                        }
                    } else {
                        actions.extend(self.piece_actions(kind, from)?);
                    }
                }
            }
        }
        if !movement_override
            && layer_movement.is_none()
            && (definition.initial_double_step || rolled_kind == Some(pieces::PAWN))
            && !self.moved_ids.contains(&piece.id)
            && from.rank == if piece.owner == PLAYER { 6 } else { 1 }
        {
            let double = self.initial_double_step.execute(&self.board, from)?;
            if let Some(second) = double.get(1) {
                actions.push(second.clone())
            }
        }
        let later_moves = actions.split_off(abilities_index);
        let actions = actions
            .into_iter()
            .map(BattleAction::Move)
            .chain(self.raw_special_actions(piece, from))
            .chain(later_moves.into_iter().map(BattleAction::Move));
        let last_rank = if piece.owner == PLAYER { 0 } else { 7 };
        let mut moves = Vec::new();
        let mut seen = None;
        let mut order = Vec::new();
        for action in actions {
            if self.mechanics.suppressed.contains(&piece.id) && action.destination() != from {
                continue;
            }
            if (piece.owner == ENEMY && self.initiative_turns_left > 0
                || piece.owner == PLAYER && self.enemy_initiative_turns_left > 0)
                && self.battle_action_captures_owner(&action, 1 - piece.owner)?
            {
                continue;
            }
            let destination = action.destination();
            let action = match action {
                BattleAction::Move(action) => action,
                BattleAction::Ability(action) => {
                    order.push(Some(action));
                    continue;
                }
            };
            let mut append_move = |action| {
                let index = moves.len();
                push_unique_action(&mut moves, &mut seen, action);
                if moves.len() > index {
                    order.push(None);
                }
            };
            // A promotion is part of the validated move, including royal captures.
            if destination.rank == last_rank && !definition.promotions.is_empty() {
                for &kind in definition.promotions {
                    let promotion = self.piece_definition(kind).ok_or(Error::InvalidSetup)?;
                    let mut promoted = action.clone();
                    let step = promoted
                        .continuation
                        .last_mut()
                        .unwrap_or(&mut promoted.first);
                    step.transition = Some(promotion.key.into());
                    append_move(promoted);
                }
            } else {
                append_move(action);
            }
        }
        let mut moves = moves.into_iter();
        let mut result: Vec<_> = order
            .into_iter()
            .map(|entry| match entry {
                Some(action) => BattleAction::Ability(action),
                None => BattleAction::Move(moves.next().unwrap()),
            })
            .collect();
        self.filter_hunger(piece, &mut result);
        if self.stats(piece.id).disarmed {
            result.retain(|action| {
                self.action_capture_squares(action).all(|at| {
                    self.board
                        .piece_at(at)
                        .ok()
                        .flatten()
                        .is_none_or(|p| p.owner == piece.owner)
                })
            });
        }
        if enforce_turn && self.uses_move_rights() && self.turn == PLAYER {
            result.retain(|action| match action {
                BattleAction::Move(action) => {
                    action.free_move || self.stats(piece.id).move_rights > 0
                }
                BattleAction::Ability(_) => piece.owner == PLAYER && self.normal_actions_used == 0,
            });
        }
        if enforce_turn && self.player_uses_mana_movement() {
            let can_move = self
                .move_mana_cost(piece)
                .is_some_and(|cost| self.can_afford_mana(cost));
            result.retain(|action| match action {
                BattleAction::Move(_) => can_move,
                BattleAction::Ability(_) => !action_budget_exhausted,
            });
        }
        if enforce_turn && self.is_boss_actor(piece) {
            result.retain(|action| {
                self.boss_slot_available(Self::boss_battle_action_is_movement(action))
            });
        }
        Ok(result)
    }

    pub(super) fn action_capture_squares<'a>(
        &self,
        action: &'a BattleAction,
    ) -> impl Iterator<Item = Position> + 'a {
        let (movement, ability) = match action {
            BattleAction::Move(action) => (Some(action), None),
            BattleAction::Ability(action) => (None, action.affected_square()),
        };
        movement
            .into_iter()
            .flat_map(DefaultAction::steps)
            .filter(|step| !matches!(step.effect, crate::Effect::Move | crate::Effect::Shift))
            .map(|step| step.take)
            .chain(ability)
    }

    fn battle_action_captures_owner(
        &self,
        action: &BattleAction,
        owner: PlayerId,
    ) -> Result<bool, Error> {
        match action {
            BattleAction::Move(action) => self.captures_owner(action, owner),
            BattleAction::Ability(action) => Ok(action
                .affected_square()
                .and_then(|at| self.board.piece_at(at).ok().flatten())
                .is_some_and(|piece| piece.owner == owner)),
        }
    }

    pub(in crate::battle) fn actions_from(
        &self,
        from: Position,
        enforce_turn: bool,
    ) -> Result<Vec<DefaultAction>, Error> {
        Ok(self
            .battle_actions_from(from, enforce_turn)?
            .into_iter()
            .filter_map(|action| action.legacy_action())
            .collect())
    }
    pub(in crate::battle) fn piece_actions(
        &self,
        kind: PieceType,
        from: Position,
    ) -> Result<Vec<DefaultAction>, Error> {
        let definition = self.piece_definition(kind).ok_or(Error::InvalidSetup)?;
        let layer = self
            .board
            .piece_at(from)?
            .filter(|piece| piece.kind == kind)
            .map_or(definition.initial_layer, |piece| self.active_layer(piece));
        let movement = definition.layer(layer).and_then(|layer| layer.movement);
        let subspace = self.subspace();
        let collapsing = subspace.is_some_and(|space| space.remaining == 0);
        let core_board = subspace.and_then(|space| {
            let is_caster = self
                .board
                .piece_at(from)
                .ok()
                .flatten()
                .is_some_and(|piece| piece.id == space.actor_id);
            (!is_caster).then(|| self.board.without_extra_cells())
        });
        let board = core_board.as_ref().unwrap_or(&self.board);
        let mut actions = match movement {
            Some(LayerMovement::Native(calculate)) => calculate(board, from)?,
            Some(LayerMovement::Program(_)) => self
                .programs
                .get(&(kind, Some(layer)))
                .ok_or(Error::InvalidSetup)?
                .execute(board, from)?,
            None => {
                if let Some(calculate) = definition.native_movement {
                    calculate(board, from)?
                } else {
                    self.programs
                        .get(&(kind, None))
                        .ok_or(Error::InvalidSetup)?
                        .execute(board, from)?
                }
            }
        };
        if movement.is_none() {
            actions.extend(self.follower_jump_actions(kind, from)?);
        }
        if collapsing || core_board.is_some() {
            actions.retain(|action| {
                action.steps().all(|step| {
                    self.board.contains_base(step.take) && self.board.contains_base(step.move_to)
                })
            });
        }
        Ok(actions)
    }

    fn follower_jump_actions(
        &self,
        kind: PieceType,
        from: Position,
    ) -> Result<Vec<DefaultAction>, Error> {
        let Some(jump) = self
            .piece_definition(kind)
            .and_then(|piece| piece.follower_jump)
        else {
            return Ok(vec![]);
        };
        let owner = self
            .board
            .piece_at(from)?
            .ok_or(Error::IllegalAction)?
            .owner;
        let mut actions = Vec::new();
        for (dx, dy) in jump.directions {
            let mut square = Position::new(from.file + dx, from.rank + dy);
            let mut crossed_follower = false;
            let mut distance = 1;
            while self.board.contains(square) && jump.max_distance.is_none_or(|max| distance <= max)
            {
                let occupant = self.board.piece_at(square)?;
                if occupant.is_some_and(|piece| {
                    piece.owner == owner
                        && self
                            .piece_definition(piece.kind)
                            .is_some_and(|definition| definition.allows_ally_jump_over)
                }) {
                    crossed_follower = true;
                } else if occupant
                    .is_some_and(|piece| jump.passes_corpses && piece.kind == pieces::CORPSE)
                {
                    if crossed_follower && occupant.is_some_and(|piece| piece.owner != owner) {
                        actions.push(DefaultAction::one(crate::ActionStep::new(
                            from,
                            square,
                            square,
                            crate::Effect::TakeMove,
                        )));
                    }
                } else {
                    if crossed_follower && occupant.is_none_or(|piece| piece.owner != owner) {
                        actions.push(DefaultAction::one(crate::ActionStep::new(
                            from,
                            square,
                            square,
                            crate::Effect::TakeMove,
                        )));
                    }
                    if occupant.is_some() {
                        break;
                    }
                }
                square = Position::new(square.file + dx, square.rank + dy);
                distance += 1;
            }
        }
        Ok(actions)
    }
    pub(in crate::battle) fn captures_owner(
        &self,
        action: &DefaultAction,
        owner: PlayerId,
    ) -> Result<bool, Error> {
        if action.continuation.is_empty() {
            let step = &action.first;
            return Ok(
                !matches!(step.effect, crate::Effect::Move | crate::Effect::Shift)
                    && self
                        .board
                        .piece_at(step.take)?
                        .is_some_and(|p| p.owner == owner),
            );
        }
        let mut next = self.board.clone();
        for step in action.steps() {
            if !matches!(step.effect, crate::Effect::Move | crate::Effect::Shift)
                && next.piece_at(step.take)?.is_some_and(|p| p.owner == owner)
            {
                return Ok(true);
            }
            apply_default_action(&mut next, &DefaultAction::one(step.clone()))?;
        }
        Ok(false)
    }

    pub fn temporary_upgrades(&mut self, choices: &[(PieceId, PieceType)]) -> Result<(), Error> {
        if self.phase != Phase::Active || choices.is_empty() {
            return Err(Error::IllegalAction);
        }
        let mut seen = HashSet::new();
        let mut changes = vec![];
        for &(id, target) in choices {
            if !seen.insert(id) {
                return Err(Error::IllegalAction);
            }
            let (i, piece) = self
                .board
                .cells()
                .iter()
                .enumerate()
                .find_map(|(i, p)| p.filter(|p| p.id == id).map(|p| (i, p)))
                .ok_or(Error::IllegalAction)?;
            if !self.can_temporary_upgrade(piece, target) {
                return Err(Error::IllegalAction);
            }
            changes.push((
                Position::new(i as i32 % 8, i as i32 / 8),
                piece.kind,
                Piece {
                    kind: target,
                    ..piece
                },
            ));
        }
        let mut next = self.board.clone();
        for &(at, _, piece) in &changes {
            next.set_piece(at, Some(piece))?;
        }
        self.board = next;
        for (_, previous_kind, piece) in changes {
            self.temporary_upgrades
                .entry(piece.id)
                .or_insert(previous_kind);
            if self.legacy_divinity.is_some() {
                // The old card rolled once here, then applied roster passives and rolled again.
                self.roll_gambler_die(piece);
            } else {
                self.refresh_upgrade_effects(piece.id, Some(piece), true);
            }
        }
        Ok(())
    }
    pub fn temporary_upgrade_options(&self, id: PieceId) -> Vec<PieceType> {
        if self.phase != Phase::Active {
            return vec![];
        }
        let Some(piece) = self
            .board
            .cells()
            .iter()
            .flatten()
            .find(|piece| piece.id == id)
            .copied()
        else {
            return vec![];
        };
        self.piece_definition(piece.kind)
            .map_or_else(Vec::new, |definition| {
                definition
                    .upgrades
                    .iter()
                    .filter(|upgrade| self.can_temporary_upgrade(piece, upgrade.target))
                    .map(|upgrade| upgrade.target)
                    .collect()
            })
    }
    pub(in crate::battle) fn can_temporary_upgrade(&self, piece: Piece, target: PieceType) -> bool {
        piece.owner == PLAYER
            && self.piece_definition(piece.kind).is_some_and(|definition| {
                definition
                    .upgrades
                    .iter()
                    .any(|upgrade| upgrade.target == target)
            })
            && self.piece_definition(target).is_some_and(|definition| {
                definition.required_owned.iter().all(|&kind| {
                    self.players.iter().any(|owned| owned.kind == kind)
                        || self.board.cells().iter().flatten().any(|donor| {
                            donor.owner == PLAYER
                                && donor.kind == kind
                                && self.has_temporary_upgrade(donor.id)
                        })
                })
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{content::cell_effects::PLAGUE, ActionStep, Effect};

    #[test]
    fn reposition_resolves_plague_at_the_final_destination() {
        let mut battle = Battle::sandbox().unwrap();
        let king = Position::new(4, 7);
        let plague = Position::new(2, 1);
        let other = Position::new(5, 5);
        battle
            .sandbox_place(1, pieces::TEMPEST_KING, PLAYER, king)
            .unwrap();
        battle.sandbox_place(2, PAWN, ENEMY, plague).unwrap();
        battle.sandbox_place(3, ROOK, ENEMY, other).unwrap();
        battle.enable_card_movement();
        battle
            .execute_effect(EffectCommand::ApplyCellEffect {
                at: plague,
                id: PLAGUE,
                source: battle.board.piece_at(king).unwrap().unwrap().into(),
            })
            .unwrap();

        let mut historical = battle.clone();
        historical.legacy_cell_effects = true;
        historical
            .reposition_enemies(king, &[other, plague])
            .unwrap();
        assert_eq!(historical.status(2).pest, 3);
        assert_eq!(historical.status(3).pest, 3);

        battle.reposition_enemies(king, &[other, plague]).unwrap();

        assert!(matches!(
            battle.combat_events.last(),
            Some(CombatEvent::ActionResolved {
                action_id: ActionId::Ability(ActiveAbilityId::KingReposition),
                targets, path, area, ..
            }) if targets == &[(other, Some(3)), (plague, Some(2))]
                && path == &[king] && area == &[other, plague]
        ));
        assert_eq!(battle.piece_position(2).unwrap().0, other);
        assert_eq!(battle.piece_position(3).unwrap().0, plague);
        assert_eq!(battle.status(2).pest, 0);
        assert_eq!(battle.status(3).pest, 3);
        assert!(battle.status(3).ingredient);
    }

    #[test]
    fn en_passant_card_triggers_entry_only_when_the_pawn_lands() {
        let mut battle = Battle::sandbox().unwrap();
        let from = Position::new(3, 3);
        let victim = Position::new(4, 3);
        let to = Position::new(4, 2);
        battle.sandbox_place(1, PAWN, PLAYER, from).unwrap();
        battle.sandbox_place(2, PAWN, ENEMY, victim).unwrap();
        battle.en_passant = Some((2, to));
        battle
            .execute_effect(EffectCommand::ApplyCellEffect {
                at: to,
                id: PLAGUE,
                source: battle.board.piece_at(victim).unwrap().unwrap().into(),
            })
            .unwrap();

        let mut warded = battle.clone();
        warded.grant_ward(2).unwrap();
        warded.en_passant(1).unwrap();
        assert_eq!(warded.piece_position(1).unwrap().0, from);
        assert_eq!(warded.status(1).pest, 0);
        assert!(!warded.has_ward(2));

        let mut historical = battle.clone();
        historical.legacy_cell_effects = true;
        historical.en_passant(1).unwrap();
        assert_eq!(historical.piece_position(1).unwrap().0, to);
        assert_eq!(historical.status(1).pest, 0);

        battle.en_passant(1).unwrap();
        assert_eq!(battle.piece_position(1).unwrap().0, to);
        assert_eq!(battle.status(1).pest, 3);
        assert!(battle.piece_position(2).is_none());
    }

    #[test]
    fn extra_movement_checks_the_landing_cell_without_charging_an_action() {
        let mut battle = Battle::sandbox().unwrap();
        let from = Position::new(2, 4);
        let to = Position::new(3, 4);
        battle.sandbox_place(1, ROOK, PLAYER, from).unwrap();
        battle
            .execute_effect(EffectCommand::ApplyCellEffect {
                at: to,
                id: PLAGUE,
                source: battle.board.piece_at(from).unwrap().unwrap().into(),
            })
            .unwrap();
        let actions_left = battle.actions_left;
        let target = 10000 + battle.board.index(to).unwrap() as u32;
        battle.enqueue(
            "추가 이동",
            vec![target],
            super::mechanics::ChoiceEffect::ExtraMoveDestination(1),
            false,
        );
        let mut historical = battle.clone();
        historical.legacy_cell_effects = true;
        historical.resolve_choice(target).unwrap();
        assert_eq!(historical.piece_position(1).unwrap().0, to);
        assert_eq!(historical.status(1).pest, 0);
        assert_eq!(historical.actions_left, actions_left);

        battle.resolve_choice(target).unwrap();

        assert_eq!(battle.piece_position(1).unwrap().0, to);
        assert_eq!(battle.status(1).pest, 3);
        assert_eq!(battle.actions_left, actions_left);
    }

    #[test]
    fn compound_capture_reports_only_contacts_and_landings_that_resolved() {
        let mut battle = Battle::sandbox().unwrap();
        let at = |file| Position::new(file, 4);
        battle.sandbox_place(1, ROOK, PLAYER, at(1)).unwrap();
        for id in 2..=4 {
            battle.sandbox_place(id, PAWN, ENEMY, at(id as i32)).unwrap();
        }
        battle.set_health(3, 2, 2);
        let step = |file| ActionStep::new(at(file), at(file + 1), at(file + 1), Effect::Take);
        let mut action = DefaultAction::one(step(1));
        action.continuation.extend([step(2), step(3)]);

        let mut all_lethal = battle.clone();
        all_lethal.set_health(3, 1, 2);
        let projected = GeneratedBattleAction {
            battle: &all_lethal,
            action: BattleAction::Move(action.clone()),
        }
        .project(None, None, 0)
        .unwrap();
        assert_eq!(
            projected.capture_records().iter().map(|record| record.victim_id).collect::<Vec<_>>(),
            [2, 3, 4]
        );
        assert!(all_lethal.capture_records().is_empty());

        let mut warded = battle.clone();
        warded.grant_ward(3).unwrap();
        warded.apply_piece_action_unchecked(&action).unwrap();
        assert!(warded.capture_records().is_empty());
        assert!(matches!(
            warded.combat_events.last(),
            Some(CombatEvent::ActionResolved { result: ActionResult::Ward, targets, path, .. })
                if targets == &[(at(3), Some(3))] && path == &[at(1)]
        ));

        battle.apply_piece_action_unchecked(&action).unwrap();
        assert_eq!(battle.capture_records().len(), 1);
        assert_eq!(battle.capture_records()[0].victim_id, 2);
        assert!(matches!(
            battle.combat_events.last(),
            Some(CombatEvent::ActionResolved { result: ActionResult::Hit, targets, path, destination, .. })
                if targets == &[(at(2), Some(2)), (at(3), Some(3))]
                    && path == &[at(1), at(2)] && *destination == Some(at(2))
        ));
    }

    #[test]
    fn compound_action_ignores_transient_cell_entries() {
        let mut battle = Battle::sandbox().unwrap();
        let from = Position::new(2, 4);
        let middle = Position::new(3, 4);
        battle.sandbox_place(1, ROOK, PLAYER, from).unwrap();
        battle.enable_card_movement();
        let piece = battle.board.piece_at(from).unwrap().unwrap();
        for at in [from, middle] {
            battle
                .execute_effect(EffectCommand::ApplyCellEffect {
                    at,
                    id: PLAGUE,
                    source: piece.into(),
                })
                .unwrap();
        }

        let mut action = DefaultAction::one(ActionStep::new(from, middle, middle, Effect::Move));
        action
            .continuation
            .push(ActionStep::new(middle, from, from, Effect::Move));
        battle.apply_piece_action_unchecked(&action).unwrap();
        assert_eq!(battle.piece_position(piece.id).unwrap().0, from);
        assert_eq!(battle.status(piece.id).pest, 0);
        assert!(!battle.status(piece.id).ingredient);

        battle
            .apply_piece_action_unchecked(&DefaultAction::one(action.first))
            .unwrap();
        assert_eq!(battle.status(piece.id).pest, 3);
        assert!(battle.status(piece.id).ingredient);
    }
}
