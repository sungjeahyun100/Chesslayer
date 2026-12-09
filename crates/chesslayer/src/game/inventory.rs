use super::*;

/// Expedition item quantities keyed by IDs registered in the active mode.
#[derive(Clone, Debug, Default)]
pub struct Inventory {
    quantities: BTreeMap<&'static str, u32>,
}

impl Inventory {
    pub fn quantity(&self, id: &str) -> u32 {
        self.quantities.get(id).copied().unwrap_or(0)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum ItemTarget {
    None,
    Piece { id: PieceId },
    Cell { cell: usize },
}

pub struct ItemDefinition {
    pub id: &'static str,
    pub name: &'static str,
    pub description: &'static str,
    pub image: &'static str,
    pub phases: &'static [RunPhase],
    pub can_use: fn(&Game) -> bool,
    /// Enumerate legal targets in a deterministic order. Use ItemTarget::None for an untargeted item.
    pub targets: fn(&Game) -> Vec<ItemTarget>,
    /// Apply the effect through the engine. The command commits only if this and its aftermath succeed.
    pub consume: fn(&mut Game, ItemTarget) -> Result<(), String>,
}

#[derive(Debug, Serialize)]
pub struct InventoryItemView {
    pub id: &'static str,
    pub name: &'static str,
    pub description: &'static str,
    pub image: &'static str,
    pub quantity: u32,
    pub usable: bool,
    pub targets: Vec<ItemTarget>,
}

impl Game {
    pub fn inventory(&self) -> &Inventory {
        &self.inventory
    }

    pub fn item_definition(&self, id: &str) -> Option<&'static ItemDefinition> {
        self.definition.items().iter().find(|item| item.id == id)
    }

    /// Use from a recorded command's policy or effect so replay can reconstruct the grant.
    pub fn grant_item(&mut self, id: &str, quantity: u32) -> Result<(), String> {
        let item = self
            .item_definition(id)
            .ok_or("등록되지 않은 소모품입니다.")?;
        if quantity == 0 {
            return Err("소모품은 한 개 이상 지급해야 합니다.".into());
        }
        let total = self
            .inventory
            .quantity(item.id)
            .checked_add(quantity)
            .ok_or("소모품 수량이 숫자 범위를 초과했습니다.")?;
        self.inventory.quantities.insert(item.id, total);
        Ok(())
    }

    pub(super) fn set_item_quantity(&mut self, id: &str, quantity: u32) -> Result<(), String> {
        let item = self.item_definition(id).ok_or("등록되지 않은 소모품입니다.")?;
        if quantity == 0 {
            self.inventory.quantities.remove(item.id);
        } else {
            self.inventory.quantities.insert(item.id, quantity);
        }
        Ok(())
    }

    pub fn item_targets(&self, id: &str) -> Vec<ItemTarget> {
        let Some(item) = self.item_definition(id) else {
            return vec![];
        };
        self.available_item_targets(item)
    }

    pub(crate) fn consume_item(&mut self, id: &str, quantity: u32) -> Result<(), String> {
        let item = self.item_definition(id).ok_or("등록되지 않은 소모품입니다.")?;
        let remaining = self.inventory.quantity(id).checked_sub(quantity)
            .ok_or("보유한 소모품 수량이 부족합니다.")?;
        if remaining == 0 {
            self.inventory.quantities.remove(item.id);
        } else {
            self.inventory.quantities.insert(item.id, remaining);
        }
        Ok(())
    }

    fn available_item_targets(&self, item: &ItemDefinition) -> Vec<ItemTarget> {
        if self.inventory.quantity(item.id) == 0
            || !item.phases.contains(&self.phase)
            || self.ppongtta_choice_pending()
            || (self.phase == RunPhase::Combat
                && (self.battle.phase != Phase::Active
                    || self.require_player().is_err()
                    || self.battle.time_stop().is_some()))
            || !(item.can_use)(self)
        {
            return vec![];
        }
        let mut targets = (item.targets)(self);
        let fog = (self.phase == RunPhase::Combat)
            .then(|| self.battle.fog_of_war())
            .filter(|fog| fog.has_hidden_enemy());
        targets.retain(|target| match *target {
            ItemTarget::None => true,
            ItemTarget::Piece { id } => fog.as_ref().is_none_or(|fog| !fog.hides_piece(id)),
            ItemTarget::Cell { cell } => {
                battle_position(cell).is_some_and(|at| self.battle.board.contains(at))
                    && fog.as_ref().is_none_or(|fog| fog.sees_index(cell))
            }
        });
        targets
    }

    pub(super) fn inventory_view(&self) -> Vec<InventoryItemView> {
        self.inventory
            .quantities
            .iter()
            .map(|(&id, &quantity)| {
                let item = self
                    .item_definition(id)
                    .expect("owned item is registered in its mode");
                let targets = self.available_item_targets(item);
                InventoryItemView {
                    id,
                    name: item.name,
                    description: item.description,
                    image: item.image,
                    quantity,
                    usable: !targets.is_empty(),
                    targets,
                }
            })
            .collect()
    }

    pub(super) fn use_item(&mut self, id: &str, target: ItemTarget) -> Result<(), String> {
        let item = self
            .item_definition(id)
            .ok_or("등록되지 않은 소모품입니다.")?;
        if !self.available_item_targets(item).contains(&target) {
            return Err("지금은 해당 대상에 소모품을 사용할 수 없습니다.".into());
        }
        let mut next = self.clone();
        next.battle.combat_events.clear();
        (item.consume)(&mut next, target)?;
        next.consume_item(item.id, 1)?;
        next.log(format!("소모품 사용: {}", item.name));
        if self.phase == RunPhase::Combat {
            next.battle.finish_forced_turn().map_err(engine_error)?;
            next.finish_action(self.battle.turn)?;
        }
        *self = next;
        Ok(())
    }
}

#[cfg(test)]
pub(crate) const TEST_ITEM: ItemDefinition = ItemDefinition {
    id: "test_tonic",
    name: "테스트 물약",
    description: "아군 기물의 체력을 늘립니다.",
    image: "test_tonic",
    phases: &[RunPhase::Combat],
    can_use: |_| true,
    targets: |game| {
        game.battle
            .board
            .cells()
            .iter()
            .flatten()
            .map(|piece| ItemTarget::Piece { id: piece.id })
            .collect()
    },
    consume: |game, target| {
        let ItemTarget::Piece { id } = target else {
            return Err("기물 대상을 선택하세요.".into());
        };
        let (_, piece) = game.battle.piece_position(id).ok_or("기물이 없습니다.")?;
        let stats = game.battle.stats(id);
        let bonus = 2 + game.rng.index(3) as i32;
        game.battle
            .execute_effect(EffectCommand::SetHealth {
                target: id,
                health: stats.health + bonus,
                max_health: stats.max_health + bonus,
            })
            .map_err(engine_error)?;
        if piece.owner != PLAYER {
            return Err("실패 시 상태 복원을 검증하는 테스트 대상입니다.".into());
        }
        Ok(())
    },
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inventory_rewards_and_use_replay_without_recording_failed_attempts() {
        let new_game = || Game::new_run("inventory_test", 17, 1, Progress::default()).unwrap();
        let mut game = new_game();
        let mut history = vec![];
        let mut execute = |game: &mut Game, command| {
            let recorded = game.dispatch_for_history(command)?;
            history.push(recorded);
            Ok::<_, String>(())
        };
        let id = TEST_ITEM.id;
        let use_item = |target| Command::UseItem {
            id: id.into(),
            target,
        };
        assert!(game.inventory_view().is_empty());
        assert!(game.snapshot().capabilities.has_inventory);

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
        assert_eq!(game.phase, RunPhase::Reward);
        let reward = game.snapshot();
        assert!(!reward.capabilities.can_end_turn);
        assert_eq!(reward.reward_continuation, Some(RewardContinuation::Map));
        let offers = reward.reward_offers;
        assert_eq!(offers.len(), 2);
        execute(&mut game, Command::ClaimRewardOffer { id: offers[0].id }).unwrap();
        execute(&mut game, Command::ClaimRewardOffer { id: offers[1].id }).unwrap();
        assert_eq!(game.inventory().quantity(id), 3);
        assert!(!game.inventory_view()[0].usable);
        let ally = ItemTarget::Piece {
            id: game.battle.king_id,
        };
        assert!(execute(&mut game, use_item(ally)).is_err());

        execute(&mut game, Command::ContinueReward).unwrap();
        execute(&mut game, Command::SelectNode { id: 1 }).unwrap();
        let enemy = ItemTarget::Piece {
            id: game.battle.royal_id,
        };
        let inventory = game.inventory_view();
        assert!(inventory[0].usable);
        assert_eq!(inventory[0].id, id);
        assert_eq!(inventory[0].image, TEST_ITEM.image);
        assert_eq!(inventory[0].targets, [enemy, ally]);

        let unchanged = serde_json::to_value(game.snapshot()).unwrap();
        let mut rng_before = game.rng.clone();
        assert!(execute(&mut game, use_item(ItemTarget::None)).is_err());
        assert!(execute(&mut game, use_item(enemy)).is_err());
        assert_eq!(serde_json::to_value(game.snapshot()).unwrap(), unchanged);
        assert_eq!(
            game.rng.clone().index(usize::MAX),
            rng_before.index(usize::MAX)
        );

        let ally_health = game.battle.stats(game.battle.king_id).health;
        execute(&mut game, use_item(ally)).unwrap();
        assert!(game.battle.stats(game.battle.king_id).health > ally_health);
        assert_eq!(game.inventory().quantity(id), 2);

        execute(&mut game, Command::EndTurn).unwrap();
        assert!(!game.inventory_view()[0].usable);
        assert!(execute(&mut game, use_item(ally)).is_err());
        assert_eq!(game.inventory().quantity(id), 2);

        let encoded = serde_json::to_string(&history).unwrap();
        let mut restored = new_game();
        for command in serde_json::from_str::<Vec<Command>>(&encoded).unwrap() {
            restored.replay_command(command).unwrap();
        }
        assert_eq!(restored.inventory().quantity(id), 2);
        assert_eq!(
            serde_json::to_value(restored.snapshot()).unwrap(),
            serde_json::to_value(game.snapshot()).unwrap(),
        );
        assert_eq!(game.rng.index(usize::MAX), restored.rng.index(usize::MAX));
    }
}
