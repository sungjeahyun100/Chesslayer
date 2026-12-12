//! The Avenger expedition and its card-driven rules.
pub(crate) mod content;
pub(crate) mod floors;
mod tech_tree;

use super::{CardRules, Finale, ModeDefinition, ModeInfo, RewardRules, RouteRules, ShopRules};
use crate::cards::CardTurnRule;
use crate::content::cards::avenger::Rarity;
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
        id: "avenger",
        name: "복수귀 부대",
        title: "카드로 지휘하는 복수",
        description: "행마권을 카드로 부여하고 같은 기물을 여러 번 움직입니다. 턴 종료 버튼으로 적에게 차례를 넘깁니다.",
        relic: Some(crate::content::Relic::SelfDefense),
        unlock_floor: 0,
    },
    starting_roster: Battle::standard_roster,
    encounters: content::encounters::ENCOUNTERS,
    campaign_encounter_visible: Some(content::encounters::is_campaign_encounter),
    setup_encounter: Some(0),
    archived_simulator_encounter: Some(content::encounters::archived_simulator_definition),
    deploy: Some(EncounterDefinition::deploy),
    tech_tree: tech_tree::TECH_TREE,
    rest_upgrades: true,
    combat_only_upgrades: tech_tree::TEMPORARY_UPGRADES,
    battle_rules: BattleRules {
        player_movement: PlayerMovement::MoveRights,
        ability_mana_cost: None,
        mana: Some(crate::ManaPolicy {
            initial: crate::content::BASE_MANA,
            turn_start: crate::ManaRecovery::Reset(crate::content::BASE_MANA),
        }),
    },
    configure_battle: Some(|game, encounter, rules_floor, options| {
        options.arbiter = game.mode == RunMode::Campaign
            && rules_floor == 2
            && !game.final_battle
            && encounter.has_start_rule(StartRule::Arbiter);
    }),
    on_battle_finished: None,
    starting_mode_state: None,
    snapshot_view: None,
    cards: Some(CardRules {
        starting_deck: content::STARTING_DECK,
        pool: content::cards::REWARD_POOL,
        turn: CardTurnRule::FreshFive,
    }),
    nodes: crate::game::NodeDefinitions::STANDARD,
    shop: ShopRules {
        offers: |game, _| game.card_shop_stock(3, 20),
        card_burn_cost: Some(|burned| burned.saturating_add(1).saturating_mul(100)),
        ..ShopRules::NONE
    },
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
        relics: content::RELIC_POOL,
        victory_gold: |game| {
            if game.is_ambush() {
                AMBUSH_GOLD
            } else if game.node_kind() == Some(NodeKind::Combat) {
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
        campaign: Some(floors::campaign),
        last_floor: |_| 3,
        endless: Some(floors::endless),
        endless_scaling: Some(Scaling::for_node),
        finale: Some(Finale {
            encounter: content::encounters::DICTATOR_BOSS,
            victory_message: "부족의 독재자를 쓰러뜨렸습니다. 원정을 완수했습니다.",
        }),
        event: Some(super::EventRules {
            kinds: || crate::game::EventKind::ALL.to_vec(),
            enter: Game::enter_avenger_event,
            choose: Game::resolve_event_choice,
        }),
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

pub(super) fn export_state(state: Option<serde_json::Value>) -> crate::save::ModeSave {
    crate::save::ModeSave::Avenger(state.into())
}

pub(super) fn restore_state(
    state: crate::save::ModeSave,
    ctx: &crate::save::RestoreContext,
) -> Result<Option<serde_json::Value>, crate::save::SaveError> {
    let crate::save::ModeSave::Avenger(state) = state else {
        return Err(ctx.invalid("mode state disagrees with the header's mode"));
    };
    Ok(state.into())
}
