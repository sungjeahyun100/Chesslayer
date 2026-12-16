use chesslayer::content::dungeons::{
    DungeonDefinition, DungeonRegistry, DungeonRewardRules, DungeonSettings, FixedRowRule,
    MapGenerationRules, NodeWeights, MONO_ID, OPENING_ID, POLY_ID,
};
use chesslayer::content::encounters::{
    EncounterDefinition, EncounterTier, Placement, RoyalSelection,
};
use chesslayer::content::pieces::{BISHOP, KING, KNIGHT, PAWN, QUEEN};
use chesslayer::content::Relic;
use chesslayer::game::{
    Command, EventKind, ExpeditionKind, ExpeditionOutcome, Game, RewardContinuation, RunPhase,
};
use chesslayer::map::NodeKind;
use chesslayer::save::{DungeonKey, GameSave, SaveError};
use chesslayer::{ENEMY, PLAYER};
use std::collections::HashSet;
use std::sync::LazyLock;

const GAMBIT_NORMALS: [EncounterDefinition; 1] = [EncounterDefinition {
    index: 9000,
    id: "gambit-N01",
    name: "갬빗 척후대",
    description: "테스트용 신규 던전 일반 조우.",
    floor: 4,
    tier: EncounterTier::Normal,
    placements: &[Placement::new(KING, 4, 0), Placement::new(KNIGHT, 1, 0)],
    royal_id: 100,
    additional_royal_ids: &[],
    royal_selection: RoyalSelection::Fixed,
    start_rules: &[],
}];

const GAMBIT_ELITES: [EncounterDefinition; 1] = [EncounterDefinition {
    index: 9001,
    id: "gambit-E01",
    name: "갬빗 근위대",
    description: "테스트용 신규 던전 정예 조우.",
    floor: 4,
    tier: EncounterTier::Elite,
    placements: &[Placement::new(KING, 4, 0), Placement::new(BISHOP, 2, 0)],
    royal_id: 100,
    additional_royal_ids: &[],
    royal_selection: RoyalSelection::Fixed,
    start_rules: &[],
}];

const GAMBIT_BOSSES: [EncounterDefinition; 1] = [EncounterDefinition {
    index: 9002,
    id: "gambit-B01",
    name: "갬빗 군주",
    description: "테스트용 신규 던전 보스 조우.",
    floor: 4,
    tier: EncounterTier::Boss,
    placements: &[
        Placement::new(KING, 4, 0),
        Placement::new(QUEEN, 3, 0),
        Placement::new(PAWN, 4, 1),
    ],
    royal_id: 100,
    additional_royal_ids: &[],
    royal_selection: RoyalSelection::Fixed,
    start_rules: &[],
}];

const GAMBIT_FIXED_ROWS: [FixedRowRule; 3] = [
    FixedRowRule {
        row: 0,
        kind: NodeKind::Combat,
    },
    FixedRowRule {
        row: 2,
        kind: NodeKind::Event,
    },
    FixedRowRule {
        row: 3,
        kind: NodeKind::Rest,
    },
];

const GAMBIT_REWARDS: DungeonRewardRules = {
    let base = DungeonRewardRules::for_tier(1);
    DungeonRewardRules {
        combat_gold: 42,
        elite_gold: 84,
        boss_gold: 168,
        ..base
    }
};

const GAMBIT_DUNGEON: DungeonDefinition = DungeonDefinition {
    id: "gambit",
    name: "갬빗",
    description: "확장성 검증용 신규 던전입니다.",
    map: MapGenerationRules {
        grid_rows: 4,
        lanes: 3,
        path_count: 2,
        fixed_rows: &GAMBIT_FIXED_ROWS,
        weights: NodeWeights::STANDARD,
        relic_pool: &[],
    },
    normal_encounters: &GAMBIT_NORMALS,
    elite_encounters: &GAMBIT_ELITES,
    boss_encounters: &GAMBIT_BOSSES,
    events: &[EventKind::Enhancement],
    rewards: GAMBIT_REWARDS,
    settings: DungeonSettings {
        arbiter: true,
        economy_tier: 4,
    },
};

static EXTENDED_DUNGEONS: LazyLock<[DungeonDefinition; 4]> = LazyLock::new(|| {
    let base = chesslayer::content::dungeons::BASIC_DUNGEONS;
    [base[0], base[1], base[2], GAMBIT_DUNGEON]
});

static EXTENDED_REGISTRY: LazyLock<DungeonRegistry> =
    LazyLock::new(|| DungeonRegistry::new(&*EXTENDED_DUNGEONS));

fn boss_index_for(game: &Game) -> usize {
    game.active_dungeon().boss_encounters[0].index
}

fn round_trip_with(game: &Game, registry: &'static DungeonRegistry) -> Game {
    let json = serde_json::to_string(&game.export_state()).unwrap();
    let save = GameSave::from_json(&json).unwrap();
    Game::restore_state_with_registry(save, registry).unwrap()
}

#[test]
fn basic_dungeons_can_be_played_independently_and_finish_on_boss_clear() {
    for (dungeon_id, expected_arbiter, expected_combat_gold, expected_boss_gold, expected_reroll) in
        [
            (OPENING_ID, false, 14, 100, 10),
            (POLY_ID, true, 21, 150, 20),
            (MONO_ID, false, 28, 200, 30),
        ]
    {
        let mut game = Game::new_dungeon(31, dungeon_id).unwrap();
        assert_eq!(game.floor, 1);
        assert_eq!(game.route().kind, ExpeditionKind::Dungeon);
        assert_eq!(game.route().total_floors(), 1);
        assert_eq!(game.active_dungeon().id, dungeon_id);
        assert_eq!(game.outcome(), None);

        let initial_snapshot = game.snapshot();
        assert_eq!(initial_snapshot.expedition.kind, ExpeditionKind::Dungeon);
        assert_eq!(initial_snapshot.expedition.dungeon_id, dungeon_id);
        assert_eq!(initial_snapshot.expedition.floor, 1);
        assert_eq!(initial_snapshot.expedition.total_floors, 1);
        assert_eq!(initial_snapshot.expedition.outcome, None);

        // Combat rules (including Arbiter for Poly) and gold rewards apply per dungeon.
        let start_node = game.available_nodes()[0];
        game.dispatch(Command::SelectNode { id: start_node }).unwrap();
        assert_eq!(
            game.battle.status(game.battle.king_id()).arbiter,
            expected_arbiter,
            "arbiter mismatch in {dungeon_id}"
        );
        assert_eq!(
            game.battle.status(game.battle.royal_id()).arbiter,
            expected_arbiter,
            "enemy royal arbiter mismatch in {dungeon_id}"
        );
        game.debug_finish_battle(PLAYER).unwrap();
        assert_eq!(game.gold, expected_combat_gold);
        assert_eq!(
            game.snapshot().reward_continuation,
            Some(RewardContinuation::Map)
        );
        game.dispatch(Command::ContinueReward).unwrap();
        assert_eq!(game.phase, RunPhase::Map);

        // Economy tier applies per dungeon even when started standalone.
        game.debug_enter_node(NodeKind::Shop, None).unwrap();
        assert_eq!(game.snapshot().shop_reroll_cost, Some(expected_reroll));
        game.dispatch(Command::ShopLeave).unwrap();

        // Boss kill ends the basic dungeon expedition immediately without advancing.
        let boss = boss_index_for(&game);
        game.debug_enter_node(NodeKind::Boss, Some(boss)).unwrap();
        game.debug_finish_battle(PLAYER).unwrap();
        assert_eq!(game.gold, expected_combat_gold + expected_boss_gold);
        assert_eq!(
            game.snapshot().reward_continuation,
            Some(RewardContinuation::Victory)
        );
        game.dispatch(Command::ContinueReward).unwrap();

        assert_eq!(game.phase, RunPhase::Victory);
        assert_eq!(game.outcome(), Some(ExpeditionOutcome::Victory));
        assert_eq!(game.bosses_defeated, 1);
        assert_eq!(game.floor, 1);
        assert_eq!(game.active_dungeon().id, dungeon_id);
        assert_eq!(
            game.snapshot().expedition.outcome,
            Some(ExpeditionOutcome::Victory)
        );
    }
}

#[test]
fn defeat_sets_defeat_outcome_clearly() {
    let mut game = Game::new_dungeon(19, POLY_ID).unwrap();
    let start_node = game.available_nodes()[0];
    game.dispatch(Command::SelectNode { id: start_node }).unwrap();
    game.debug_finish_battle(ENEMY).unwrap();

    assert_eq!(game.phase, RunPhase::Defeat);
    assert_eq!(game.outcome(), Some(ExpeditionOutcome::Defeat));
    assert_eq!(
        game.snapshot().expedition.outcome,
        Some(ExpeditionOutcome::Defeat)
    );
}

#[test]
fn chronicle_progresses_across_all_basic_dungeons_preserving_run_state() {
    let mut game = Game::new_chronicle(47).unwrap();
    assert_eq!(game.route().kind, ExpeditionKind::Chronicle);
    assert_eq!(game.route().dungeons, vec![OPENING_ID, POLY_ID, MONO_ID]);
    assert_eq!(game.floor, 1);
    assert_eq!(game.active_dungeon().id, OPENING_ID);

    // Acquire persistent progression across floors: gold, item, relic, and recruit.
    game.grant_item("imperfect_evolution_stone", 1).unwrap();
    game.relics.push(Relic::Initiative);
    game.ammo = Some(4);
    game.debug_enter_node(NodeKind::Combat, Some(0)).unwrap();
    // Mark queen dead before finishing boss to verify boss transition revival.
    game.battle.force_remove(&[4]).unwrap();
    game.debug_finish_battle(PLAYER).unwrap();
    game.dispatch(Command::ContinueReward).unwrap();

    // Floor 1 boss -> Floor 2 (Poly)
    let opening_boss = boss_index_for(&game);
    game.debug_enter_node(NodeKind::Boss, Some(opening_boss)).unwrap();
    assert!(!game.battle.status(game.battle.king_id()).arbiter);
    game.debug_finish_battle(PLAYER).unwrap();
    assert_eq!(
        game.snapshot().reward_continuation,
        Some(RewardContinuation::NextFloor)
    );
    let expected_gold_after_f1 = game.gold;
    game.dispatch(Command::ContinueReward).unwrap();

    assert_eq!(game.phase, RunPhase::Map);
    assert_eq!(game.floor, 2);
    assert_eq!(game.active_dungeon().id, POLY_ID);
    assert_eq!(game.gold, expected_gold_after_f1);
    assert_eq!(game.relics, vec![Relic::Initiative]);
    assert_eq!(game.inventory().quantity("imperfect_evolution_stone"), 1);
    assert_eq!(game.ammo, game.snapshot().ammo_capacity);
    assert!(game
        .battle
        .outcome()
        .iter()
        .all(|piece| piece.position.is_some()));

    // Enter Floor 2 (Poly) combat: Arbiter must be active.
    let poly_node = game.available_nodes()[0];
    game.dispatch(Command::SelectNode { id: poly_node }).unwrap();
    assert!(game.battle.status(game.battle.king_id()).arbiter);
    game.debug_finish_battle(PLAYER).unwrap();
    game.dispatch(Command::ContinueReward).unwrap();

    // Floor 2 boss -> Floor 3 (Mono)
    let poly_boss = boss_index_for(&game);
    game.debug_enter_node(NodeKind::Boss, Some(poly_boss)).unwrap();
    game.debug_finish_battle(PLAYER).unwrap();
    assert_eq!(
        game.snapshot().reward_continuation,
        Some(RewardContinuation::NextFloor)
    );
    game.dispatch(Command::ContinueReward).unwrap();

    assert_eq!(game.phase, RunPhase::Map);
    assert_eq!(game.floor, 3);
    assert_eq!(game.active_dungeon().id, MONO_ID);

    // Enter Floor 3 (Mono) combat: Arbiter must not be active.
    let mono_node = game.available_nodes()[0];
    game.dispatch(Command::SelectNode { id: mono_node }).unwrap();
    assert!(!game.battle.status(game.battle.king_id()).arbiter);
    game.debug_finish_battle(PLAYER).unwrap();
    game.dispatch(Command::ContinueReward).unwrap();

    // Floor 3 boss -> Chronicle Victory
    let mono_boss = boss_index_for(&game);
    game.debug_enter_node(NodeKind::Boss, Some(mono_boss)).unwrap();
    game.debug_finish_battle(PLAYER).unwrap();
    assert_eq!(
        game.snapshot().reward_continuation,
        Some(RewardContinuation::Victory)
    );
    game.dispatch(Command::ContinueReward).unwrap();

    assert_eq!(game.phase, RunPhase::Victory);
    assert_eq!(game.outcome(), Some(ExpeditionOutcome::Victory));
    assert_eq!(game.bosses_defeated, 3);
    assert_eq!(game.floor, 3);
}

#[test]
fn dungeon_and_chronicle_saves_round_trip_and_reject_invalid_routes() {
    let mut poly = Game::new_dungeon(63, POLY_ID).unwrap();
    let poly_node = poly.available_nodes()[0];
    let mut restored_poly = round_trip_with(&poly, chesslayer::content::dungeons::registry());
    assert_eq!(
        serde_json::to_value(poly.snapshot()).unwrap(),
        serde_json::to_value(restored_poly.snapshot()).unwrap()
    );
    poly.dispatch(Command::SelectNode { id: poly_node }).unwrap();
    restored_poly
        .dispatch(Command::SelectNode { id: poly_node })
        .unwrap();
    assert_eq!(
        serde_json::to_value(poly.snapshot()).unwrap(),
        serde_json::to_value(restored_poly.snapshot()).unwrap()
    );

    // Chronicle mid-run round trip on floor 2
    let mut chronicle = Game::new_chronicle(88).unwrap();
    let opening_boss = boss_index_for(&chronicle);
    chronicle
        .debug_enter_node(NodeKind::Boss, Some(opening_boss))
        .unwrap();
    chronicle.debug_finish_battle(PLAYER).unwrap();
    chronicle.dispatch(Command::ContinueReward).unwrap();
    assert_eq!(chronicle.floor, 2);

    let mut restored_chronicle =
        round_trip_with(&chronicle, chesslayer::content::dungeons::registry());
    let next_node = chronicle.available_nodes()[0];
    chronicle.dispatch(Command::SelectNode { id: next_node }).unwrap();
    restored_chronicle
        .dispatch(Command::SelectNode { id: next_node })
        .unwrap();
    assert_eq!(
        serde_json::to_value(chronicle.snapshot()).unwrap(),
        serde_json::to_value(restored_chronicle.snapshot()).unwrap()
    );

    // Invalid route mutations must be rejected on restore.
    let valid_save = chronicle.export_state();

    let mut empty_route = valid_save.clone();
    empty_route.current.route.dungeons.clear();
    assert!(matches!(
        Game::restore_state(empty_route),
        Err(SaveError::InvalidState { .. })
    ));

    let mut extra_single = poly.export_state();
    extra_single
        .current
        .route
        .dungeons
        .push(DungeonKey(MONO_ID.into()));
    assert!(matches!(
        Game::restore_state(extra_single),
        Err(SaveError::InvalidState { .. })
    ));

    let mut bad_cursor = valid_save.clone();
    bad_cursor.current.route.cursor = 3;
    assert!(matches!(
        Game::restore_state(bad_cursor),
        Err(SaveError::InvalidState { .. })
    ));

    let mut duplicate = valid_save.clone();
    duplicate.current.route.dungeons = vec![
        DungeonKey(OPENING_ID.into()),
        DungeonKey(OPENING_ID.into()),
        DungeonKey(MONO_ID.into()),
    ];
    assert!(matches!(
        Game::restore_state(duplicate),
        Err(SaveError::DuplicateId { .. })
    ));

    let mut unknown = valid_save.clone();
    unknown.current.route.dungeons[1] = DungeonKey("missing_dungeon".into());
    assert!(matches!(
        Game::restore_state(unknown),
        Err(SaveError::MissingDefinition { .. })
    ));

    let mut mismatched_floor = valid_save;
    mismatched_floor.current.floor = 1;
    assert!(matches!(
        Game::restore_state(mismatched_floor),
        Err(SaveError::InvalidState { .. })
    ));
}

#[test]
fn adding_a_new_dungeon_works_without_modifying_engines_and_preserves_in_progress_chronicles() {
    // 1. Start a Chronicle before the new dungeon was released, advance to Floor 2, and save.
    let mut ongoing = Game::new_chronicle(101).unwrap();
    let opening_boss = boss_index_for(&ongoing);
    ongoing
        .debug_enter_node(NodeKind::Boss, Some(opening_boss))
        .unwrap();
    ongoing.debug_finish_battle(PLAYER).unwrap();
    ongoing.dispatch(Command::ContinueReward).unwrap();
    assert_eq!(ongoing.floor, 2);
    let saved_ongoing = GameSave::from_json(&serde_json::to_string(&ongoing.export_state()).unwrap()).unwrap();

    // 2. Restore the saved Chronicle under the expanded 4-dungeon registry.
    // Its route must remain [opening, poly, mono] and finish after Mono.
    let mut restored = Game::restore_state_with_registry(saved_ongoing, &EXTENDED_REGISTRY).unwrap();
    assert_eq!(restored.route().dungeons, vec![OPENING_ID, POLY_ID, MONO_ID]);
    assert_eq!(restored.floor, 2);

    let poly_boss = boss_index_for(&restored);
    restored
        .debug_enter_node(NodeKind::Boss, Some(poly_boss))
        .unwrap();
    restored.debug_finish_battle(PLAYER).unwrap();
    restored.dispatch(Command::ContinueReward).unwrap();
    assert_eq!(restored.floor, 3);
    assert_eq!(restored.active_dungeon().id, MONO_ID);

    let mono_boss = boss_index_for(&restored);
    restored
        .debug_enter_node(NodeKind::Boss, Some(mono_boss))
        .unwrap();
    restored.debug_finish_battle(PLAYER).unwrap();
    assert_eq!(
        restored.snapshot().reward_continuation,
        Some(RewardContinuation::Victory)
    );
    restored.dispatch(Command::ContinueReward).unwrap();
    assert_eq!(restored.outcome(), Some(ExpeditionOutcome::Victory));

    // 3. New Chronicles under the 4-dungeon registry automatically include the new dungeon.
    let mut new_chronicle = Game::new_chronicle_with_registry(101, &EXTENDED_REGISTRY).unwrap();
    assert_eq!(
        new_chronicle.route().dungeons,
        vec![OPENING_ID, POLY_ID, MONO_ID, "gambit"]
    );
    for expected_id in [OPENING_ID, POLY_ID, MONO_ID] {
        assert_eq!(new_chronicle.active_dungeon().id, expected_id);
        let boss = boss_index_for(&new_chronicle);
        new_chronicle
            .debug_enter_node(NodeKind::Boss, Some(boss))
            .unwrap();
        new_chronicle.debug_finish_battle(PLAYER).unwrap();
        assert_eq!(
            new_chronicle.snapshot().reward_continuation,
            Some(RewardContinuation::NextFloor)
        );
        new_chronicle.dispatch(Command::ContinueReward).unwrap();
    }
    assert_eq!(new_chronicle.floor, 4);
    assert_eq!(new_chronicle.active_dungeon().id, "gambit");
    let gambit_boss = boss_index_for(&new_chronicle);
    new_chronicle
        .debug_enter_node(NodeKind::Boss, Some(gambit_boss))
        .unwrap();
    new_chronicle.debug_finish_battle(PLAYER).unwrap();
    assert_eq!(
        new_chronicle.snapshot().reward_continuation,
        Some(RewardContinuation::Victory)
    );
    new_chronicle.dispatch(Command::ContinueReward).unwrap();
    assert_eq!(new_chronicle.outcome(), Some(ExpeditionOutcome::Victory));

    // 4. Standalone play of the new dungeon uses its map rules, encounters, events, rewards, and settings.
    let mut gambit = Game::new_dungeon_with_registry(77, "gambit", &EXTENDED_REGISTRY).unwrap();
    assert_eq!(gambit.map.rows, 5);
    let lanes: HashSet<_> = gambit.map.nodes.iter().map(|node| node.lane).collect();
    assert!(lanes.iter().all(|&lane| lane < 3));
    assert!(gambit
        .map
        .nodes
        .iter()
        .filter(|node| node.row == 2)
        .all(|node| node.kind == NodeKind::Event));
    assert!(gambit
        .map
        .nodes
        .iter()
        .filter(|node| node.row == 3)
        .all(|node| node.kind == NodeKind::Rest));

    let row0 = gambit.available_nodes()[0];
    gambit.dispatch(Command::SelectNode { id: row0 }).unwrap();
    assert!(gambit.battle.status(gambit.battle.king_id()).arbiter);
    assert_eq!(gambit.snapshot().encounter, "갬빗 척후대");
    gambit.debug_finish_battle(PLAYER).unwrap();
    assert_eq!(gambit.gold, 42);
    gambit.dispatch(Command::ContinueReward).unwrap();

    // Round-trip save & restore with custom registry, then visit row 2 event (only Enhancement is allowed).
    let mut gambit_restored = round_trip_with(&gambit, &EXTENDED_REGISTRY);
    let row1 = gambit_restored.available_nodes()[0];
    if matches!(
        gambit_restored.map.nodes[row1].kind,
        NodeKind::Combat | NodeKind::Elite
    ) {
        gambit_restored
            .dispatch(Command::SelectNode { id: row1 })
            .unwrap();
        gambit_restored.debug_finish_battle(PLAYER).unwrap();
        gambit_restored.dispatch(Command::ContinueReward).unwrap();
    } else if gambit_restored.map.nodes[row1].kind == NodeKind::Shop {
        gambit_restored
            .dispatch(Command::SelectNode { id: row1 })
            .unwrap();
        gambit_restored.dispatch(Command::ShopLeave).unwrap();
    } else if gambit_restored.map.nodes[row1].kind == NodeKind::Rest {
        gambit_restored
            .dispatch(Command::SelectNode { id: row1 })
            .unwrap();
        gambit_restored.dispatch(Command::RestSkip).unwrap();
    } else if gambit_restored.map.nodes[row1].kind == NodeKind::Event {
        gambit_restored
            .dispatch(Command::SelectNode { id: row1 })
            .unwrap();
        let event = gambit_restored.snapshot().event.unwrap();
        assert_eq!(event.kind, EventKind::Enhancement);
        gambit_restored
            .dispatch(Command::EventChoice {
                choice: event.choices[0].id.clone(),
                instance_id: event.instance_id,
            })
            .unwrap();
    }
    let row2 = gambit_restored.available_nodes()[0];
    assert_eq!(gambit_restored.map.nodes[row2].kind, NodeKind::Event);
    gambit_restored
        .dispatch(Command::SelectNode { id: row2 })
        .unwrap();
    let event = gambit_restored.snapshot().event.unwrap();
    assert_eq!(event.kind, EventKind::Enhancement);
    gambit_restored
        .dispatch(Command::EventChoice {
            choice: event.choices[0].id.clone(),
            instance_id: event.instance_id,
        })
        .unwrap();

    // Boss node clears standalone dungeon.
    let boss = boss_index_for(&gambit_restored);
    gambit_restored
        .debug_enter_node(NodeKind::Boss, Some(boss))
        .unwrap();
    gambit_restored.debug_finish_battle(PLAYER).unwrap();
    gambit_restored.dispatch(Command::ContinueReward).unwrap();
    assert_eq!(gambit_restored.outcome(), Some(ExpeditionOutcome::Victory));
}

#[test]
fn extended_registry_catalog_and_settings_arbiter_apply_automatically() {
    let catalog = EXTENDED_REGISTRY.catalog();
    let ids: Vec<&str> = catalog.dungeons.iter().map(|entry| entry.id).collect();
    assert_eq!(ids, vec![OPENING_ID, POLY_ID, MONO_ID, "gambit"]);
    assert_eq!(
        catalog.chronicle.dungeon_ids,
        vec![OPENING_ID, POLY_ID, MONO_ID, "gambit"]
    );

    let mut gambit = Game::new_dungeon_with_registry(19, "gambit", &EXTENDED_REGISTRY).unwrap();
    let boss = boss_index_for(&gambit);
    gambit.debug_enter_node(NodeKind::Boss, Some(boss)).unwrap();
    assert!(
        gambit.battle.status(gambit.battle.king_id()).arbiter,
        "arbiter setting in DungeonDefinition should activate in battle automatically"
    );
}
