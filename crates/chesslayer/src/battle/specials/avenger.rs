use crate::battle::*;
use crate::{ActionStep, Effect};

impl Battle {
    pub(crate) fn finish_legacy_summon_replay(
        &mut self,
        at_rest: bool,
    ) -> Result<Vec<PieceId>, Error> {
        let Some(summons) = self
            .legacy_summons
            .take()
            .filter(|summons| !summons.is_empty())
        else {
            return Ok(Vec::new());
        };
        self.players
            .retain(|piece| !summons.contains_key(&piece.id));
        if at_rest {
            self.replace_roster_at_rest(self.outcome())?;
        } else {
            let mut removed_from_board = false;
            for (&id, &in_current_battle) in &summons {
                // Reserve the ID until this battle ends, even for an expired pawn.
                self.mechanics.temporary_pieces.insert(id);
                if !in_current_battle {
                    if let Some((at, piece)) = self.piece_position(id) {
                        self.clear_defeated_board_piece(at, piece)?;
                        removed_from_board = true;
                    }
                    self.refresh_upgrade_effects(id, None, false);
                    self.limiter.remove(&id);
                    self.temporary_upgrades.remove(&id);
                }
            }
            if removed_from_board {
                self.sync_players();
                self.refresh_remaining_turn_budget();
            }
            self.prune_expired_summon_choices(&summons);
        }
        if self
            .ppongtta_piece
            .is_some_and(|id| summons.contains_key(&id))
        {
            self.ppongtta_piece = None;
        }
        Ok(summons.into_keys().collect())
    }

    pub(crate) fn finish_legacy_divinity_replay(&mut self, at_rest: bool) -> Result<(), Error> {
        let Some(originals) = self
            .legacy_divinity
            .take()
            .filter(|originals| !originals.is_empty())
        else {
            return Ok(());
        };
        let mut expired = Vec::new();
        for player in &mut self.players {
            if let Some(&LegacyDivinityUpgrade {
                kind,
                path_len,
                in_current_battle,
            }) = originals.get(&player.id)
            {
                let upgraded_kind = player.kind;
                player.kind = kind;
                player.upgrades.truncate(path_len);
                if !at_rest {
                    if in_current_battle {
                        self.temporary_upgrades.insert(player.id, kind);
                    } else {
                        expired.push((player.id, upgraded_kind, kind));
                    }
                }
            }
        }
        if at_rest {
            self.replace_roster_at_rest(self.outcome())?;
        }
        for (id, upgraded_kind, kind) in expired {
            if let Some((at, piece)) = self
                .piece_position(id)
                .filter(|(_, p)| p.kind == upgraded_kind)
            {
                let restored = Piece { kind, ..piece };
                self.board.set_piece(at, Some(restored))?;
                self.refresh_upgrade_effects(id, Some(restored), self.phase == Phase::Active);
            }
        }
        Ok(())
    }

    pub(crate) fn apply_divinity_upgrades(
        &mut self,
        choices: &[(PieceId, PieceType)],
    ) -> Result<(), Error> {
        if choices.is_empty() {
            return Ok(());
        }
        self.execute_effect(EffectCommand::TemporaryUpgrades { choices })?;
        let Some(mut originals) = self.legacy_divinity.take() else {
            return Ok(());
        };
        for &(id, target) in choices {
            if let Some(player) = self.players.iter().find(|p| p.id == id) {
                originals
                    .entry(id)
                    .and_modify(|upgrade| upgrade.in_current_battle = true)
                    .or_insert(LegacyDivinityUpgrade {
                        kind: player.kind,
                        path_len: player.upgrades.len(),
                        in_current_battle: true,
                    });
                let mut path = player.upgrades.clone();
                if let Some(edge) = self
                    .upgrade_tree
                    .edges_from(player.kind)
                    .find(|edge| edge.to == target)
                {
                    path.push(edge.key.into());
                }
                self.set_permanent_upgrade(id, target, path, true)?;
            }
        }
        self.legacy_divinity = Some(originals);
        Ok(())
    }

    pub(crate) fn card_used_this_turn(&self, kind: CardKind) -> bool {
        !self.legacy_card_balance && self.limited_cards_played_this_turn.contains(&kind)
    }

    pub(crate) fn mark_card_used_this_turn(&mut self, kind: CardKind) {
        self.limited_cards_played_this_turn.insert(kind);
    }

    pub(crate) fn prepare_card_target(&mut self, target: PieceId) {
        if target == self.boss_id && self.boss.is_some() {
            self.combat_stats.insert(target, self.stats(target));
        }
    }

    pub(crate) fn castle_positions(
        &self,
        major: PieceId,
    ) -> Option<(Position, Position, Position, Position)> {
        let (from, p) = self.piece_position(major)?;
        let (king, k) = self.piece_position(self.king_id)?;
        if p.owner != PLAYER
            || k.owner != PLAYER
            || major == self.king_id
            || self.piece_class(major) != PieceClass::Major
        {
            return None;
        }
        let dx = from.file - king.file;
        let dy = from.rank - king.rank;
        let distance = dx.abs().max(dy.abs());
        if (dx != 0 && dy != 0) || distance < 3 {
            return None;
        }
        if (1..distance).any(|n| {
            self.board
                .piece_at(Position::new(
                    king.file + dx.signum() * n,
                    king.rank + dy.signum() * n,
                ))
                .ok()
                .flatten()
                .is_some()
        }) {
            return None;
        }
        Some((
            king,
            from,
            Position::new(king.file + dx.signum() * 2, king.rank + dy.signum() * 2),
            Position::new(king.file + dx.signum(), king.rank + dy.signum()),
        ))
    }
    pub(crate) fn en_passant_action(&self, id: PieceId) -> Option<DefaultAction> {
        let (victim, land) = self.en_passant?;
        let (from, p) = self.piece_position(id)?;
        let (at, q) = self.piece_position(victim)?;
        if p.owner != PLAYER
            || q.owner != ENEMY
            || !self.matches_kind(p, PAWN)
            || self.stats(id).disarmed
            || from.rank != at.rank
            || (from.file - at.file).abs() != 1
            || land.rank != from.rank - 1
            || self.board.piece_at(land).ok().flatten().is_some()
        {
            return None;
        }
        Some(DefaultAction::one(ActionStep::new(
            from,
            at,
            land,
            Effect::TakeJump,
        )))
    }
    pub fn spawn_pawn(&mut self, at: Position) -> Result<PieceId, Error> {
        self.spawn_allied_pawn(at, true)
    }

    pub(in crate::battle) fn summon_pawn(&mut self, at: Position) -> Result<PieceId, Error> {
        let id = self.spawn_allied_pawn(at, self.legacy_summons.is_some())?;
        if let Some(summons) = &mut self.legacy_summons {
            summons.insert(id, true);
        }
        Ok(id)
    }

    fn spawn_allied_pawn(&mut self, at: Position, permanent: bool) -> Result<PieceId, Error> {
        if !self.board.contains_base(at) || at.rank == 0 || self.board.piece_at(at)?.is_some() {
            return Err(Error::IllegalAction);
        }
        let id = (1_000_000..=1_000_064)
            .find(|id| {
                !self.board.cells().iter().flatten().any(|p| p.id == *id)
                    && !self.players.iter().any(|p| p.id == *id)
                    && !self.mechanics.temporary_pieces.contains(id)
            })
            .ok_or(Error::InvalidSetup)?;
        if permanent {
            let origin = (0..8)
                .rev()
                .flat_map(|rank| (0..8).map(move |file| Position::new(file, rank)))
                .find(|pos| !self.players.iter().any(|p| p.origin == *pos))
                .ok_or(Error::InvalidSetup)?;
            self.players.push(PlayerPiece {
                id,
                kind: PAWN,
                origin,
                position: Some(at),
                moved: false,
                upgrades: vec![],
                persistent: BTreeMap::new(),
            });
        } else {
            self.mechanics.temporary_pieces.insert(id);
        }
        let ingredient = self.has_ingredient_lord();
        self.mechanics.statuses.insert(
            id,
            PieceStatus {
                ingredient,
                ..PieceStatus::default()
            },
        );
        self.place_summoned_pawn(id, at)?;
        self.emit_cell_entry(id)?;
        Ok(id)
    }
    pub(crate) fn castle(&mut self, major: PieceId) -> Result<(), Error> {
        let (royal, from, royal_to, major_to) =
            self.castle_positions(major).ok_or(Error::IllegalAction)?;
        self.relocate_pieces_with_cell_effects(&[(royal, royal_to), (from, major_to)])?;
        self.moved_ids.insert(major);
        self.moved_ids.insert(self.king_id);
        self.sync_players();
        self.update_result(ResultReason::RoyalCaptured);
        Ok(())
    }

    pub(crate) fn en_passant(&mut self, pawn: PieceId) -> Result<(), Error> {
        let action = self.en_passant_action(pawn).ok_or(Error::IllegalAction)?;
        if let Some((_, victim)) = self.warded_victim(&action, PLAYER)? {
            self.execute_effect(EffectCommand::ChangeStatus {
                target: victim.id,
                change: StatusChange::Clear(StatusId::Ward),
            })?;
        } else if self.legacy_cell_effects {
            self.apply_effect(&action, ActionSource::PieceMove)?;
        } else {
            self.apply_movement_with_cell_effects(&action)?;
        }
        self.moved_ids.insert(pawn);
        self.en_passant = None;
        Ok(())
    }

    pub(crate) fn enable_movement_god_this_turn(&mut self) {
        self.movement_god_this_turn = true;
    }

    pub(crate) fn random_battle_index(&mut self, len: usize) -> usize {
        self.mechanics.rng.index(len)
    }
}
