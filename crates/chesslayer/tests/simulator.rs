use chesslayer::content::{cards, characters, encounters::ENCOUNTERS, pieces};
use chesslayer::game::{CardUpgradeChoice, Game, SimulatorConfig};

fn assert_snapshot_board_sync(game: &Game) {
    let engine: Vec<_> = game
        .battle
        .board
        .cells()
        .iter()
        .enumerate()
        .filter_map(|(cell, piece)| piece.map(|piece| (piece.id, cell)))
        .collect();
    let snapshot: Vec<_> = game
        .snapshot()
        .pieces
        .iter()
        .map(|piece| (piece.id, piece.cell))
        .collect();
    assert_eq!(engine, snapshot);
}

#[test]
fn stealth_bishop_hides_motion_but_resolves_both_sides_attacks() {
    use chesslayer::content::cards::CardKind;
    use chesslayer::content::encounters::floor_one_beta;
    use chesslayer::game::Command;
    use chesslayer::{battle_position, BattleAction};

    fn enemy_move(game: &mut Game, from: usize, to: usize) {
        game.dispatch(Command::EndTurn).unwrap();
        let index = game
            .battle
            .battle_actions(battle_position(from).unwrap())
            .unwrap()
            .into_iter()
            .filter(|action| action.legacy_action().is_some())
            .position(|action| {
                matches!(action, BattleAction::Move(_))
                    && action.destination() == battle_position(to).unwrap()
            })
            .unwrap();
        game.dispatch(Command::EnemyStepSelected { from: Some(from), index: Some(index) }).unwrap();
    }

    let encounter = floor_one_beta::definitions()
        .find(|encounter| encounter.id == "beta-1F-N05")
        .unwrap();
    let mut config = setup("avenger", encounter.index);
    config.deck = vec![CardKind::PawnOrder];
    config.relics.clear();
    let mut game = Game::new_simulator(&config).unwrap();
    let enemy = encounter.royal_id;

    let mut worker_game = game.clone();
    worker_game.dispatch(Command::EndTurn).unwrap();
    let recommendation = worker_game.enemy_battle_recommendation().unwrap().unwrap();
    let worker_payload = serde_json::to_value(&recommendation).unwrap();
    assert_eq!(worker_payload["type"], "enemy_piece_step_selected");
    assert_eq!(worker_payload["piece_id"], enemy);
    assert!(worker_payload.get("from").is_none());
    worker_game.dispatch(recommendation).unwrap();

    enemy_move(&mut game, 4, 25); // e8 to b5
    let quiet = serde_json::to_value(game.snapshot()).unwrap();
    assert_eq!(quiet["concealed_enemies"][0]["key"], "stealth_bishop");
    assert!(quiet["concealed_enemies"][0].get("cell").is_none());
    assert!(quiet["pieces"].as_array().unwrap().iter().all(|piece| piece["id"] != enemy));
    assert!(quiet["combat_events"].as_array().unwrap().is_empty());
    assert_eq!(game.inspect_enemy(25).err(), game.inspect_enemy(0).err());
    assert_eq!(game.battle.piece_position(enemy).unwrap().0, battle_position(25).unwrap());
    assert!(!quiet["log"].as_array().unwrap().last().unwrap().as_str().unwrap().contains("b5"));

    enemy_move(&mut game, 25, 43); // b5 to d3
    let victim = game.battle.board.piece_at(battle_position(52).unwrap()).unwrap().unwrap().id;
    let mut captured = game.clone();
    enemy_move(&mut captured, 43, 52); // d3 to e2
    let impact = serde_json::to_value(captured.snapshot()).unwrap();
    let impact = impact["combat_events"].as_array().unwrap().iter()
        .find(|event| event["kind"] == "concealed_impact").unwrap();
    assert_eq!(impact["hits"][0]["piece_id"], victim);
    assert_eq!(impact["hits"][0]["hp_after"], 0);
    assert_eq!(impact["removals"][0]["cell"], 52);
    for hidden in ["actor_id", "from", "destination", "path"] {
        assert!(impact.get(hidden).is_none());
    }

    let card = game.cards.hand.iter().find(|card| card.kind == CardKind::PawnOrder).unwrap().id;
    game.dispatch(Command::PlayCard { id: card, target: Some(victim) }).unwrap();
    game.dispatch(Command::Move { from: 52, to: 43, promotion: None }).unwrap();
    let direct = serde_json::to_value(game.snapshot()).unwrap();
    assert!(direct.get("concealed_enemies").is_none());
    assert!(direct["combat_events"].as_array().unwrap().iter().any(|event|
        event["kind"] == "action_resolved" && event["targets"][0]["piece_id"] == enemy
            && event["result"] == "hit"));
}

#[test]
fn summoned_rank_stays_registered_through_cards_and_turns() {
    use chesslayer::content::{cards::CardKind, relics::Relic};
    use chesslayer::game::Command;
    let mut config = setup("avenger", 0);
    config.deck = vec![CardKind::BabyRank, CardKind::BabyRank, CardKind::PawnOrder];
    config.relics.push(Relic::PalaceFamily);
    config.relics.push(Relic::IceCream);
    let mut game = Game::new_simulator(&config).unwrap();
    let before = game.snapshot();
    assert!(!before.pieces.iter().any(|p| p.id >= 1_000_000));
    assert_snapshot_board_sync(&game);
    let target = (CardKind::BabyRank.definition().target_candidates)(&game.battle)[0];
    let card = game
        .cards
        .hand
        .iter()
        .find(|c| c.kind == CardKind::BabyRank)
        .unwrap()
        .id;
    game.dispatch(Command::PlayCard {
        id: card,
        target: Some(target),
    })
    .unwrap();
    let summoned: Vec<_> = game
        .snapshot()
        .pieces
        .iter()
        .filter(|p| p.id >= 1_000_000)
        .map(|p| p.id)
        .collect();
    assert_eq!(summoned.len(), 8);
    assert_snapshot_board_sync(&game);
    for id in &summoned {
        assert!(game.battle.player_pieces().iter().any(|p| p.id == *id));
        assert!(game.battle.piece_position(*id).is_some());
    }
    game.dispatch(Command::EndTurn).unwrap();
    assert_snapshot_board_sync(&game);
    assert!(summoned
        .iter()
        .all(|id| game.battle.piece_position(*id).is_some()));
    game.dispatch(Command::EnemyStep).unwrap();
    assert_snapshot_board_sync(&game);
    let survivors: Vec<_> = summoned
        .into_iter()
        .filter(|id| game.battle.piece_position(*id).is_some())
        .collect();
    assert!(!survivors.is_empty());
    let other = game
        .cards
        .hand
        .iter()
        .find(|c| c.kind == CardKind::PawnOrder)
        .unwrap()
        .id;
    game.dispatch(Command::PlayCard {
        id: other,
        target: Some(survivors[0]),
    })
    .unwrap();
    assert_snapshot_board_sync(&game);
    assert!(survivors
        .iter()
        .all(|id| game.battle.piece_position(*id).is_some()));
    game.dispatch(Command::EndTurn).unwrap();
    game.dispatch(Command::EnemyStep).unwrap();
    let before_second = game.snapshot();
    let existing: Vec<_> = before_second
        .pieces
        .iter()
        .filter(|p| p.id >= 1_000_000)
        .map(|p| p.id)
        .collect();
    let second = game
        .cards
        .hand
        .iter()
        .find(|c| c.kind == CardKind::BabyRank)
        .unwrap()
        .id;
    let target = (CardKind::BabyRank.definition().target_candidates)(&game.battle)[0];
    game.dispatch(Command::PlayCard {
        id: second,
        target: Some(target),
    })
    .unwrap();
    assert_snapshot_board_sync(&game);
    assert!(existing
        .iter()
        .all(|id| game.battle.piece_position(*id).is_some()));
    assert_eq!(
        game.snapshot()
            .pieces
            .iter()
            .filter(|p| p.id >= 1_000_000)
            .count(),
        existing.len() + 8
    );
}

fn setup(squad: &str, encounter: usize) -> SimulatorConfig {
    SimulatorConfig {
        squad: squad.into(),
        encounter,
        seed: 17,
        deck: cards::starting_deck(squad)
            .into_iter()
            .map(|card| card.kind)
            .collect(),
        relics: vec![characters::definition(squad).unwrap().character.relic],
        upgrades: vec![],
    }
}

#[test]
fn every_registered_encounter_and_squad_can_enter_real_combat() {
    for (index, encounter) in ENCOUNTERS.iter().enumerate() {
        let game = Game::new_simulator(&setup("avenger", index))
            .unwrap_or_else(|error| panic!("encounter {index}: {error}"));
        assert_eq!(game.snapshot().encounter, encounter.name);
    }
    for squad in characters::ALL {
        let game = Game::new_simulator(&setup(squad.id, 0))
            .unwrap_or_else(|error| panic!("squad {}: {error}", squad.id));
        assert_eq!(game.snapshot().squad_id, squad.id);
    }
}

#[test]
fn same_kind_starters_keep_independent_permanent_lineage() {
    let root = characters::roster("avenger")
        .into_iter()
        .find(|piece| piece.id == 9)
        .unwrap();
    let target = pieces::definition(root.kind).unwrap().upgrades[0].target;
    let mut config = setup("avenger", 0);
    config.upgrades = vec![CardUpgradeChoice { id: 9, target }];
    let game = Game::new_simulator(&config).unwrap();
    let roster = game.battle.player_pieces();
    assert_eq!(
        roster.iter().find(|piece| piece.id == 9).unwrap().kind,
        target
    );
    assert_eq!(
        roster.iter().find(|piece| piece.id == 10).unwrap().kind,
        root.kind
    );
    assert!(pieces::owned_matches_kind(
        roster.iter().find(|piece| piece.id == 9).unwrap(),
        root.kind
    ));
}
