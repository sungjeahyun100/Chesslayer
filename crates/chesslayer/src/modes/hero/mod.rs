//! The hero expedition's stone progression and captured-piece rewards.
pub(crate) mod events;
mod growth;
pub(crate) mod rest;
pub(crate) mod rewards;
mod services;
mod shop;
mod tech_tree;
#[cfg(test)]
mod tests;

pub(crate) use rest::HeroRestState;
pub use rewards::RecruitPlacement;

use super::{avenger, ModeDefinition, ModeInfo, RouteRules};
use crate::content::pieces::{KING, QUEEN};
use crate::game::{Game, RewardId, RunPhase};
use crate::{
    class_mana_cost, Battle, BattleRules, ManaPolicy, ManaRecovery, Piece, PieceId, PieceType,
    PlayerMovement, PlayerPiece, Position,
};
use growth::EvolutionStoneKind;
use serde::Deserialize;
use serde_json::{json, Value};

const ID: &str = "hero";
const TURN_MANA: u32 = 4;

const HERO_NODES: crate::game::NodeDefinitions = crate::game::NodeDefinitions {
    rest: &rest::HeroRestNode,
    ..crate::game::NodeDefinitions::STANDARD
};

pub(crate) static DEFINITION: ModeDefinition = ModeDefinition {
    character: ModeInfo {
        id: ID,
        name: "영웅 부대",
        title: "두 기물에서 시작하는 부대",
        description: "퀸과 킹으로 원정을 시작합니다. 매 턴 마나를 써서 행마하고, 포획한 적을 영입해 진화석으로 강화합니다.",
        relic: None,
        unlock_floor: 0,
    },
    starting_roster,
    encounters: avenger::DEFINITION.encounters,
    campaign_encounter_visible: avenger::DEFINITION.campaign_encounter_visible,
    setup_encounter: None,
    archived_simulator_encounter: None,
    deploy: avenger::DEFINITION.deploy,
    tech_tree: tech_tree::TECH_TREE,
    rest_upgrades: false,
    combat_only_upgrades: &[],
    battle_rules: BattleRules {
        player_movement: PlayerMovement::Mana(move_mana_cost),
        mana: Some(ManaPolicy {
            initial: TURN_MANA,
            turn_start: ManaRecovery::Reset(TURN_MANA),
        }),
        ability_mana_cost: None,
    },
    configure_battle: avenger::DEFINITION.configure_battle,
    on_battle_finished: None,
    starting_mode_state: None,
    snapshot_view: Some(snapshot_view),
    cards: None,
    nodes: HERO_NODES,
    shop: shop::RULES,
    items: growth::ITEMS,
    ammo_capacity: avenger::DEFINITION.ammo_capacity,
    rewards: rewards::RULES,
    route: RouteRules {
        campaign: None,
        last_floor: |_| 3,
        endless: None,
        endless_scaling: None,
        finale: None,
        event: Some(events::RULES),
    },
    dispatch: Some(dispatch),
};

fn move_mana_cost(battle: &Battle, piece: Piece) -> u32 {
    if piece.kind == QUEEN {
        2
    } else {
        class_mana_cost(battle, piece)
    }
}

fn starting_roster() -> Vec<PlayerPiece> {
    [(4, QUEEN, 3, false), (5, KING, 4, true)]
        .into_iter()
        .map(|(id, kind, file, royal)| {
            let origin = Position::new(file, 7);
            PlayerPiece {
                id,
                kind,
                origin,
                position: Some(origin),
                moved: false,
                upgrades: vec![],
                persistent: [("royal".into(), i32::from(royal))].into(),
            }
        })
        .collect()
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
enum HeroCommand {
    Event {
        instance_id: u32,
        revision: u32,
        action: events::Action,
    },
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
    RestRecruit {
        offer_index: usize,
        cell: usize,
        replace_id: Option<PieceId>,
    },
    RestSkipRecruit,
    RestClearSlot {
        piece_id: PieceId,
    },
}

fn dispatch(game: &mut Game, command: Value) -> Result<(), String> {
    // Game::dispatch runs the mode handler on a clone and commits successful commands.
    match serde_json::from_value(command).map_err(|err| err.to_string())? {
        HeroCommand::Event { instance_id, revision, action } => events::dispatch(game, instance_id, revision, action),
        HeroCommand::Evolve {
            piece_id,
            target,
            stone,
            count,
        } => {
            if game.phase == RunPhase::Event {
                return Err("현재 이벤트의 방문 정보가 필요합니다.".into());
            }
            growth::evolve(game, piece_id, target, stone, count)
        }
        HeroCommand::Recruit {
            offer_id,
            cell,
            replace_id,
        } => rewards::recruit(game, offer_id, cell, replace_id),
        HeroCommand::RestRecruit {
            offer_index,
            cell,
            replace_id,
        } => rest::recruit_starter(game, offer_index, cell, replace_id),
        HeroCommand::RestSkipRecruit => rest::skip_recruit(game),
        HeroCommand::RestClearSlot { piece_id } => rest::clear_dead_slot(game, piece_id),
    }
}

fn snapshot_view(game: &Game) -> Option<Value> {
    match game.phase {
        RunPhase::Event if events::can_enhance(game) => Some(growth::view(game)),
        RunPhase::Rest => Some(rest::view(game)),
        RunPhase::Reward => Some(json!({ "recruit_placements": rewards::placements(game) })),
        _ => None,
    }
}

pub(super) fn export_state(state: Option<serde_json::Value>) -> crate::save::ModeSave {
    crate::save::ModeSave::Hero(state.into())
}

pub(super) fn restore_state(
    state: crate::save::ModeSave,
    ctx: &crate::save::RestoreContext,
) -> Result<Option<serde_json::Value>, crate::save::SaveError> {
    let crate::save::ModeSave::Hero(state) = state else {
        return Err(ctx.invalid("mode state disagrees with the header's mode"));
    };
    Ok(state.into())
}
