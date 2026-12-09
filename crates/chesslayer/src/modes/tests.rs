use super::*;
use crate::content::encounters::{EncounterTier, Placement, RoyalSelection};
use crate::content::pieces::{king, AMAZON, PAWN, TEMPEST_PAWN};
use crate::game::{Command, Progress, RunMode, RunPhase, ShopProduct};
use crate::PlayerMovement;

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
    save_revision: None,
    starting_roster: CARDLESS.starting_roster,
    encounters: ENCOUNTERS,
    campaign_encounter_visible: None,
    legacy_setup_encounter: None,
    archived_simulator_encounter: None,
    deploy: None,
    tech_tree: &[],
    rest_upgrades: true,
    combat_only_upgrades: &[],
    battle_rules: CARDLESS.battle_rules,
    configure_battle: None,
    on_battle_finished: None,
    starting_mode_state: Some(|seed| serde_json::json!({ "seed": seed, "recruited": [] })),
    snapshot_view: None,
    cards: None,
    nodes: crate::game::NodeDefinitions::WITHOUT_EVENTS,
    shop: ShopRules {
        offers: |game, _| vec![
            ShopOffer {
                product: ShopProduct::Item { id: crate::game::TEST_ITEM.id, quantity: 2 },
                price: 3,
            },
            ShopOffer {
                product: ShopProduct::Relic { relic: Relic::Haste },
                price: 4,
            },
            ShopOffer {
                product: ShopProduct::Upgrade { id: game.battle.king_id, target: king::KING },
                price: 2,
            },
        ],
        ..ShopRules::NONE
    },
    items: &[crate::game::TEST_ITEM],
    ammo_capacity: None,
    rewards: RewardRules {
        victory_gold: CARDLESS.rewards.victory_gold,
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
        campaign: Some(|_, _, _, _| {
            let mut map = CARDLESS.campaign_map(CARDLESS.current_campaign_route(), 0, 1)?;
            let next = crate::map::MapNode {
                id: 1,
                row: 1,
                ..map.nodes[0].clone()
            };
            map.nodes[0].next.push(1);
            map.nodes[0].next.push(2);
            let shop = crate::map::MapNode {
                id: 2,
                kind: NodeKind::Shop,
                encounter: None,
                ..next.clone()
            };
            map.nodes.push(next);
            map.nodes.push(shop);
            map.rows = 2;
            Ok(map)
        }),
        last_floor: CARDLESS.route.last_floor,
        endless: None,
        endless_scaling: None,
        finale: None,
        event: None,
    },
    dispatch: Some(|game, command| {
        #[derive(serde::Deserialize)]
        struct RecruitCommand {
            cell: usize,
            replace_id: Option<PieceId>,
        }
        let command: RecruitCommand = serde_json::from_value(command).map_err(|e| e.to_string())?;
        let origin = crate::battle_position(command.cell).ok_or("보드 밖의 칸입니다.")?;
        let id = game.recruit_piece(king::KING, origin, command.replace_id)?;
        game.mode_state_mut().unwrap()["recruited"]
            .as_array_mut()
            .unwrap()
            .push(id.into());
        Ok(())
    }),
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
    save_revision: None,
    starting_roster: || {
        Battle::standard_roster()
            .into_iter()
            .filter(|piece| piece.kind == king::KING)
            .collect()
    },
    encounters: ENCOUNTERS,
    campaign_encounter_visible: None,
    legacy_setup_encounter: None,
    archived_simulator_encounter: None,
    deploy: None,
    tech_tree: &[UpgradeEdge {
        from: PAWN,
        to: AMAZON,
        key: "recruited_amazon",
        effect: "",
        requirement: "",
        required_owned: &[],
    }],
    rest_upgrades: true,
    combat_only_upgrades: &[],
    battle_rules: BattleRules {
        player_movement: PlayerMovement::ActionBudget,
        mana: None,
        ability_mana_cost: None,
    },
    configure_battle: None,
    on_battle_finished: None,
    starting_mode_state: None,
    snapshot_view: None,
    cards: None,
    nodes: crate::game::NodeDefinitions::WITHOUT_EVENTS,
    shop: ShopRules::NONE,
    items: &[],
    ammo_capacity: None,
    rewards: RewardRules {
        victory_gold: |_| 8,
        ..RewardRules::NONE
    },
    route: RouteRules {
        campaign: Some(|_, _, _, _| {
            let mut map = ActMap::single_boss(1);
            map.nodes[0].kind = NodeKind::Combat;
            Ok(map)
        }),
        last_floor: |_| 1,
        endless: None,
        endless_scaling: None,
        finale: None,
        event: None,
    },
    dispatch: None,
};

#[test]
fn automatic_mode_routes_by_floor_tier_and_stable_encounter_id() {
    const DEFINITIONS: &[EncounterDefinition] = &[
        EncounterDefinition { index: 90, id: "boss", tier: EncounterTier::Boss, ..NORMAL },
        EncounterDefinition { index: 24, id: "elite", tier: EncounterTier::Elite, ..NORMAL },
        EncounterDefinition { index: 72, id: "normal", ..NORMAL },
        EncounterDefinition { index: 81, id: "other-floor", floor: 2, ..NORMAL },
    ];
    let mode = ModeDefinition {
        character: CARDLESS.character,
        save_revision: None,
        starting_roster: CARDLESS.starting_roster,
        encounters: DEFINITIONS,
        campaign_encounter_visible: None,
        legacy_setup_encounter: None,
        archived_simulator_encounter: None,
        deploy: None,
        tech_tree: &[],
        rest_upgrades: true,
    combat_only_upgrades: &[],
        battle_rules: CARDLESS.battle_rules,
        configure_battle: None,
        on_battle_finished: None,
        starting_mode_state: None,
        snapshot_view: None,
        cards: None,
        nodes: crate::game::NodeDefinitions::WITHOUT_EVENTS,
        shop: ShopRules::NONE,
        items: &[],
        ammo_capacity: None,
            rewards: RewardRules::NONE,
        route: RouteRules {
            campaign: None,
            last_floor: |_| 1,
            endless: None,
            endless_scaling: None,
            finale: None,
            event: None,
        },
        dispatch: None,
    };
    let pool = FloorPool::from_encounters(DEFINITIONS, 1);
    assert_eq!(pool, mode.campaign_pool(1));
    assert_eq!((pool.normals, pool.elites, pool.bosses), (vec![72], vec![24], vec![90]));
    let route = mode.current_campaign_route();
    let map = mode.campaign_map(route, 7, 1).unwrap();
    for node in map.nodes {
        let expected = match node.kind {
            NodeKind::Combat => Some(72),
            NodeKind::Elite => Some(24),
            NodeKind::Boss => Some(90),
            _ => None,
        };
        assert_eq!(node.encounter, expected);
        if let Some(index) = expected {
            let opponent = mode.simulator_encounter(index).unwrap();
            assert_eq!(opponent.index, index);
            assert_eq!(NodeKind::from(opponent.tier), node.kind);
        }
    }
    assert!(mode.campaign_map(route, 7, 2).is_err());
    assert!(mode.campaign_map(CampaignRoute::Automatic { encounter_count: 2 }, 7, 1).is_err());
    assert!(mode.campaign_map(CampaignRoute::Automatic { encounter_count: 5 }, 7, 1).is_err());
}

#[test]
fn two_squads_upgrade_the_same_global_pawn_through_different_trees() {
    let mut avenger = Game::new("avenger", 7).unwrap();
    avenger.debug_enter_node(NodeKind::Combat, Some(0)).unwrap();
    avenger.debug_finish_battle(crate::PLAYER).unwrap();
    avenger.dispatch(Command::ContinueReward).unwrap();
    let mut cardless = Game::new(CARDLESS.character.id, 7).unwrap();
    assert!(std::ptr::eq(
        avenger.battle.piece_definition(PAWN).unwrap(),
        cardless.battle.piece_definition(PAWN).unwrap(),
    ));
    assert!(pieces::registry().is_monster_only(AMAZON));
    let recruited = cardless.recruit_piece(PAWN, Position::new(0, 6), None).unwrap();
    let cases = [
        (&mut avenger, 9, TEMPEST_PAWN, AMAZON, "tempest"),
        (&mut cardless, recruited, AMAZON, TEMPEST_PAWN, "recruited_amazon"),
    ];
    for (game, id, target, other_target, save_key) in cases {
        game.debug_enter_node(NodeKind::Rest, None).unwrap();
        let snapshot = game.snapshot();
        let options: Vec<_> = snapshot.upgrade_paths.iter().filter(|edge| edge.from == PAWN).collect();
        assert!(options.iter().any(|edge| edge.to == target && edge.unlocked));
        assert!(options.iter().all(|edge| edge.to != other_target));
        assert!(game.dispatch(Command::RestUpgrade { id, target: other_target }).is_err());
        game.dispatch(Command::RestUpgrade { id, target }).unwrap_or_else(|error| {
            panic!("{} could not upgrade pawn {id} to {target}: {error}", game.mode_id())
        });
        let pawn = game.battle.player_pieces().iter().find(|piece| piece.id == id).unwrap();
        assert_eq!(pawn.kind, target);
        assert_eq!(pawn.upgrades, [save_key]);
        let mode = definition(game.mode_id()).unwrap();
        assert_eq!(
            mode.upgrades().upgrade_lineage(mode.piece_catalog(), pawn.kind, &pawn.upgrades),
            [target, PAWN],
        );
    }
}

#[test]
fn registered_cardless_mode_uses_the_global_catalog_and_its_own_expedition_rules() {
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
    assert!(std::ptr::eq(king, avenger_king));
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

#[test]
fn mode_state_and_recruited_roster_are_rebuilt_from_serialized_commands() {
    let mode = INVENTORY.character.id;
    let mut game = Game::new_run(mode, 19, 1, Progress::default()).unwrap();
    let initial_royal = game.battle.king_id;
    let recruit = |cell, replace_id: Option<PieceId>| Command::Mode {
        game_mode: mode.into(),
        command: serde_json::json!({ "cell": cell, "replace_id": replace_id }),
    };
    let snapshot = |game: &Game| serde_json::to_value(game.snapshot()).unwrap();
    let before = snapshot(&game);
    assert_eq!(
        before["mode_state"],
        serde_json::json!({ "custom": { "seed": 19, "recruited": [] } }),
    );
    for invalid in [
        recruit(40, None),
        recruit(64, None),
        recruit(60, None),
        recruit(56, Some(initial_royal)),
        recruit(56, Some(100)),
    ] {
        assert!(game.dispatch(invalid).is_err());
        assert_eq!(snapshot(&game), before);
    }

    let first = game.dispatch_for_history(recruit(56, None)).unwrap();
    let first_id = game.battle.player_pieces().last().unwrap().id;
    let after_first = snapshot(&game);
    assert!(game.dispatch(recruit(56, None)).is_err());
    assert_eq!(snapshot(&game), after_first);
    let replacement = game
        .dispatch_for_history(recruit(56, Some(first_id)))
        .unwrap();
    let replacement_id = game.battle.player_pieces().last().unwrap().id;
    assert_ne!(first_id, replacement_id);
    assert_eq!(game.battle.player_pieces().len(), 2);
    assert!(game.battle.player_pieces().iter().all(|piece| piece.id != first_id));
    assert_eq!(
        snapshot(&game)["mode_state"]["custom"]["recruited"],
        serde_json::json!([first_id, replacement_id]),
    );

    let combat = game.dispatch_for_history(Command::SelectNode { id: 0 }).unwrap();
    assert_eq!(game.battle.king_id, initial_royal);
    assert!(!game.battle.is_royal_piece(replacement_id));
    assert_eq!(
        game.battle.piece_position(replacement_id).unwrap().0,
        Position::new(0, 7),
    );
    assert!(game.dispatch(recruit(57, None)).is_err());

    let saved = serde_json::to_string(&[first, replacement, combat]).unwrap();
    let mut restored = Game::new_run(mode, 19, 1, Progress::default()).unwrap();
    for command in serde_json::from_str::<Vec<Command>>(&saved).unwrap() {
        restored.replay_command(command).unwrap();
    }
    assert_eq!(snapshot(&restored), snapshot(&game));
}
