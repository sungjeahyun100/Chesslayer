use super::*;
use crate::content::encounters::{EncounterTier, Placement, RoyalSelection};
use crate::content::pieces::{king, PieceDefinition};
use crate::game::{Command, Progress, RunMode, RunPhase};
use crate::PlayerMovement;
use std::sync::LazyLock;

static PIECES: &[PieceDefinition] = &[PieceDefinition {
    description: "테스트 모드의 킹",
    ..king::DEFINITION
}];
static CATALOG: LazyLock<PieceCatalog> = LazyLock::new(|| PieceCatalog::new(PIECES, &[]));
const NORMAL: EncounterDefinition = EncounterDefinition {
    index: 1,
    id: "test-king",
    name: "테스트 모드의 결전",
    description: "테스트 모드의 조우",
    floor: 1,
    tier: EncounterTier::Normal,
    placements: &[Placement::new(king::KING, 4, 6)],
    royal_id: 100,
    additional_royal_ids: &[],
    royal_selection: RoyalSelection::Fixed,
    start_rules: &[],
};

static ENCOUNTERS: &[EncounterDefinition] = &[
    EncounterDefinition {
        index: 0,
        id: "test-overlapping-king",
        placements: &[Placement::new(king::KING, 4, 7)],
        ..NORMAL
    },
    NORMAL,
];

pub(super) static INVENTORY: ModeDefinition = ModeDefinition {
    character: ModeInfo {
        id: "inventory_test",
        ..CARDLESS.character
    },
    starting_roster: CARDLESS.starting_roster,
    encounters: ENCOUNTERS,
    legacy_setup_encounter: None,
    simulator_encounter: CARDLESS.simulator_encounter,
    deploy: None,
    pieces: CARDLESS.pieces,
    battle_rules: CARDLESS.battle_rules,
    configure_battle: None,
    on_battle_finished: None,
    cards: None,
    items: &[crate::game::TEST_ITEM],
    ammo_capacity: None,
    rewards: RewardRules {
        offers: |_| {
            let item = &crate::game::TEST_ITEM;
            [1, 2]
                .into_iter()
                .map(|quantity| {
                    Reward::Custom(crate::game::CustomReward {
                        kind: "item",
                        name: item.name,
                        description: item.description,
                        image: Some(item.image),
                        data: serde_json::json!({ "item": item.id, "quantity": quantity }),
                    })
                })
                .collect()
        },
        can_claim: |_, _| true,
        claim: |game, offer| {
            let Reward::Custom(reward) = &offer.reward else {
                return Err("소모품 보상이 아닙니다.".into());
            };
            let id = reward.data["item"].as_str().ok_or("소모품 ID가 없습니다.")?;
            let quantity = reward.data["quantity"]
                .as_u64()
                .and_then(|quantity| u32::try_from(quantity).ok())
                .ok_or("잘못된 소모품 수량입니다.")?;
            game.grant_item(id, quantity)
        },
        can_continue: |game| game.reward_offers_claimed() == 2,
        ..RewardRules::NONE
    },
    route: RouteRules {
        campaign: |_, _, _| {
            let mut map = (CARDLESS.route.campaign)(CampaignRoute::ThreeFloors, 0, 1);
            let next = crate::map::MapNode {
                id: 1,
                row: 1,
                ..map.nodes[0].clone()
            };
            map.nodes[0].next.push(1);
            map.nodes.push(next);
            map.rows = 2;
            map
        },
        last_floor: CARDLESS.route.last_floor,
        endless: None,
        endless_scaling: None,
        finale: None,
        event: None,
    },
    dispatch: None,
};

pub(super) static CARDLESS: ModeDefinition = ModeDefinition {
    character: ModeInfo {
        id: "cardless_test",
        name: "테스트 부대",
        title: "",
        description: "",
        relic: None,
        unlock_floor: 0,
    },
    starting_roster: || {
        Battle::standard_roster()
            .into_iter()
            .filter(|piece| piece.kind == king::KING)
            .collect()
    },
    encounters: ENCOUNTERS,
    legacy_setup_encounter: None,
    simulator_encounter: |index| ENCOUNTERS.get(index),
    deploy: None,
    pieces: || &CATALOG,
    battle_rules: BattleRules {
        player_movement: PlayerMovement::ActionBudget,
        mana: None,
    },
    configure_battle: None,
    on_battle_finished: None,
    cards: None,
    items: &[],
    ammo_capacity: None,
    rewards: RewardRules {
        victory_gold: |_, _| 8,
        ..RewardRules::NONE
    },
    route: RouteRules {
        campaign: |_, _, _| {
            let mut map = ActMap::single_boss(1);
            map.nodes[0].kind = NodeKind::Combat;
            map
        },
        last_floor: |_| 1,
        endless: None,
        endless_scaling: None,
        finale: None,
        event: None,
    },
    dispatch: None,
};

#[test]
fn registered_cardless_mode_uses_its_own_catalog_and_expedition_rules() {
    let avenger = Game::new_run("avenger", 7, 1, Progress::default()).unwrap();
    let mut other = Game::new_run(CARDLESS.character.id, 7, 1, Progress::default()).unwrap();
    assert!(Game::new_run_with_mode(
        CARDLESS.character.id,
        7,
        1,
        Progress::default(),
        RunMode::Endless
    )
    .is_err());
    assert_eq!(other.mode_id(), CARDLESS.character.id);
    assert!(other.card_state().is_none());
    assert!(other.relics.is_empty());
    assert_eq!(
        other.battle.outcome()[0].position,
        Some(Position::new(4, 7))
    );
    assert!(other
        .battle
        .board
        .cells()
        .iter()
        .flatten()
        .all(|piece| piece.owner != crate::ENEMY));
    let map = other.snapshot().map;
    assert_eq!(map.nodes[0].name, NORMAL.name);
    let king = other.battle.piece_definition(king::KING).unwrap();
    let avenger_king = avenger.battle.piece_definition(king.kind).unwrap();
    assert_eq!(king.key, avenger_king.key);
    assert_eq!(king.name, avenger_king.name);
    assert_ne!(king.description, avenger_king.description);
    assert!(avenger.card_state().is_some());

    other.dispatch(Command::SelectNode { id: 0 }).unwrap();
    assert!(other
        .dispatch(Command::PlayCard {
            id: 1,
            target: None
        })
        .is_err());
    assert!(other
        .dispatch(Command::Mode {
            game_mode: "avenger".into(),
            command: serde_json::json!({"type": "play_card", "id": 1}),
        })
        .is_err());
    let snapshot = serde_json::to_value(other.snapshot()).unwrap();
    assert!(snapshot.get("mode_state").is_none());
    other
        .dispatch(Command::Move {
            from: 60,
            to: 52,
            promotion: None,
        })
        .unwrap();
    assert_eq!(other.phase, RunPhase::Reward);
    assert_eq!(other.gold, 8);
    assert!(other.snapshot().rewards.is_empty());
    other.dispatch(Command::ContinueReward).unwrap();
    assert_eq!(other.phase, RunPhase::Map);
    assert_eq!(other.cleared_stages, 1);
    assert!(other.card_state().is_none());
}
