use chesslayer::content::{pieces, Relic};
use chesslayer::game::{Command, ExpeditionOutcome, Game, RewardContinuation, RunPhase};
use chesslayer::map::{ActMap, NodeKind, EXPEDITION_FLOORS, MAP_ROWS};
use chesslayer::save::{GameSave, SaveError};
use chesslayer::{ENEMY, PLAYER};

fn round_trip(game: &Game) -> Game {
    let save = game.export_state();
    let json = serde_json::to_string(&save).unwrap();
    let restored = Game::restore_state(GameSave::from_json(&json).unwrap()).unwrap();
    assert_eq!(save, restored.export_state());
    restored
}

fn dispatch_across_save(game: &mut Game, command: Command) {
    let mut restored = round_trip(game);
    game.dispatch(command.clone()).unwrap();
    restored.dispatch(command).unwrap();
    assert_eq!(game.export_state(), restored.export_state());
}

fn clear_route_node(game: &mut Game, kind: NodeKind) {
    if game.phase == RunPhase::Combat {
        if kind != NodeKind::Event {
            let view = game.snapshot();
            assert!(view.pieces.iter().filter(|p| p.owner == ENEMY).count() >= 5);
        }
        game.debug_finish_battle(PLAYER).unwrap();
    }
    let exit = match game.phase {
        RunPhase::Rest => Command::RestSkip,
        RunPhase::Shop => Command::ShopLeave,
        RunPhase::Treasure => Command::SkipTreasure,
        RunPhase::Event => {
            let event = game.snapshot().event.unwrap();
            Command::EventChoice {
                instance_id: event.instance_id,
                choice: event.choices[0].id.clone(),
            }
        }
        RunPhase::Reward => {
            assert_eq!(
                game.snapshot().reward_continuation,
                Some(RewardContinuation::Map)
            );
            Command::ContinueReward
        }
        phase => panic!("unexpected phase {phase:?} on {kind:?}"),
    };
    dispatch_across_save(game, exit);
}

#[test]
fn generated_expedition_traverses_ten_floors_across_save_boundaries() {
    let mut game = Game::new(19).unwrap();
    let queen = game
        .battle
        .outcome()
        .into_iter()
        .find(|p| !p.is_royal())
        .unwrap()
        .id;
    game.grant_item("imperfect_evolution_stone", 1).unwrap();
    game.relics.push(Relic::Initiative);
    let mut elites = 0;
    for floor in 1..=EXPEDITION_FLOORS {
        let map = ActMap::generate_for_floor(game.seed, floor);
        assert_eq!(game.map, map);
        assert_eq!(game.available_nodes(), map.starts());
        assert!(game.path.is_empty() && game.completed.is_empty() && game.current_node.is_none());
        assert!(game.reward_offers().is_empty());
        assert!(!game
            .snapshot()
            .map
            .nodes
            .iter()
            .any(|n| n.visited || n.reward_revisit));
        assert_eq!(
            game.export_state().current.traversal.prior_floor_elites,
            elites
        );

        for row in 0..MAP_ROWS {
            let id = game.available_nodes()[0];
            let node = &map.nodes[id];
            assert_eq!(node.row, row);
            dispatch_across_save(&mut game, Command::SelectNode { id });
            assert_eq!(game.floor, floor);
            clear_route_node(&mut game, node.kind);
            elites += u32::from(node.kind == NodeKind::Elite);
            assert_eq!(game.floor, floor);
            assert_eq!(game.available_nodes(), node.next);
        }

        let boss = map.nodes.last().unwrap();
        assert_eq!(game.available_nodes(), [boss.id]);
        let expected_boss_kind = game.floor_boss(floor).unwrap();
        let map_preview = game.snapshot().map.boss_preview.expect("boss preview on map");
        assert_eq!(map_preview.kind, expected_boss_kind);
        let saved = game.export_state();
        let json = serde_json::to_string(&saved).unwrap();
        let restored = Game::restore_state(GameSave::from_json(&json).unwrap()).unwrap();
        assert_eq!(restored.boss_lineup(), game.boss_lineup());
        assert_eq!(restored.snapshot().map.boss_preview, Some(map_preview.clone()));

        dispatch_across_save(&mut game, Command::SelectNode { id: boss.id });
        let view = game.snapshot();
        assert_eq!(view.expedition.total_floors, EXPEDITION_FLOORS);
        assert_eq!(view.node_kind, Some(NodeKind::Boss));
        assert_eq!(view.phase, RunPhase::Combat);
        let enemy_count = view.pieces.iter().filter(|p| p.owner == ENEMY).count()
            + view.concealed_enemies.len();
        let has_enemy_kind = |kind| {
            view.pieces.iter().any(|p| p.owner == ENEMY && p.kind == kind)
                || view.concealed_enemies.iter().any(|p| p.kind == kind)
        };
        match floor {
            5 => {
                assert!((3..=5).contains(&enemy_count));
                assert!(has_enemy_kind(pieces::NOVA_PHOENIX));
            }
            10 => {
                assert!(has_enemy_kind(pieces::TRIBAL_DICTATOR));
            }
            _ => {
                assert!((3..=5).contains(&enemy_count));
                assert!(has_enemy_kind(expected_boss_kind));
                assert_eq!(view.encounter, "층 보스");
            }
        }
        if game.battle.piece_position(queen).is_some() {
            game.battle.force_remove(&[queen]).unwrap();
        }
        game.debug_finish_battle(PLAYER).unwrap();
        let destination = if floor == EXPEDITION_FLOORS {
            RewardContinuation::Victory
        } else {
            RewardContinuation::NextFloor
        };
        assert_eq!(game.snapshot().reward_continuation, Some(destination));
        let stones = game.inventory().quantity("perfect_evolution_stone");
        let id = game.reward_offers()[0].id;
        dispatch_across_save(&mut game, Command::ClaimRewardOffer { id });
        assert_eq!(
            game.inventory().quantity("perfect_evolution_stone"),
            stones + 1
        );
        assert_eq!((game.phase, game.floor), (RunPhase::Reward, floor));
        assert_eq!(game.map.nodes.last(), Some(boss));
        let gold = game.gold;
        dispatch_across_save(&mut game, Command::ContinueReward);
        assert_eq!(game.gold, gold);
        assert_eq!(
            game.inventory().quantity("perfect_evolution_stone"),
            stones + 1
        );
        assert_eq!(game.bosses_defeated, floor);
        assert_eq!(game.inventory().quantity("imperfect_evolution_stone"), 1);
        assert_eq!(game.relics, [Relic::Initiative]);
        if floor < EXPEDITION_FLOORS {
            assert_eq!((game.phase, game.floor), (RunPhase::Map, floor + 1));
            assert_ne!(game.map, map);
            assert!(game.battle.piece_position(queen).is_some());
        }
    }
    assert_eq!(game.outcome(), Some(ExpeditionOutcome::Victory));
    assert_eq!(game.floor, EXPEDITION_FLOORS);
    assert_eq!(
        game.cleared_stages,
        u64::from(EXPEDITION_FLOORS) * (MAP_ROWS + 1) as u64
    );
    assert!(game.available_nodes().is_empty());
    assert!(game.battle.piece_position(queen).is_none());
    round_trip(&game);
}

#[test]
fn expedition_save_rejects_a_floor_that_disagrees_with_traversal() {
    let mut game = Game::new(31).unwrap();
    let id = game.available_nodes()[0];
    game.dispatch(Command::SelectNode { id }).unwrap();
    let mut invalid = game.export_state();
    invalid.current.floor = 2;
    assert!(matches!(
        Game::restore_state(invalid),
        Err(SaveError::InvalidState { path, .. }) if path.ends_with(".floor")
    ));
    let mut invalid = game.export_state();
    invalid.current.map.nodes[id].kind = NodeKind::Boss;
    assert!(matches!(
        Game::restore_state(invalid),
        Err(SaveError::InvalidState { path, .. }) if path.ends_with(".map")
    ));
    let mut invalid = game.export_state();
    invalid.current.traversal.prior_floor_elites = 1;
    assert!(matches!(
        Game::restore_state(invalid),
        Err(SaveError::InvalidState { path, .. }) if path.ends_with(".prior_floor_elites")
    ));
}
