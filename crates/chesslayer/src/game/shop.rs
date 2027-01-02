//! Shop stock, piece incineration, rerolls, and purchases are owned by the expedition.
use super::economy::{get_incinerate_refund, get_item_price, get_piece_price, get_shop_reroll_cost};
use super::growth::ITEMS;
use super::*;

const PIECE_SLOTS: usize = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ShopProduct {
    Piece { kind: PieceType },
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
    pub name: &'static str,
    pub description: &'static str,
    pub image: Option<&'static str>,
    pub upgrade_level: Option<u32>,
}

#[derive(Serialize)]
pub struct ShopRosterView {
    pub has_free_slot: bool,
    pub piece_bought: bool,
    pub incineration: Vec<ShopIncinerationView>,
}

#[derive(Serialize)]
pub struct ShopIncinerationView {
    pub id: PieceId,
    pub name: &'static str,
    pub image: &'static str,
    pub alive: bool,
    pub origin: usize,
    pub refund: u32,
}

#[derive(Clone, Default)]
pub(crate) struct ShopState {
    pub(super) offers: Vec<ShopOffer>,
    pub(super) bought: Vec<usize>,
    /// Fixed stock in debugger-authored nodes has no reroll count.
    pub(super) rerolls: Option<u32>,
    pub(super) piece_bought: bool,
}

fn default_shop_offers(game: &mut Game, rerolls: u32) -> Vec<ShopOffer> {
    let mut kinds: Vec<_> = pieces::registry()
        .battle_definitions()
        .filter(|piece| piece.kind != pieces::CORPSE)
        .map(|piece| piece.kind)
        .collect();
    kinds.sort_unstable();
    // Sample a separate stock generator so shop stock does not advance the expedition's RNG.
    let stock_seed = game.rng.clone().index(u32::MAX as usize) as u32;
    Rng::new(stock_seed.wrapping_add(rerolls)).shuffle(&mut kinds);
    let piece_offers = kinds.into_iter().take(PIECE_SLOTS).map(|kind| ShopOffer {
        product: ShopProduct::Piece { kind },
        price: get_piece_price(game.piece_pricing(kind).expect("registered shop piece")),
    });
    let item_offers = ITEMS.iter().filter_map(|item| {
        Some(ShopOffer {
            product: ShopProduct::Item {
                id: item.id,
                quantity: 1,
            },
            price: get_item_price(item.id)?,
        })
    });
    piece_offers.chain(item_offers).map(|mut offer| {
        offer.price = game.shop_price(offer.price);
        offer
    }).collect()
}

impl Game {
    pub(super) fn generate_shop_offers(&mut self) {
        self.nodes.shop = ShopState {
            offers: default_shop_offers(self, 0),
            bought: vec![],
            rerolls: Some(0),
            piece_bought: false,
        };
    }

    pub fn shop_products(&self) -> Vec<ShopOfferView> {
        self.nodes
            .shop
            .offers
            .iter()
            .copied()
            .enumerate()
            .map(|(index, offer)| {
                let (name, description, image) = match offer.product {
                    ShopProduct::Piece { kind } | ShopProduct::Upgrade { target: kind, .. } => {
                        let piece = self
                            .battle
                            .piece_definition(kind)
                            .expect("registered shop piece");
                        (piece.name, piece.description, Some(piece.key))
                    }
                    ShopProduct::Item { id, .. } => {
                        let item = self.item_definition(id).expect("registered shop item");
                        (item.name, item.description, Some(item.image))
                    }
                    ShopProduct::Relic { relic } => (relic.name(), relic.description(), None),
                };
                let upgrade_level = match offer.product {
                    ShopProduct::Piece { kind } => {
                        self.piece_pricing(kind).map(|price| price.upgrade_level)
                    }
                    _ => None,
                };
                ShopOfferView {
                    index,
                    offer,
                    purchased: self.nodes.shop.bought.contains(&index),
                    name,
                    description,
                    image,
                    upgrade_level,
                }
            })
            .collect()
    }

    pub(super) fn shop_roster_view(&self) -> ShopRosterView {
        let incineration = self
            .battle
            .player_pieces()
            .iter()
            .filter_map(|piece| {
                if self.battle.is_royal_piece(piece.id) {
                    return None;
                }
                let definition = self.battle.piece_definition(piece.kind)?;
                Some(ShopIncinerationView {
                    id: piece.id,
                    name: definition.name,
                    image: definition.key,
                    alive: piece.position.is_some(),
                    origin: cell(piece.origin),
                    refund: get_incinerate_refund(self.piece_pricing(piece.kind)?),
                })
            })
            .collect();
        ShopRosterView {
            has_free_slot: self.free_recruit_origin().is_some(),
            piece_bought: self.nodes.shop.piece_bought,
            incineration,
        }
    }

    fn shop_price(&self, base: u32) -> u32 {
        let rules = AscensionRules::for_level(self.ascension);
        economy::rounded_percent(base, 100 + rules.shop_markup_percent)
    }

    pub(super) fn shop_reroll_cost(&self) -> Option<u32> {
        Some(self.shop_price(get_shop_reroll_cost(
            self.economy_tier(),
            self.nodes.shop.rerolls?,
        )))
    }

    pub(super) fn reroll_shop(&mut self) -> Result<(), String> {
        let cost = self
            .shop_reroll_cost()
            .ok_or("이 상점에서는 진열대를 새로고침할 수 없습니다.")?;
        if self.gold < cost {
            return Err("금화가 부족합니다.".into());
        }
        let rerolls = self
            .nodes
            .shop
            .rerolls
            .expect("rerollable stock")
            .saturating_add(1);
        self.nodes.shop.offers = default_shop_offers(self, rerolls);
        self.nodes.shop.bought.clear();
        self.nodes.shop.rerolls = Some(rerolls);
        self.gold -= cost;
        self.log(format!("상점: 진열대 새로고침 · 금화 {cost}"));
        Ok(())
    }

    pub(super) fn incinerate_shop_piece(&mut self, id: PieceId) -> Result<(), String> {
        if self.phase != RunPhase::Shop {
            return Err("상점에 있지 않습니다.".into());
        }
        if self.battle.is_royal_piece(id) {
            return Err("로얄 기물은 소각할 수 없습니다.".into());
        }
        let mut roster = self.battle.outcome();
        let index = roster
            .iter()
            .position(|piece| piece.id == id)
            .ok_or("소각할 기물이 없습니다.")?;
        let piece = roster.remove(index);
        let pricing = self
            .piece_pricing(piece.kind)
            .ok_or("등록되지 않은 기물입니다.")?;
        let refund = get_incinerate_refund(pricing);
        self.battle
            .replace_roster_at_rest(roster)
            .map_err(engine_error)?;
        self.clear_roster_piece_resources(id);
        self.gold = self.gold.saturating_add(refund);
        self.log(format!(
            "상점: {} 소각 · 금화 {refund} 환급",
            self.battle.piece_name(piece.kind)
        ));
        Ok(())
    }

    pub(super) fn buy_shop_offer(&mut self, index: usize) -> Result<(), String> {
        if self.phase != RunPhase::Shop || self.nodes.shop.bought.contains(&index) {
            return Err("구입할 수 없는 상품입니다.".into());
        }
        let &offer = self
            .nodes
            .shop
            .offers
            .get(index)
            .ok_or("상품이 없습니다.")?;
        if matches!(offer.product, ShopProduct::Piece { .. }) && self.nodes.shop.piece_bought {
            return Err("이번 상점에서는 기물을 1기만 영입할 수 있습니다.".into());
        }
        if self.gold < offer.price {
            return Err("금화가 부족합니다.".into());
        }
        let name = match offer.product {
            ShopProduct::Piece { kind } => {
                let origin = self
                    .free_recruit_origin()
                    .ok_or("아군 진형에 빈 칸이 없습니다.")?;
                self.recruit_piece_with_source(kind, origin, None, RecruitmentSource::Shop)?;
                self.nodes.shop.piece_bought = true;
                self.battle.piece_name(kind)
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
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::economy::IMPERFECT_EVOLUTION;
    use serde_json::to_value;

    #[test]
    fn shop_purchases_and_reroll_are_atomic() {
        let mut game = Game::new(17).unwrap();
        game.gold = 200;
        game.debug_enter_node(NodeKind::Shop, None).unwrap();
        assert_eq!(game.phase, RunPhase::Shop);
        let in_shop = game.snapshot();
        assert_eq!(in_shop.shop_products.len(), 8);
        assert!(in_shop.shop_reroll_cost.is_some());

        let item_index = in_shop
            .shop_products
            .iter()
            .position(|offer| matches!(offer.offer.product, ShopProduct::Item { id, .. } if id == IMPERFECT_EVOLUTION))
            .unwrap();
        let price = in_shop.shop_products[item_index].offer.price;
        game.dispatch(Command::ShopBuy { index: item_index }).unwrap();
        assert_eq!(game.inventory().quantity(IMPERFECT_EVOLUTION), 1);
        assert_eq!(game.gold, 200 - price);
        assert!(game.snapshot().shop_products[item_index].purchased);

        let unchanged = to_value(game.snapshot()).unwrap();
        assert!(game.dispatch(Command::ShopBuy { index: item_index }).is_err());
        assert!(game.dispatch(Command::ShopBuy { index: 999 }).is_err());
        assert_eq!(to_value(game.snapshot()).unwrap(), unchanged);
        game.dispatch(Command::ShopLeave).unwrap();
        assert_eq!(game.phase, RunPhase::Map);
    }

    #[test]
    fn shop_piece_purchase_is_limited_to_once_per_visit_across_rerolls() {
        let mut game = Game::new(19).unwrap();
        game.gold = 1_000;
        game.debug_enter_node(NodeKind::Shop, None).unwrap();
        let snap = game.snapshot();
        assert!(!snap.shop_roster.as_ref().unwrap().piece_bought);
        let piece_indices: Vec<_> = snap
            .shop_products
            .iter()
            .filter(|offer| matches!(offer.offer.product, ShopProduct::Piece { .. }))
            .map(|offer| offer.index)
            .collect();
        assert!(piece_indices.len() >= 2);

        game.dispatch(Command::ShopBuy {
            index: piece_indices[0],
        })
        .unwrap();
        assert!(game.snapshot().shop_roster.as_ref().unwrap().piece_bought);
        assert_eq!(
            game.dispatch(Command::ShopBuy {
                index: piece_indices[1],
            })
            .unwrap_err(),
            "이번 상점에서는 기물을 1기만 영입할 수 있습니다."
        );

        // Reroll keeps piece_bought set and continues blocking piece purchases.
        game.dispatch(Command::ShopReroll).unwrap();
        let after_reroll = game.snapshot();
        assert!(after_reroll.shop_roster.as_ref().unwrap().piece_bought);
        let new_piece_index = after_reroll
            .shop_products
            .iter()
            .find(|offer| matches!(offer.offer.product, ShopProduct::Piece { .. }))
            .unwrap()
            .index;
        assert_eq!(
            game.dispatch(Command::ShopBuy {
                index: new_piece_index,
            })
            .unwrap_err(),
            "이번 상점에서는 기물을 1기만 영입할 수 있습니다."
        );

        // Consumables remain purchasable after buying a piece and rerolling.
        let item_index = after_reroll
            .shop_products
            .iter()
            .find(|offer| {
                matches!(
                    offer.offer.product,
                    ShopProduct::Item { id, .. } if id == IMPERFECT_EVOLUTION
                )
            })
            .unwrap()
            .index;
        game.dispatch(Command::ShopBuy { index: item_index }).unwrap();
        assert_eq!(game.inventory().quantity(IMPERFECT_EVOLUTION), 1);
    }
}

pub(crate) mod state;
