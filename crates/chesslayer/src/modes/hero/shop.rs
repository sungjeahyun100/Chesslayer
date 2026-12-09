use crate::content::Rng;
use crate::game::economy::{get_item_price, get_piece_price, get_shop_reroll_cost};
use crate::game::{Game, ShopOffer, ShopProduct};
use crate::modes::ShopRules;

const PIECE_SLOTS: usize = 3;

pub(super) const RULES: ShopRules = ShopRules {
    offers,
    incinerates_pieces: true,
    reroll_cost: Some(get_shop_reroll_cost),
    ..ShopRules::NONE
};

fn offers(game: &mut Game, rerolls: u32) -> Vec<ShopOffer> {
    let definition = game.mode_definition();
    let mut kinds: Vec<_> = definition
        .piece_catalog()
        .battle_definitions()
        .map(|piece| piece.kind)
        .collect();
    kinds.sort_unstable();
    // Sample a separate stock generator so adding shop stock leaves older game histories replayable.
    let stock_seed = game.rng.clone().index(u32::MAX as usize) as u32;
    Rng::new(stock_seed.wrapping_add(rerolls)).shuffle(&mut kinds);
    let pieces = kinds.into_iter().take(PIECE_SLOTS).map(|kind| ShopOffer {
        product: ShopProduct::Piece { kind },
        price: get_piece_price(game.piece_pricing(kind).expect("registered shop piece")),
    });
    let items = definition.items().iter().filter_map(|item| {
        Some(ShopOffer {
            product: ShopProduct::Item {
                id: item.id,
                quantity: 1,
            },
            price: get_item_price(item.id)?,
        })
    });
    pieces.chain(items).collect()
}
