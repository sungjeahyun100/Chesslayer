use super::*;
use crate::profile::{Profile, ProfileError};
use crate::save::ProfileSave;

fn clear_route(game: &mut Game) -> u32 {
    let mut elites = 0;
    while game.phase != RunPhase::Victory {
        let id = game.available_nodes()[0];
        let kind = game.map.nodes[id].kind;
        let floor = game.floor;
        elites += u32::from(kind == NodeKind::Elite);
        if matches!(
            kind,
            NodeKind::Combat | NodeKind::Elite | NodeKind::Boss
        ) {
            game.dispatch(Command::SelectNode { id }).unwrap();
        } else {
            let encounter = content::dungeons::opening().normal_encounters[0].index;
            game.debug_enter_node(NodeKind::Combat, Some(encounter))
                .unwrap();
        }
        game.debug_finish_battle(PLAYER).unwrap();
        game.dispatch(Command::ContinueReward).unwrap();
        assert_eq!(
            game.phase == RunPhase::Victory,
            kind == NodeKind::Boss && floor == EXPEDITION_FLOORS
        );
    }
    elites
}

fn ready_profile() -> Profile {
    let mut profile = Profile::new();
    profile.place_piece(1, Position::new(4, 7)).unwrap();
    profile.place_piece(2, Position::new(3, 7)).unwrap();
    profile
}

#[test]
fn sequential_product_clears_settle_floor_and_kill_rewards_and_unlock_ascension() {
    let mut profile = ready_profile();
    assert!(profile.start_expedition(19, None, 1, false).is_err());
    assert!(profile.start_expedition(19, None, 4, true).is_err());

    let mut debug = Game::new(20).unwrap();
    clear_route(&mut debug);
    debug.expedition_debugger = true;
    assert_eq!(
        profile.settle_expedition(&debug),
        Err(ProfileError::NonProductRun)
    );
    debug.expedition_debugger = false;
    debug.simulator = true;
    assert_eq!(
        profile.settle_expedition(&debug),
        Err(ProfileError::NonProductRun)
    );

    for level in 0..=MAX_ASCENSION {
        let mut game = profile
            .start_expedition(21, Some(format!("expedition-{level}")), level, false)
            .unwrap();
        assert_eq!(
            profile.settle_expedition(&game),
            Err(ProfileError::ExpeditionInProgress)
        );
        let elite_count = clear_route(&mut game);
        let expected_unlock = (level < MAX_ASCENSION).then_some(level + 1);
        let receipt = profile.settle_expedition(&game).unwrap();
        assert_eq!(receipt.ascension_unlocked, expected_unlock);
        assert_eq!(
            profile.max_ascension_unlocked(),
            (level + 1).min(MAX_ASCENSION)
        );
        assert_eq!(receipt.reward.reached_floor, 10);
        assert_eq!(receipt.reward.floor_reward, 420);
        assert_eq!(receipt.reward.boss_bonus, EXPEDITION_FLOORS * 50);
        assert_eq!(receipt.reward.completion_bonus, 150);
        assert_eq!(receipt.reward.elite_bonus, elite_count * 15);
        assert_eq!(receipt.reward.total, 420 + EXPEDITION_FLOORS * 50 + 150 + elite_count * 15);

        let saved = profile.export_state();
        let mut restored = Profile::restore_state(
            ProfileSave::from_json(&serde_json::to_string(&saved).unwrap()).unwrap(),
        )
        .unwrap();
        assert_eq!(restored.export_state(), saved);
        assert_eq!(restored.settle_expedition(&game).unwrap(), receipt);
        assert_eq!(restored.export_state(), saved);
    }
}

#[test]
fn defeated_runs_credit_evolution_once_even_after_the_piece_leaves_the_roster() {
    use pieces::{AMAZON, QUEEN};
    let mut profile = Profile::new();
    let mut game = Game::new(9).unwrap();
    let starting_queen = game
        .battle
        .player_pieces()
        .iter()
        .find(|piece| piece.kind == QUEEN)
        .unwrap()
        .id;
    game.upgrade_piece(starting_queen, AMAZON, "테스트")
        .unwrap();
    assert!(game
        .upgrade_piece(starting_queen, AMAZON, "테스트")
        .is_err());
    game.remove_roster_piece(starting_queen).unwrap();
    let initial = game.export_state();
    let json = serde_json::to_string(&initial).unwrap();
    let mut restored = Game::restore_state(GameSave::from_json(&json).unwrap()).unwrap();
    assert_eq!(restored.export_state(), initial);
    for run in [&mut game, &mut restored] {
        run.dispatch(Command::AbandonExpedition).unwrap();
    }
    assert_eq!(restored.export_state(), game.export_state());
    let receipt = profile.settle_expedition(&restored).unwrap();
    assert_eq!(receipt.discoveries.len(), 1);
    assert_eq!(receipt.discoveries[0].key.0, "amazon");
    assert_eq!(receipt.discoveries[0].gained, 1);
    assert_eq!(receipt.reward.growth_bonus, 0);
}

#[test]
fn ascension_timer_round_trips_prevents_time_increase_and_resets_for_next_battle() {
    for level in 0..=MAX_ASCENSION {
        let mut game = Game::new_with_profile(19, &ready_profile(), None, level, true).unwrap();
        let id = game.available_nodes()[0];
        game.dispatch(Command::SelectNode { id }).unwrap();
        assert_eq!(
            game.snapshot().battle_time_remaining_ms,
            (level > 0).then_some(180_000)
        );
        if level == 0 {
            assert!(game
                .dispatch(Command::SyncBattleTimer { remaining_ms: 0 })
                .is_err());
            continue;
        }

        let action = game.snapshot().moves.into_iter().next().unwrap();
        game.dispatch(Command::Move {
            from: action.from,
            to: action.to,
            promotion: None,
        })
        .unwrap();
        game.dispatch(Command::SyncBattleTimer {
            remaining_ms: 1_234,
        })
        .unwrap();
        game.dispatch(Command::UndoBattleAction).unwrap();
        game.dispatch(Command::SyncBattleTimer {
            remaining_ms: 180_000,
        })
        .unwrap();
        assert_eq!(game.snapshot().battle_time_remaining_ms, Some(1_234));

        let saved = game.export_state();
        let mut restored = Game::restore_state(
            GameSave::from_json(&serde_json::to_string(&saved).unwrap()).unwrap(),
        )
        .unwrap();
        assert_eq!(restored.export_state(), saved);
        let command = Command::SyncBattleTimer { remaining_ms: 0 };
        restored.dispatch(command.clone()).unwrap();
        let mut timed_out = game.clone();
        timed_out.dispatch(command).unwrap();
        assert_eq!(timed_out.export_state(), restored.export_state());
        assert_eq!(restored.phase, RunPhase::Defeat);
        assert_eq!(restored.snapshot().battle_time_remaining_ms, None);
        assert!(!restored.snapshot().can_retry_battle);
        assert_eq!(
            restored.log.last().unwrap(),
            "전투 시간 제한(3분)을 초과했습니다."
        );
        Game::restore_state(restored.export_state()).unwrap();

        game.dispatch(Command::EndTurn).unwrap();
        assert_eq!(game.battle.turn, ENEMY);
        assert!(game
            .dispatch(Command::SyncBattleTimer { remaining_ms: 0 })
            .is_err());
        assert_eq!(game.snapshot().battle_time_remaining_ms, Some(1_234));
        game.debug_finish_battle(PLAYER).unwrap();
        assert_eq!(game.snapshot().battle_time_remaining_ms, None);
        game.dispatch(Command::ContinueReward).unwrap();
        let next = content::dungeons::opening().normal_encounters[0].index;
        game.debug_enter_node(NodeKind::Combat, Some(next)).unwrap();
        assert_eq!(game.snapshot().battle_time_remaining_ms, Some(180_000));
    }
}

#[test]
fn ascension_event_duel_has_its_own_clock_and_times_out_the_expedition() {
    let profile = ready_profile();
    let mut duel = (1..=64)
        .find_map(|seed| {
            let mut game = Game::new_with_profile(seed, &profile, None, 1, true).unwrap();
            game.debug_enter_node(NodeKind::Event, None).unwrap();
            game.nodes.duel.is_some().then_some(game)
        })
        .expect("one seeded event enters an ambush duel");
    assert_eq!(duel.snapshot().battle_time_remaining_ms, Some(180_000));
    duel.dispatch(Command::SyncBattleTimer { remaining_ms: 950 })
        .unwrap();
    let save = duel.export_state();
    let mut restored = Game::restore_state(save.clone()).unwrap();
    assert_eq!(restored.export_state(), save);

    let mut resolved = restored.clone();
    resolved.debug_finish_battle(PLAYER).unwrap();
    assert_eq!(resolved.phase, RunPhase::Event);
    assert_eq!(resolved.snapshot().battle_time_remaining_ms, None);

    let timeout = Command::SyncBattleTimer { remaining_ms: 0 };
    duel.dispatch(timeout.clone()).unwrap();
    restored.dispatch(timeout).unwrap();
    assert_eq!(restored.export_state(), duel.export_state());
    assert_eq!(restored.phase, RunPhase::Defeat);
    assert!(restored.nodes.duel.is_none());
    assert!(restored.event_view().is_none());
    Game::restore_state(restored.export_state()).unwrap();
}

#[test]
fn cumulative_shop_prices_and_floor_revival_survive_resume() {
    let start = |level| Game::new_with_profile(19, &ready_profile(), None, level, true).unwrap();
    let mut base = start(1);
    base.debug_enter_node(NodeKind::Shop, None).unwrap();
    for level in [2, 3] {
        let rules = AscensionRules::for_level(level);
        assert_eq!(rules.enemy_budget_bonus_percent, 15);
        let mut game = start(level);
        game.gold = 200;
        game.debug_enter_node(NodeKind::Shop, None).unwrap();
        for (offer, original) in game.shop_products().iter().zip(base.shop_products()) {
            assert_eq!(offer.offer.product, original.offer.product);
            assert_eq!(offer.offer.price, (original.offer.price * 120 + 50) / 100);
        }
        let reroll = (base.shop_reroll_cost().unwrap() * 120 + 50) / 100;
        assert_eq!(game.shop_reroll_cost(), Some(reroll));
        let save = game.export_state();
        let mut restored = Game::restore_state(
            GameSave::from_json(&serde_json::to_string(&save).unwrap()).unwrap(),
        )
        .unwrap();
        assert_eq!(restored.export_state(), save);
        for run in [&mut game, &mut restored] {
            run.reroll_shop().unwrap();
            assert_eq!(run.gold, 200 - reroll);
        }
        assert_eq!(game.export_state(), restored.export_state());

        let mut game = start(level);
        while game.map.nodes[game.available_nodes()[0]].kind != NodeKind::Boss {
            let id = game.available_nodes()[0];
            game.current_node = Some(id);
            game.path.push(id);
            game.complete_node();
        }
        game.dispatch(Command::SelectNode {
            id: game.available_nodes()[0],
        })
        .unwrap();
        let id = game
            .battle
            .player_pieces()
            .iter()
            .find(|p| !game.battle.is_royal_piece(p.id))
            .unwrap()
            .id;
        game.battle.force_remove(&[id]).unwrap();
        game.debug_finish_battle(PLAYER).unwrap();
        let save = game.export_state();
        let mut restored = Game::restore_state(save.clone()).unwrap();
        assert_eq!(restored.export_state(), save);
        for run in [&mut game, &mut restored] {
            run.dispatch(Command::ContinueReward).unwrap();
            assert_eq!(run.floor, 2);
            assert_eq!(run.battle.piece_position(id).is_some(), level == 2);
        }
        assert_eq!(game.export_state(), restored.export_state());
    }
}
