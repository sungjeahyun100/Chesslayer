//! Free relic placements use the active-ability protocol and the board's cell checkpoints.
use super::*;

impl Battle {
    fn relic_family(&self, mut kind: PieceType) -> PieceType {
        while let Some(parent) = self.upgrade_tree.previous_permanent_upgrade(kind) {
            kind = parent;
        }
        kind
    }

    pub(in crate::battle) fn relic_pawn(&self, kind: PieceType) -> bool {
        self.relic_family(kind) == PAWN
    }

    pub(super) fn relic_minor(&self, kind: PieceType) -> bool {
        matches!(self.relic_family(kind), KNIGHT | BISHOP)
    }

    pub(in crate::battle) fn relic_abilities(
        &self, actor: Piece, copied_kind: Option<PieceType>,
    ) -> impl Iterator<Item = &'static ActiveAbilityDefinition> + '_ {
        self.mechanics.relics.iter()
            .filter(move |_| actor.owner == PLAYER && copied_kind.is_none())
            .flat_map(|relic| relic.effects())
            .filter_map(|effect| match effect {
                RelicEffect::Active(definition) => Some(*definition),
                _ => None,
            })
    }

    fn between_pawns(&self, at: Position) -> bool {
        [(1, 0), (0, 1)].into_iter().any(|(dx, dy)| {
            [-1, 1].into_iter().all(|sign| {
                let neighbor = Position::new(at.file + dx * sign, at.rank + dy * sign);
                self.board.contains_base(neighbor)
                    && self.board.piece_at(neighbor).ok().flatten()
                        .is_some_and(|p| p.owner == PLAYER && self.relic_pawn(p.kind))
            })
        })
    }

    pub(in crate::battle) fn relic_placement_targets(
        &self, actor: Piece, from: Position, id: ActiveAbilityId,
    ) -> Vec<Position> {
        let state = &self.mechanics.relic_state;
        let mut targets = vec![];
        match id {
            ActiveAbilityId::AlekhineBattery if !state.battery_used => {
                let other = match self.relic_family(actor.kind) {
                    ROOK => QUEEN,
                    QUEEN => ROOK,
                    _ => return targets,
                };
                for (dx, dy) in [(0, -1), (1, 0), (0, 1), (-1, 0)] {
                    for n in 1..8 {
                        let at = Position::new(from.file + n * dx, from.rank + n * dy);
                        if !self.board.contains_base(at) { break; }
                        if let Ok(Some(p)) = self.board.piece_at(at) {
                            if p.owner == PLAYER && self.relic_family(p.kind) == other {
                                targets.push(at);
                            }
                            break;
                        }
                    }
                }
            }
            ActiveAbilityId::FrontlineLeap if state.leaps_used < 2 && self.between_pawns(from) => {
                for (index, occupant) in self.board.base_cells().iter().enumerate() {
                    if occupant.is_none() {
                        let at = battle_position(index).unwrap();
                        if self.between_pawns(at) {
                            targets.push(at);
                        }
                    }
                }
            }
            _ => return targets,
        }
        targets.retain(|&at| {
            let mut next = self.clone();
            next.place_by_relic(actor, from, at, id).is_ok() && next.relic_royal_safe()
        });
        targets
    }

    pub(in crate::battle) fn place_by_relic(
        &mut self, actor: Piece, from: Position, at: Position, id: ActiveAbilityId,
    ) -> Result<Vec<PieceRelocation>, Error> {
        let mut moves = vec![(from, at)];
        let mut relocations = vec![PieceRelocation { piece_id: actor.id, from, to: at }];
        let royal = self.is_royal_piece(actor.id);
        match id {
            ActiveAbilityId::AlekhineBattery => {
                let other = self.board.piece_at(at)?.ok_or(Error::IllegalAction)?;
                moves.push((at, from));
                relocations.push(PieceRelocation { piece_id: other.id, from: at, to: from });
                self.mechanics.relic_state.battery_used = true;
                if royal || self.is_royal_piece(other.id) {
                    self.recover_mana(ManaRecovery::Add(1));
                }
            }
            ActiveAbilityId::FrontlineLeap => {
                self.mechanics.relic_state.leaps_used += 1;
                if !royal {
                    self.mechanics.relic_state.leap_discount.insert(actor.id);
                }
            }
            _ => return Err(Error::IllegalAction),
        }
        self.resolve_action_cell_effects(|battle| {
            battle.relocate_pieces_atomically(&moves)?;
            battle.sync_relocation(&moves);
            Ok(())
        })?;
        self.update_result(ResultReason::RoyalCaptured);
        Ok(relocations)
    }

    /// Check only the new relic actions. A ward or high health does not remove a threat.
    pub(in crate::battle) fn relic_royal_safe(&self) -> bool {
        if self.phase == Phase::Finished {
            return matches!(self.result, GameResult::Win { winner: PLAYER, .. });
        }
        if self.is_time_stopped(ENEMY) {
            return true;
        }
        let royal = |at| self.board.piece_at(at).ok().flatten()
            .is_some_and(|p| p.owner == PLAYER && self.is_royal_piece(p.id));
        for (from, _) in self.living(ENEMY) {
            let Ok(actions) = self.battle_actions_from(from, false) else { return false };
            for action in actions {
                if self.action_target_chances(&action).into_iter()
                    .any(|(at, chance)| chance != Some(0) && royal(at))
                {
                    return false;
                }
                if let BattleAction::Ability(ability) = &action {
                    if matches!(ability.id, ActiveAbilityId::Shoot | ActiveAbilityId::SelfDestruct) {
                        let (chance, area, paths) = self.ability_preview(ability);
                        if chance != Some(0) && area.into_iter().chain(paths.into_iter().flatten()).any(royal) {
                            return false;
                        }
                    }
                }
            }
        }
        true
    }
}
