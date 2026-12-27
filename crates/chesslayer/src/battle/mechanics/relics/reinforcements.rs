//! Battle-only reinforcements use the same placement and cell effects as other summons.
use super::*;

#[cfg(test)]
mod tests;

fn a1() -> Position {
    Position::new(0, 7)
}

impl Battle {
    pub(super) fn configure_reinforcements(&mut self, added: &[Relic]) {
        let phantom = added.contains(&Relic::PhantomReinforcements);
        if phantom {
            self.mechanics.relic_state.early_reinforcement =
                self.board.piece_at(a1()).is_ok_and(|p| p.is_none());
        }
        if added.contains(&Relic::DesperationBanner) {
            let forward = i32::from(self.board.direction(PLAYER).expect("allied orientation"));
            let mut moves = vec![];
            // All blockers are checked against the original formation.
            for (from, pawn) in self.living(PLAYER) {
                if !self.relic_pawn(pawn.kind) {
                    continue;
                }
                self.mechanics.relic_state.banner_pawns.insert(pawn.id);
                let to = Position::new(from.file, from.rank - forward);
                if self.board.contains_base(to)
                    && self.board.piece_at(to).is_ok_and(|p| p.is_none())
                {
                    moves.push((from, to));
                }
            }
            self.relocate_pieces_atomically(&moves)
                .expect("distinct empty opening squares");
            self.sync_relocation(&moves);
        }
        if phantom && self.turn == PLAYER {
            // The initial player turn starts before relics are configured.
            self.mechanics.relic_state.reinforcement_turns =
                u8::from(self.board.piece_at(a1()).is_ok_and(|p| p.is_none()));
        }
    }

    pub(crate) fn apply_dress_code(&mut self) {
        if !self.mechanics.relics.contains(&Relic::DressCode) || self.phase != Phase::Active {
            return;
        }
        let mut targets = self.living(ENEMY);
        targets.retain(|(_, p)| self.relic_minor(p.kind) && !self.is_royal_piece(p.id));
        if targets.len() > 2 {
            self.mechanics.rng.shuffle(&mut targets);
            targets.truncate(2);
        }
        self.mechanics.relic_state.exiled = targets.len() as u8;
        if !targets.is_empty() {
            self.events
                .push(format!("복장 불량: 적 {}기를 추방했습니다.", targets.len()));
        }
        for (at, piece) in targets {
            self.withdraw_relic_piece(at, piece);
        }
    }

    pub(in crate::battle) fn start_reinforcement_turn(&mut self) -> Result<(), Error> {
        // The default turn-start recovery resets mana, so enemy-turn bonuses follow it.
        let bonus = std::mem::take(&mut self.mechanics.relic_state.banner_mana);
        if bonus > 0 {
            self.recover_mana(ManaRecovery::Add(bonus));
        }
        if !self
            .mechanics
            .relics
            .contains(&Relic::PhantomReinforcements)
            || self.board.piece_at(a1())?.is_some()
        {
            return Ok(());
        }
        let state = &mut self.mechanics.relic_state;
        state.reinforcement_turns += 1;
        let threshold = if state.early_reinforcement { 3 } else { 5 };
        if state.reinforcement_turns < threshold {
            return Ok(());
        }
        state.reinforcement_turns = 0;
        state.early_reinforcement = false;
        let id = self.place_temporary_piece(PLAYER, ROOK, a1())?;
        self.mechanics.relic_state.phantom_rooks.insert(id);
        self.mechanics.relic_state.free_rook = Some(id);
        self.emit_cell_entry(id)?;
        self.events
            .push("환각의 증원: a1에 임시 룩을 소환했습니다.".into());
        Ok(())
    }

    pub(in crate::battle) fn resolve_reinforcement_capture(
        &mut self,
        captor: Piece,
        victim: Piece,
        at: Position,
        cause: CaptureCause,
    ) -> Result<(), Error> {
        if victim.owner == PLAYER
            && captor.owner == ENEMY
            && self.mechanics.relic_state.banner_pawns.contains(&victim.id)
            && !self.is_royal_piece(captor.id)
            && self.boss_state(captor.id).is_none()
        {
            if let Some((cell, _)) = self.piece_position(captor.id) {
                // No player capture credit: this kill cannot appear in recruitment.
                let origin = CaptureOrigin::unattributed(CaptureCause::SelfDestruct);
                if self.kill_at_by(cell, false, None, origin)? {
                    if self.turn == ENEMY {
                        let pending = &mut self.mechanics.relic_state.banner_mana;
                        *pending = pending.saturating_add(1);
                        self.events
                            .push("결사대의 깃발: 자폭으로 적 제거 · 다음 턴 마나 +1".into());
                    } else {
                        self.recover_mana(ManaRecovery::Add(1));
                        self.events
                            .push("결사대의 깃발: 자폭으로 적 제거 · 마나 +1".into());
                    }
                }
            }
            return Ok(());
        }
        if captor.owner != PLAYER
            || victim.owner != ENEMY
            || !self.mechanics.relics.contains(&Relic::CellDivision)
            || !self.relic_pawn(captor.kind)
            || self.mechanics.relic_state.split_pawns.len() >= 4
        {
            return Ok(());
        }
        let forward = -i32::from(self.board.direction(captor.owner)?);
        let destination = [(0, forward), (-1, 0), (1, 0), (0, -forward)]
            .into_iter()
            .map(|(dx, dy)| Position::new(at.file + dx, at.rank + dy))
            .find(|&cell| {
                self.board.contains_base(cell)
                    && self.board.piece_at(cell).is_ok_and(|p| p.is_none())
            });
        if let Some(cell) = destination {
            let id = self.place_temporary_piece(PLAYER, PAWN, cell)?;
            // Keep dead IDs so that losses do not replenish the four summons.
            self.mechanics.relic_state.split_pawns.insert(id);
            // Movement already compares cell occupants at the action boundary.
            if cause != CaptureCause::Movement {
                self.emit_cell_entry(id)?;
            }
            self.events.push(format!(
                "세포 분열: {}에 임시 폰을 소환했습니다.",
                square(cell)
            ));
        }
        Ok(())
    }

    pub(in crate::battle) fn dismiss_reinforcements(&mut self) {
        let state = &self.mechanics.relic_state;
        if state.split_pawns.is_empty() && state.phantom_rooks.is_empty() {
            return;
        }
        let pieces: Vec<_> = state
            .split_pawns
            .iter()
            .chain(&state.phantom_rooks)
            .filter_map(|&id| self.piece_position(id))
            .collect();
        for (at, piece) in pieces {
            self.withdraw_relic_piece(at, piece);
        }
        self.mechanics.relic_state.free_rook = None;
    }

    /// Withdrawal is not a defeat. It grants neither capture credit nor death effects.
    fn withdraw_relic_piece(&mut self, at: Position, piece: Piece) {
        self.board.set_piece(at, None).expect("deployed piece");
        self.active_layers.remove(&piece.id);
        self.wards.remove(&piece.id);
        self.mechanics.statuses.remove(&piece.id);
        self.combat_stats.remove(&piece.id);
        self.kind_passives.remove(&piece.id);
        self.gambler_dice.remove(&piece.id);
        self.moved_ids.remove(&piece.id);
        self.mechanics.turn_moved.remove(&piece.id);
    }
}
