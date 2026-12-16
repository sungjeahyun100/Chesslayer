use chesslayer::cards::CardKind;
use chesslayer::content::{
    encounters::{EncounterTier, ENCOUNTERS},
    pieces, Relic,
};
use chesslayer::game::{
    BattleSpec, Command, DebugResources, DebugStatus, EventKind, ExpeditionDebugConfig,
    ExpeditionDebugOp, Game, HeroEventKind, NodeSpec, Progress, RunMode, RunPhase, SimulatorConfig,
};
use chesslayer::map::NodeKind;
use chesslayer::modes;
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
        view.as_object_mut().unwrap().remove("combat_events");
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

fn debug(squad: &str, config: Value) -> Game {
    let mut setup = json!({ "squad": squad, "seed": 41, "floor": 1, "gold": 1000 });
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

fn tier_index(squad: &str, tier: EncounterTier) -> usize {
    modes::definition(squad)
        .unwrap()
        .campaign_encounters()
        .find(|definition| definition.floor == 1 && definition.tier == tier)
        .unwrap()
        .index
}

fn simulator(encounter: usize, seed: u32) -> Game {
    Game::new_simulator(&SimulatorConfig {
        squad: "avenger".into(),
        encounter,
        seed,
        deck: vec![CardKind::PawnOrder; 12],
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
    for squad in ["avenger", "hero"] {
        let mut game = Game::new_run(squad, 31, 1, Progress::default()).unwrap();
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
fn hero_promotion_spends_the_source_cost_then_uses_the_new_kind_after_restore() {
    let mut game = debug("hero", json!({
        "roster": {
            "replace_all": true, "king_id": 4,
            "upsert": [{ "id": 4, "kind": pieces::PAWN, "position": { "file": 0, "rank": 1 } }]
        }
    }));
    enter(
        &mut game,
        NodeKind::Elite,
        Some(NodeSpec::Battle(BattleSpec {
            encounter: Some(tier_index("hero", EncounterTier::Elite)),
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
            persistent: Default::default(),
        }],
        encounter: chesslayer::Encounter {
            royal_id: 100,
            additional_royal_ids: vec![],
            enemies: vec![chesslayer::EnemyPiece {
                id: 100,
                kind: pieces::KING,
                position: chesslayer::Position::new(4, 0),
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
fn ambush_reservation_has_identical_fight_and_bypass_branches() {
    let mut game = debug("avenger", json!({ "deck": ["pawn_order", "pawn_order"] }));
    event(&mut game, EventKind::Ambush);
    let original = game.export_state();
    assert!(original.current.nodes.event.ambush_rng_after_draw.is_some());

    let mut fight = game.clone();
    let command = choice(&fight, "fight");
    next(&mut fight, command);
    assert_eq!(fight.phase, RunPhase::Combat);
    assert_ne!(fight.export_state().current.rng, original.current.rng);
    fight.debug_finish_battle(PLAYER).unwrap();
    next(&mut fight, Command::ContinueReward);

    let command = choice(&game, "bypass");
    next(&mut game, command);
    assert_eq!(game.phase, RunPhase::Map);
    assert_eq!(game.export_state().current.rng, original.current.rng);
}

#[test]
fn double_burn_restores_mid_selection_and_commits_once() {
    let mut game = debug(
        "avenger",
        json!({ "deck": ["pawn_order", "pawn_order", "pawn_order"] }),
    );
    event(&mut game, EventKind::DoubleBurn);
    let command = choice(&game, "1");
    next(&mut game, command);
    assert_eq!(game.card_state().unwrap().deck.len(), 3);
    let mut restored = round_trip(&game);

    let rejected = choice(&game, "1");
    let original = game.export_state();
    assert_eq!(game.dispatch(rejected.clone()), restored.dispatch(rejected));
    assert_eq!(game.export_state(), original);
    let command = choice(&game, "2");
    apply_both(&mut game, &mut restored, command);
    assert_eq!(game.card_state().unwrap().deck.len(), 1);
    let command = choice(&game, "continue");
    next(&mut game, command);
}

#[test]
fn rest_and_reward_upgrade_history_is_persistent_and_ordered() {
    let mut game = Game::new("avenger", 41).unwrap();
    let id = game
        .battle
        .player_pieces()
        .iter()
        .find(|piece| piece.kind == pieces::BISHOP)
        .unwrap()
        .id;
    game.debug_enter_node(
        NodeKind::Combat,
        Some(tier_index("avenger", EncounterTier::Normal)),
    )
    .unwrap();
    game.debug_finish_battle(PLAYER).unwrap();
    game.dispatch(Command::ContinueReward).unwrap();
    game.debug_enter_node(NodeKind::Rest, None).unwrap();
    let illegal = Command::RestUpgrade {
        id,
        target: pieces::KING,
    };
    assert!(game.dispatch(illegal).is_err());
    assert!(game.upgrade_history().is_empty());
    next(
        &mut game,
        Command::RestUpgrade {
            id,
            target: pieces::RIFLEMAN,
        },
    );
    game.debug_enter_node(
        NodeKind::Elite,
        Some(tier_index("avenger", EncounterTier::Elite)),
    )
    .unwrap();
    game.debug_finish_battle(PLAYER).unwrap();
    assert!(game.snapshot().can_claim_upgrade);
    next(
        &mut game,
        Command::ClaimUpgrade {
            id,
            target: pieces::SNIPER,
        },
    );
    let restored = round_trip(&game);
    let snapshot = restored.snapshot();
    let rest = snapshot.upgrade_history;
    let both = snapshot.reward_upgrade_history;
    assert_eq!(
        rest.iter()
            .map(|view| (view.id, view.target))
            .collect::<Vec<_>>(),
        [(id, pieces::RIFLEMAN)]
    );
    assert_eq!(
        both.iter()
            .map(|view| (view.id, view.target))
            .collect::<Vec<_>>(),
        [(id, pieces::RIFLEMAN), (id, pieces::SNIPER)]
    );
}

#[test]
fn hero_shop_rest_and_rewards_preserve_inventory_stock_and_cursors() {
    let mut game = debug("hero", json!({}));
    enter(&mut game, NodeKind::Rest, None);
    let rest = serde_json::to_value(game.export_state()).unwrap();
    assert!(!rest["current"]["nodes"]["hero_rest"]["recruit_offers"]
        .as_array()
        .unwrap()
        .is_empty());
    next(
        &mut game,
        Command::Mode {
            game_mode: "hero".into(),
            command: json!({ "type": "rest_recruit", "offer_index": 0, "cell": 48, "replace_id": null }),
        },
    );
    next(&mut game, Command::RestSkip);
    event(&mut game, EventKind::Hero(HeroEventKind::HeroShop));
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
    assert_eq!(reward["type"], "hero");
    assert_eq!(reward["data"]["type"], "growth_item");
    let id = game.reward_offers()[0].id;
    next(&mut game, Command::ClaimRewardOffer { id });
    assert!(game.reward_offers()[0].is_claimed());
    let node = game.current_node.unwrap();
    next(&mut game, Command::ContinueReward);
    next(&mut game, Command::SelectNode { id: node });
    assert!(game.reward_offers()[0].is_claimed());
}

#[test]
fn hero_duel_restores_both_boards_and_resolves_the_original_visit() {
    let mut game = debug("hero", json!({}));
    event(&mut game, EventKind::Hero(HeroEventKind::HeroAmbush));
    assert_eq!(game.phase, RunPhase::Combat);
    let mut saved = serde_json::to_value(game.export_state()).unwrap();
    let nodes = &mut saved["current"]["nodes"];
    assert_eq!(nodes["event"]["active"]["body"]["type"], "hero");
    assert_eq!(nodes["duel"]["finish"]["type"], "hero_ambush");
    nodes["duel"]["finish"]["data"]["instance_id"] = json!(0);
    let invalid = GameSave::from_json(&saved.to_string()).unwrap();
    assert!(
        matches!(Game::restore_state(invalid), Err(SaveError::InvalidReference { path, .. }) if path.ends_with("nodes.duel.finish"))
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
        game.snapshot().event.unwrap().hero.unwrap().service,
        chesslayer::game::HeroService::Duel {
            won: Some(false),
            ..
        }
    ));
}

#[test]
fn boss_reward_and_floor_transition_keep_progress_and_next_map() {
    for mode in [RunMode::Campaign, RunMode::Endless] {
        let mut game =
            Game::new_run_with_mode("avenger", 41, 1, Progress::default(), mode).unwrap();
        game.debug_enter_node(
            NodeKind::Boss,
            Some(tier_index("avenger", EncounterTier::Boss)),
        )
        .unwrap();
        game.debug_finish_battle(PLAYER).unwrap();
        next(&mut game, Command::ContinueReward);
        assert_eq!(game.floor, 2);
        assert_eq!(game.bosses_defeated, 1);
        let node = game.available_nodes()[0];
        next(&mut game, Command::SelectNode { id: node });
    }
}

#[test]
fn debugger_checkpoint_restores_authored_map_and_diagnostics() {
    let encounter = tier_index("hero", EncounterTier::Normal);
    let mut game = debug(
        "hero",
        json!({
            "mode_state": { "counter": 5 },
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
    let game = Game::new("avenger", 41).unwrap();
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
    let game = Game::new("avenger", 41).unwrap();
    let original = game.export_state();
    let mut wrong = original.clone();
    wrong.current.map.nodes[0].encounter.as_mut().unwrap().0 = "missing-encounter".into();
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
        persistent: Default::default(),
    };
    let enemy = |id, kind, position| EnemyPiece { id, kind, position };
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
fn boss_search_request_preserves_remaining_slots_and_revival_context() {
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
    let mut run = Game::new_run("avenger", 17, 3, Progress::default()).unwrap();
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
        for remaining_slots in [2, 1] {
            let start = game.export_state();
            let search = game.battle_search_request(ticket).unwrap();
            assert_eq!(search, loaded.battle_search_request(ticket).unwrap());
            assert_eq!(search.victory_revives_roster, revives);
            assert_eq!(search.remaining_intents.len(), remaining_slots);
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
    use chesslayer::game::EnemyIntentView;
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
    let announced = game.snapshot().enemy_intents;
    assert_eq!(announced.len(), 5);
    assert_eq!(announced[1..], [EnemyIntentView::Move; 4]);

    let mut restored = round_trip(&game);
    apply_both(&mut game, &mut restored, Command::EndTurn);
    let active = game.export_state().current.battle.state.mechanics;
    assert!(!active.pending_enemy_blessing);
    assert_eq!(active.pending_enemy_guest_moves, 0);
    assert_eq!(active.enemy_bonus_moves, 4);
    assert_eq!(game.battle.actions_left(), 5);
    assert_eq!(game.snapshot().enemy_intents, announced);
    apply_both(&mut game, &mut restored, Command::EnemyStep);

    let ticket = SearchTicket {
        session_id: 1,
        revision: 1,
        request_id: 1,
    };
    for remaining in (1..=4).rev() {
        assert_eq!(game.battle.turn, ENEMY);
        assert_eq!(game.battle.actions_left(), remaining);
        assert_eq!(
            game.snapshot().enemy_intents,
            vec![EnemyIntentView::Move; usize::from(remaining)]
        );
        let request = game.battle_search_request(ticket).unwrap();
        assert_eq!(request.remaining_intents.len(), usize::from(remaining));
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
    assert_eq!(game.snapshot().enemy_intents.len(), 1);
}

#[test]
fn status_rng_and_resources_match_during_the_next_combat_command() {
    let mut game = debug("avenger", json!({ "deck": ["pawn_order", "pawn_order"] }));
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
fn hero_service_revision_and_random_growth_survive_resume() {
    let mut game = debug(
        "hero",
        json!({ "inventory": { "imperfect_evolution_stone": 3 } }),
    );
    event(&mut game, EventKind::Hero(HeroEventKind::HeroBlacksmith));
    let instance_id = game.snapshot().event.unwrap().instance_id;
    let evolve = |revision| Command::Mode {
        game_mode: "hero".into(),
        command: json!({
            "type": "event", "instance_id": instance_id, "revision": revision,
            "action": { "type": "evolve", "piece_id": 4, "target": pieces::TEMPEST_QUEEN, "stone": "imperfect", "count": 1 }
        }),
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
fn treasure_and_explicit_json_null_round_trip() {
    let mut game = Game::new("avenger", 41).unwrap();
    game.debug_enter_node(NodeKind::Treasure, None).unwrap();
    next(&mut game, Command::ClaimTreasure);

    let mut config: ExpeditionDebugConfig = serde_json::from_value(json!({
        "squad": "hero", "seed": 41, "floor": 1
    }))
    .unwrap();
    config.mode_state = Some(Value::Null);
    let game = Game::new_expedition_debugger(&config).unwrap();
    let saved = serde_json::to_value(game.export_state()).unwrap();
    assert_eq!(
        saved["current"]["mode_state"],
        json!({"type": "hero", "data": {"type": "present", "data": null}}),
    );
    assert_eq!(round_trip(&game).mode_state(), Some(&Value::Null));
}

#[test]
fn avenger_visits_preserve_entry_draws_and_resolved_offers() {
    for kind in [
        EventKind::Roulette,
        EventKind::LuckyDay,
        EventKind::UnluckyDay,
        EventKind::Hidden,
        EventKind::Supplies,
        EventKind::Disposal,
        EventKind::RandomBurn,
        EventKind::Restaurant,
    ] {
        let mut game = debug("avenger", json!({ "deck": ["pawn_order", "pawn_order"] }));
        event(&mut game, kind);
        let visit = game.snapshot().event.unwrap();
        let selection = visit
            .choices
            .into_iter()
            .find(|choice| !choice.disabled)
            .unwrap();
        let command = choice(&game, selection.id);
        next(&mut game, command);
        round_trip(&game);
    }
}
