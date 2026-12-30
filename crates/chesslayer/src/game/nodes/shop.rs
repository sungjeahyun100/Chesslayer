use super::*;

pub(crate) struct ShopNode;

impl NodeDefinition for ShopNode {
    fn state<'a>(&self, _game: &'a Game) -> NodeState<'a> {
        NodeState::Shop
    }

    fn on_enter(&self, game: &mut Game, spec: Option<&NodeSpec>) -> Result<NodeTransition, String> {
        game.phase = RunPhase::Shop;
        if let Some(NodeSpec::Shop { offers }) = spec {
            game.nodes.shop = super::super::shop::ShopState {
                offers: offers
                    .iter()
                    .map(|offer| offer.resolve(game))
                    .collect::<Result<_, _>>()?,
                bought: vec![],
                rerolls: None,
                piece_bought: false,
            };
        } else {
            game.generate_shop_offers();
        }
        Ok(NodeTransition::Stay)
    }

    fn snapshot(&self, game: &Game, view: &mut Snapshot) {
        view.shop_products = game.shop_products();
        view.shop_roster = Some(game.shop_roster_view());
        view.shop_reroll_cost = game.shop_reroll_cost();
    }

    fn available_actions(&self, game: &Game, view: &Snapshot) -> Vec<&'static str> {
        let mut actions = vec!["shop_leave"];
        if view.shop_products.iter().any(|offer| {
            if offer.purchased || offer.offer.price > game.gold {
                return false;
            }
            let mut candidate = game.clone();
            candidate.buy_shop_offer(offer.index).is_ok()
        }) {
            actions.push("shop_buy");
        }
        if view
            .shop_roster
            .as_ref()
            .is_some_and(|roster| !roster.incineration.is_empty())
        {
            actions.push("shop_incinerate");
        }
        if view
            .shop_reroll_cost
            .is_some_and(|price| price <= game.gold)
        {
            actions.push("shop_reroll");
        }
        actions
    }

    fn dispatch(&self, game: &mut Game, command: Command) -> Result<NodeTransition, String> {
        match command {
            Command::ShopBuy { index } => game.buy_shop_offer(index)?,
            Command::ShopIncinerate { id } => game.incinerate_shop_piece(id)?,
            Command::ShopReroll => game.reroll_shop()?,
            Command::ShopLeave => return Ok(NodeTransition::Complete),
            _ => return Err("이 노드에서 실행할 수 없는 행동입니다.".into()),
        }
        Ok(NodeTransition::Stay)
    }
}
