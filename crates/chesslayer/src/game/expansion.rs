use super::*;

impl Game {
    pub(super) fn configure_expansion(&mut self, opening: &RelicOpening) -> Result<(), String> {
        if let Some(mana) = opening.initial_mana.filter(|_| self.battle.mana().is_some()) {
            let bonus = self.battle.living_player_max_mana_bonus();
            self.battle
                .set_mana(mana.saturating_add_signed(bonus))
                .map_err(engine_error)?;
        }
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
            let starting = self.battle.stats(*id);
            let stats = self.next_battle_stats(*id, starting.clone(), opening);
            if (stats.health, stats.max_health) != (starting.health, starting.max_health) {
                self.battle
                    .execute_effect_follow_up(EffectCommand::SetHealth {
                        target: *id,
                        health: stats.health,
                        max_health: stats.max_health,
                    })
                    .map_err(engine_error)?;
            }
            if stats.attack != starting.attack {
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
                let attack = stats.attack.max(0);
                self.carried_attack.insert(piece.id, attack);
            }
        }
    }
    pub(super) fn next_battle_stats(
        &self,
        id: PieceId,
        mut stats: crate::battle::CombatStats,
        opening: &RelicOpening,
    ) -> crate::battle::CombatStats {
        // Carried values are effective combat stats and already include any instance bonus.
        if let Some(&(health, max_health)) = self.carried_health.get(&id) {
            stats.health = health;
            stats.max_health = max_health;
        }
        if let Some(&attack) = self.carried_attack.get(&id) {
            stats.attack = attack;
        } else if opening.attack != 0 {
            // The opening relic uses standard attack as its baseline for fresh pieces.
            stats.attack = 1_i32.saturating_add(self.battle.piece_attack_bonus(id));
        }
        stats.attack = stats.attack.saturating_add(opening.attack);
        stats
    }
}
