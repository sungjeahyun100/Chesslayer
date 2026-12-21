use super::*;
use crate::content::dungeons::{MONO_ID, OPENING_ID, POLY_ID};
use crate::profile::{
    ClearRewardPolicy, FormationPolicy, Profile, ProfileCurrencies, StartingSlot,
};
use crate::save::ProfileSave;

fn clear_route(game: &mut Game) {
    while game.phase != RunPhase::Victory {
        let is_last_dungeon = !game.route.has_next_dungeon();
        let boss = game.active_dungeon().boss_encounters[0].index;
        game.debug_enter_node(NodeKind::Boss, Some(boss)).unwrap();
        game.debug_finish_battle(PLAYER).unwrap();
        game.dispatch(Command::ContinueReward).unwrap();
        assert_eq!(game.phase == RunPhase::Victory, is_last_dungeon);
    }
}

#[test]
fn ascension_unlocks_only_from_sequential_product_chronicle_clears() {
    let mut profile = Profile::new();
    let policy = ClearRewardPolicy::default();

    for dungeon_id in [OPENING_ID, POLY_ID, MONO_ID] {
        let mut game = Game::new_dungeon_with_profile(
            19,
            dungeon_id,
            &profile,
            Some(dungeon_id.into()),
        )
        .unwrap();
        assert_eq!(game.ascension(), 0);
        clear_route(&mut game);
        let reward = profile
            .prepare_clear_reward_from_game(&game, &policy)
            .unwrap();
        assert_eq!(reward.ascension_unlocked, None);
        assert_eq!(profile.max_ascension_unlocked(), 0);
    }

    assert!(Game::new_chronicle_with_profile(19, &profile, None, 1, false).is_err());
    assert!(Game::new_chronicle_with_profile(19, &profile, None, 4, true).is_err());
    let mut out_of_order =
        Game::new_chronicle_with_profile(19, &profile, Some("out-of-order".into()), 1, true)
            .unwrap();
    clear_route(&mut out_of_order);
    profile
        .prepare_clear_reward_from_game(&out_of_order, &policy)
        .unwrap();
    assert_eq!(profile.max_ascension_unlocked(), 0);

    let mut debug = Game::new_chronicle(20).unwrap();
    clear_route(&mut debug);
    debug.expedition_debugger = true;
    assert!(profile
        .prepare_clear_reward_from_game(&debug, &policy)
        .is_err());
    debug.expedition_debugger = false;
    debug.simulator = true;
    assert!(profile
        .prepare_clear_reward_from_game(&debug, &policy)
        .is_err());
    assert_eq!(profile.max_ascension_unlocked(), 0);

    for level in 0..=MAX_ASCENSION {
        let mut game = Game::new_chronicle_with_profile(
            21,
            &profile,
            Some(format!("chronicle-{level}")),
            level,
            false,
        )
        .unwrap();
        assert!(profile
            .prepare_clear_reward_from_game(&game, &policy)
            .is_err());
        clear_route(&mut game);
        assert_eq!(
            game.expedition_summary().expedition_kind,
            ExpeditionKind::Chronicle
        );
        assert_eq!(game.expedition_summary().ascension, level);
        let expected_unlock = (level < MAX_ASCENSION).then_some(level + 1);
        let reward = profile
            .prepare_clear_reward_from_game(&game, &policy)
            .unwrap();
        assert_eq!(reward.ascension_unlocked, expected_unlock);
        assert_eq!(
            profile.max_ascension_unlocked(),
            (level + 1).min(MAX_ASCENSION)
        );

        let saved = profile.export_state();
        let mut restored = Profile::restore_state(
            ProfileSave::from_json(&serde_json::to_string(&saved).unwrap()).unwrap(),
        )
        .unwrap();
        assert_eq!(restored.export_state(), saved);
        restored
            .prepare_clear_reward_from_game(&game, &policy)
            .unwrap();
        profile
            .prepare_clear_reward_from_game(&game, &policy)
            .unwrap();
        assert_eq!(restored.export_state(), profile.export_state());
        assert_eq!(profile.export_state(), saved);

        if level == 0 {
            let _ = profile.prepare_clear_reward_from_game(&out_of_order, &policy);
            assert_eq!(profile.max_ascension_unlocked(), 1);
        }
    }
}

#[test]
fn ascension_legacy_profile_defaults_to_level_zero() {
    let mut legacy = serde_json::to_value(Profile::new().export_state()).unwrap();
    legacy["header"]["schema_version"] = 4.into();
    legacy
        .as_object_mut()
        .unwrap()
        .remove("max_ascension_unlocked");
    let profile =
        Profile::restore_state(ProfileSave::from_json(&legacy.to_string()).unwrap()).unwrap();
    assert_eq!(profile.max_ascension_unlocked(), 0);
}

#[test]
fn ascension_admission_counts_all_slots_and_keeps_instance_abilities() {
    let mut slots = StartingPosition::default_formation().slots().to_vec();
    for file in 0..5 {
        slots.push(StartingSlot {
            position: Position::new(file, 6),
            kind: pieces::PAWN,
            owned_piece_id: None,
            royal: false,
        });
    }
    let seven = StartingPosition::from_slots(slots.clone()).unwrap();
    assert!(validate_starting_position_for_ascension(&seven, 1).is_ok());
    assert!(matches!(
        validate_starting_position_for_ascension(&seven, 2),
        Err(crate::ascension::AscensionValidationError::TooManyStartingPieces { count: 7, max: 6 })
    ));
    slots.pop();
    assert!(validate_starting_position_for_ascension(
        &StartingPosition::from_slots(slots).unwrap(),
        3
    )
    .is_ok());

    let mut profile = Profile::new();
    profile.developer_set_currencies(ProfileCurrencies {
        join_contracts: 2,
        ..Default::default()
    });
    let id = profile
        .register_owned_piece_with_abilities(
            pieces::KNIGHT,
            vec![RandomAbilityId::AttackPlus1],
            None,
        )
        .unwrap();
    profile
        .use_join_contract(id, Position::new(1, 7), &FormationPolicy::default(), None)
        .unwrap();
    let mut game = Game::new_chronicle_with_profile(19, &profile, None, 3, true).unwrap();
    let id = game.available_nodes()[0];
    game.dispatch(Command::SelectNode { id }).unwrap();
    assert!(game.snapshot().pieces.iter().any(|piece| {
        piece
            .random_abilities
            .contains(&RandomAbilityId::AttackPlus1.view())
    }));
    let id = profile
        .register_owned_piece(pieces::TEMPEST_PAWN, None)
        .unwrap();
    profile
        .use_join_contract(id, Position::new(0, 6), &FormationPolicy::default(), None)
        .unwrap();
    assert!(Game::new_chronicle_with_profile(19, &profile, None, 2, true).is_ok());
    let error = Game::new_chronicle_with_profile(19, &profile, None, 3, true)
        .err()
        .unwrap();
    assert!(error.contains(
        pieces::registry()
            .definition(pieces::TEMPEST_PAWN)
            .unwrap()
            .name
    ));
}

#[test]
fn single_dungeon_ignores_ascension_limits_and_never_starts_timer() {
    let mut profile = Profile::new();
    let policy = FormationPolicy::default();
    let enhanced = profile
        .register_owned_piece(pieces::TEMPEST_PAWN, None)
        .unwrap();
    profile
        .use_join_contract(enhanced, Position::new(0, 6), &policy, None)
        .unwrap();
    for file in 1..6 {
        let pawn = profile.register_owned_piece(pieces::PAWN, None).unwrap();
        profile
            .use_join_contract(pawn, Position::new(file, 6), &policy, None)
            .unwrap();
    }
    assert_eq!(profile.starting_position().slots().len(), 8);

    // Chronicle rejects 8 pieces on ascension 2+ and enhanced piece on ascension 3.
    assert!(Game::new_chronicle_with_profile(19, &profile, None, 2, true).is_err());
    assert!(Game::new_chronicle_with_profile(19, &profile, None, 3, true).is_err());

    // Every single dungeon still starts freely at ascension 0 with no battle timer.
    for dungeon_id in [OPENING_ID, POLY_ID, MONO_ID] {
        let mut game =
            Game::new_dungeon_with_profile(19, dungeon_id, &profile, None).unwrap();
        assert_eq!(game.ascension(), 0);
        let node = game.available_nodes()[0];
        game.dispatch(Command::SelectNode { id: node }).unwrap();
        assert_eq!(game.snapshot().ascension, 0);
        assert_eq!(game.snapshot().battle_time_limit_ms, None);
        assert_eq!(game.snapshot().battle_time_remaining_ms, None);
    }

    // Restoring a non-chronicle save tampered with ascension > 0 is rejected.
    let mut tampered = Game::new_dungeon_with_profile(19, OPENING_ID, &profile, None)
        .unwrap()
        .export_state();
    tampered.current.ascension = 1;
    assert!(Game::restore_state(tampered).is_err());
}

#[test]
fn ascension_timer_round_trips_prevents_time_increase_and_resets_for_next_battle() {
    for level in 0..=MAX_ASCENSION {
        let mut game =
            Game::new_chronicle_with_profile(19, &Profile::new(), None, level, true)
                .unwrap();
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
        let next = game.active_dungeon().normal_encounters[0].index;
        game.debug_enter_node(NodeKind::Combat, Some(next)).unwrap();
        assert_eq!(game.snapshot().battle_time_remaining_ms, Some(180_000));
    }
}

#[test]
fn ascension_event_duel_has_its_own_clock_and_times_out_the_expedition() {
    let profile = Profile::new();
    let mut duel = (1..=64)
        .find_map(|seed| {
            let mut game =
                Game::new_chronicle_with_profile(seed, &profile, None, 1, true).unwrap();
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
