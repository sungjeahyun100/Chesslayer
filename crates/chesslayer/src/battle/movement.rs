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

    pub(super) fn emit_cell_movement(
        &mut self,
        piece: Piece,
        from: Position,
        to: Position,
    ) -> Result<(), Error> {
        self.resolve_battle_event(BattleEvent::CellExited { piece, at: from })?;
        if let Some(piece) = self.board.piece_at(to)?.filter(|p| p.id == piece.id) {
            self.resolve_battle_event(BattleEvent::CellEntered { piece, at: to })?;
        }
        Ok(())
    }

    /// Empty-square movement from a rule effect, independent of a piece's legal actions.
    pub(super) fn relocate_for_effect(
        &mut self,
        target: PieceId,
        to: Position,
    ) -> Result<(), Error> {
        let (from, piece) = self.piece_position(target).ok_or(Error::IllegalAction)?;
        if self.board.piece_at(to)?.is_some() {
            return Err(Error::IllegalAction);
        }
        self.board.set_piece(to, Some(piece))?;
        self.board.set_piece(from, None)?;
        self.emit_cell_movement(piece, from, to)?;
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
        let pieces: Vec<_> = targets
            .iter()
            .map(|&p| {
                self.board
                    .piece_at(p)
                    .map(|piece| piece.expect("validated target"))
            })
            .collect::<Result<_, _>>()?;
        let mut shuffled = pieces.clone();
        if !shuffle {
            shuffled.swap(0, 1);
        } else {
            self.mechanics.rng.shuffle(&mut shuffled);
            if shuffled == pieces {
                shuffled.rotate_left(1);
            }
        }
        for ((&position, before), piece) in targets.iter().zip(pieces).zip(shuffled) {
            self.board.set_piece(position, Some(piece))?;
            if before.id != piece.id {
                self.resolve_battle_event(BattleEvent::CellExited {
                    piece: before,
                    at: position,
                })?;
            }
            // Each replacement resolves its entry against the current board.
            // During the permutation the piece's original slot may still exist.
            self.emit_cell_entry(piece.id)?;
        }
        self.events.push(format!(
            "{}: 적 기물 {}기의 위치를 바꾸었습니다.",
            piece_name(actor.kind),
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
    ) -> Result<Option<(BattleAction, Piece, Option<Piece>)>, Error>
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
        let enemy_at = |at| {
            self.board
                .piece_at(at)
                .ok()
                .flatten()
                .filter(|p| p.owner != piece.owner)
        };
        let captured = match &action {
            BattleAction::Move(action) => action.steps().find_map(|step| {
                (!matches!(step.effect, crate::Effect::Move | crate::Effect::Shift))
                    .then(|| enemy_at(step.take))
                    .flatten()
            }),
            BattleAction::Ability(action) => action.affected_square().and_then(enemy_at),
        };
        self.apply_battle_action_unchecked(&action)?;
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
            && !(self.card_movement && self.turn == PLAYER && self.player_controls(piece))
        {
            return Err(Error::WrongTurn);
        }
        if (enforce_turn && self.pending_choice().is_some()) || !self.can_act(piece) {
            return Ok(vec![]);
        }
        if enforce_turn
            && !(self.card_movement && self.turn == PLAYER)
            && self.normal_actions_used >= self.side_actions(piece.owner)
            && self.agility(piece.id) == 0
            && !self.limiter.contains_key(&piece.id)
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
            && !(self.card_movement && self.turn == PLAYER)
            && self.limiter_turn
            && !self.limiter.contains_key(&piece.id)
            && self.agility(piece.id) == 0
            && self.normal_actions_used >= self.actions_per_turn
        {
            return Ok(vec![]);
        }
        let movement_override = self.uses_movement_god(piece);
        let rolled_kind = self
            .gambler_die(piece.id)
            .filter(|_| !movement_override)
            .map(|die| {
                [
                    pieces::PAWN,
                    pieces::KNIGHT,
                    pieces::BISHOP,
                    pieces::ROOK,
                    pieces::QUEEN,
                    pieces::KING,
                ][usize::from(die - 1)]
            });
        let movement_kind = if movement_override {
            pieces::MOVEMENT_GOD
        } else {
            rolled_kind.unwrap_or(piece.kind)
        };
        let mut actions = self.piece_actions(movement_kind, from)?;
        if !movement_override
            && self.card_movement
            && self.turn == PLAYER
            && self.stats(piece.id).move_rights > 0
        {
            if let Some(action) = self.en_passant_action(piece.id) {
                actions.push(action);
            }
        }
        if piece.kind == pieces::JOCKEY && rolled_kind.is_some_and(|kind| kind != pieces::KING) {
            actions.extend(self.piece_actions(pieces::KING, from)?);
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
                    if !self.board.contains(to)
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
        if !movement_override && matches!(piece.kind, pieces::EMPEROR | pieces::TRIBAL_DICTATOR) {
            if let Some(absorbed) = self.absorbed.get(&piece.id) {
                let mut kinds: Vec<_> = absorbed.iter().copied().collect();
                kinds.sort_unstable();
                for kind in kinds {
                    if piece.kind == pieces::TRIBAL_DICTATOR {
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
            && (pieces::definition(piece.kind).is_some_and(|d| d.initial_double_step)
                || rolled_kind == Some(pieces::PAWN))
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
        let definition = pieces::definition(piece.kind).ok_or(Error::InvalidSetup)?;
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
                    let mut promoted = action.clone();
                    let step = promoted
                        .continuation
                        .last_mut()
                        .unwrap_or(&mut promoted.first);
                    step.transition = Some(pieces::definition(kind).unwrap().key.into());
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
        if enforce_turn && self.card_movement && self.turn == PLAYER {
            result.retain(|action| match action {
                BattleAction::Move(action) => {
                    action.free_move || self.stats(piece.id).move_rights > 0
                }
                BattleAction::Ability(_) => piece.owner == PLAYER && self.normal_actions_used == 0,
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
        let definition = pieces::definition(kind).ok_or(Error::InvalidSetup)?;
        let mut actions = if let Some(calculate) = definition.native_movement {
            calculate(&self.board, from)?
        } else {
            self.programs
                .get(&kind)
                .ok_or(Error::InvalidSetup)?
                .execute(&self.board, from)?
        };
        actions.extend(self.follower_jump_actions(kind, from)?);
        Ok(actions)
    }

    fn follower_jump_actions(
        &self,
        kind: PieceType,
        from: Position,
    ) -> Result<Vec<DefaultAction>, Error> {
        let directions = match kind {
            pieces::INTOXICATED_PRIEST
            | pieces::FEAST_PRIEST
            | pieces::LOCUST_HIGH_PRIEST
            | pieces::HUNGER_PRIEST => pieces::movement::DIAGONAL.to_vec(),
            pieces::BUTCHER_CART
            | pieces::FUNERAL_CART
            | pieces::SLAUGHTER_CART
            | pieces::FEAST_CART => pieces::movement::ORTHOGONAL.to_vec(),
            pieces::MASKED_LADY
            | pieces::RED_LADY
            | pieces::BANQUET_LADY
            | pieces::INVITING_LADY
            | pieces::TOAST_LORD
            | pieces::ECSTATIC_LORD
            | pieces::ETERNAL_GUEST => pieces::movement::all_directions(),
            // Dancers already have knight moves, which jump over every intervening piece.
            _ => return Ok(vec![]),
        };
        let owner = self
            .board
            .piece_at(from)?
            .ok_or(Error::IllegalAction)?
            .owner;
        let lord = matches!(
            kind,
            pieces::TOAST_LORD | pieces::ECSTATIC_LORD | pieces::ETERNAL_GUEST
        );
        let passes_corpses = matches!(
            kind,
            pieces::FUNERAL_CART | pieces::SLAUGHTER_CART | pieces::FEAST_CART
        );
        let mut actions = Vec::new();
        for (dx, dy) in directions {
            let mut square = Position::new(from.file + dx, from.rank + dy);
            let mut crossed_follower = false;
            let mut distance = 1;
            while self.board.contains(square) && (!lord || distance <= 2) {
                let occupant = self.board.piece_at(square)?;
                if occupant.is_some_and(|piece| {
                    piece.owner == owner
                        && pieces::definition(piece.kind)
                            .is_some_and(|definition| definition.allows_ally_jump_over)
                }) {
                    crossed_follower = true;
                } else if occupant
                    .is_some_and(|piece| passes_corpses && piece.kind == pieces::CORPSE)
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
    pub fn forward_pawn_candidates(&self) -> Vec<PieceId> {
        self.board
            .cells()
            .iter()
            .enumerate()
            .filter_map(|(i, p)| {
                let piece = p.as_ref()?;
                if piece.owner != PLAYER || !piece_name(piece.kind).contains("폰") {
                    return None;
                }
                let from = Position::new(i as i32 % 8, i as i32 / 8);
                let to = Position::new(from.file, from.rank - 1);
                self.board
                    .index(to)
                    .filter(|_| self.board.piece_at(to).ok().flatten().is_none())
                    .map(|_| piece.id)
            })
            .collect()
    }
    pub fn advance_pawns(&mut self, ids: &[PieceId]) -> Result<(), Error> {
        if self.phase != Phase::Active || ids.is_empty() {
            return Err(Error::IllegalAction);
        }
        let eligible = self.forward_pawn_candidates();
        let mut seen = HashSet::new();
        if ids
            .iter()
            .any(|id| !seen.insert(*id) || !eligible.contains(id))
        {
            return Err(Error::IllegalAction);
        }
        let moves: Vec<_> = self
            .board
            .cells()
            .iter()
            .enumerate()
            .filter_map(|(i, p)| {
                let piece = p.as_ref()?;
                ids.contains(&piece.id).then(|| {
                    let from = Position::new(i as i32 % 8, i as i32 / 8);
                    (from, Position::new(from.file, from.rank - 1), *piece)
                })
            })
            .collect();
        let mut destinations = HashSet::new();
        if moves.len() != ids.len() || moves.iter().any(|(_, to, _)| !destinations.insert(*to)) {
            return Err(Error::IllegalAction);
        }
        let mut next = self.board.clone();
        for (from, _, _) in &moves {
            next.set_piece(*from, None)?;
        }
        for (_, to, piece) in &moves {
            next.set_piece(*to, Some(*piece))?;
        }
        self.board = next;
        self.sync_players();
        Ok(())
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
        pieces::definition(piece.kind).map_or_else(Vec::new, |definition| {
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
            && pieces::definition(piece.kind).is_some_and(|definition| {
                definition
                    .upgrades
                    .iter()
                    .any(|upgrade| upgrade.target == target)
            })
            && pieces::required_owned(target).iter().all(|&kind| {
                self.players.iter().any(|owned| owned.kind == kind)
                    || self.board.cells().iter().flatten().any(|donor| {
                        donor.owner == PLAYER
                            && donor.kind == kind
                            && self.has_temporary_upgrade(donor.id)
                    })
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{content::cell_effects::PLAGUE, ActionStep, Effect};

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
