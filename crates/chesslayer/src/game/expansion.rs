use super::*;

impl Game {
    pub fn set_legacy_summon_replay(&mut self, enabled: bool) -> Result<(), String> {
        if enabled {
            self.battle
                .legacy_summons
                .get_or_insert_with(Default::default);
        } else {
            let at_rest = self.phase != RunPhase::Combat && !self.simulator;
            for id in self
                .battle
                .finish_legacy_summon_replay(at_rest)
                .map_err(engine_error)?
            {
                self.carried_health.remove(&id);
                self.carried_attack.remove(&id);
                if self.ppongtta_piece == Some(id) {
                    self.ppongtta_piece = None;
                }
            }
        }
        Ok(())
    }

    /// Replay moves and rewards against their historical roster. At the boundary,
    /// restore permanent kinds while leaving any battle already in progress playable.
    pub fn set_legacy_divinity_replay(&mut self, enabled: bool) -> Result<(), String> {
        if enabled {
            self.battle
                .legacy_divinity
                .get_or_insert_with(Default::default);
            Ok(())
        } else {
            self.battle
                .finish_legacy_divinity_replay(self.phase != RunPhase::Combat && !self.simulator)
                .map_err(engine_error)
        }
    }

    pub(super) fn roll_reward_card(
        &mut self,
        minimum: content::cards::avenger::Rarity,
    ) -> CardKind {
        let pool = self.card_pool();
        self.roll_card_candidates(pool, minimum)
    }
    pub(super) fn roll_card_candidates(
        &mut self,
        pool: &[CardKind],
        minimum: content::cards::avenger::Rarity,
    ) -> CardKind {
        use content::cards::avenger::Rarity::*;
        let roll = self.rng.index(100);
        let rarity = match roll {
            0..=53 => Common,
            54..=83 => Rare,
            84..=98 => Epic,
            _ => Legendary,
        }
        .max(minimum);
        let mut candidates: Vec<_> = pool
            .iter()
            .copied()
            .filter(|k| k.definition().rarity == rarity)
            .collect();
        if candidates.is_empty() {
            candidates = pool
                .iter()
                .copied()
                .filter(|k| k.definition().rarity >= minimum)
                .collect();
        }
        if candidates.is_empty() {
            candidates = pool.to_vec();
        }
        candidates[self.rng.index(candidates.len())]
    }
    pub(super) fn roll_unique_cards(
        &mut self,
        pool: &[CardKind],
        count: usize,
        minimum: content::cards::avenger::Rarity,
    ) -> Vec<CardKind> {
        let mut available = pool.to_vec();
        available.sort_unstable();
        available.dedup();
        let mut chosen = Vec::with_capacity(count.min(available.len()));
        for _ in 0..count.min(available.len()) {
            let kind = self.roll_card_candidates(&available, minimum);
            available.retain(|candidate| *candidate != kind);
            chosen.push(kind);
        }
        chosen
    }
    pub(super) fn configure_expansion(&mut self, opening: &RelicOpening) -> Result<(), String> {
        if content::characters::definition(&self.squad_id).is_some_and(|squad| squad.card_movement)
        {
            self.battle.enable_card_movement();
        }
        if let Some(id) = self.ppongtta_piece {
            self.battle.set_ppongtta_piece(id);
        }
        if let Some(mana) = opening.initial_mana {
            self.cards.mana = mana;
        }
        self.cards.draw_cards(opening.draw, &mut self.rng);
        let allies: Vec<_> = self
            .battle
            .board
            .cells()
            .iter()
            .flatten()
            .filter(|p| p.owner == PLAYER)
            .map(|p| p.id)
            .collect();
        if opening.random_move_rights > 0 && !allies.is_empty() {
            let target = allies[self.rng.index(allies.len())];
            self.battle
                .execute_effect(EffectCommand::GrantMoveRights {
                    target,
                    count: opening.random_move_rights,
                })
                .map_err(engine_error)?;
        }
        for id in &allies {
            let stats = self.next_battle_stats(*id, opening);
            if (stats.health, stats.max_health) != (1, 1) {
                self.battle
                    .execute_effect_follow_up(EffectCommand::SetHealth {
                        target: *id,
                        health: stats.health,
                        max_health: stats.max_health,
                    })
                    .map_err(engine_error)?;
            }
            if stats.attack != 1 {
                self.battle
                    .execute_effect_follow_up(EffectCommand::SetAttack {
                        target: *id,
                        attack: stats.attack,
                    })
                    .map_err(engine_error)?;
            }
            if opening.score != 0 {
                self.battle
                    .execute_effect_follow_up(EffectCommand::AddScore {
                        target: *id,
                        amount: opening.score,
                    })
                    .map_err(engine_error)?;
            }
        }
        if opening.remove_random_nonroyal {
            let targets: Vec<_> = allies
                .into_iter()
                .filter(|id| !self.battle.is_royal_piece(*id))
                .collect();
            if !targets.is_empty() {
                self.battle
                    .execute_effect_follow_up(EffectCommand::ForceRemove {
                        targets: &[targets[self.rng.index(targets.len())]],
                    })
                    .map_err(engine_error)?;
            }
        }
        Ok(())
    }
    pub(super) fn save_carried_stats(&mut self) {
        let carry_health = relics_enable(&self.relics, RunRule::CarryHealth);
        let carry_attack = relics_enable(&self.relics, RunRule::CarryAttack);
        self.carried_health.clear();
        self.carried_attack.clear();
        if !carry_health && !carry_attack {
            return;
        }
        // Only surviving roster IDs represent the same pieces in the next battle.
        for piece in self
            .battle
            .player_pieces()
            .iter()
            .filter(|p| p.position.is_some())
        {
            let stats = self.battle.stats(piece.id);
            if carry_health {
                self.carried_health.insert(piece.id, stats.carried_health());
            }
            if carry_attack {
                let attack = stats.attack.saturating_sub(stats.temporary_attack).max(0);
                self.carried_attack.insert(piece.id, attack);
            }
        }
    }
    pub(super) fn next_battle_stats(
        &self,
        id: PieceId,
        opening: &RelicOpening,
    ) -> crate::battle::CombatStats {
        let mut stats = crate::battle::CombatStats::default();
        if let Some(&(health, max_health)) = self.carried_health.get(&id) {
            stats.health = health;
            stats.max_health = max_health;
        }
        if let Some(&attack) = self.carried_attack.get(&id) {
            stats.attack = attack;
        }
        stats.attack = stats.attack.saturating_add(opening.attack);
        stats
    }
}
