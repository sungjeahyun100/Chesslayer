//! The existing card-driven expedition and its historical replay rules.
pub(crate) mod content;
pub(crate) mod floors;

use super::{CardRules, Finale, ModeDefinition, ModeInfo, RewardRules, RouteRules};
use crate::cards::CardTurnRule;
use crate::content::cards::avenger::{Rarity, LEGACY_REWARD_POOL, REWARD_POOL};
use crate::content::encounters::{EncounterDefinition, StartRule};
use crate::content::endless::Scaling;
use crate::content::pieces::WAREHOUSE;
use crate::game::{CardUpgradeChoice, Command, Game, Reward, RunMode};
use crate::map::NodeKind;
use crate::{Battle, BattleRules, PlayerMovement};
use serde::Deserialize;

pub(crate) const AMBUSH_GOLD: u32 = 45;
pub(crate) const AMBUSH_CARD_RARITY: Rarity = Rarity::Epic;
pub(crate) const AMBUSH_CARD_OFFERS: usize = 3;

pub(crate) static DEFINITION: ModeDefinition = ModeDefinition {
    character: ModeInfo {
        id: content::CHARACTER.id,
        name: content::CHARACTER.name,
        title: content::CHARACTER.title,
        description: content::CHARACTER.description,
        relic: Some(content::CHARACTER.relic),
        unlock_floor: content::CHARACTER.unlock_floor,
    },
    starting_roster: Battle::standard_roster,
    encounters: &content::encounters::ENCOUNTERS,
    // Earlier histories start from this staging board.
    legacy_setup_encounter: Some(0),
    simulator_encounter: content::encounters::simulator_definition,
    deploy: Some(EncounterDefinition::deploy),
    pieces: || &content::pieces::CATALOG,
    battle_rules: BattleRules {
        player_movement: PlayerMovement::MoveRights,
        mana: Some(crate::ManaPolicy {
            initial: crate::content::BASE_MANA,
            turn_start: crate::ManaRecovery::Reset(crate::content::BASE_MANA),
        }),
    },
    configure_battle: Some(|game, encounter, options| {
        options.arbiter = game.mode == RunMode::Campaign
            && game.floor == 2
            && !game.final_battle
            && encounter.has_start_rule(StartRule::Arbiter);
    }),
    on_battle_finished: None,
    cards: Some(CardRules {
        starting_deck: content::STARTING_DECK,
        pool: |legacy_content, legacy_expansion| {
            if legacy_content {
                &LEGACY_REWARD_POOL[..LEGACY_REWARD_POOL.len() - 2]
            } else if legacy_expansion {
                LEGACY_REWARD_POOL
            } else {
                REWARD_POOL
            }
        },
        turn: CardTurnRule::FreshFive,
    }),
    items: &[],
    ammo_capacity: Some(|battle| {
        10 + battle
            .player_pieces()
            .iter()
            .filter(|p| p.kind == WAREHOUSE && p.position.is_some())
            .count() as u32
            * 200
    }),
    rewards: RewardRules {
        relics: |legacy| {
            if legacy {
                content::LEGACY_RELIC_POOL
            } else {
                content::RELIC_POOL
            }
        },
        victory_gold: |kind, ambush| {
            if ambush {
                AMBUSH_GOLD
            } else if kind == Some(NodeKind::Combat) {
                15
            } else {
                30
            }
        },
        offers: |game| {
            let minimum = if game.is_ambush() {
                AMBUSH_CARD_RARITY
            } else if game.node_kind() == Some(NodeKind::Boss) {
                Rarity::Legendary
            } else if game.mode == RunMode::Endless && game.floor >= 5 {
                Rarity::Rare
            } else {
                Rarity::Common
            };
            let offers = if game.is_ambush() {
                AMBUSH_CARD_OFFERS
            } else {
                3
            };
            game.card_rewards(offers, minimum, |roll| match roll {
                0..=53 => Rarity::Common,
                54..=83 => Rarity::Rare,
                84..=98 => Rarity::Epic,
                _ => Rarity::Legendary,
            })
        },
        can_claim: |game, offer| {
            game.reward_offers_claimed() == 0
                && matches!(offer.reward, Reward::Card(_) | Reward::Relic(_))
        },
        claim: |game, offer| {
            match offer.reward {
                Reward::Card(kind) => {
                    game.add_card(kind);
                    game.log(format!(
                        "보상: {}을 덱에 추가했습니다.",
                        kind.definition().name
                    ));
                }
                Reward::Relic(relic) => game.grant_relic(relic),
                Reward::Custom(_) => return Err("복수귀 보상이 아닙니다.".into()),
            }
            Ok(())
        },
        can_claim_upgrade: |game| {
            game.reward_upgrades_claimed() == 0
                && matches!(game.node_kind(), Some(NodeKind::Elite | NodeKind::Boss))
        },
        claim_upgrade: |game, id, target| game.upgrade_piece(id, target, "보상"),
        can_continue: |_| true,
    },
    route: RouteRules {
        campaign: floors::campaign,
        last_floor: floors::last_floor,
        endless: Some(floors::endless),
        endless_scaling: Some(Scaling::for_node),
        finale: Some(Finale {
            encounter: content::encounters::DICTATOR_BOSS,
            victory_message: "부족의 독재자를 쓰러뜨렸습니다. 원정을 완수했습니다.",
        }),
        event: Some(Game::enter_random_event),
    },
    dispatch: Some(dispatch),
};

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
enum AvengerCommand {
    PlayCard {
        id: u32,
        target: Option<u32>,
    },
    PlayNamedCard {
        id: u32,
        target: u32,
        name: String,
    },
    PlayCardSelection {
        id: u32,
        #[serde(default)]
        targets: Vec<u32>,
        #[serde(default)]
        upgrades: Vec<CardUpgradeChoice>,
    },
}

fn dispatch(game: &mut Game, command: serde_json::Value) -> Result<(), String> {
    let command = serde_json::from_value(command).map_err(|err| err.to_string())?;
    game.dispatch_command(match command {
        AvengerCommand::PlayCard { id, target } => Command::PlayCard { id, target },
        AvengerCommand::PlayNamedCard { id, target, name } => {
            Command::PlayNamedCard { id, target, name }
        }
        AvengerCommand::PlayCardSelection {
            id,
            targets,
            upgrades,
        } => Command::PlayCardSelection {
            id,
            targets,
            upgrades,
        },
    })
}
