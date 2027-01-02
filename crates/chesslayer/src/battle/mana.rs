use super::{ActiveAbilityId, Battle, Error, Piece, PieceClass, PlayerMovement, PLAYER};
use crate::content::random_abilities;
use crate::{RandomAbilityEffect, RandomAbilityId};
use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(tag = "kind", content = "amount", rename_all = "snake_case")]
pub enum ManaRecovery {
    Reset(u32),
    Add(u32),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
pub struct ManaPolicy {
    pub initial: u32,
    pub turn_start: ManaRecovery,
}

impl ManaPolicy {
    pub(crate) fn with_bonus(mut self, bonus: i32) -> Self {
        self.initial = self.initial.saturating_add_signed(bonus);
        match &mut self.turn_start {
            ManaRecovery::Reset(amount) | ManaRecovery::Add(amount) => {
                *amount = amount.saturating_add_signed(bonus);
            }
        }
        self
    }
}

/// Standard class costs. Modes may select their own cost function.
pub fn class_mana_cost(battle: &Battle, piece: Piece) -> u32 {
    if battle.is_royal_piece(piece.id) {
        return 3;
    }
    match battle.classify_kind(piece.kind).0 {
        PieceClass::Pawn => 1,
        PieceClass::Minor => 2,
        PieceClass::Major | PieceClass::Other => 3,
    }
}

impl Battle {
    pub fn piece_random_abilities(&self, id: crate::PieceId) -> &[RandomAbilityId] {
        self.players
            .iter()
            .find(|piece| piece.id == id)
            .map_or(&[], |piece| piece.random_abilities.as_slice())
    }

    pub(crate) fn piece_move_mana_delta(&self, id: crate::PieceId) -> i32 {
        random_abilities::move_mana_delta(self.piece_random_abilities(id))
    }

    pub(crate) fn living_player_max_mana_bonus(&self) -> i32 {
        self.living(PLAYER)
            .into_iter()
            .flat_map(|(_, piece)| self.piece_random_abilities(piece.id).iter())
            .map(|ability| match ability.definition().effect {
                RandomAbilityEffect::MaxManaBonus(bonus) => bonus,
                RandomAbilityEffect::MoveManaCostDelta(_)
                | RandomAbilityEffect::AttackBonus(_)
                | RandomAbilityEffect::HealthBonus(_) => 0,
            })
            .sum()
    }

    pub fn piece_attack_bonus(&self, id: crate::PieceId) -> i32 {
        random_abilities::attack_bonus(self.piece_random_abilities(id))
    }

    pub fn piece_health_bonus(&self, id: crate::PieceId) -> i32 {
        random_abilities::health_bonus(self.piece_random_abilities(id))
    }

    pub fn configure_mana(&mut self, policy: ManaPolicy) {
        if self.rules.mana != Some(policy) {
            self.save_rules = None;
        }
        self.rules.mana = Some(policy);
        self.mana = self
            .effective_mana_policy()
            .map_or(policy.initial, |effective| effective.initial);
    }

    pub fn mana_policy(&self) -> Option<ManaPolicy> {
        self.rules.mana
    }

    pub fn effective_mana_policy(&self) -> Option<ManaPolicy> {
        let policy = self.rules.mana?;
        let bonus = self.living_player_max_mana_bonus() + self.relic_mana_bonus();
        Some(policy.with_bonus(bonus))
    }

    pub fn mana(&self) -> Option<u32> {
        self.mana_policy().map(|_| self.mana)
    }

    pub fn set_mana(&mut self, amount: u32) -> Result<(), Error> {
        self.mana_policy().ok_or(Error::IllegalAction)?;
        self.mana = amount;
        Ok(())
    }

    pub fn adjust_mana(&mut self, delta: i32) -> Result<(), Error> {
        self.set_mana(self.mana.saturating_add_signed(delta))
    }

    pub fn spend_mana(&mut self, amount: u32) -> Result<(), Error> {
        self.set_mana(self.mana.checked_sub(amount).ok_or(Error::IllegalAction)?)
    }

    pub(super) fn settle_mana(&mut self) {
        if self.mana_policy().is_some() {
            let pending = std::mem::take(&mut self.mechanics.pending_mana);
            self.mana = self.mana.saturating_add_signed(pending);
        }
    }

    pub(crate) fn recover_mana(&mut self, recovery: ManaRecovery) {
        if self.mana_policy().is_some() {
            self.mana = match recovery {
                ManaRecovery::Reset(amount) => amount,
                ManaRecovery::Add(amount) => self.mana.saturating_add(amount),
            };
        }
    }

    pub fn uses_mana_movement(&self) -> bool {
        self.rules.player_movement.uses_mana()
    }

    pub(super) fn player_uses_mana_movement(&self) -> bool {
        self.turn == PLAYER && self.uses_mana_movement()
    }

    pub(super) fn free_moves(&self, id: crate::PieceId) -> u8 {
        let charges = self.combat_stats.get(&id).map_or(0, |s| s.free_moves);
        let relics = &self.mechanics.relic_state;
        // Rook and frenzy waive the next move only, even when it is already free.
        let next_free = relics.free_rook == Some(id)
            || relics.frenzy.get(&id).is_some_and(|&moves| moves > 0);
        charges.max(u8::from(next_free))
    }

    pub fn move_mana_cost(&self, piece: Piece) -> Option<u32> {
        if piece.owner != PLAYER {
            return None;
        }
        let base = match self.rules.player_movement {
            PlayerMovement::Mana(cost) => cost(self, piece),
            movement => movement.mana_cost_for_kind(piece.kind)?,
        };
        let relics = &self.mechanics.relic_state;
        if self.free_moves(piece.id) > 0 || relics.split_pawns.contains(&piece.id) {
            return Some(0);
        }
        let cost = base.saturating_add_signed(self.piece_move_mana_delta(piece.id));
        Some(cost.saturating_sub(u32::from(relics.leap_discount.contains(&piece.id))))
    }

    pub fn ability_mana_cost(&self, piece: Piece, ability: ActiveAbilityId) -> Option<u32> {
        if matches!(ability, ActiveAbilityId::AlekhineBattery | ActiveAbilityId::FrontlineLeap) {
            return None;
        }
        self.rules
            .ability_mana_cost
            .filter(|_| piece.owner == PLAYER)
            .map(|cost| cost(self, piece, ability))
    }

    pub(super) fn can_afford_ability_mana(&self, piece: Piece, ability: ActiveAbilityId) -> bool {
        self.ability_mana_cost(piece, ability)
            .is_none_or(|cost| self.can_afford_mana(cost))
    }

    pub(crate) fn can_afford_mana(&self, amount: u32) -> bool {
        self.mana().is_some_and(|mana| mana >= amount)
    }
}

#[cfg(test)]
mod tests {
    use crate::battle::movement_costs::expedition_rules;
    use crate::content::{pieces, upgrades::upgrade_tree, Rng};
    use crate::{
        Battle, BattleOptions, BattleStart, Encounter, EnemyPiece, Position, RandomAbilityId::*,
        KING, PAWN, QUEEN, ROOK,
    };

    fn start(abilities: Vec<crate::RandomAbilityId>) -> BattleStart {
        let mut players = Battle::standard_roster();
        players.retain(|piece| {
            [
                Position::new(0, 7),
                Position::new(0, 6),
                Position::new(3, 7),
                Position::new(4, 7),
            ]
            .contains(&piece.origin)
        });
        for piece in players.iter_mut().filter(|piece| piece.kind != KING) {
            piece.random_abilities.clone_from(&abilities);
            if piece.kind == ROOK {
                piece.position = Some(Position::new(0, 5));
            }
        }
        BattleStart {
            players,
            encounter: Encounter {
                enemies: vec![
                    EnemyPiece {
                        id: 100,
                        kind: KING,
                        position: Position::new(7, 0),
                        stats_override: None,
                    },
                    EnemyPiece {
                        id: 101,
                        kind: ROOK,
                        position: Position::new(0, 3),
                        stats_override: None,
                    },
                ],
                royal_id: 100,
                additional_royal_ids: vec![],
            },
        }
    }

    #[test]
    fn random_ability_mana_deltas_apply_to_pawn_and_queen_with_zero_floor() {
        for (ability, pawn_cost, queen_cost) in [
            (MoveManaPlus1, 2, 4),
            (MoveManaPlus2, 3, 5),
            (MoveManaPlus3, 4, 6),
            (MoveManaMinus1, 0, 2),
            (MoveManaMinus2, 0, 1),
            (MoveManaMinus3, 0, 0),
        ] {
            let battle = Battle::with_rules(
                start(vec![ability]),
                BattleOptions::default(),
                &mut Rng::new(0),
                pieces::registry(),
                upgrade_tree(),
                expedition_rules(),
            )
            .unwrap();
            for (kind, cost) in [(PAWN, pawn_cost), (QUEEN, queen_cost)] {
                let piece = battle
                    .living(crate::PLAYER)
                    .into_iter()
                    .find(|(_, piece)| piece.kind == kind)
                    .unwrap()
                    .1;
                assert_eq!(battle.move_mana_cost(piece), Some(cost), "{ability:?}");
            }
        }
    }

    #[test]
    fn random_ability_stat_bonuses_affect_capture_damage_and_survival() {
        for (attack_ability, health_ability, boosted) in
            [(AttackPlus1, HealthPlus1, 2), (AttackPlus2, HealthPlus2, 3)]
        {
            let mut battle = Battle::new(start(vec![attack_ability, health_ability])).unwrap();
            let ally = Position::new(0, 5);
            let enemy = Position::new(0, 3);
            let rook = battle.board.piece_at(ally).unwrap().unwrap();
            let stats = battle.stats(rook.id);
            assert_eq!(
                (stats.attack, stats.health, stats.max_health),
                (boosted, boosted, boosted)
            );
            battle.set_health(101, 3, 3);

            battle.end_turn().unwrap();
            let attack = battle
                .legal_actions(enemy)
                .unwrap()
                .into_iter()
                .find(|action| action.first.take == ally)
                .unwrap();
            battle.apply_piece_action(&attack).unwrap();
            assert_eq!(battle.board.piece_at(ally).unwrap(), Some(rook));
            assert_eq!(battle.stats(rook.id).health, boosted - 1);

            let counter = battle
                .legal_actions(ally)
                .unwrap()
                .into_iter()
                .find(|action| action.first.take == enemy)
                .unwrap();
            battle.apply_piece_action(&counter).unwrap();
            if boosted == 3 {
                assert_eq!(battle.board.piece_at(enemy).unwrap(), Some(rook));
            } else {
                assert_eq!(battle.board.piece_at(enemy).unwrap().unwrap().id, 101);
                assert_eq!(battle.stats(101).health, 1);
            }
        }
    }
}
