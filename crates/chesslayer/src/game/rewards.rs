//! Reward-stage bookkeeping and shared grant operations.
use super::*;
use content::cards::Rarity;

#[derive(Clone, Default)]
pub(crate) struct RewardState {
    pub(super) node: Option<usize>,
    offers: Vec<RewardOffer>,
    upgrades_claimed: usize,
    next_id: RewardId,
}

impl RewardState {
    pub(super) fn clear(&mut self) {
        self.node = None;
        self.offers.clear();
        self.upgrades_claimed = 0;
    }

    pub(super) fn legacy_offers(&self) -> impl Iterator<Item = &RewardOffer> {
        self.offers
            .iter()
            .filter(|offer| matches!(offer.reward, Reward::Card(_) | Reward::Relic(_)))
    }

    pub(super) fn legacy_choice(&self) -> Option<usize> {
        self.legacy_offers().position(|offer| offer.claimed)
    }
}

impl Game {
    pub(super) fn generate_rewards(&mut self) -> Result<(), String> {
        self.nodes.reward.clear();
        self.nodes.reward.node = self.current_node;
        let fixed = self.current_node.and_then(|id| self.node_spec(id)).and_then(|spec| match spec {
            NodeSpec::Battle(spec) => spec.rewards.as_ref(),
            _ => None,
        });
        let rewards = match fixed {
            Some(rewards) => rewards.iter().map(|reward| reward.resolve(self)).collect::<Result<_, _>>()?,
            None => (self.definition.rewards.offers)(self),
        };
        for reward in rewards {
            self.nodes.reward.next_id += 1;
            self.nodes.reward.offers.push(RewardOffer {
                id: self.nodes.reward.next_id,
                reward,
                claimed: false,
            });
        }
        Ok(())
    }

    pub fn reward_offers_claimed(&self) -> usize {
        self.reward_offers().iter().filter(|offer| offer.claimed).count()
    }

    pub fn reward_offers(&self) -> &[RewardOffer] {
        &self.nodes.reward.offers
    }

    pub fn reward_upgrades_claimed(&self) -> usize {
        self.nodes.reward.upgrades_claimed
    }

    pub(super) fn reward_is_active(&self) -> bool {
        self.phase == RunPhase::Reward
            && self.current_node.is_some()
            && self.current_node == self.nodes.reward.node
    }

    pub(super) fn can_claim_offer(&self, offer: &RewardOffer) -> bool {
        !offer.is_claimed() && (self.is_debug_item_reward(offer)
            || (self.definition.rewards.can_claim)(self, offer))
    }

    pub(super) fn claim_legacy_reward(&mut self, index: usize, finish: bool) -> Result<(), String> {
        if !self.reward_is_active() {
            return Err("지금은 보상을 선택할 수 없습니다.".into());
        }
        let id = self
            .nodes.reward
            .legacy_offers()
            .nth(index)
            .ok_or("보상 선택이 잘못되었습니다.")?
            .id;
        self.claim_reward_offer(id, finish)
    }

    pub(super) fn claim_reward_offer(&mut self, id: RewardId, finish: bool) -> Result<(), String> {
        self.claim_reward_offer_with(id, finish, |game, offer| {
            if game.is_debug_item_reward(offer) {
                let Reward::Custom(reward) = &offer.reward else { unreachable!() };
                let item = reward.data["item"].as_str().ok_or("잘못된 디버거 보상입니다.")?;
                let quantity: u32 = serde_json::from_value(reward.data["quantity"].clone())
                    .map_err(|_| "잘못된 디버거 보상 수량입니다.")?;
                game.grant_item(item, quantity)?;
                game.log(format!("전투 보상 · {} {quantity}개 획득", reward.name));
                Ok(())
            } else {
                (game.definition.rewards.claim)(game, offer)
            }
        })
    }

    fn is_debug_item_reward(&self, offer: &RewardOffer) -> bool {
        self.expedition_debugger && matches!(&offer.reward, Reward::Custom(reward) if reward.kind == "item")
            && matches!(self.current_node.and_then(|id| self.node_spec(id)),
                Some(NodeSpec::Battle(BattleSpec { rewards: Some(_), .. })))
    }

    pub(crate) fn claim_reward_offer_with(
        &mut self,
        id: RewardId,
        finish: bool,
        claim: impl FnOnce(&mut Game, &RewardOffer) -> Result<(), String>,
    ) -> Result<(), String> {
        if !self.reward_is_active() || self.ppongtta_choice_pending() {
            return Err("지금은 보상을 선택할 수 없습니다.".into());
        }
        let index = self
            .reward_offers()
            .iter()
            .position(|offer| offer.id == id)
            .ok_or("보상 선택이 잘못되었습니다.")?;
        let offer = &self.reward_offers()[index];
        if !self.can_claim_offer(offer) {
            return Err("지금은 보상을 선택할 수 없습니다.".into());
        }
        let mut next = self.clone();
        next.battle.combat_events.clear();
        claim(&mut next, offer)?;
        next.nodes.reward.offers[index].claimed = true;
        if finish {
            next.finish_reward_stage()?;
        }
        *self = next;
        Ok(())
    }

    pub(super) fn claim_upgrade(&mut self, id: u32, target: PieceType) -> Result<(), String> {
        if !self.reward_is_active() || !(self.definition.rewards.can_claim_upgrade)(self) {
            return Err("지금은 기물 강화 보상을 받을 수 없습니다.".into());
        }
        let mut next = self.clone();
        next.battle.combat_events.clear();
        (self.definition.rewards.claim_upgrade)(&mut next, id, target)?;
        next.nodes.reward.upgrades_claimed += 1;
        *self = next;
        Ok(())
    }
    pub(crate) fn upgrade_piece(
        &mut self,
        id: u32,
        target: PieceType,
        source: &str,
    ) -> Result<(), String> {
        let mut roster = self.battle.outcome();
        let index = roster
            .iter()
            .position(|p| p.id == id && p.position.is_some())
            .ok_or("살아 있는 아군 기물을 선택하세요.")?;
        let previous_kind = roster[index].kind;
        let tree = self.definition.upgrades();
        let catalog = self.definition.piece_catalog();
        if !tree.has_permanent_path(previous_kind) || !tree.has_permanent_path(target)
        {
            return Err("이 부대에서 영구 강화할 수 없는 기물입니다.".into());
        }
        let upgrade = tree.permanent_from(previous_kind)
            .find(|edge| edge.to == target)
            .ok_or("이 기물에 정의된 강화 경로가 없습니다.")?;
        let missing: Vec<_> = upgrade.required_owned
            .iter()
            .filter(|&&kind| {
                !roster
                    .iter()
                    .any(|p| tree.owned_matches_kind(catalog, p, kind))
            })
            .map(|&kind| self.battle.piece_name(kind))
            .collect();
        if !missing.is_empty() {
            return Err(format!(
                "영구 로스터에 필요한 기물이 없습니다: {}",
                missing.join(", ")
            ));
        }
        let p = &mut roster[index];
        p.kind = upgrade.to;
        p.upgrades.push(upgrade.key.into());
        self.battle
            .replace_roster_at_rest(roster)
            .map_err(engine_error)?;
        if let Some(originals) = &mut self.battle.legacy_divinity {
            originals.remove(&id);
        }
        self.log(format!(
            "{source}: {} → {} 강화",
            self.battle.piece_name(previous_kind),
            self.battle.piece_name(target)
        ));
        Ok(())
    }
    pub(super) fn developer_set_upgrade(
        &mut self,
        id: u32,
        target: PieceType,
    ) -> Result<(), String> {
        let roster = self.battle.outcome();
        let piece = roster
            .iter()
            .find(|p| p.id == id)
            .ok_or("아군 기물을 선택하세요.")?;
        let previous_kind = piece.kind;
        let tree = self.definition.upgrades();
        let catalog = self.definition.piece_catalog();
        if !tree.has_permanent_path(previous_kind) || !tree.has_permanent_path(target)
        {
            return Err("이 부대에서 영구 강화할 수 없는 기물입니다.".into());
        }
        // Upgrade keys are shared by families. Resolve each recorded edge from
        // its destination, then search only this piece's actual family tree.
        let mut root = previous_kind;
        for key in piece.upgrades.iter().rev() {
            let edge = tree.recorded_edge(catalog, root, key)
                .ok_or("기물의 기존 강화 경로를 찾을 수 없습니다.")?;
            root = edge.from;
        }
        let mut queue = VecDeque::from([(root, Vec::new())]);
        let mut visited = HashSet::new();
        let path = loop {
            let Some((kind, path)) = queue.pop_front() else {
                return Err("이 기물에 정의된 강화 상태가 아닙니다.".into());
            };
            if kind == target {
                break path;
            }
            if !visited.insert(kind) {
                continue;
            }
            for upgrade in tree.permanent_from(kind) {
                let mut next = path.clone();
                next.push(upgrade.key.to_string());
                queue.push_back((upgrade.to, next));
            }
        };
        let board_matches = piece.position.is_none_or(|at| {
            self.battle
                .board
                .piece_at(at)
                .ok()
                .flatten()
                .is_some_and(|on_board| on_board.kind == target)
        });
        if previous_kind == target && piece.upgrades == path && board_matches {
            return Ok(());
        }
        self.battle
            .set_permanent_upgrade(id, target, path, self.phase == RunPhase::Combat)
            .map_err(engine_error)?;
        self.log(format!(
            "개발자 강화: {} → {}",
            self.battle.piece_name(previous_kind),
            self.battle.piece_name(target)
        ));
        Ok(())
    }
    pub(crate) fn add_card(&mut self, kind: CardKind) {
        if let Some(state) = &mut self.card_state {
            state.deck.push(Card { id: state.next_card_id, kind });
            state.next_card_id += 1;
        }
    }

    pub(super) fn card_pool(&self) -> &'static [CardKind] {
        self.definition.cards.as_ref().map_or(&[], |rules| {
            (rules.pool)(self.legacy_content, self.legacy_expansion_content)
        })
    }

    pub(super) fn relic_pool(&self) -> &'static [Relic] {
        (self.definition.rewards.relics)(self.legacy_expansion_content)
    }

    pub(super) fn ppongtta_choice_pending(&self) -> bool {
        self.ppongtta_piece.is_none()
            && relics_enable(&self.relics, RunRule::CarrySelectedMoveRights)
            && !matches!(self.phase, RunPhase::Victory | RunPhase::Defeat)
            && self
                .battle
                .player_pieces()
                .iter()
                .any(|p| p.position.is_some())
    }
    pub(super) fn choose_ppongtta_piece(&mut self, id: PieceId) -> Result<(), String> {
        if !self.ppongtta_choice_pending() {
            return Err("지금은 뽕따맛 아이스크림의 대상을 선택할 수 없습니다.".into());
        }
        let piece = self
            .battle
            .player_pieces()
            .iter()
            .find(|p| p.id == id && p.position.is_some())
            .ok_or("살아 있는 아군 기물을 선택하세요.")?;
        let name = self.battle.piece_name(piece.kind);
        self.ppongtta_piece = Some(id);
        if self.phase == RunPhase::Combat {
            self.battle.set_ppongtta_piece(id);
        }
        self.log(format!(
            "뽕따맛 아이스크림 · {name}의 행마권이 턴을 넘어 유지됩니다."
        ));
        Ok(())
    }
    pub(crate) fn grant_relic(&mut self, relic: Relic) {
        if self.relics.contains(&relic) {
            if let Some(&kind) = self.card_pool().first() {
                self.add_card(kind);
                self.log(format!(
                    "{}은 이미 보유 중입니다. 대신 부대 전용 카드 1장을 얻었습니다.",
                    relic.name()
                ));
            }
        } else {
            self.relics.push(relic);
            self.log(format!(
                "유물 획득: {} · {}",
                relic.name(),
                relic.description()
            ));
        }
    }
    pub(crate) fn card_rewards(&mut self, count: usize, minimum: Rarity, rarity_for_roll: fn(usize) -> Rarity) -> Vec<Reward> {
        let pool = self.card_pool();
        if pool.is_empty() {
            return vec![];
        }
        if self.legacy_content {
            (0..count)
                .map(|_| Reward::Card(self.roll_card_candidates(pool, minimum, rarity_for_roll)))
                .collect()
        } else {
            self.roll_unique_cards(pool, count, minimum, rarity_for_roll)
                .into_iter().map(Reward::Card).collect()
        }
    }

}

impl RewardOffer {
    pub fn is_claimed(&self) -> bool {
        self.claimed
    }
}

#[cfg(test)]
mod reward_tests;

#[cfg(test)]
mod upgrade_tests {
    use super::*;
    use content::pieces::*;

    #[test]
    fn normal_and_developer_upgrades_record_the_new_parent_and_reject_monsters() {
        let mut game = Game::new("avenger", 7).unwrap();
        game.battle.phase = Phase::Finished;
        let bishop = game
            .battle
            .outcome()
            .into_iter()
            .find(|p| p.kind == BISHOP)
            .unwrap()
            .id;
        game.upgrade_piece(bishop, RIFLEMAN, "테스트").unwrap();
        game.upgrade_piece(bishop, SNIPER, "테스트").unwrap();
        let owned = game
            .battle
            .outcome()
            .into_iter()
            .find(|p| p.id == bishop)
            .unwrap();
        assert_eq!(
            game.definition.upgrades().upgrade_lineage(game.definition.piece_catalog(), owned.kind, &owned.upgrades),
            vec![SNIPER, RIFLEMAN, BISHOP]
        );
        game.developer_set_upgrade(bishop, BISHOP).unwrap();
        game.developer_set_upgrade(bishop, MARKSMAN).unwrap();
        let owned = game
            .battle
            .outcome()
            .into_iter()
            .find(|p| p.id == bishop)
            .unwrap();
        assert_eq!(
            game.definition.upgrades().upgrade_lineage(game.definition.piece_catalog(), owned.kind, &owned.upgrades),
            vec![MARKSMAN, SNIPER, RIFLEMAN, BISHOP]
        );
        assert!(game.developer_set_upgrade(bishop, SCOUT).is_err());
        assert!(game.upgrade_piece(bishop, WAREHOUSE, "테스트").is_err());
    }
}
