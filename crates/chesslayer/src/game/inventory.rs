use super::*;

/// Expedition item quantities keyed by IDs registered for expeditions.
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
        super::growth::ITEMS.iter().find(|item| item.id == id)
    }

    /// Grant an item from a rule or effect.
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
            || (self.phase == RunPhase::Combat
                && (self.battle.phase != Phase::Active
                    || self.require_player().is_err()
                    || self.battle.is_time_stopped(PLAYER)))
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
                    .expect("owned item is registered");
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

    pub(crate) fn use_item(&mut self, id: &str, target: ItemTarget) -> Result<(), String> {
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
mod tests {
    use super::*;
    use crate::game::economy::{IMPERFECT_EVOLUTION, PERFECT_EVOLUTION, PHILOSOPHERS};

    #[test]
    fn items_can_convert_philosophers_stone_only_with_four_imperfect_stones() {
        let mut game = Game::new(11).unwrap();
        game.phase = RunPhase::Rest;
        game.battle.phase = Phase::Finished;
        game.grant_item(PHILOSOPHERS, 1).unwrap();
        game.grant_item(IMPERFECT_EVOLUTION, 3).unwrap();
        assert!(game.item_targets(PHILOSOPHERS).is_empty());

        game.grant_item(IMPERFECT_EVOLUTION, 1).unwrap();
        assert_eq!(game.item_targets(PHILOSOPHERS), vec![ItemTarget::None]);
        game.dispatch(Command::UseItem {
            id: PHILOSOPHERS.into(),
            target: ItemTarget::None,
        })
        .unwrap();
        assert_eq!(game.inventory().quantity(PHILOSOPHERS), 0);
        assert_eq!(game.inventory().quantity(IMPERFECT_EVOLUTION), 0);
        assert_eq!(game.inventory().quantity(PERFECT_EVOLUTION), 1);
    }
}

pub(crate) mod state;
