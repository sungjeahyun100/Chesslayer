//! Shared combat attributes and live position predicates. Presets never set predicates.
use super::*;
use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PieceClass {
    Pawn,
    Minor,
    Major,
    Other,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize)]
pub struct CombatStats {
    pub health: i32,
    pub max_health: i32,
    pub attack: i32,
    pub move_rights: u32,
    pub disarmed: bool,
    pub name: Option<String>,
    pub score_bonus: i32,
    pub score_multiplier: i32,
    pub(crate) temporary_health: i32,
    pub(crate) temporary_attack: i32,
    pub(crate) dies_next_turn: bool,
}
impl Default for CombatStats {
    fn default() -> Self {
        Self {
            health: 1,
            max_health: 1,
            attack: 1,
            move_rights: 0,
            disarmed: false,
            name: None,
            score_bonus: 0,
            score_multiplier: 1,
            temporary_health: 0,
            temporary_attack: 0,
            dies_next_turn: false,
        }
    }
}

impl CombatStats {
    pub(crate) fn carried_health(&self) -> (i32, i32) {
        let max_health = self.max_health.saturating_sub(self.temporary_health).max(1);
        (self.health.clamp(1, max_health), max_health)
    }
}

pub fn classification(kind: PieceType) -> (PieceClass, i32) {
    classify(pieces::registry(), kind)
}

fn classify(catalog: &PieceCatalog, kind: PieceType) -> (PieceClass, i32) {
    let definition = catalog.definition(kind);
    if let Some(profile) = definition.and_then(|piece| piece.combat_profile) {
        profile
    } else if catalog.is_royal(kind) {
        (PieceClass::Other, 0)
    } else {
        let score = definition.map_or(1, |piece| (piece.value / 10).max(1));
        (
            if score <= 1 {
                PieceClass::Pawn
            } else if score <= 3 {
                PieceClass::Minor
            } else {
                PieceClass::Major
            },
            score,
        )
    }
}

impl Battle {
    /// Apply direct HP loss and defeat reactions in the caller's cell order.
    /// The enclosing effect settles victory after the complete batch.
    pub(crate) fn damage_area(
        &mut self,
        cells: &[Position],
        damage: i32,
    ) -> Result<Vec<EffectHit>, Error> {
        let mut hits = Vec::new();
        for &at in cells {
            let Some(victim) = self.board.piece_at(at)? else {
                continue;
            };
            let stats = self.stats(victim.id);
            let health = stats.health.saturating_sub(damage).max(0);
            self.set_health(victim.id, health, stats.max_health);
            let origin = self.capture_origin_or(CaptureCause::Other);
            let remaining = self.resolve_piece_damage(victim, at, stats.health, origin.id)?;
            if remaining <= 0 && self.board.piece_at(at)? == Some(victim) {
                self.kill_at(at, false)?;
            }
            if self.record_action_events {
                hits.push(EffectHit {
                    at,
                    piece_id: victim.id,
                    hp_before: stats.health,
                    hp_after: health,
                });
            }
        }
        Ok(hits)
    }

    /// Dispatch after HP is reduced, before deciding whether the piece was defeated.
    pub(super) fn resolve_piece_damage(
        &mut self,
        victim: Piece,
        at: Position,
        before: i32,
        source: Option<PieceId>,
    ) -> Result<i32, Error> {
        let health = self.stats(victim.id).health;
        if health >= before || victim.kind == pieces::CORPSE {
            return Ok(health);
        }
        self.resolve_battle_event(BattleEvent::PieceDamaged { piece: victim, at, source })?;
        Ok(self.stats(victim.id).health)
    }

    pub fn stats(&self, id: PieceId) -> CombatStats {
        let mut stats = self.combat_stats.get(&id).cloned().unwrap_or_default();
        if id == self.boss_id {
            if let Some(boss) = &self.boss {
                stats.health = boss.hp;
                stats.max_health = stats.max_health.max(boss.max_health).max(boss.hp);
            }
        }
        stats
    }
    pub fn set_health(&mut self, id: PieceId, health: i32, max_health: i32) {
        let s = self.stats_mut(id);
        s.health = health;
        s.max_health = max_health.max(health);
        if id == self.boss_id {
            if let Some(boss) = &mut self.boss {
                boss.hp = health;
                boss.max_health = max_health.max(health);
            }
        }
    }
    pub(crate) fn set_attack(&mut self, id: PieceId, attack: i32) {
        let excited = self
            .mechanics
            .statuses
            .get(&id)
            .is_some_and(|status| status.excited);
        let s = self.stats_mut(id);
        if attack > s.attack && excited {
            s.move_rights = s.move_rights.saturating_add(1);
        }
        s.attack = attack;
    }
    pub(crate) fn set_ppongtta_piece(&mut self, id: PieceId) {
        self.ppongtta_piece = Some(id);
    }
    pub(super) fn uses_movement_god(&self, piece: Piece) -> bool {
        self.movement_god_this_turn && piece.owner == PLAYER && !self.is_royal_piece(piece.id)
    }
    pub fn stats_mut(&mut self, id: PieceId) -> &mut CombatStats {
        self.combat_stats.entry(id).or_default()
    }
    pub fn card_movement(&self) -> bool {
        self.uses_move_rights()
    }
    pub fn uses_move_rights(&self) -> bool {
        matches!(self.rules.player_movement, PlayerMovement::MoveRights)
    }
    pub fn enable_card_movement(&mut self) {
        self.rules.player_movement = PlayerMovement::MoveRights;
    }
    pub fn player_controls(&self, piece: Piece) -> bool {
        piece.owner == PLAYER || (self.uses_move_rights() && self.stats(piece.id).move_rights > 0)
    }
    pub(crate) fn classify_kind(&self, kind: PieceType) -> (PieceClass, i32) {
        classify(self.piece_catalog, kind)
    }
    pub fn piece_class(&self, id: PieceId) -> PieceClass {
        self.piece_position(id)
            .map(|(_, p)| self.classify_kind(p.kind).0)
            .unwrap_or(PieceClass::Other)
    }
    pub fn piece_score(&self, id: PieceId) -> i32 {
        let s = self.stats(id);
        self.piece_position(id)
            .map(|(_, p)| {
                self.classify_kind(p.kind)
                    .1
                    .saturating_add(s.score_bonus)
                    .saturating_mul(s.score_multiplier)
            })
            .unwrap_or(0)
    }
    pub fn matches_kind(&self, piece: Piece, kind: PieceType) -> bool {
        piece.kind == kind
            || (piece.owner == PLAYER
                && self.players.iter().any(|owned| {
                    owned.id == piece.id && self.upgrade_tree.owned_matches_kind(self.piece_catalog, owned, kind)
                }))
            || self.stats(piece.id).name.as_deref() == Some(self.piece_name(kind))
    }
    pub fn grant_move_rights(&mut self, id: PieceId, count: u32) -> Result<(), Error> {
        if self.phase != Phase::Active || self.piece_position(id).is_none() {
            return Err(Error::IllegalAction);
        }
        let stats = self.stats_mut(id);
        stats.move_rights = stats.move_rights.saturating_add(count);
        Ok(())
    }
    /// Exact R-K-Q / P-P-P pattern, relative to each owner's forward direction.
    pub fn family_formations(&self, owner: PlayerId) -> Vec<[PieceId; 6]> {
        let forward = if owner == PLAYER { -1 } else { 1 };
        let mut found = vec![];
        for rank in 0..8 {
            for file in 0..6 {
                let cells = [
                    (file, rank, ROOK),
                    (file + 1, rank, KING),
                    (file + 2, rank, QUEEN),
                    (file, rank + forward, PAWN),
                    (file + 1, rank + forward, PAWN),
                    (file + 2, rank + forward, PAWN),
                ];
                let ids: Option<Vec<_>> = cells
                    .iter()
                    .map(|&(x, y, kind)| {
                        self.board
                            .piece_at(Position::new(x, y))
                            .ok()
                            .flatten()
                            .filter(|p| p.owner == owner && self.matches_kind(*p, kind))
                            .map(|p| p.id)
                    })
                    .collect();
                if let Some(ids) = ids {
                    found.push(ids.try_into().unwrap());
                }
            }
        }
        found
    }
    /// R-R-Q, front to back; intervening squares need not be adjacent or empty.
    pub fn gun_formations(&self, owner: PlayerId) -> Vec<[PieceId; 3]> {
        let pieces: Vec<_> = self
            .board
            .cells()
            .iter()
            .enumerate()
            .filter_map(|(i, p)| {
                p.filter(|p| p.owner == owner)
                    .map(|p| (Position::new(i as i32 % 8, i as i32 / 8), p))
            })
            .collect();
        let ahead = |a: i32, b: i32| if owner == PLAYER { a < b } else { a > b };
        let mut found = vec![];
        for &(a, r1) in &pieces {
            if !self.matches_kind(r1, ROOK) {
                continue;
            }
            for &(b, r2) in &pieces {
                if a.file != b.file || !ahead(a.rank, b.rank) || !self.matches_kind(r2, ROOK) {
                    continue;
                }
                for &(c, q) in &pieces {
                    if b.file == c.file && ahead(b.rank, c.rank) && self.matches_kind(q, QUEEN) {
                        found.push([r1.id, r2.id, q.id]);
                    }
                }
            }
        }
        found
    }
    /// Forced removals bypass health, wards and direct-capture reactions; outcome once at the end.
    pub fn force_remove(&mut self, ids: &[PieceId]) -> Result<usize, Error> {
        self.transact(|battle| battle.force_remove_batch(ids, false))
    }

    pub(super) fn force_remove_with_defeat_reactions(
        &mut self,
        ids: &[PieceId],
    ) -> Result<usize, Error> {
        self.force_remove_batch(ids, true)
    }

    pub(super) fn force_remove_batch(&mut self, ids: &[PieceId], react: bool) -> Result<usize, Error> {
        let origin = self.capture_origin_or(CaptureCause::Other);
        let mut count = 0;
        let mut defeated = Vec::new();
        for (index, &id) in ids.iter().enumerate() {
            if let Some((at, piece)) = self.piece_position(id) {
                // A replaced royal still has the same ID. A single removal batch
                // must not target its replacement a second time.
                if ids[..index].contains(&id) {
                    continue;
                }
                if self.remove_board_piece(at, piece, origin)? {
                    count += 1;
                    if react {
                        defeated.push((piece, at));
                    }
                }
            }
        }
        for (piece, at) in defeated {
            self.resolve_defeat_reaction(piece, at)?;
        }
        self.sync_players();
        self.update_result(ResultReason::RoyalCaptured);
        Ok(count)
    }
    pub fn change_player_royal(&mut self, id: PieceId) -> Result<(), Error> {
        let (_, p) = self
            .piece_position(id)
            .filter(|(_, p)| p.owner == PLAYER)
            .ok_or(Error::IllegalAction)?;
        if p.id == self.king_id {
            return Err(Error::IllegalAction);
        }
        let old = self.king_id;
        if !self.players.iter().any(|p| p.id == id) {
            let origin = self
                .players
                .iter()
                .find(|p| p.id == old)
                .ok_or(Error::IllegalAction)?
                .origin;
            let base_kind = self.temporary_upgrades.get(&id).copied().unwrap_or(p.kind);
            let kind = if let Some(originals) = &mut self.legacy_divinity {
                if base_kind != p.kind {
                    originals.insert(
                        id,
                        LegacyDivinityUpgrade {
                            kind: base_kind,
                            path_len: 0,
                            in_current_battle: true,
                        },
                    );
                }
                p.kind
            } else {
                base_kind
            };
            self.players.push(PlayerPiece {
                id,
                kind,
                origin,
                position: self.piece_position(id).map(|(at, _)| at),
                moved: true,
                upgrades: vec![],
                persistent: BTreeMap::new(),
            });
        }
        self.king_id = id;
        for p in &mut self.players {
            p.persistent.insert("royal".into(), i32::from(p.id == id));
        }
        self.force_remove_batch(&[old], false)?;
        self.players.retain(|p| p.id != old);
        self.temporary_upgrades.remove(&old);
        if let Some(summons) = &mut self.legacy_summons {
            summons.remove(&id);
            summons.remove(&old);
        }
        if let Some(originals) = &mut self.legacy_divinity {
            originals.remove(&old);
        }
        Ok(())
    }
    pub(crate) fn enemy_royal_candidates(&self) -> Vec<PieceId> {
        if self.enemy_royal_objective_locked() {
            return vec![];
        }
        self.board.cells().iter().flatten()
            .filter(|piece| piece.owner == ENEMY && !self.is_enemy_royal(piece.id))
            .map(|piece| piece.id)
            .collect()
    }
    pub fn change_enemy_royal(&mut self, id: PieceId) -> Result<(), Error> {
        if !self.enemy_royal_candidates().contains(&id) {
            return Err(Error::IllegalAction);
        }
        self.royal_id = id;
        self.additional_royal_ids.clear();
        self.update_result(ResultReason::RoyalCaptured);
        Ok(())
    }
    pub(super) fn finish_stats_turn(&mut self) -> Result<(), Error> {
        let mut dead = vec![];
        let mut expiring = vec![];
        for (&id, s) in &mut self.combat_stats {
            if self.turn == PLAYER {
                if self.ppongtta_piece != Some(id)
                    && !self
                        .mechanics
                        .statuses
                        .get(&id)
                        .is_some_and(|status| status.spirit_bomb)
                {
                    s.move_rights = 0;
                }
                s.name = None;
                s.max_health -= s.temporary_health;
                if id == self.boss_id {
                    if let Some(boss) = &mut self.boss {
                        s.max_health = s.max_health.max(boss.max_health - s.temporary_health);
                        if s.temporary_health > 0 {
                            boss.hp = boss.hp.min(s.max_health);
                        }
                        boss.max_health = s.max_health;
                        s.health = boss.hp;
                        s.max_health = s.max_health.max(boss.hp);
                    }
                }
                s.health = s.health.min(s.max_health);
                s.attack = s.attack.saturating_sub(s.temporary_attack).max(0);
                s.temporary_health = 0;
                s.temporary_attack = 0;
                if s.health <= 0
                    && self
                        .board
                        .cells()
                        .iter()
                        .flatten()
                        .any(|p| p.id == id && p.kind != pieces::CORPSE)
                {
                    dead.push(id);
                }
            }
            let owner = self
                .board
                .cells()
                .iter()
                .flatten()
                .find(|p| p.id == id)
                .map(|p| p.owner);
            if owner == Some(self.turn) {
                expiring.push(id);
            }
        }
        // Combat-stat expiry precedes cell damage and pest in the turn-end sequence.
        for id in expiring {
            self.expire_piece_statuses(
                id,
                crate::content::statuses::Duration::OwnerCombatStatsEnd,
            )?;
        }
        if self.turn == PLAYER {
            self.movement_god_this_turn = false;
            self.limited_cards_played_this_turn.clear();
        }
        self.with_capture_origin(CaptureOrigin::unattributed(CaptureCause::Status), |battle| {
            battle.force_remove_batch(&dead, false)
        })?;
        Ok(())
    }
    pub(super) fn start_stats_turn(&mut self) -> Result<(), Error> {
        if self.turn == PLAYER {
            crate::content::statuses::resolve_phase(
                self,
                crate::content::statuses::StatusPhase::PlayerTurnStart,
            )?;
        }
        Ok(())
    }

    pub(crate) fn resolve_next_turn_deaths(&mut self) -> Result<(), Error> {
        let dead: Vec<_> = self
            .combat_stats
            .iter()
            .filter(|(_, s)| s.dies_next_turn)
            .map(|(&id, _)| id)
            .collect();
        self.execute_effect_follow_up(EffectCommand::ForceRemove { targets: &dead })?;
        Ok(())
    }
}
