use chesslayer::content::{
    encounters::{EncounterTier, ENCOUNTERS},
    pieces, Relic,
};
use chesslayer::game::{
    BattleSpec, Command, DebugResources, DebugStatus, EventKind, ExpeditionDebugConfig,
    ExpeditionDebugOp, Game, NodeSpec, RunPhase, SimulatorConfig,
};
use chesslayer::map::NodeKind;
use chesslayer::save::{BattleSave, GameSave, SaveError};
use chesslayer::{ActiveAbilityId, Battle, StatusId, ENEMY, PLAYER};
use serde_json::{json, Value};

fn round_trip(game: &Game) -> Game {
    let original = game.export_state();
    let json = serde_json::to_string(&original).unwrap();
    let saved = GameSave::from_json(&json).unwrap();
    assert_eq!(original, saved);
    let restored = Game::restore_state(saved).unwrap();
    assert_eq!(original, restored.export_state());
    assert!(restored.battle.combat_events().is_empty());
    assert_snapshot_eq(game, &restored);
    restored
}

fn assert_snapshot_eq(original: &Game, restored: &Game) {
    let snapshot = |game: &Game| {
        let mut view = serde_json::to_value(game.snapshot()).unwrap();
        let fields = view.as_object_mut().unwrap();
        for key in ["combat_events", "can_undo", "can_retry_battle"] {
            fields.remove(key);
        }
        view
    };
    let left = snapshot(original);
    let right = snapshot(restored);
    for (key, value) in left.as_object().unwrap() {
        assert_eq!(value, &right[key], "snapshot field {key}");
    }
    assert_eq!(
        left.as_object().unwrap().len(),
        right.as_object().unwrap().len()
    );
}

fn apply_both(game: &mut Game, restored: &mut Game, command: Command) {
    let desc = serde_json::to_string(&command).unwrap();
    game.dispatch(command.clone())
        .unwrap_or_else(|err| panic!("{desc}: {err}"));
    restored
        .dispatch(command)
        .unwrap_or_else(|err| panic!("{desc}: {err}"));
    assert_eq!(game.export_state(), restored.export_state());
    assert_snapshot_eq(game, restored);
}

fn next(game: &mut Game, command: Command) {
    let mut restored = round_trip(game);
    apply_both(game, &mut restored, command);
}

fn debug(config: Value) -> Game {
    let mut setup = json!({ "seed": 41, "floor": 1, "gold": 1000 });
    setup
        .as_object_mut()
        .unwrap()
        .extend(config.as_object().unwrap().clone());
    Game::new_expedition_debugger(&serde_json::from_value::<ExpeditionDebugConfig>(setup).unwrap())
        .unwrap()
}

fn enter(game: &mut Game, kind: NodeKind, spec: Option<NodeSpec>) {
    game.debug_apply(ExpeditionDebugOp::EnterNode { kind, spec })
        .unwrap();
}

fn tier_index(tier: EncounterTier) -> usize {
    chesslayer::content::encounters::campaign_definitions()
        .find(|definition| definition.floor == 1 && definition.tier == tier)
        .unwrap()
        .index
}

fn simulator(encounter: usize, seed: u32) -> Game {
    Game::new_simulator(&SimulatorConfig {
        encounter,
        seed,
        relics: vec![Relic::IceCream],
        upgrades: vec![],
    })
    .unwrap()
}

fn event(game: &mut Game, kind: EventKind) {
    enter(game, NodeKind::Event, Some(NodeSpec::Event { kind }));
}

fn choice(game: &Game, id: impl Into<String>) -> Command {
    Command::EventChoice {
        choice: id.into(),
        instance_id: game.snapshot().event.unwrap().instance_id,
    }
}

fn enemy_ability(from: usize, ability: ActiveAbilityId) -> Command {
    Command::EnemyAbilitySelected {
        from,
        ability,
        targets: vec![],
        copied_kind: None,
    }
}

#[test]
fn start_and_combat_restore_follow_live_commands_and_status_rules() {
    {
        let mut game = Game::new(31).unwrap();
        let node = game.available_nodes()[0];
        next(&mut game, Command::SelectNode { id: node });
        assert_eq!(game.phase, RunPhase::Combat);
        next(&mut game, Command::EndTurn);
        if game.phase == RunPhase::Combat && game.battle.turn == ENEMY {
            next(&mut game, Command::EnemyStep);
        }
    }
}

#[test]
fn promotion_spends_the_source_cost_then_uses_the_new_kind_after_restore() {
    let mut game = debug(json!({
        "roster": {
            "replace_all": true, "king_id": 4,
            "upsert": [{ "id": 4, "kind": pieces::PAWN, "position": { "file": 0, "rank": 1 } }]
        }
    }));
    enter(
        &mut game,
        NodeKind::Elite,
        Some(NodeSpec::Battle(BattleSpec {
            encounter: Some(tier_index(EncounterTier::Elite)),
            ..BattleSpec::default()
        })),
    );
    let opening = game.snapshot();
    let pawn = opening.pieces.iter().find(|piece| piece.id == 4).unwrap();
    assert!(pawn.royal);
    assert_eq!((pawn.kind, pawn.move_mana_cost), (pieces::PAWN, Some(1)));
    let promotion = opening
        .moves
        .iter()
        .find(|movement| {
            movement.from == 8
                && movement.to == 0
                && movement
                    .promotion
                    .as_ref()
                    .is_some_and(|target| target.kind == pieces::QUEEN)
        })
        .unwrap();
    assert_eq!(promotion.mana_cost, pawn.move_mana_cost);
    next(
        &mut game,
        Command::Move { from: 8, to: 0, promotion: Some(pieces::QUEEN) },
    );
    assert_eq!(game.battle.mana(), Some(3));

    let promoted = game.snapshot();
    let queen = promoted.pieces.iter().find(|piece| piece.id == 4).unwrap();
    assert!(queen.royal);
    assert_eq!((queen.kind, queen.move_mana_cost), (pieces::QUEEN, Some(3)));
    let roster = promoted.next_battle_pieces
        .iter()
        .find(|piece| piece.id == 4)
        .unwrap();
    assert_eq!((roster.kind, roster.move_mana_cost), (pieces::PAWN, Some(1)));
    let movement = promoted.moves
        .iter()
        .find(|movement| (movement.from, movement.to) == (0, 8))
        .unwrap();
    assert_eq!(movement.mana_cost, queen.move_mana_cost);
    next(&mut game, Command::Move { from: 0, to: 8, promotion: None });
    assert_eq!(game.battle.mana(), Some(0));
}

#[test]
fn independent_battle_restores_with_programs_and_live_rng() {
    let mut battle = Battle::new(chesslayer::BattleStart {
        players: vec![chesslayer::PlayerPiece {
            id: 1,
            kind: pieces::GAMBLER,
            origin: chesslayer::Position::new(4, 6),
            position: Some(chesslayer::Position::new(4, 6)),
            moved: false,
            upgrades: vec![],
            persistent: [("royal".into(), 1)].into(),
            random_abilities: vec![],
        }],
        encounter: chesslayer::Encounter {
            royal_id: 100,
            additional_royal_ids: vec![],
            enemies: vec![chesslayer::EnemyPiece {
                id: 100,
                kind: pieces::KING,
                position: chesslayer::Position::new(4, 0),
                stats_override: None,
            }],
        },
    })
    .unwrap();
    let state = battle.export_state();
    let mut restored = Battle::restore_state(
        BattleSave::from_json(&serde_json::to_string(&state).unwrap()).unwrap(),
    )
    .unwrap();
    assert_eq!(restored.export_state(), state);
    assert_eq!(
        battle
            .legal_actions(chesslayer::Position::new(4, 6))
            .unwrap(),
        restored
            .legal_actions(chesslayer::Position::new(4, 6))
            .unwrap()
    );
    for _ in 0..4 {
        battle.end_turn().unwrap();
        restored.end_turn().unwrap();
        assert_eq!(restored.export_state(), battle.export_state());
    }
    assert_ne!(
        state.state.mechanics.rng,
        battle.export_state().state.mechanics.rng
    );
}

#[test]
fn timed_battles_keep_intents_extra_cells_and_time_stop() {
    for (encounter_id, seed, ability) in [
        ("mono-3F-E02", 17, ActiveAbilityId::SpaceExpansion),
        ("mono-3F-E03", 7, ActiveAbilityId::TimeStop),
    ] {
        let encounter = ENCOUNTERS
            .iter()
            .find(|encounter| encounter.id == encounter_id)
            .unwrap();
        let mut game = simulator(encounter.index, seed);
        next(&mut game, Command::EndTurn);
        next(&mut game, enemy_ability(4, ability));
        assert!(game.battle.subspace().is_some() || game.battle.time_stop().is_some());
        if game.battle.turn == ENEMY {
            next(&mut game, Command::EnemyStep);
        } else {
            next(&mut game, Command::EndTurn);
        }
        game.debug_finish_battle(PLAYER).unwrap();
        assert_eq!(game.phase, RunPhase::Victory);
        round_trip(&game);
    }
    round_trip(&simulator(1000, 17));
}

#[test]
fn shop_rest_and_rewards_preserve_inventory_stock_and_cursors() {
    let mut game = debug(json!({}));
    enter(&mut game, NodeKind::Rest, None);
    let rest = serde_json::to_value(game.export_state()).unwrap();
    assert!(!rest["current"]["nodes"]["rest"]["recruit_offers"]
        .as_array()
        .unwrap()
        .is_empty());
    next(
        &mut game,
        Command::RestRecruit { offer_index: 0, cell: 48, replace_id: None },
    );
    next(&mut game, Command::RestSkip);
    event(&mut game, EventKind::Shop);
    let item = game
        .shop_products()
        .into_iter()
        .find(|offer| {
            matches!(
                offer.offer.product,
                chesslayer::game::ShopProduct::Item { .. }
            )
        })
        .unwrap();
    next(&mut game, Command::ShopBuy { index: item.index });
    assert!(game.shop_products()[item.index].purchased);
    next(&mut game, Command::ShopReroll);
    next(&mut game, Command::ShopLeave);
    enter(&mut game, NodeKind::Combat, None);
    game.debug_finish_battle(PLAYER).unwrap();
    let rewards = serde_json::to_value(game.export_state()).unwrap();
    let reward = &rewards["current"]["nodes"]["reward"]["offers"][0]["reward"];
    assert_eq!(reward["type"], "item");
    let id = game.reward_offers()[0].id;
    next(&mut game, Command::ClaimRewardOffer { id });
    assert!(game.reward_offers()[0].is_claimed());
    let node = game.current_node.unwrap();
    next(&mut game, Command::ContinueReward);
    next(&mut game, Command::SelectNode { id: node });
    assert!(game.reward_offers()[0].is_claimed());
}

#[test]
fn duel_restores_both_boards_and_resolves_the_original_visit() {
    let mut game = debug(json!({}));
    event(&mut game, EventKind::Ambush);
    assert_eq!(game.phase, RunPhase::Combat);
    let mut saved = serde_json::to_value(game.export_state()).unwrap();
    let nodes = &mut saved["current"]["nodes"];
    nodes["duel"]["instance_id"] = json!(0);
    let invalid = GameSave::from_json(&saved.to_string()).unwrap();
    assert!(
        matches!(Game::restore_state(invalid), Err(SaveError::InvalidReference { path, .. }) if path.ends_with("nodes.duel.instance_id"))
    );
    let restored = round_trip(&game);
    for winner in [PLAYER, ENEMY] {
        let (mut live, mut loaded) = (game.clone(), restored.clone());
        live.debug_finish_battle(winner).unwrap();
        loaded.debug_finish_battle(winner).unwrap();
        assert_eq!(live.export_state(), loaded.export_state());
        assert_snapshot_eq(&live, &loaded);
        assert_eq!(live.phase, RunPhase::Event);
        assert!(live.export_state().current.nodes.duel.is_none());
        let command = choice(&live, "continue");
        apply_both(&mut live, &mut loaded, command);
    }

    let mut loaded = restored;
    apply_both(
        &mut game,
        &mut loaded,
        Command::Move {
            from: 52,
            to: 51,
            promotion: None,
        },
    );
    assert_eq!(game.battle.mana(), Some(1));
    apply_both(&mut game, &mut loaded, Command::EndTurn);
    apply_both(&mut game, &mut loaded, Command::EnemyStep);
    assert_eq!(game.phase, RunPhase::Event);
    assert!(matches!(
        game.snapshot().event.unwrap().service,
        chesslayer::game::EventService::Duel {
            won: Some(false),
            ..
        }
    ));
}

#[test]
fn boss_reward_and_floor_transition_keep_progress_and_next_map() {
    let mut game = debug(json!({ "floor": 5 }));
    game.debug_jump(5, game.map.rows - 1).unwrap();
    let id = game.available_nodes()[0];
    assert_eq!(game.map.nodes[id].kind, NodeKind::Boss);
    next(&mut game, Command::SelectNode { id });
    game.debug_finish_battle(PLAYER).unwrap();
    let map = game.map.clone();
    next(&mut game, Command::ContinueReward);
    assert_eq!(game.floor, 6);
    assert_ne!(game.map, map);
    assert_eq!(game.available_nodes(), game.map.starts());
    assert!(game.export_state().checkpoint.is_none());
    assert_eq!(game.bosses_defeated, 1);
    let id = game.available_nodes()[0];
    next(&mut game, Command::SelectNode { id });
    assert_eq!(game.floor, 6);
}

#[test]
fn debugger_checkpoint_restores_authored_map_and_diagnostics() {
    let encounter = tier_index(EncounterTier::Normal);
    let mut game = debug(json!({
            "inventory": { "imperfect_evolution_stone": 2 },
            "statuses": [{ "id": 5, "status": "pest", "stacks": 2 }],
            "map": {
                "boss_policy": "follow_edges",
                "nodes": [
                    { "id": 0, "row": 0, "lane": 2, "kind": "combat", "next": [1],
                      "spec": { "type": "battle", "encounter": encounter, "rewards": [], "arbiter": true } },
                    { "id": 1, "row": 1, "lane": 2, "kind": "rest", "next": [], "spec": null }
                ]
            }
        }),
    );
    let entry = game.available_nodes()[0];
    next(&mut game, Command::SelectNode { id: entry });
    game.debug_apply(ExpeditionDebugOp::SetResources(DebugResources {
        gold: Some(777),
        ..Default::default()
    }))
    .unwrap();
    game.debug_apply(ExpeditionDebugOp::SetStatus(DebugStatus {
        id: game.battle.king_id(),
        status: StatusId::Hunger,
        stacks: 9,
        ignore_cap: true,
    }))
    .unwrap();
    let mut restored = round_trip(&game);
    assert!(restored.export_state().checkpoint.is_some());
    game.debug_apply(ExpeditionDebugOp::RestartNode).unwrap();
    restored
        .debug_apply(ExpeditionDebugOp::RestartNode)
        .unwrap();
    assert_eq!(game.export_state(), restored.export_state());
    assert_eq!(game.gold, 1000);
    assert_ne!(game.battle.status(game.battle.king_id()).hunger, 9);
}

#[test]
fn header_validation_precedes_the_body_and_applies_to_nested_battles() {
    let game = Game::new(41).unwrap();
    let mut state = game.export_state();
    let correct = state.header.clone();
    state.header.game_version = "diagnostic-only".into();
    assert!(Game::restore_state(state.clone()).is_ok());

    state.header.schema_version += 1;
    state.header.ruleset_id = "different".into();
    assert!(matches!(
        Game::restore_state(state.clone()),
        Err(SaveError::UnsupportedSchema { .. })
    ));
    let bad_body = json!({ "header": state.header, "current": 0 }).to_string();
    assert!(matches!(
        GameSave::from_json(&bad_body),
        Err(SaveError::UnsupportedSchema { .. })
    ));
    state.header.schema_version = correct.schema_version;
    assert!(matches!(
        Game::restore_state(state.clone()),
        Err(SaveError::RulesetMismatch { .. })
    ));
    state.header = correct;
    state.current.battle.header.ruleset_id = "different".into();
    assert!(matches!(
        Game::restore_state(state),
        Err(SaveError::RulesetMismatch { .. })
    ));
}

#[test]
fn rejects_missing_or_inconsistent_state_without_mutating_the_live_game() {
    let game = Game::new(41).unwrap();
    let original = game.export_state();
    let mut wrong = original.clone();
    wrong.current.map.nodes[0].encounter = Some("missing-encounter".into());
    assert!(
        matches!(Game::restore_state(wrong), Err(SaveError::MissingDefinition { path, .. }) if path.ends_with("map.nodes[0].encounter"))
    );
    let mut wrong = original.clone();
    let occupied = wrong
        .current
        .battle
        .state
        .board
        .cells
        .iter()
        .flatten()
        .next()
        .cloned()
        .unwrap();
    wrong.current.battle.state.board.cells[30] = Some(occupied);
    assert!(matches!(
        Game::restore_state(wrong),
        Err(SaveError::DuplicateId { .. })
    ));

    let mut json = serde_json::to_value(&original).unwrap();
    json["current"]["rng"]["data"] = json!("0000000000000000");
    assert!(matches!(
        GameSave::from_json(&json.to_string()),
        Err(SaveError::InvalidRng { .. })
    ));
    let mut json = serde_json::to_value(&original).unwrap();
    json.as_object_mut().unwrap().remove("checkpoint");
    assert!(matches!(
        GameSave::from_json(&json.to_string()),
        Err(SaveError::Decode { .. })
    ));
    assert_eq!(game.export_state(), original);
}

#[test]
fn queued_piece_reactions_restore_the_source_and_apply_in_order() {
    use chesslayer::{BattleOptions, BattleStart, Encounter, EnemyPiece, PlayerPiece, Position};
    let at = Position::new;
    let player = |id, kind, position| PlayerPiece {
        id,
        kind,
        origin: position,
        position: Some(position),
        moved: false,
        upgrades: vec![],
        persistent: if id == 1 { [("royal".into(), 1)].into() } else { Default::default() },
        random_abilities: vec![],
    };
    let enemy = |id, kind, position| EnemyPiece { id, kind, position, stats_override: None };
    let mut battle = Battle::with_options(
        BattleStart {
            players: vec![
                player(1, pieces::KING, at(7, 7)),
                player(2, pieces::INVITING_FOLLOWER, at(3, 1)),
            ],
            encounter: Encounter {
                enemies: vec![
                    enemy(100, pieces::KING, at(5, 0)),
                    enemy(101, pieces::PAWN, at(4, 1)),
                    enemy(102, pieces::PAWN, at(7, 3)),
                    enemy(103, pieces::CORPSE, at(3, 0)),
                ],
                royal_id: 100,
                additional_royal_ids: vec![],
            },
        },
        BattleOptions {
            actions_per_turn: 2,
            ..Default::default()
        },
        &mut chesslayer::content::Rng::new(0),
    )
    .unwrap();
    let capture = battle
        .legal_actions(at(3, 1))
        .unwrap()
        .into_iter()
        .find(|action| action.first.move_to == at(3, 0))
        .unwrap();
    battle.apply_piece_action(&capture).unwrap();

    let saved = battle.export_state();
    assert_eq!(saved.state.mechanics.choices.len(), 2);
    let mut restored = Battle::restore_state(
        BattleSave::from_json(&serde_json::to_string(&saved).unwrap()).unwrap(),
    )
    .unwrap();
    assert_eq!(restored.export_state(), saved);
    for target in [101, 102] {
        assert_eq!(
            battle.pending_choice().unwrap().targets,
            restored.pending_choice().unwrap().targets
        );
        battle.resolve_choice(target).unwrap();
        restored.resolve_choice(target).unwrap();
        assert_eq!(battle.export_state(), restored.export_state());
    }
    assert_eq!(restored.status(101).hunger, 1);
    assert!(restored.piece_position(102).is_none());
    assert!(restored.pending_choice().is_none());
    assert_eq!(restored.turn, ENEMY);
}

#[test]
fn boss_search_request_preserves_free_search_and_revival_context() {
    use chesslayer::save::{BattleSearchRequest, SearchTicket};
    let encounter = ENCOUNTERS
        .iter()
        .find(|definition| {
            definition.tier == EncounterTier::Boss
                && definition
                    .encounter()
                    .enemies
                    .iter()
                    .any(|piece| piece.kind == pieces::TRIBAL_DICTATOR)
        })
        .unwrap();
    let mut run = debug(json!({ "seed": 17 }));
    run.debug_enter_node(NodeKind::Boss, Some(encounter.index))
        .unwrap();
    let simulator = simulator(encounter.index, 17);
    for (mut game, revives) in [(run, true), (simulator, false)] {
        let ticket = SearchTicket {
            session_id: u64::MAX,
            revision: 12,
            request_id: 19,
        };
        assert!(game.battle_search_request(ticket).is_err());
        game.dispatch(Command::EndTurn).unwrap();
        let mut loaded = round_trip(&game);
        for actions_left in [2, 1] {
            assert_eq!(game.battle.actions_left(), actions_left);
            let start = game.export_state();
            let search = game.battle_search_request(ticket).unwrap();
            assert_eq!(search, loaded.battle_search_request(ticket).unwrap());
            assert_eq!(search.victory_revives_roster, revives);
            assert_eq!(search.remaining_intents, None);
            let wire = serde_json::to_string(&search).unwrap();
            let response = BattleSearchRequest::from_json(&wire)
                .unwrap()
                .recommend()
                .unwrap();
            assert_eq!(ticket, response.ticket);
            let live = game.enemy_battle_recommendation().unwrap();
            assert_eq!(
                serde_json::to_value(live).unwrap(),
                serde_json::to_value(&response.recommendation).unwrap()
            );
            assert_eq!(game.export_state(), start);
            let command = response
                .recommendation
                .unwrap_or(Command::EnemyStepSelected {
                    from: None,
                    index: None,
                });
            game.dispatch(Command::EnemyStep).unwrap();
            loaded.dispatch(command).unwrap();
            assert_eq!(game.export_state(), loaded.export_state());
            assert_snapshot_eq(&game, &loaded);
            if game.battle.turn != ENEMY || game.battle.pending_choice().is_some() {
                break;
            }
        }
    }
}

#[test]
fn reserved_enemy_moves_round_trip_before_and_during_the_next_enemy_turn() {
    use chesslayer::save::{BattleSearchRequest, SearchTicket};
    use chesslayer::Position;

    let mut game = simulator(19, 17);
    game.dispatch(Command::EndTurn).unwrap();
    let from = Position::new(3, 1);
    let corpse = Position::new(3, 2);
    let capture = game
        .battle
        .legal_actions(from)
        .unwrap()
        .iter()
        .position(|action| action.first.take == corpse)
        .unwrap();
    game.dispatch(Command::EnemyStepSelected {
        from: Some(11),
        index: Some(capture),
    })
    .unwrap();
    assert_eq!(game.battle.turn, PLAYER);
    let reserved = game.export_state().current.battle.state.mechanics;
    assert!(reserved.pending_enemy_blessing);
    assert_eq!(reserved.pending_enemy_guest_moves, 1);
    assert_eq!(reserved.enemy_bonus_moves, 0);
    let mut restored = round_trip(&game);
    apply_both(&mut game, &mut restored, Command::EndTurn);
    let active = game.export_state().current.battle.state.mechanics;
    assert!(!active.pending_enemy_blessing);
    assert_eq!(active.pending_enemy_guest_moves, 0);
    assert_eq!(active.enemy_bonus_moves, 4);
    assert_eq!(game.battle.actions_left(), 5);
    apply_both(&mut game, &mut restored, Command::EnemyStep);

    let ticket = SearchTicket {
        session_id: 1,
        revision: 1,
        request_id: 1,
    };
    for remaining in (1..=4).rev() {
        assert_eq!(game.battle.turn, ENEMY);
        assert_eq!(game.battle.actions_left(), remaining);
        let request = game.battle_search_request(ticket).unwrap();
        assert_eq!(request.remaining_intents, None);
        if remaining == 3 {
            restored = round_trip(&game);
            let wire = serde_json::to_string(&request).unwrap();
            let response = BattleSearchRequest::from_json(&wire)
                .unwrap()
                .recommend()
                .unwrap();
            assert_eq!(
                serde_json::to_value(response.recommendation).unwrap(),
                serde_json::to_value(game.enemy_battle_recommendation().unwrap()).unwrap()
            );
        }

        // Spend each extra slot with a piece other than the original captor.
        let (cell, index) = (0..24)
            .filter_map(|cell| {
                let from = Position::new((cell % 8) as i32, (cell / 8) as i32);
                let piece = game.battle.board.piece_at(from).ok().flatten()?;
                if piece.owner != ENEMY || from == corpse {
                    return None;
                }
                let index = game
                    .battle
                    .legal_actions(from)
                    .ok()?
                    .iter()
                    .position(|action| {
                        action.continuation.is_empty()
                            && action.first.effect == chesslayer::Effect::Move
                            && action.first.move_to.rank <= 3
                    })?;
                Some((cell, index))
            })
            .next()
            .unwrap();
        apply_both(
            &mut game,
            &mut restored,
            Command::EnemyStepSelected {
                from: Some(cell),
                index: Some(index),
            },
        );
    }
    assert_eq!(game.battle.turn, PLAYER);
}

#[test]
fn status_rng_and_resources_match_during_the_next_combat_command() {
    let mut game = debug(json!({}));
    enter(&mut game, NodeKind::Combat, None);
    let id = game.battle.king_id();
    game.debug_apply(ExpeditionDebugOp::SetStatus(DebugStatus {
        id,
        status: StatusId::Pest,
        stacks: 3,
        ignore_cap: false,
    }))
    .unwrap();
    let before = game.export_state();
    assert_eq!(game.battle.status(id).pest, 3);
    next(&mut game, Command::EndTurn);
    assert_ne!(
        game.export_state().current.battle.state.mechanics.rng,
        before.current.battle.state.mechanics.rng
    );
    assert_ne!(game.battle.status(id).pest, 3);
}

#[test]
fn event_service_revision_and_random_growth_survive_resume() {
    let mut game = debug(json!({ "inventory": { "imperfect_evolution_stone": 3 } }),
    );
    event(&mut game, EventKind::Blacksmith);
    let instance_id = game.snapshot().event.unwrap().instance_id;
    let evolve = |revision| Command::EventAction {
        instance_id, revision,
        action: chesslayer::game::EventAction::Evolve {
            piece_id: 4, target: pieces::AMAZON,
            stone: chesslayer::game::EvolutionStoneKind::Imperfect, count: 1,
        },
    };
    let before = game.export_state();
    next(&mut game, evolve(0));
    assert_ne!(game.export_state().current.rng, before.current.rng);
    assert_eq!(game.inventory().quantity("imperfect_evolution_stone"), 2);
    let mut restored = round_trip(&game);
    let state = game.export_state();
    let error = game.dispatch(evolve(0)).unwrap_err();
    assert_eq!(restored.dispatch(evolve(0)).unwrap_err(), error);
    assert_eq!(game.export_state(), state);
    let leave = choice(&game, "leave");
    apply_both(&mut game, &mut restored, leave);
}

#[test]
fn treasure_round_trips() {
    let mut game = Game::new(41).unwrap();
    game.debug_enter_node(NodeKind::Treasure, None).unwrap();
    assert!(game.snapshot().node_reward.is_some());
    next(&mut game, Command::ClaimTreasure);
    assert_eq!(game.relics.len(), 1);

    round_trip(&game);
}

#[test]
fn ability_cooldown_round_trips_and_advances_across_turns() {
    let mut game = debug(json!({
        "roster": {
            "replace_all": true,
            "upsert": [
                { "id": 4, "kind": pieces::KING, "origin": { "file": 4, "rank": 7 }, "position": { "file": 4, "rank": 7 } },
                { "id": 5, "kind": pieces::MORTAR, "origin": { "file": 3, "rank": 5 }, "position": { "file": 3, "rank": 5 } }
            ]
        }
    }));
    enter(&mut game, NodeKind::Combat, Some(NodeSpec::Battle(BattleSpec {
        custom_encounter: None,
        encounter: Some(0),
        rewards: None,
        rules_floor: None,
        arbiter: None,
    })));
    let target = game
        .snapshot()
        .abilities
        .iter()
        .find(|ability| ability.piece_id == 5 && ability.id == ActiveAbilityId::Shoot)
        .unwrap()
        .targets[0]
        .cell;
    let opening = game.export_state();
    let shoot = Command::UseAbility {
        from: 43,
        ability: ActiveAbilityId::Shoot,
        targets: vec![target],
        copied_kind: None,
    };
    next(&mut game, shoot.clone());
    assert_eq!(game.battle.ability_cooldown(5, ActiveAbilityId::Shoot), 3);
    let after_shot = game.export_state();
    game.dispatch(Command::UndoBattleAction).unwrap();
    assert_eq!(game.export_state(), opening);
    assert!(game.battle.combat_events().is_empty());
    game.dispatch(shoot).unwrap();
    assert_eq!(game.export_state(), after_shot);

    // Round-trip while on cooldown (manual end turn -> enemy turn -> player turn decrements 3 -> 2).
    let mut restored = round_trip(&game);
    assert_eq!(
        restored.battle.ability_cooldown(5, ActiveAbilityId::Shoot),
        3
    );
    apply_both(&mut game, &mut restored, Command::EndTurn);
    assert_eq!(game.battle.ability_cooldown(5, ActiveAbilityId::Shoot), 3);
    apply_both(&mut game, &mut restored, Command::EnemyStep);
    assert_eq!(game.battle.ability_cooldown(5, ActiveAbilityId::Shoot), 2);
    assert_eq!(
        restored.battle.ability_cooldown(5, ActiveAbilityId::Shoot),
        2
    );

    // Reject zero or duplicate cooldown entries on restore.
    let mut zero_cd = game.export_state();
    zero_cd.current.battle.state.mechanics.ability_cooldowns[0].remaining = 0;
    assert!(matches!(
        Game::restore_state(zero_cd),
        Err(SaveError::InvalidState { .. })
    ));

    let mut dup_cd = game.export_state();
    let copy = dup_cd.current.battle.state.mechanics.ability_cooldowns[0].clone();
    dup_cd.current.battle.state.mechanics.ability_cooldowns.push(copy);
    assert!(matches!(
        Game::restore_state(dup_cd),
        Err(SaveError::DuplicateId { .. })
    ));
}

#[test]
fn copied_shot_keeps_its_cooldown_metadata_after_use() {
    let mut game = debug(json!({
        "roster": {
            "upsert": [{
                "id": 5, "kind": pieces::TRIBAL_DICTATOR,
                "origin": { "file": 4, "rank": 2 }, "position": { "file": 4, "rank": 2 }
            }]
        }
    }));
    enter(
        &mut game,
        NodeKind::Combat,
        Some(NodeSpec::Battle(BattleSpec {
            custom_encounter: None,
            encounter: Some(25),
            rewards: None,
            rules_floor: None,
            arbiter: None,
        })),
    );
    game.dispatch(Command::UseAbility {
        from: 20,
        ability: ActiveAbilityId::BossShot,
        targets: vec![19],
        copied_kind: None,
    })
    .unwrap();
    assert_eq!(game.battle.absorbed_kinds(5), [pieces::RIFLEMAN]);

    game.dispatch(Command::EndTurn).unwrap();
    while game.snapshot().turn == ENEMY {
        game.dispatch(Command::EnemyStep).unwrap();
    }
    let snapshot = game.snapshot();
    let shot = snapshot
        .abilities
        .iter()
        .find(|ability| ability.piece_id == 5 && ability.copied_kind == Some(pieces::RIFLEMAN))
        .unwrap();
    game.dispatch(Command::UseAbility {
        from: 20,
        ability: ActiveAbilityId::Shoot,
        targets: vec![shot.targets[0].cell],
        copied_kind: Some(pieces::RIFLEMAN),
    })
    .unwrap();
    let snapshot = game.snapshot();
    let actor = snapshot.pieces.iter().find(|piece| piece.id == 5).unwrap();
    let info = actor
        .active_ability_info
        .iter()
        .find(|ability| {
            ability.id == ActiveAbilityId::Shoot && ability.copied_kind == Some(pieces::RIFLEMAN)
        })
        .unwrap();
    let cooldown = actor
        .ability_cooldowns
        .iter()
        .find(|ability| {
            ability.id == ActiveAbilityId::Shoot && ability.copied_kind == Some(pieces::RIFLEMAN)
        })
        .unwrap();
    assert_eq!(info.mana_cost, 0);
    assert_eq!(
        (info.cooldown, cooldown.cooldown, cooldown.remaining),
        (1, 1, 1)
    );
}

#[test]
fn visit_limit_flags_round_trip_and_stay_enforced_after_restore() {
    // 1. Rest: revive_done and evolve_done persist.
    let mut rest_game = debug(json!({
        "gold": 200,
        "inventory": { "perfect_evolution_stone": 2 },
        "roster": {
            "replace_all": true,
            "upsert": [
                { "id": 4, "kind": pieces::QUEEN, "origin": { "file": 3, "rank": 7 }, "position": { "file": 3, "rank": 7 } },
                { "id": 5, "kind": pieces::KING, "origin": { "file": 4, "rank": 7 }, "position": { "file": 4, "rank": 7 } },
                { "id": 6, "kind": pieces::PAWN, "origin": { "file": 0, "rank": 6 }, "position": null },
                { "id": 7, "kind": pieces::PAWN, "origin": { "file": 1, "rank": 6 }, "position": null }
            ]
        }
    }));
    enter(&mut rest_game, NodeKind::Rest, None);
    next(&mut rest_game, Command::RestRevive { id: 6 });
    next(
        &mut rest_game,
        Command::Evolve {
            piece_id: 4,
            target: pieces::AMAZON,
            stone: chesslayer::game::EvolutionStoneKind::Perfect,
            count: 1,
        },
    );
    let mut rest_loaded = round_trip(&rest_game);
    let rest_hub = rest_loaded.snapshot().rest.unwrap();
    assert!(rest_hub.revive_done && rest_hub.evolve_done);
    assert!(rest_loaded.dispatch(Command::RestRevive { id: 7 }).is_err());
    assert!(rest_loaded
        .dispatch(Command::Evolve {
            piece_id: 4,
            target: pieces::TEMPEST_QUEEN,
            stone: chesslayer::game::EvolutionStoneKind::Perfect,
            count: 1,
        })
        .is_err());

    // 2. Enhancement event: remaining == 0 persists.
    let mut event_game = debug(json!({
        "inventory": { "perfect_evolution_stone": 2 }
    }));
    event(&mut event_game, EventKind::Enhancement);
    let instance_id = event_game.snapshot().event.unwrap().instance_id;
    next(
        &mut event_game,
        Command::EventAction {
            instance_id,
            revision: 0,
            action: chesslayer::game::EventAction::Evolve {
                piece_id: 4,
                target: pieces::AMAZON,
                stone: chesslayer::game::EvolutionStoneKind::Perfect,
                count: 1,
            },
        },
    );
    let mut event_loaded = round_trip(&event_game);
    let second_action = Command::EventAction {
        instance_id,
        revision: 1,
        action: chesslayer::game::EventAction::Evolve {
            piece_id: 4,
            target: pieces::TEMPEST_QUEEN,
            stone: chesslayer::game::EvolutionStoneKind::Perfect,
            count: 1,
        },
    };
    assert_eq!(
        event_loaded.dispatch(second_action.clone()).unwrap_err(),
        event_game.dispatch(second_action).unwrap_err()
    );

    // 3. Battle reward: recruit_claimed persists.
    let mut reward_game = debug(json!({}));
    enter(&mut reward_game, NodeKind::Combat, None);
    let king = reward_game.battle.king_id();
    for (id, kind, at) in [
        (901, pieces::PAWN, chesslayer::Position::new(4, 3)),
        (902, pieces::KNIGHT, chesslayer::Position::new(4, 2)),
    ] {
        reward_game
            .battle
            .board
            .set_piece(
                at,
                Some(chesslayer::Piece {
                    id,
                    kind,
                    owner: ENEMY,
                }),
            )
            .unwrap();
        let src = reward_game.battle.piece_position(king).unwrap().0;
        let step = chesslayer::ActionStep::new(src, at, at, chesslayer::Effect::TakeMove);
        reward_game
            .battle
            .apply_resolved_effect(&chesslayer::DefaultAction::one(step))
            .unwrap();
    }
    reward_game.debug_finish_battle(PLAYER).unwrap();
    let recruits: Vec<_> = reward_game
        .snapshot()
        .reward_offers
        .into_iter()
        .filter(|o| matches!(o.reward, chesslayer::game::RewardView::Recruit { .. }))
        .map(|o| o.id)
        .collect();
    assert!(recruits.len() >= 2);
    next(
        &mut reward_game,
        Command::Recruit {
            offer_id: recruits[0],
            cell: 48,
            replace_id: None,
        },
    );
    let mut reward_loaded = round_trip(&reward_game);
    assert!(reward_loaded.snapshot().reward_recruit_claimed);
    assert!(reward_loaded
        .dispatch(Command::Recruit {
            offer_id: recruits[1],
            cell: 49,
            replace_id: None,
        })
        .is_err());

    // 4. Shop: piece_bought persists even after reroll.
    let mut shop_game = debug(json!({ "gold": 1000 }));
    enter(&mut shop_game, NodeKind::Shop, None);
    let piece_index = shop_game
        .shop_products()
        .into_iter()
        .find(|o| matches!(o.offer.product, chesslayer::game::ShopProduct::Piece { .. }))
        .unwrap()
        .index;
    next(&mut shop_game, Command::ShopBuy { index: piece_index });
    next(&mut shop_game, Command::ShopReroll);
    let mut shop_loaded = round_trip(&shop_game);
    assert!(shop_loaded.snapshot().shop_roster.unwrap().piece_bought);
    let new_piece_index = shop_loaded
        .shop_products()
        .into_iter()
        .find(|o| matches!(o.offer.product, chesslayer::game::ShopProduct::Piece { .. }))
        .unwrap()
        .index;
    assert_eq!(
        shop_loaded
            .dispatch(Command::ShopBuy {
                index: new_piece_index,
            })
            .unwrap_err(),
        "이번 상점에서는 기물을 1기만 영입할 수 있습니다."
    );
}

#[test]
fn free_move_charges_survive_resume_and_pay_for_one_move_each() {
    let mut game = Game::new(31).unwrap();
    game.dispatch(Command::SelectNode {
        id: game.available_nodes()[0],
    })
    .unwrap();
    let from = game.snapshot().moves[0].from;
    let id = game
        .snapshot()
        .pieces
        .iter()
        .find(|p| p.cell == from)
        .unwrap()
        .id;
    game.battle.stats_mut(id).free_moves = 2;
    game.battle.set_mana(0).unwrap();
    let view = game.snapshot();
    let action = view.moves.iter().find(|m| m.from == from).unwrap();
    assert_eq!(action.mana_cost, Some(0));
    next(
        &mut game,
        Command::Move {
            from,
            to: action.to,
            promotion: None,
        },
    );
    assert_eq!(game.battle.stats(id).free_moves, 1);
    next(&mut game, Command::EndTurn);
    assert_eq!(game.battle.stats(id).free_moves, 0);
}

#[test]
fn debugger_restores_timed_procedural_battle_and_instance_abilities() {
    let mut game = debug(json!({
        "ascension": 3,
        "roster": {"upsert": [{"id": 7, "kind": pieces::PAWN,
            "position": {"file": 0, "rank": 7},
            "random_abilities": ["max_mana_plus_1", "move_mana_minus_1", "attack_plus_2"]}]},
        "map": {"nodes": [{"id": 0, "kind": "combat", "row": 0, "lane": 3, "next": []}]}
    }));
    next(&mut game, Command::SelectNode { id: 0 });
    let snapshot = game.snapshot();
    assert_eq!(snapshot.ascension, 3);
    assert_eq!(snapshot.pieces.iter().find(|p| p.id == 7).unwrap().random_abilities.len(), 3);
    next(&mut game, Command::SyncBattleTimer { remaining_ms: 170_000 });
}

#[test]
fn custom_playtest_openings_survive_the_next_turn() {
    for id in ["pt-swaps-reposition", "pt-drones-fallout", "pt-slaughter-plague", "pt-nova-phoenix"] {
        for enemy in [false, true] {
            let mut game = Game::start_playtest_preset(id, enemy).unwrap();
            next(&mut game, Command::EndTurn);
        }
    }
}

#[test]
fn custom_deployment_restores_before_node_entry_and_applies_neutral_status() {
    let mut game = debug(json!({
        "map": { "nodes": [{
            "id": 0, "row": 0, "lane": 0, "kind": "combat", "next": [],
            "spec": { "type": "battle", "custom_encounter": {
                "royal_id": 100, "additional_royal_ids": [101],
                "enemies": [
                    {"id": 100, "kind": pieces::KING, "position": {"file": 0, "rank": 0}},
                    {"id": 101, "kind": pieces::ROOK, "position": {"file": 1, "rank": 0},
                     "hp": 2, "max_health": 5, "attack": 3},
                    {"id": 102, "kind": pieces::BARRIER, "position": {"file": 2, "rank": 0},
                     "neutral": true}
                ],
                "enemy_statuses": [{"id": 102, "status": StatusId::Ward, "stacks": 1}]
            }}
        }]}
    }));
    next(&mut game, Command::SelectNode { id: 0 });
    let stats = game.battle.stats(101);
    assert_eq!((stats.health, stats.max_health, stats.attack), (2, 5, 3));
    assert!(game.battle.is_royal_piece(101));
    assert_eq!(game.battle.board.cells()[2].unwrap().owner, 2);
    assert!(game.battle.has_ward(102));
    next(&mut game, Command::EndTurn);
}
