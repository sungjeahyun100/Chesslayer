use crate::save::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShopSave {
    pub offers: Vec<ShopOfferSave>,
    pub bought: Vec<u32>,
    #[serde(deserialize_with = "crate::save::required")]
    pub rerolls: Option<u32>,
    pub piece_bought: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShopOfferSave {
    pub product: ProductSave,
    pub price: u32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(
    deny_unknown_fields,
    rename_all = "snake_case",
    tag = "type",
    content = "data"
)]
pub enum ProductSave {
    Piece(PieceKey),
    Item(ItemStack),
    Relic(RelicKey),
    Upgrade { id: PieceId, target: PieceKey },
}

use super::{ShopOffer, ShopProduct, ShopState};

impl ShopOffer {
    pub(in crate::game) fn export_state(&self) -> ShopOfferSave {
        ShopOfferSave {
            product: match self.product {
                ShopProduct::Piece { kind } => ProductSave::Piece(piece_key(kind)),
                ShopProduct::Item { id, quantity } => ProductSave::Item(ItemStack {
                    id: id.into(),
                    quantity,
                }),
                ShopProduct::Relic { relic } => ProductSave::Relic(RelicKey(enum_key(relic))),
                ShopProduct::Upgrade { id, target } => ProductSave::Upgrade {
                    id,
                    target: piece_key(target),
                },
            },
            price: self.price,
        }
    }

    pub(in crate::game) fn restore_state(
        state: ShopOfferSave,
        ctx: &RestoreContext,
    ) -> Result<Self, SaveError> {
        let ctx = ctx.field("product");
        let product = match state.product {
            ProductSave::Piece(key) => ShopProduct::Piece {
                kind: ctx.piece(&key)?,
            },
            ProductSave::Item(stack) => ShopProduct::Item {
                id: stack.definition(&ctx)?.id,
                quantity: stack.quantity,
            },
            ProductSave::Relic(key) => ShopProduct::Relic {
                relic: ctx.relic(&key)?,
            },
            ProductSave::Upgrade { id, target } => ShopProduct::Upgrade {
                id,
                target: ctx.field("target").piece(&target)?,
            },
        };
        Ok(Self {
            product,
            price: state.price,
        })
    }
}

impl ShopState {
    pub(in crate::game) fn export_state(&self) -> ShopSave {
        ShopSave {
            offers: self.offers.iter().map(ShopOffer::export_state).collect(),
            bought: self.bought.iter().map(|&index| index as u32).collect(),
            rerolls: self.rerolls,
            piece_bought: self.piece_bought,
        }
    }

    pub(in crate::game) fn restore_state(
        state: ShopSave,
        ctx: &RestoreContext,
    ) -> Result<Self, SaveError> {
        let offers = state
            .offers
            .into_iter()
            .enumerate()
            .map(|(index, offer)| {
                ShopOffer::restore_state(offer, &ctx.field("offers").index(index))
            })
            .collect::<Result<Vec<_>, _>>()?;
        let mut seen = Set::new();
        let bought = state
            .bought
            .into_iter()
            .enumerate()
            .map(|(index, slot)| {
                let ctx = ctx.field("bought").index(index);
                if slot as usize >= offers.len() {
                    return Err(ctx.reference(slot));
                }
                if !seen.insert(slot) {
                    return Err(ctx.duplicate(slot));
                }
                Ok(slot as usize)
            })
            .collect::<Result<Vec<_>, _>>()?;
        let bought_pieces = bought
            .iter()
            .filter(|&&index| matches!(offers[index].product, ShopProduct::Piece { .. }))
            .count();
        if bought_pieces > 1 {
            return Err(ctx
                .field("bought")
                .invalid("at most one piece offer may be bought"));
        }
        if bought_pieces == 1 && !state.piece_bought {
            return Err(ctx
                .field("piece_bought")
                .invalid("bought piece offer requires piece_bought"));
        }
        Ok(Self {
            offers,
            bought,
            rerolls: state.rerolls,
            piece_bought: state.piece_bought,
        })
    }
}
