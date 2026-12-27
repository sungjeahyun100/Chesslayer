use chesslayer::content::{encounters::ENCOUNTERS, pieces};
use chesslayer::game::{UpgradeChoice, Game, SimulatorConfig};

fn move_stealth_bishop(game: &mut Game, from: usize, to: usize) {
    use chesslayer::game::Command;
    use chesslayer::{battle_position, BattleAction};

    game.dispatch(Command::EndTurn).unwrap();
    let at = battle_position(from).unwrap();
    let (piece_id, to) = (
        game.battle.board.piece_at(at).unwrap().unwrap().id,
        battle_position(to).unwrap(),
    );
    let index = game
        .battle
        .battle_actions(at)
        .unwrap()
        .into_iter()
        .filter(|action| action.indexed_action().is_some())
        .position(|action| matches!(action, BattleAction::Move(_)) && action.destination() == to)
        .unwrap();
    game.dispatch(Command::EnemyPieceStepSelected { piece_id, index }).unwrap();
}

#[test]
fn stealth_bishop_reveals_and_hides_without_disclosing_boundary_paths() {
    use chesslayer::content::encounters::ENCOUNTERS;
    use chesslayer::game::Command;
    use chesslayer::battle_position;

    let encounter = ENCOUNTERS.iter()
        .find(|encounter| encounter.id == "mono-3F-E09")
        .unwrap();
    let mut config = setup(encounter.index);
    config.relics.clear();
    let mut game = Game::new_simulator(&config).unwrap();
    let enemy = encounter.royal_id;
    let at = battle_position(52).unwrap();
    game.battle.board.set_piece(at, Some(chesslayer::Piece { id: 16, kind: pieces::PAWN, owner: chesslayer::PLAYER })).unwrap();

    let mut worker_game = game.clone();
    worker_game.dispatch(Command::EndTurn).unwrap();
    let recommendation = worker_game.enemy_battle_recommendation().unwrap().unwrap();
    let worker_payload = serde_json::to_value(&recommendation).unwrap();
    assert_eq!(worker_payload["type"], "enemy_piece_step_selected");
    assert_eq!(worker_payload["piece_id"], enemy);
    assert!(worker_payload.get("from").is_none());
    worker_game.dispatch(recommendation).unwrap();

    move_stealth_bishop(&mut game, 4, 25); // e8 to b5
    let quiet = serde_json::to_value(game.snapshot()).unwrap();
    assert_eq!(quiet["concealed_enemies"][0]["key"], "stealth_bishop");
    assert!(quiet["concealed_enemies"][0].get("cell").is_none());
    assert!(quiet["pieces"].as_array().unwrap().iter().all(|piece| piece["id"] != enemy));
    assert!(quiet["combat_events"].as_array().unwrap().is_empty());
    assert_eq!(game.inspect_enemy(25).err(), game.inspect_enemy(0).err());
    assert_eq!(game.battle.piece_position(enemy).unwrap().0, battle_position(25).unwrap());
    assert!(!quiet["log"].as_array().unwrap().last().unwrap().as_str().unwrap().contains("b5"));

    move_stealth_bishop(&mut game, 25, 43); // b5 to d3, into pawn sight
    let revealed = game.snapshot();
    assert!(revealed.concealed_enemies.is_empty());
    assert!(revealed.pieces.iter().any(|piece| piece.id == enemy && piece.cell == 43));
    let inspection = game.inspect_enemy(43).unwrap();
    assert_eq!(inspection.piece_id, enemy);
    assert!(!inspection.moves.is_empty());
    assert!(revealed.combat_events.is_empty());
    assert!(!revealed.log.last().unwrap().contains("b5"));

    let mut hidden_again = game.clone();
    move_stealth_bishop(&mut hidden_again, 43, 25);
    let concealed = hidden_again.snapshot();
    assert_eq!(concealed.concealed_enemies[0].id, enemy);
    assert!(concealed.combat_events.is_empty());
    assert!(!concealed.log.last().unwrap().contains("b5"));
    assert!(hidden_again.inspect_enemy(25).is_err());

    let victim = game.battle.board.piece_at(battle_position(52).unwrap()).unwrap().unwrap().id;
    let mut captured = game.clone();
    move_stealth_bishop(&mut captured, 43, 52); // d3 to e2, both visible
    let impact = serde_json::to_value(captured.snapshot()).unwrap();
    let impact = impact["combat_events"].as_array().unwrap().iter()
        .find(|event| event["kind"] == "action_resolved").unwrap();
    assert_eq!(impact["from"], 43);
    assert_eq!(impact["destination"], 52);
    assert_eq!(impact["hits"][0]["piece_id"], victim);
    assert_eq!(impact["hits"][0]["hp_after"], 0);
    assert_eq!(impact["removals"][0]["cell"], 52);

    game.dispatch(Command::Move { from: 52, to: 43, promotion: None }).unwrap();
    let direct = serde_json::to_value(game.snapshot()).unwrap();
    assert!(direct.get("concealed_enemies").is_none());
    assert!(direct["combat_events"].as_array().unwrap().iter().any(|event|
        event["kind"] == "action_resolved" && event["targets"][0]["piece_id"] == enemy
            && event["result"] == "hit"));
}

fn stealth_scene(allies: &[(u16, usize)], enemy_at: usize) -> Game {
    use chesslayer::{battle_position, Battle, BattleStart, Encounter, EnemyPiece};

    let mut config = setup(57);
    config.relics.clear();
    let mut game = Game::new_simulator(&config).unwrap();
    let mut players = Battle::standard_roster();
    for piece in &mut players {
        piece.position = None;
    }
    players[4].position = battle_position(56);
    for (piece, &(kind, cell)) in players.iter_mut().filter(|piece| piece.id != 5).zip(allies) {
        piece.kind = kind;
        piece.position = battle_position(cell);
    }
    game.battle = Battle::new(BattleStart {
        players,
        encounter: Encounter {
            enemies: vec![EnemyPiece {
                id: 100,
                kind: pieces::STEALTH_BISHOP,
                position: battle_position(enemy_at).unwrap(),
                stats_override: None,
            }],
            royal_id: 100,
            additional_royal_ids: vec![],
        },
    }).unwrap();
    game
}

#[test]
fn stealth_bishop_sight_uses_blockers_landing_squares_and_pawn_capture_directions() {
    use chesslayer::game::Command;

    // The knight on d3 blocks the rook on d1 from seeing the bishop on d5.
    let mut blocked = stealth_scene(&[(pieces::ROOK, 59), (pieces::KNIGHT, 43)], 27);
    assert!(blocked.inspect_enemy(27).is_err());
    blocked.dispatch(Command::Move { from: 43, to: 53, promotion: None }).unwrap();
    assert_eq!(blocked.battle.turn, chesslayer::ENEMY);
    assert!(blocked.inspect_enemy(27).is_ok());
    assert!(blocked.snapshot().concealed_enemies.is_empty());

    // A knight on c3 sees its d5 landing with an intervening pawn on c4.
    let knight = (pieces::KNIGHT, 42);
    assert!(stealth_scene(&[knight, (pieces::PAWN, 34)], 27).inspect_enemy(27).is_ok());
    assert!(stealth_scene(&[knight], 34).inspect_enemy(34).is_err());

    let pawn = (pieces::PAWN, 35); // d4
    assert!(stealth_scene(&[pawn], 27).inspect_enemy(27).is_err()); // d5
    assert!(stealth_scene(&[pawn], 28).inspect_enemy(28).is_ok()); // e5
}

#[test]
fn stealth_bishop_abilities_and_blind_impacts_do_not_show_its_cell() {
    use chesslayer::game::Command;
    use chesslayer::ActiveAbilityId;

    // The rifleman can shoot along this file, but its movement grants no sight there.
    let rifle = (pieces::RIFLEMAN, 59);
    let mut hidden = stealth_scene(&[rifle], 35);
    let target_is_shown = |game: &Game| game.snapshot().abilities.iter().any(|ability| {
        ability.id == ActiveAbilityId::Shoot && ability.targets.iter().any(|at| at.cell == 35)
    });
    assert!(!target_is_shown(&hidden));
    let seen = stealth_scene(&[rifle, (pieces::PAWN, 44)], 35); // e3 sees d4
    assert!(target_is_shown(&seen));

    hidden.dispatch(Command::UseAbility {
        copied_kind: None,
        from: 59, ability: ActiveAbilityId::Shoot, targets: vec![35],
    }).unwrap();
    let shot = serde_json::to_value(hidden.snapshot()).unwrap();
    let event = &shot["combat_events"][0];
    assert_eq!(event["action_id"], "shoot");
    assert_eq!(event["targets"], serde_json::json!([]));
    assert!(event["path"].as_array().unwrap().iter().all(|cell| cell != 35));
    assert!(!shot["log"].as_array().unwrap().last().unwrap().as_str().unwrap().contains("d4"));

    for from in [35, 27] {
        // From d5 the pawn spots the bishop until the capture removes the spotter.
        let mut ambush = stealth_scene(&[(pieces::PAWN, 36)], from);
        assert_eq!(ambush.inspect_enemy(from).is_ok(), from == 27);
        let victim = ambush.snapshot().pieces.iter().find(|piece| piece.cell == 36).unwrap().id;
        move_stealth_bishop(&mut ambush, from, 36);
        let snapshot = serde_json::to_value(ambush.snapshot()).unwrap();
        assert!(snapshot["concealed_enemies"][0].get("cell").is_none());
        let impact = &snapshot["combat_events"][0];
        assert_eq!(impact["kind"], "concealed_impact");
        assert_eq!(impact["hits"][0]["piece_id"], victim);
        assert_eq!(impact["removals"][0]["cell"], 36);
        for hidden in ["actor_id", "from", "destination", "path"] {
            assert!(impact.get(hidden).is_none());
        }
        assert!(ambush.inspect_enemy(36).is_err());
    }
}

fn setup(encounter: usize) -> SimulatorConfig {
    SimulatorConfig { encounter, seed: 17, relics: vec![], upgrades: vec![] }
}

#[test]
fn every_registered_encounter_can_enter_real_combat() {
    for encounter in ENCOUNTERS {
        let game = Game::new_simulator(&setup(encounter.index))
            .unwrap_or_else(|error| panic!("{}: {error}", encounter.id));
        assert_eq!(game.snapshot().encounter, encounter.name);
    }
}

#[test]
fn simulator_upgrade_keeps_the_starting_roster_and_lineage() {
    let mut config = setup(0);
    config.upgrades = vec![UpgradeChoice { id: 4, target: pieces::TEMPEST_QUEEN }];
    let game = Game::new_simulator(&config).unwrap();
    let roster = game.battle.player_pieces();
    assert_eq!(roster.len(), 2);
    let queen = roster.iter().find(|piece| piece.id == 4).unwrap();
    assert_eq!(queen.kind, pieces::TEMPEST_QUEEN);
    assert!(chesslayer::content::upgrades::upgrade_tree()
        .owned_matches_kind(pieces::registry(), queen, pieces::QUEEN));
}

#[test]
fn mono_normals_deploy_alone_and_guardsman_builds_one_barrier() {
    use chesslayer::content::dungeons;
    use chesslayer::game::Command;
    use chesslayer::save::{BattleSearchRequest, SearchTicket};
    use chesslayer::ActiveAbilityId;
    let mono = Game::new_dungeon(17, dungeons::MONO_ID).unwrap();
    let normals = mono.active_dungeon().normal_encounters;
    let expected = [
        (pieces::HOOK, 1, 1),
        (pieces::AMAZON, 1, 1),
        (pieces::TENGU, 1, 1),
        (pieces::MARKSMAN, 1, 1),
        (pieces::DOUBLE_KING, 1, 1),
        (pieces::GUARDSMAN, 2, 1),
        (pieces::SLIME, 8, 1),
        (pieces::MONSTER, 3, 3),
    ];
    assert_eq!(normals.len(), expected.len());
    for (entry, (kind, hp, atk)) in normals.iter().zip(expected) {
        let mut game = Game::new_simulator(&setup(entry.index)).unwrap();
        assert_eq!(entry.placements.len(), 1);
        let (at, piece) = game.battle.piece_position(entry.royal_id).unwrap();
        let stats = game.battle.stats(piece.id);
        assert_eq!((piece.kind, stats.health, stats.attack), (kind, hp, atk));
        if kind == pieces::DOUBLE_KING {
            assert_eq!(entry.id, "mono-3F-N10");
            assert_eq!(entry.placements[0].stats_override, Some((1, 1)));
            assert_eq!(pieces::definition(kind).unwrap().starting_stats, None);
            let mut restored = Game::restore_state(game.export_state()).unwrap();
            assert_eq!(restored.export_state(), game.export_state());
            game.dispatch(Command::EndTurn).unwrap();
            restored.dispatch(Command::EndTurn).unwrap();
            assert_eq!(restored.export_state(), game.export_state());
        }
        if kind == pieces::GUARDSMAN {
            game.dispatch(Command::EndTurn).unwrap();
            let request = game.battle_search_request(SearchTicket {
                session_id: 1, revision: 1, request_id: 1,
            }).unwrap();
            let request = serde_json::to_string(&request).unwrap();
            let recommendation = BattleSearchRequest::from_json(&request).unwrap().recommend().unwrap();
            let command = recommendation.recommendation.unwrap();
            assert!(matches!(command, Command::EnemyAbilitySelected {
                ability: ActiveAbilityId::BuildBarrier, ..
            }));
            let mut loaded = Game::restore_state(game.export_state()).unwrap();
            assert_eq!(loaded.export_state(), game.export_state());
            game.dispatch(Command::EnemyStep).unwrap();
            loaded.dispatch(command).unwrap();
            for current in [&mut game, &mut loaded] {
                assert_eq!(current.battle.piece_position(piece.id).unwrap().0, at);
                let wall = current.snapshot().pieces.into_iter().find(|p| p.kind == pieces::BARRIER).unwrap();
                assert!(current.inspect_enemy(wall.cell).unwrap().moves.is_empty());
            }
            assert_eq!(loaded.export_state(), game.export_state());
            game.dispatch(Command::EndTurn).unwrap();
            assert!(matches!(game.enemy_battle_recommendation().unwrap(), Some(Command::EnemyStepSelected { .. })));
        }
    }
}
