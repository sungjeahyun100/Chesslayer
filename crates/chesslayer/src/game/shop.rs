//! shop rules. The call sites retain their original ordering.
use super::*;

impl Game {
    pub(super) fn generate_shop_offers(&mut self) {
        let pool = self.card_pool();
        let Some(state) = &mut self.card_state else { return };
        state.shop_offers = pool.to_vec();
        if !self.legacy_content {
            state.shop_offers.sort_unstable();
            state.shop_offers.dedup();
        }
        self.rng.shuffle(&mut state.shop_offers);
        state.shop_offers.truncate(3);
        state.shop_bought.clear();
    }
    /// Remove one card instance from the expedition and every active combat pile.
    pub(super) fn burn_card(&mut self, id: u32) -> Result<Card, String> {
        let state = self.card_state_mut().ok_or("소각할 카드가 없습니다.")?;
        let index = state.deck
            .iter()
            .position(|card| card.id == id)
            .ok_or("소각할 카드가 없습니다.")?;
        let card = state.deck.remove(index);
        state.combat.hand.retain(|other| other.id != id);
        state.combat.draw.retain(|other| other.id != id);
        state.combat.discard.retain(|other| other.id != id);
        state.combat.exhausted.retain(|other| other.id != id);
        state.combat.cost_overrides.remove(&id);
        Ok(card)
    }
    pub fn next_burn_cost(&self) -> u32 {
        self.card_state().map_or(0, |state| state.cards_burned.saturating_add(1).saturating_mul(100))
    }
}
