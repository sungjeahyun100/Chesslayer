//! Shop stock and purchases are owned by the expedition.
use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ShopProduct {
    Card { kind: CardKind },
    Item { id: &'static str, quantity: u32 },
    Relic { relic: Relic },
    Upgrade { id: PieceId, target: PieceType },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct ShopOffer {
    pub product: ShopProduct,
    pub price: u32,
}

#[derive(Serialize)]
pub struct ShopOfferView {
    pub index: usize,
    #[serde(flatten)]
    pub offer: ShopOffer,
    pub purchased: bool,
}

#[derive(Clone, Default)]
pub(crate) struct ShopState {
    pub(super) offers: Vec<ShopOffer>,
    pub(super) bought: Vec<usize>,
}

impl ShopState {
    pub(super) fn retain_offers(&mut self, keep: impl Fn(&ShopOffer) -> bool) {
        let mut next_index = 0;
        let index_map: Vec<_> = self
            .offers
            .iter()
            .map(|offer| {
                keep(offer).then(|| {
                    let index = next_index;
                    next_index += 1;
                    index
                })
            })
            .collect();
        self.offers.retain(keep);
        self.bought = self
            .bought
            .iter()
            .filter_map(|&index| index_map.get(index).copied().flatten())
            .collect();
    }
    pub(super) fn products(&self) -> Vec<ShopOfferView> {
        self
            .offers
            .iter()
            .copied()
            .enumerate()
            .map(|(index, offer)| ShopOfferView {
                index,
                offer,
                purchased: self.bought.contains(&index),
            })
            .collect()
    }

    pub(super) fn legacy_cards(&self) -> (Vec<CardKind>, Vec<usize>) {
        let cards: Option<Vec<_>> = self
            .offers
            .iter()
            .map(|offer| match offer.product {
                ShopProduct::Card { kind } => Some(kind),
                _ => None,
            })
            .collect();
        cards.map_or_else(Default::default, |cards| {
            (cards, self.bought.clone())
        })
    }
}

impl Game {
    pub(super) fn generate_shop_offers(&mut self) {
        self.nodes.shop = ShopState {
            offers: (self.definition.shop.offers)(self),
            bought: vec![],
        };
    }

    /// Draw card stock in the same order as the historical Avenger shop.
    pub(crate) fn card_shop_stock(&mut self, count: usize, price: u32) -> Vec<ShopOffer> {
        let mut cards = self.card_pool().to_vec();
        if !self.legacy_content {
            cards.sort_unstable();
            cards.dedup();
        }
        self.rng.shuffle(&mut cards);
        cards.truncate(count);
        cards
            .into_iter()
            .map(|kind| ShopOffer {
                product: ShopProduct::Card { kind },
                price,
            })
            .collect()
    }

    pub fn shop_products(&self) -> Vec<ShopOfferView> { self.nodes.shop.products() }

    pub(super) fn legacy_card_shop(&self) -> (Vec<CardKind>, Vec<usize>) { self.nodes.shop.legacy_cards() }

    pub(super) fn buy_shop_offer(&mut self, index: usize) -> Result<(), String> {
        if self.phase != RunPhase::Shop || self.nodes.shop.bought.contains(&index) {
            return Err("구입할 수 없는 상품입니다.".into());
        }
        let &offer = self
            .nodes.shop
            .offers
            .get(index)
            .ok_or("상품이 없습니다.")?;
        if self.gold < offer.price {
            return Err("금화가 부족합니다.".into());
        }
        let name = match offer.product {
            ShopProduct::Card { kind } => {
                if self.card_state().is_none() {
                    return Err("카드를 사용할 수 없는 부대입니다.".into());
                }
                self.add_card(kind);
                kind.definition().name
            }
            ShopProduct::Item { id, quantity } => {
                let item = self
                    .item_definition(id)
                    .ok_or("등록되지 않은 소모품입니다.")?;
                self.grant_item(id, quantity)?;
                item.name
            }
            ShopProduct::Relic { relic } => {
                if self.relics.contains(&relic) {
                    return Err("이미 보유 중인 유물입니다.".into());
                }
                self.grant_relic(relic);
                relic.name()
            }
            ShopProduct::Upgrade { id, target } => {
                self.upgrade_piece(id, target, "상점")?;
                self.battle.piece_name(target)
            }
        };
        self.gold -= offer.price;
        self.nodes.shop.bought.push(index);
        self.log(format!("상점: {name} 구입 · 금화 {}", offer.price));
        Ok(())
    }

    pub(super) fn burn_shop_card(&mut self, id: u32) -> Result<(), String> {
        if self.phase != RunPhase::Shop {
            return Err("상점에 있지 않습니다.".into());
        }
        let cost = self
            .shop_burn_cost()
            .ok_or("이 상점에서는 카드를 소각할 수 없습니다.")?;
        if !self.deck().iter().any(|card| card.id == id) {
            return Err("소각할 카드가 없습니다.".into());
        }
        if self.gold < cost {
            return Err("금화가 부족합니다.".into());
        }
        let card = self.burn_card(id)?;
        self.gold -= cost;
        let state = self.card_state_mut().expect("burning requires a card");
        state.cards_burned = state.cards_burned.saturating_add(1);
        self.log(format!(
            "상점: {} 소각 · 금화 {cost}",
            card.kind.definition().name
        ));
        Ok(())
    }

    /// Remove one card instance from the expedition and every active combat pile.
    pub(super) fn burn_card(&mut self, id: u32) -> Result<Card, String> {
        let state = self.card_state_mut().ok_or("소각할 카드가 없습니다.")?;
        let index = state
            .deck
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
        self.shop_burn_cost().unwrap_or(0)
    }

    pub(super) fn shop_burn_cost(&self) -> Option<u32> {
        let price = self.definition.shop.card_burn_cost?;
        Some(price(self.card_state()?.cards_burned))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::to_value;

    #[test]
    fn cardless_shop_purchases_are_atomic_and_replayable() {
        let new_game = || Game::new_run("inventory_test", 17, 1, Progress::default()).unwrap();
        let mut game = new_game();
        let mut history = vec![];
        let mut execute = |game: &mut Game, command| {
            history.push(game.dispatch_for_history(command)?);
            Ok::<_, String>(())
        };
        execute(&mut game, Command::SelectNode { id: 0 }).unwrap();
        execute(
            &mut game,
            Command::Move {
                from: 60,
                to: 52,
                promotion: None,
            },
        )
        .unwrap();
        let rewards: Vec<_> = game.reward_offers().iter().map(|offer| offer.id).collect();
        for id in rewards {
            execute(&mut game, Command::ClaimRewardOffer { id }).unwrap();
        }
        execute(&mut game, Command::ContinueReward).unwrap();
        execute(&mut game, Command::SelectNode { id: 2 }).unwrap();
        assert_eq!(game.phase, RunPhase::Shop);
        let in_shop = game.snapshot();
        assert_eq!(in_shop.shop_products.len(), 3);
        assert!(in_shop.shop_offers.is_empty());
        assert!(game.card_state().is_none());

        let unchanged = to_value(&in_shop).unwrap();
        assert!(execute(&mut game, Command::ShopBuy { index: 2 }).is_err());
        assert!(execute(&mut game, Command::ShopBurn { id: 1 }).is_err());
        assert_eq!(to_value(game.snapshot()).unwrap(), unchanged);

        execute(&mut game, Command::ShopBuy { index: 0 }).unwrap();
        execute(&mut game, Command::ShopBuy { index: 1 }).unwrap();
        assert_eq!(game.inventory().quantity(TEST_ITEM.id), 5);
        assert_eq!(game.relics, [Relic::Haste]);
        assert_eq!(game.gold, 1);
        assert!(game.snapshot().shop_products[0].purchased);
        assert!(execute(&mut game, Command::ShopBuy { index: 0 }).is_err());
        assert!(execute(&mut game, Command::ShopBuy { index: 2 }).is_err());
        execute(&mut game, Command::ShopLeave).unwrap();

        let mut restored = new_game();
        for command in history {
            restored.replay_command(command).unwrap();
        }
        assert_eq!(
            to_value(restored.snapshot()).unwrap(),
            to_value(game.snapshot()).unwrap()
        );
    }
}
