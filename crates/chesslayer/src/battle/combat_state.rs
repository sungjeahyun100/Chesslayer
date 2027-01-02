//! Shared combat attributes and live position predicates. Presets never set predicates.
use super::*;
use crate::content::random_abilities;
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
    pub free_moves: u8,
    pub disarmed: bool,
    pub name: Option<String>,
    pub score_bonus: i32,
}
impl Default for CombatStats {
    fn default() -> Self {
        Self {
            health: 1,
            max_health: 1,
            attack: 1,
            move_rights: 0,
            free_moves: 0,
            disarmed: false,
            name: None,
            score_bonus: 0,
        }
    }
}

impl CombatStats {
    pub(crate) fn preview(
        definition: &PieceDefinition,
        abilities: &[crate::RandomAbilityId],
    ) -> Self {
        let (health, attack) = definition.initial_stats().unwrap_or((1, 1));
        let mut stats = Self {
            health,
            max_health: health,
            attack,
            ..Self::default()
        };
        if let Some(initialize) = definition.boss {
            let boss = initialize();
            stats.health = boss.hp;
            stats.max_health = boss.max_health;
        }
        stats.with_bonuses(
            random_abilities::attack_bonus(abilities),
            random_abilities::health_bonus(abilities),
        )
    }

    pub(super) fn with_bonuses(mut self, attack: i32, health: i32) -> Self {
        self.attack = self.attack.saturating_add(attack);
        self.health = self.health.saturating_add(health);
        self.max_health = self.max_health.saturating_add(health);
        self
    }

    pub(crate) fn carried_health(&self) -> (i32, i32) {
        let max_health = self.max_health.max(1);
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
            if victim.kind == pieces::BARRIER {
                continue;
            }
            let stats = self.stats(victim.id);
            let health = stats.health.saturating_sub(damage).max(0);
            let origin = self.capture_origin_or(CaptureCause::Other);
            let remaining = if damage > 0 && self.bosses.contains_key(&victim.id) {
                self.damage_boss(victim, at, origin.id, damage, origin)?;
                self.stats(victim.id).health
            } else {
                self.set_health(victim.id, health, stats.max_health);
                self.resolve_piece_damage(victim, at, stats.health, origin.id)?
            };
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
        if let Some(boss) = self.bosses.get(&id) {
            stats.health = boss.hp;
            stats.max_health = stats.max_health.max(boss.max_health).max(boss.hp);
        }
        stats
    }
    pub fn set_health(&mut self, id: PieceId, health: i32, max_health: i32) {
        if self.piece_position(id).is_some_and(|(_, p)| p.kind == pieces::BARRIER) {
            return;
        }
        let s = self.stats_mut(id);
        s.health = health;
        s.max_health = max_health.max(health);
        if let Some(boss) = self.bosses.get_mut(&id) {
            boss.hp = health;
            boss.max_health = max_health.max(health);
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
    pub fn stats_mut(&mut self, id: PieceId) -> &mut CombatStats {
        self.combat_stats.entry(id).or_default()
    }
    pub fn uses_move_rights(&self) -> bool {
        matches!(self.rules.player_movement, PlayerMovement::MoveRights)
    }
    pub fn enable_move_rights(&mut self) {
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
    pub(super) fn finish_stats_turn(&mut self) -> Result<(), Error> {
        let mut dead = vec![];
        let mut expiring = vec![];
        for (&id, s) in &mut self.combat_stats {
            if self.turn == PLAYER {
                s.move_rights = 0;
                s.name = None;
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
                s.free_moves = 0;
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
        self.with_capture_origin(CaptureOrigin::unattributed(CaptureCause::Status), |battle| {
            battle.force_remove_batch(&dead, false)
        })?;
        Ok(())
    }
}

pub(crate) mod state;
