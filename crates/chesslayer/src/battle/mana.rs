use super::{ActiveAbilityId, Battle, Error, Piece, PieceClass, PlayerMovement, PLAYER};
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
    pub fn configure_mana(&mut self, policy: ManaPolicy) {
        if self.rules.mana != Some(policy) {
            self.save_rules = None;
        }
        self.rules.mana = Some(policy);
        self.mana = policy.initial;
    }

    pub fn mana_policy(&self) -> Option<ManaPolicy> {
        self.rules.mana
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

    pub fn move_mana_cost(&self, piece: Piece) -> Option<u32> {
        if piece.owner != PLAYER {
            return None;
        }
        match self.rules.player_movement {
            PlayerMovement::Mana(cost) => Some(cost(self, piece)),
            movement => movement.mana_cost_for_kind(piece.kind),
        }
    }

    pub fn ability_mana_cost(&self, piece: Piece, ability: ActiveAbilityId) -> Option<u32> {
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
