//! Post-battle rewards: gold, evolution stones, and captured-piece recruitment.
use super::economy::{
    EXTRACTION, IMPERFECT_EVOLUTION, IMPERFECT_EXTRACTION, PERFECT_EVOLUTION, PHILOSOPHERS,
};
use super::roster::{place_recruit, recruit_placements};
use super::*;
use crate::content::upgrades;

struct BattleDropRule {
    guaranteed_item: &'static str,
    bonus_item: &'static str,
    bonus_chance_percent: usize,
}

impl BattleDropRule {
    fn for_kind(kind: NodeKind) -> Option<Self> {
        let (guaranteed_item, bonus_item, bonus_chance_percent) = match kind {
            NodeKind::Combat => (IMPERFECT_EVOLUTION, IMPERFECT_EXTRACTION, 30),
            NodeKind::Elite => (PHILOSOPHERS, IMPERFECT_EXTRACTION, 50),
            NodeKind::Boss => (PERFECT_EVOLUTION, EXTRACTION, 30),
            _ => return None,
        };
        Some(Self {
            guaranteed_item,
            bonus_item,
            bonus_chance_percent,
        })
    }
}

#[derive(Clone, Default)]
pub(crate) struct RewardState {
    pub(super) node: Option<usize>,
    offers: Vec<RewardOffer>,
    next_id: RewardId,
    pub(super) recruit_claimed: bool,
}

impl RewardState {
    pub(super) fn clear(&mut self) {
        self.node = None;
        self.offers.clear();
        self.recruit_claimed = false;
    }
}

pub(crate) fn pick_relic_from_pool(
    pool: &[Relic],
    owned: &[Relic],
    rng: &mut Rng,
) -> Option<Relic> {
    if pool.is_empty() {
        return None;
    }
    let unowned: Vec<Relic> = pool
        .iter()
        .copied()
        .filter(|relic| !owned.contains(relic))
        .collect();
    let choices = if unowned.is_empty() {
        pool
    } else {
        unowned.as_slice()
    };
    Some(choices[rng.index(choices.len())])
}

fn item_reward(game: &Game, id: &'static str, quantity: u32) -> Reward {
    let item = game
        .item_definition(id)
        .expect("registered expedition reward item");
    Reward::Item {
        id: item.id,
        name: item.name,
        description: item.description,
        image: item.image,
        quantity,
    }
}

impl Game {
    pub(super) fn victory_gold(&self) -> u32 {
        self.node_kind()
            .map_or(0, |kind| economy::get_battle_gold(kind, self.economy_tier()))
    }

    pub(super) fn generate_rewards(&mut self) -> Result<(), String> {
        self.nodes.reward.clear();
        self.nodes.reward.node = self.current_node;
        let fixed = self.current_node.and_then(|id| self.node_spec(id)).and_then(|spec| match spec {
            NodeSpec::Battle(spec) => spec.rewards.as_ref(),
            _ => None,
        });
        let rewards = match fixed {
            Some(rewards) => rewards.iter().map(|reward| reward.resolve(self)).collect::<Result<_, _>>()?,
            None => self.roll_battle_rewards(),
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

    fn roll_battle_rewards(&mut self) -> Vec<Reward> {
        let Some(drop) = self
            .node_kind()
            .and_then(BattleDropRule::for_kind)
        else {
            return vec![];
        };
        let mut offers = vec![item_reward(self, drop.guaranteed_item, 1)];
        if let Some(mut relic) = self.current_node
            .map(|id| &self.map.nodes[id])
            .filter(|node| node.kind == NodeKind::Elite)
            .and_then(|node| node.relic)
        {
            if self.relics.contains(&relic) {
                let pool = content::relics::EXPEDITION_RELICS;
                if pool.iter().any(|candidate| !self.relics.contains(candidate)) {
                    relic = pick_relic_from_pool(pool, &self.relics, &mut self.rng).unwrap_or(relic);
                }
            }
            offers.push(Reward::Relic(relic));
        }
        if drop.bonus_chance_percent > 0 && self.rng.index(100) < drop.bonus_chance_percent {
            offers.push(item_reward(self, drop.bonus_item, 1));
        }
        let mut seen = BTreeSet::new();
        for record in self.capture_records() {
            if record.victim_owner != ENEMY
                || record.captor_owner != Some(PLAYER)
                || !seen.insert(record.victim_id)
            {
                continue;
            }
            if self.battle.piece_definition(record.victim_kind).is_some() {
                offers.push(Reward::Recruit {
                    kind: record.victim_kind,
                });
            }
        }
        offers
    }

    pub fn reward_offers_claimed(&self) -> usize {
        self.reward_offers().iter().filter(|offer| offer.claimed).count()
    }

    pub fn reward_offers(&self) -> &[RewardOffer] {
        &self.nodes.reward.offers
    }

    pub(crate) fn reward_recruit_claimed(&self) -> bool {
        self.nodes.reward.recruit_claimed
    }

    pub(super) fn reward_is_active(&self) -> bool {
        self.phase == RunPhase::Reward
            && self.current_node.is_some()
            && self.current_node == self.nodes.reward.node
    }

    pub(super) fn can_claim_offer(&self, offer: &RewardOffer) -> bool {
        if offer.is_claimed() {
            return false;
        }
        match offer.reward {
            Reward::Item { .. } | Reward::Relic(_) => true,
            Reward::Recruit { .. } => {
                !self.nodes.reward.recruit_claimed && !recruit_placements(self).is_empty()
            }
        }
    }

    pub(super) fn claim_reward_offer(&mut self, id: RewardId) -> Result<(), String> {
        self.claim_reward_offer_with(id, |game, offer| match offer.reward {
            Reward::Item { id, name, quantity, .. } => {
                game.grant_item(id, quantity)?;
                game.log(format!("전투 보상 · {name} {quantity}개 획득"));
                Ok(())
            }
            Reward::Relic(relic) => {
                game.grant_relic(relic);
                Ok(())
            }
            Reward::Recruit { .. } => Err("영입 기물을 배치할 칸을 선택하세요.".into()),
        })
    }

    pub(super) fn recruit_reward_offer(
        &mut self,
        offer_id: RewardId,
        cell: usize,
        replace_id: Option<PieceId>,
    ) -> Result<(), String> {
        self.claim_reward_offer_with(offer_id, |game, offer| {
            let Reward::Recruit { kind } = offer.reward else {
                return Err("영입 보상이 아닙니다.".into());
            };
            place_recruit(game, kind, cell, replace_id, RecruitmentSource::BattleCapture)?;
            game.nodes.reward.recruit_claimed = true;
            let name = game.battle.piece_name(kind);
            game.log(format!("포획 영입 · {name}"));
            Ok(())
        })
    }

    pub(crate) fn claim_reward_offer_with(
        &mut self,
        id: RewardId,
        claim: impl FnOnce(&mut Game, &RewardOffer) -> Result<(), String>,
    ) -> Result<(), String> {
        if !self.reward_is_active() {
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
        let tree = upgrades::upgrade_tree();
        let catalog = pieces::registry();
        if !tree.has_permanent_path(previous_kind) || !tree.has_permanent_path(target) {
            return Err("영구 강화할 수 없는 기물입니다.".into());
        }
        let upgrade = tree
            .permanent_from(previous_kind)
            .find(|edge| edge.to == target)
            .ok_or("이 기물에 정의된 강화 경로가 없습니다.")?;
        let missing: Vec<_> = upgrade
            .required_owned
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
        let count = self.evolution_discoveries.entry(crate::save::piece_key(target)).or_default();
        *count = count.saturating_add(1);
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
        let tree = upgrades::upgrade_tree();
        let catalog = pieces::registry();
        if !tree.has_permanent_path(previous_kind) || !tree.has_permanent_path(target) {
            return Err("영구 강화할 수 없는 기물입니다.".into());
        }
        // Upgrade keys are shared by families. Resolve each recorded edge from
        // its destination, then search only this piece's actual family tree.
        let mut root = previous_kind;
        for key in piece.upgrades.iter().rev() {
            let edge = tree
                .recorded_edge(catalog, root, key)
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

    pub(crate) fn grant_relic(&mut self, relic: Relic) {
        if self.relics.contains(&relic) {
            self.gold = self.gold.saturating_add(50);
            self.log(format!(
                "{}은 이미 보유 중입니다. 대신 금화 50을 얻었습니다.",
                relic.name()
            ));
        } else {
            self.relics.push(relic);
            self.log(format!(
                "유물 획득: {} · {}",
                relic.name(),
                relic.description()
            ));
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
        let mut game = Game::new(7).unwrap();
        game.battle.phase = Phase::Finished;
        let queen = game
            .battle
            .outcome()
            .into_iter()
            .find(|p| p.kind == QUEEN)
            .unwrap()
            .id;
        game.upgrade_piece(queen, AMAZON, "테스트").unwrap();
        game.upgrade_piece(queen, TEMPEST_QUEEN, "테스트").unwrap();
        game.upgrade_piece(queen, TYPHOON_QUEEN, "테스트").unwrap();
        let owned = game
            .battle
            .outcome()
            .into_iter()
            .find(|p| p.id == queen)
            .unwrap();
        assert_eq!(
            upgrades::upgrade_tree().upgrade_lineage(
                pieces::registry(),
                owned.kind,
                &owned.upgrades
            ),
            vec![TYPHOON_QUEEN, TEMPEST_QUEEN, AMAZON, QUEEN]
        );
        assert!(game.upgrade_piece(queen, KILLER_QUEEN, "테스트").is_err());
        assert!(game.developer_set_upgrade(queen, NOVA_PHOENIX).is_err());
        assert_eq!(
            game.battle
                .outcome()
                .into_iter()
                .find(|p| p.id == queen)
                .unwrap()
                .kind,
            TYPHOON_QUEEN
        );

        game.developer_set_upgrade(queen, QUEEN).unwrap();
        let reset = game
            .battle
            .outcome()
            .into_iter()
            .find(|p| p.id == queen)
            .unwrap();
        assert_eq!(reset.kind, QUEEN);
        assert!(reset.upgrades.is_empty());

        game.upgrade_piece(queen, AMAZON, "테스트").unwrap();
        game.upgrade_piece(queen, BOUNCING_QUEEN, "테스트").unwrap();
        game.upgrade_piece(queen, CULT_LEADER, "테스트").unwrap();
        let upgraded = game
            .battle
            .outcome()
            .into_iter()
            .find(|p| p.id == queen)
            .unwrap();
        assert_eq!(
            upgrades::upgrade_tree().upgrade_lineage(
                pieces::registry(),
                upgraded.kind,
                &upgraded.upgrades
            ),
            vec![CULT_LEADER, BOUNCING_QUEEN, AMAZON, QUEEN]
        );

        game.developer_set_upgrade(queen, KILLER_QUEEN).unwrap();
        let switched = game
            .battle
            .outcome()
            .into_iter()
            .find(|p| p.id == queen)
            .unwrap();
        assert_eq!(switched.kind, KILLER_QUEEN);
        assert_eq!(
            switched.upgrades,
            ["masked_lady", "red_lady", "banquet_lady", "killer_queen"]
        );
    }
}

pub(crate) mod state;
