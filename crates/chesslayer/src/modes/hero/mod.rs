//! The hero expedition's stone progression and captured-piece rewards.
mod growth;
mod rewards;
mod tech_tree;
#[cfg(test)]
mod tests;

use super::{avenger, ModeDefinition, ModeInfo, RouteRules, ShopRules};
use crate::game::{Game, RewardId, RunPhase};
use crate::{Battle, BattleRules, PieceId, PieceType, PlayerMovement};
use growth::EvolutionStoneKind;
use serde::Deserialize;
use serde_json::{json, Value};

const ID: &str = "hero";

pub(crate) static DEFINITION: ModeDefinition = ModeDefinition {
    character: ModeInfo {
        id: ID,
        name: "영웅 부대",
        title: "진화석으로 키우는 기물",
        description: "전투에서 얻은 진화석으로 기물을 강화하고 포획한 적을 부대에 영입합니다.",
        relic: None,
        unlock_floor: 0,
    },
    starting_roster: Battle::standard_roster,
    encounters: avenger::DEFINITION.encounters,
    campaign_encounter_visible: avenger::DEFINITION.campaign_encounter_visible,
    legacy_setup_encounter: None,
    archived_simulator_encounter: None,
    deploy: avenger::DEFINITION.deploy,
    tech_tree: tech_tree::TECH_TREE,
    rest_upgrades: false,
    combat_only_upgrades: &[],
    battle_rules: BattleRules {
        player_movement: PlayerMovement::ActionBudget,
        mana: None,
        ability_mana_cost: None,
    },
    configure_battle: None,
    on_battle_finished: None,
    starting_mode_state: None,
    cards: None,
    shop: ShopRules::NONE,
    items: growth::ITEMS,
    ammo_capacity: avenger::DEFINITION.ammo_capacity,
    rewards: rewards::RULES,
    route: RouteRules {
        campaign: None,
        last_floor: |_| 3,
        endless: None,
        endless_scaling: None,
        finale: None,
        event: None,
    },
    dispatch: Some(dispatch),
};

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
enum HeroCommand {
    Evolve {
        piece_id: PieceId,
        target: PieceType,
        stone: EvolutionStoneKind,
        count: u32,
    },
    Recruit {
        offer_id: RewardId,
        cell: usize,
        replace_id: Option<PieceId>,
    },
}

fn dispatch(game: &mut Game, command: Value) -> Result<(), String> {
    // Game::dispatch runs the mode handler on a clone and commits successful commands.
    match serde_json::from_value(command).map_err(|err| err.to_string())? {
        HeroCommand::Evolve {
            piece_id,
            target,
            stone,
            count,
        } => growth::evolve(game, piece_id, target, stone, count),
        HeroCommand::Recruit {
            offer_id,
            cell,
            replace_id,
        } => rewards::recruit(game, offer_id, cell, replace_id),
    }
}

pub(crate) fn growth_view(game: &Game) -> Option<Value> {
    if game.mode_id() != ID {
        return None;
    }
    match game.phase {
        RunPhase::Map => Some(growth::view(game)),
        RunPhase::Reward => Some(json!({ "recruit_placements": rewards::placements(game) })),
        _ => None,
    }
}
