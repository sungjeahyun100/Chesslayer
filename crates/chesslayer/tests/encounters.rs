use chesslayer::{
    content::{encounters::*, pieces::*, Rng},
    *,
};
use std::collections::HashSet;

fn p(square: &str) -> Position {
    let b = square.as_bytes();
    Position::new(i32::from(b[0] - b'a'), i32::from(b'8' - b[1]))
}

#[test]
fn registered_encounters_have_unique_ids_and_valid_royal_objectives() {
    let mut ids = HashSet::new();
    for (index, definition) in ENCOUNTERS.iter().enumerate() {
        assert_eq!(definition.index, index, "{}", definition.id);
        assert!(
            ids.insert(definition.id),
            "duplicate encounter {}",
            definition.id
        );
        let roster = encounter(index);
        let mut cells = HashSet::new();
        let mut pieces = HashSet::new();
        for piece in &roster.enemies {
            assert!(chesslayer::content::pieces::definition(piece.kind).is_some());
            assert!((0..8).contains(&piece.position.file) && (0..8).contains(&piece.position.rank));
            assert!(
                cells.insert(piece.position) && pieces.insert(piece.id),
                "{}",
                definition.id
            );
        }
        let mut royals = HashSet::new();
        for id in std::iter::once(&roster.royal_id).chain(&roster.additional_royal_ids) {
            assert!(
                pieces.contains(id) && royals.insert(id),
                "invalid royal in {}",
                definition.id
            );
        }
    }
}

#[test]
fn only_a_random_royal_consumes_a_draw() {
    for (index, definition) in ENCOUNTERS.iter().enumerate() {
        let mut rng = Rng::new(1234);
        let mut expected = rng.clone();
        let mut roster = encounter(index);
        if definition.royal_selection == RoyalSelection::UniformDeployed {
            let royal = roster.enemies[expected.index(roster.enemies.len())].id;
            choose_random_royal(index, &mut roster, &mut rng);
            assert_eq!(roster.royal_id, royal);
        } else {
            choose_random_royal(index, &mut roster, &mut rng);
            assert_eq!(roster.royal_id, definition.royal_id);
        }
        assert_eq!(rng.index(1000), expected.index(1000));
    }
}

#[test]
fn twin_battle_ends_only_after_both_royals_fall() {
    let twins = encounter(TWO_TWINS);
    let first = twins.royal_id;
    let second = twins.additional_royal_ids[0];
    for (removed, remaining) in [(first, second), (second, first)] {
        let mut battle = Battle::new(BattleStart {
            players: Battle::standard_roster(),
            encounter: twins.clone(),
        })
        .unwrap();
        battle.force_remove(&[removed]).unwrap();
        assert_eq!(battle.result(), GameResult::Ongoing);
        assert!(battle.piece_position(remaining).is_some());
        battle.force_remove(&[remaining]).unwrap();
        assert!(matches!(
            battle.result(),
            GameResult::Win { winner: PLAYER, .. }
        ));
    }
}

#[test]
fn emperor_absorbs_captured_movement_and_initiative_cancels() {
    let mut players = Battle::standard_roster();
    for player in &mut players {
        if player.kind != KING {
            player.position = None;
        }
    }
    players[0].position = Some(p("e7"));
    players[4].position = Some(p("h1"));
    let mut emperor_encounter = encounter(TWO_EMPEROR);
    emperor_encounter
        .enemies
        .retain(|enemy| enemy.position != p("e7"));
    let start = BattleStart {
        players,
        encounter: emperor_encounter,
    };
    let both = Battle::with_options(
        start.clone(),
        BattleOptions {
            initiative: true,
            enemy_initiative: true,
            ..BattleOptions::default()
        },
        &mut chesslayer::content::Rng::new(1),
    )
    .unwrap();
    assert_eq!(both.initiative_turns_left(), 0);
    assert_eq!(both.enemy_initiative_turns_left(), 0);
    let protected = Battle::with_options(
        start.clone(),
        BattleOptions {
            enemy_initiative: true,
            ..BattleOptions::default()
        },
        &mut chesslayer::content::Rng::new(1),
    )
    .unwrap();
    assert_eq!(protected.enemy_initiative_turns_left(), 10);
    assert!(!protected
        .legal_actions(p("e7"))
        .unwrap()
        .iter()
        .any(|a| a.first.move_to == p("e8")));
    let mut battle = Battle::new(start).unwrap();
    battle.end_turn().unwrap();
    let capture = battle
        .legal_actions(p("e8"))
        .unwrap()
        .into_iter()
        .find(|a| a.first.move_to == p("e7"))
        .unwrap();
    battle.apply_piece_action(&capture).unwrap();
    battle.end_turn().unwrap();
    assert!(battle
        .legal_actions(p("e7"))
        .unwrap()
        .iter()
        .any(|a| a.first.move_to == p("e3")));
}

fn scene(side: PlayerId) -> Battle {
    let mut b = Battle::new(BattleStart {
        players: Battle::standard_roster(),
        encounter: encounter(HOOK_BOSS),
    })
    .unwrap();
    for rank in 0..8 {
        for file in 0..8 {
            b.board.set_piece(Position::new(file, rank), None).unwrap();
        }
    }
    for (id, kind, owner, square) in [
        (100, HOOK, side, "d4"),
        (101, PAWN, side, "c4"),
        (102, PAWN, side, "d3"),
        (103, PAWN, side, "f4"),
        (9, PAWN, 1 - side, "d5"),
        (10, PAWN, 1 - side, "e5"),
        (11, PAWN, 1 - side, "e2"),
    ] {
        b.board
            .set_piece(p(square), Some(Piece { id, kind, owner }))
            .unwrap();
    }
    b.turn = side;
    b
}

#[test]
fn hook_turns_once_only_on_empty_squares_and_stops_at_blockers() {
    for side in [PLAYER, ENEMY] {
        let b = scene(side);
        let actions = b.legal_actions(p("d4")).unwrap();
        let destinations: HashSet<_> = actions.iter().map(|a| a.first.move_to).collect();
        assert_eq!(destinations, ["d5", "e4", "e5", "e3", "e2"].map(p).into());
        assert_eq!(actions.len(), destinations.len());
        for action in actions {
            let mut applied = b.clone();
            applied.apply_piece_action(&action).unwrap();
            assert_eq!(
                applied
                    .board
                    .piece_at(action.first.move_to)
                    .unwrap()
                    .unwrap()
                    .id,
                100
            );
            assert!(applied.board.piece_at(p("d4")).unwrap().is_none());
        }
        let mut open = b.clone();
        for s in ["c4", "d3", "f4", "d5", "e5", "e2"] {
            open.board.set_piece(p(s), None).unwrap();
        }
        let actions = open.legal_actions(p("d4")).unwrap();
        assert_eq!(
            actions.len(),
            63,
            "straight or one turn reaches every other empty square, with no duplicates"
        );
        assert!(
            actions.iter().any(|a| a.first.move_to == p("h1")),
            "non-queen destination"
        );
        assert!(
            actions.iter().any(|a| a.first.move_to == p("d8")),
            "unbent slide"
        );
        for action in actions {
            open.clone().apply_piece_action(&action).unwrap();
        }
    }
}

#[test]
fn new_campaign_encounters_keep_exact_deployment_in_the_simulator() {
    use chesslayer::game::{Game, SimulatorConfig};

    for definition in ENCOUNTERS.iter().filter(|definition| {
        definition.id.starts_with("plain-2F-") || definition.id.starts_with("mono-3F-")
    }) {
        let game = Game::new_simulator(&SimulatorConfig {
            squad: "avenger".into(),
            encounter: definition.index,
            seed: 19,
            deck: vec![],
            relics: vec![],
            upgrades: vec![],
        })
        .unwrap();
        let deployed = game
            .battle
            .board
            .cells()
            .iter()
            .flatten()
            .filter(|piece| piece.owner == ENEMY)
            .count();
        assert_eq!(deployed, definition.placements.len(), "{}", definition.id);
        for expected in definition.encounter().enemies {
            let (position, piece) = game.battle.piece_position(expected.id).unwrap();
            assert_eq!((position, piece.kind), (expected.position, expected.kind));
        }
        assert!(game.battle.board.cells().iter().flatten()
            .all(|piece| game.battle.status(piece.id).arbiter == (definition.floor == 2)));
        assert_eq!(game.battle.royal_id(), definition.royal_id);
        assert_eq!(definition.royal_selection, RoyalSelection::Fixed);
    }
}

#[test]
fn endless_floor_two_keeps_plain_encounters_without_arbiter() {
    use chesslayer::game::{Game, Progress, RunMode};
    use chesslayer::map::NodeKind;

    let mut game = Game::new_run_with_mode("avenger", 19, 1, Progress::default(), RunMode::Endless)
        .unwrap();
    game.debug_jump(2, 0).unwrap();
    let encounter = campaign_definitions()
        .find(|definition| definition.floor == 2 && definition.tier == EncounterTier::Normal)
        .unwrap();

    game.debug_enter_node(NodeKind::Combat, Some(encounter.index)).unwrap();
    assert!(game.battle.board.cells().iter().flatten()
        .all(|piece| !game.battle.status(piece.id).arbiter));
}
