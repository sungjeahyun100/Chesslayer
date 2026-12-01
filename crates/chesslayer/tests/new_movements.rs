#[path = "fixtures/card_play.rs"]
mod card_play;

use chesslayer::{content::pieces, *};
use std::collections::HashSet;

fn square(side: PlayerId, x: i32, y: i32) -> Position {
    if side == PLAYER {
        Position::new(3 + x, 4 - y)
    } else {
        Position::new(4 - x, 3 + y)
    }
}

fn scene(kind: PieceType, side: PlayerId) -> Battle {
    let mut players = Battle::standard_roster();
    for piece in &mut players {
        piece.position = None;
    }
    players[4].position = Some(Position::new(7, 7));
    let mut enemies = vec![EnemyPiece {
        id: 100,
        kind: KING,
        position: Position::new(7, 0),
    }];
    if side == PLAYER {
        players[8].kind = kind;
        players[8].position = Some(square(side, 0, 0));
    } else {
        enemies.push(EnemyPiece {
            id: 101,
            kind,
            position: square(side, 0, 0),
        });
    }
    let mut battle = Battle::new(BattleStart {
        players,
        encounter: Encounter {
            enemies,
            royal_id: 100,
            additional_royal_ids: vec![],
        },
    })
    .unwrap();
    battle.turn = side;
    battle
}

fn put(battle: &mut Battle, side: PlayerId, x: i32, y: i32, kind: PieceType, owner: PlayerId) {
    battle
        .board
        .set_piece(
            square(side, x, y),
            Some(Piece {
                id: 200 + (x + 4) as u32 * 8 + (y + 4) as u32,
                kind,
                owner,
            }),
        )
        .unwrap();
}

fn moves(battle: &Battle, from: Position) -> HashSet<Position> {
    battle
        .legal_actions(from)
        .unwrap()
        .iter()
        .map(|a| a.first.move_to)
        .collect()
}

fn execute(battle: &mut Battle, from: Position, to: Position) {
    let id = battle.board.piece_at(from).unwrap().unwrap().id;
    let action = battle
        .legal_actions(from)
        .unwrap()
        .into_iter()
        .find(|a| a.first.move_to == to)
        .unwrap();
    battle.apply_piece_action(&action).unwrap();
    assert_eq!(battle.board.piece_at(to).unwrap().unwrap().id, id);
}

#[test]
fn elastic_body_makes_actual_reflections_free_even_without_move_rights() {
    for (actor, wall_at, destination) in [
        (pieces::BOUNCING_ROOK, (0, 1), (1, 0)),
        (pieces::BOUNCING_KNIGHTRIDER, (1, 2), (-2, 1)),
        (pieces::BOUNCING_TEMPEST_BISHOP, (0, 1), (1, 0)),
        (pieces::CARDINAL, (1, 1), (-1, 1)),
    ] {
        for wall in [pieces::BOUNCING_PAWN, pieces::ELASTIC_BODY] {
            let mut battle = scene(actor, PLAYER);
            battle.enable_card_movement();
            put(&mut battle, PLAYER, wall_at.0, wall_at.1, wall, PLAYER);
            let from = square(PLAYER, 0, 0);
            let to = square(PLAYER, destination.0, destination.1);
            let free = wall == pieces::ELASTIC_BODY;
            assert_eq!(moves(&battle, from).contains(&to), free, "actor {actor}");

            battle.grant_move_rights(9, 1).unwrap();
            let mut action = battle
                .legal_actions(from)
                .unwrap()
                .into_iter()
                .find(|action| action.first.move_to == to)
                .unwrap_or_else(|| {
                    panic!("missing reflection for actor {actor}, wall {wall}, to {to:?}")
                });
            assert_eq!(action.free_move, free, "actor {actor}");
            action.free_move = !free; // The public API must use the generated route.
            battle.apply_piece_action(&action).unwrap();
            assert_eq!(
                battle.stats(9).move_rights,
                u32::from(free),
                "actor {actor}"
            );
        }
    }
}

#[test]
fn typhoon_adjustment_swaps_either_side_without_capturing_or_promoting() {
    let mut battle = scene(pieces::TYPHOON_PAWN, PLAYER);
    let from = square(PLAYER, 0, 0);
    let enemy = square(PLAYER, -1, 4);
    let ally = square(PLAYER, 2, 0);
    put(&mut battle, PLAYER, -1, 4, pieces::TYPHOON_KNIGHT, ENEMY);
    put(
        &mut battle,
        PLAYER,
        2,
        0,
        pieces::BOUNCING_TEMPEST_BISHOP,
        PLAYER,
    );
    put(&mut battle, PLAYER, -1, -1, pieces::TYPHOON_PAWN, PLAYER);
    put(&mut battle, PLAYER, 1, 1, PAWN, ENEMY);
    let mut tempest = battle.clone();
    let pawn = battle.board.piece_at(from).unwrap().unwrap();
    tempest
        .board
        .set_piece(
            from,
            Some(Piece {
                kind: TEMPEST_PAWN,
                ..pawn
            }),
        )
        .unwrap();
    let actions = battle.legal_actions(from).unwrap();
    assert_eq!(
        actions
            .iter()
            .filter(|a| a.first.effect != Effect::Shift)
            .cloned()
            .collect::<Vec<_>>(),
        tempest.legal_actions(from).unwrap(),
    );
    let swaps: Vec<_> = actions
        .iter()
        .filter(|a| a.first.effect == Effect::Shift)
        .collect();
    assert_eq!(
        swaps
            .iter()
            .map(|a| a.first.move_to)
            .collect::<HashSet<_>>(),
        HashSet::from([ally, enemy])
    );

    battle.enable_card_movement();
    let legal = battle.legal_actions(from).unwrap();
    assert_eq!(legal.len(), 2);
    assert!(legal.iter().all(|a| a.first.effect == Effect::Shift));
    let occupant = battle.board.piece_at(enemy).unwrap().unwrap();
    battle.grant_ward(occupant.id).unwrap();
    let swap = swaps
        .into_iter()
        .find(|a| a.first.move_to == enemy)
        .unwrap();
    battle.apply_piece_action(swap).unwrap();
    assert_eq!(battle.board.piece_at(from).unwrap(), Some(occupant));
    assert_eq!(battle.board.piece_at(enemy).unwrap(), Some(pawn));
    assert!(battle.has_ward(occupant.id));
    assert_eq!(battle.stats(9).move_rights, 0);
    assert!(battle.legal_actions(enemy).unwrap().is_empty());
}

#[test]
fn stand_in_heaven_replaces_movement_for_one_turn_without_changing_kinds() {
    let mut battle = scene(KNIGHT, PLAYER);
    let from = square(PLAYER, 0, 0);
    let king = Position::new(7, 7);
    let before = moves(&battle, from);
    let royal_moves = moves(&battle, king);
    let god_moves = moves(&scene(pieces::MOVEMENT_GOD, PLAYER), from);
    assert_ne!(before, god_moves);
    card_play::play_on_board(
        &mut battle,
        chesslayer::cards::CardKind::StandInHeaven,
        None,
    )
    .unwrap();
    assert_eq!(moves(&battle, from), god_moves);
    assert_eq!(moves(&battle, king), royal_moves);
    assert_eq!(battle.board.piece_at(from).unwrap().unwrap().kind, KNIGHT);
    battle.end_turn().unwrap();
    battle.end_turn().unwrap();
    assert_eq!(moves(&battle, from), before);
}

#[test]
fn tengu_is_minor_for_both_sides_without_changing_its_score() {
    assert_eq!(classification(pieces::TENGU), (PieceClass::Minor, 9));
    for side in [PLAYER, ENEMY] {
        let battle = scene(pieces::TENGU, side);
        let id = battle
            .board
            .piece_at(square(side, 0, 0))
            .unwrap()
            .unwrap()
            .id;
        assert_eq!(battle.piece_class(id), PieceClass::Minor);
        assert_eq!(battle.piece_score(id), 9);
    }
}

#[test]
fn knightrider_repeats_one_jump_vector_and_stops_on_landing_blockers() {
    for side in [PLAYER, ENEMY] {
        let from = square(side, 0, 0);
        let mut battle = scene(pieces::KNIGHTRIDER, side);
        assert!(moves(&battle, from).contains(&square(side, 2, 4)));
        put(&mut battle, side, 1, 1, PAWN, side);
        assert!(
            moves(&battle, from).contains(&square(side, 1, 2)),
            "jumped square is irrelevant"
        );
        put(&mut battle, side, 1, 2, PAWN, side);
        assert!(!moves(&battle, from).contains(&square(side, 2, 4)));
        put(&mut battle, side, 1, 2, PAWN, 1 - side);
        assert!(moves(&battle, from).contains(&square(side, 1, 2)));
        assert!(!moves(&battle, from).contains(&square(side, 2, 4)));
        execute(&mut battle, from, square(side, 1, 2));
    }
}

#[test]
fn unicorn_teleports_only_to_empty_cells_and_knight_captures_normally() {
    for side in [PLAYER, ENEMY] {
        let from = square(side, 0, 0);
        let mut battle = scene(pieces::UNICORN, side);
        let distant = square(side, 3, 0);
        assert!(moves(&battle, from).contains(&distant));
        put(&mut battle, side, 3, 0, PAWN, 1 - side);
        assert!(!moves(&battle, from).contains(&distant));
        let knight = square(side, 1, 2);
        put(&mut battle, side, 1, 2, PAWN, 1 - side);
        assert!(moves(&battle, from).contains(&knight));
        execute(&mut battle.clone(), from, knight);
        put(&mut battle, side, 1, 2, PAWN, side);
        assert!(!moves(&battle, from).contains(&knight));
        execute(&mut battle, from, square(side, 0, 3));
    }
}

#[test]
fn bouncing_knightrider_reflects_once_on_edges_and_pawn_walls() {
    for side in [PLAYER, ENEMY] {
        let from = square(side, 0, 0);
        let mut battle = scene(pieces::BOUNCING_KNIGHTRIDER, side);
        for &(x, y) in pieces::movement::KNIGHT {
            if (x, y) != (2, 1) {
                put(&mut battle, side, x, y, PAWN, side);
            }
        }
        let reflected = square(side, 3, 4);
        assert!(moves(&battle, from).contains(&reflected));
        execute(&mut battle.clone(), from, reflected);
        put(&mut battle, side, 2, 1, PAWN, 1 - side);
        assert!(
            !moves(&battle, from).contains(&reflected),
            "capture ends the path"
        );

        let mut wall = scene(pieces::BOUNCING_KNIGHTRIDER, side);
        for &(x, y) in pieces::movement::KNIGHT {
            if (x, y) != (2, 1) {
                put(&mut wall, side, x, y, PAWN, side);
            }
        }
        put(&mut wall, side, 4, 2, pieces::BOUNCING_PAWN, side);
        assert!(!moves(&wall, from).contains(&square(side, 4, 2)));
        assert!(moves(&wall, from).contains(&square(side, 1, 3)));
        put(&mut wall, side, 4, 2, pieces::BOUNCING_PAWN, 1 - side);
        assert!(moves(&wall, from).contains(&square(side, 4, 2)));
    }
    // The source's separate right/top branches both apply when the next jump
    // crosses two edges. `edge-*` alone would miss this corner case.
    let mut corner = scene(pieces::BOUNCING_KNIGHTRIDER, PLAYER);
    let old = square(PLAYER, 0, 0);
    let actor = corner.board.piece_at(old).unwrap().unwrap();
    corner.board.set_piece(old, None).unwrap();
    let from = Position::new(4, 1);
    corner.board.set_piece(from, Some(actor)).unwrap();
    assert!(moves(&corner, from).contains(&Position::new(7, 2)));
}

#[test]
fn tengu_uses_two_bishop_segments_and_capture_ends_first_segment() {
    for side in [PLAYER, ENEMY] {
        let from = square(side, 0, 0);
        let target = square(side, 2, 0);
        let mut battle = scene(pieces::TENGU, side);
        assert!(moves(&battle, from).contains(&target));
        execute(&mut battle.clone(), from, target);
        for &(x, y) in pieces::movement::DIAGONAL {
            if (x, y) != (1, 1) {
                put(&mut battle, side, x, y, PAWN, side);
            }
        }
        put(&mut battle, side, 1, 1, PAWN, 1 - side);
        assert!(moves(&battle, from).contains(&square(side, 1, 1)));
        assert!(!moves(&battle, from).contains(&target));
    }
}

#[test]
fn cardinal_reaches_second_reflection_without_cycles_or_wall_capture() {
    for side in [PLAYER, ENEMY] {
        let from = square(side, 0, 0);
        let second = square(side, 3, -1);
        let bishop = scene(pieces::BOUNCING_BISHOP, side);
        let mut battle = scene(pieces::CARDINAL, side);
        assert!(!moves(&bishop, from).contains(&second));
        assert!(moves(&battle, from).contains(&second));
        execute(&mut battle.clone(), from, second);
        put(&mut battle, side, 1, -1, pieces::BOUNCING_PAWN, side);
        assert!(!moves(&battle, from).contains(&square(side, 1, -1)));
        put(&mut battle, side, 1, -1, pieces::BOUNCING_PAWN, 1 - side);
        assert!(moves(&battle, from).contains(&square(side, 1, -1)));
        execute(&mut battle.clone(), from, square(side, 1, -1));
        let actions = battle.legal_actions(from).unwrap();
        assert!(actions.len() <= 63);
        assert!(actions
            .iter()
            .all(|a| battle.board.contains(a.first.move_to)));
        for action in actions {
            battle.clone().apply_piece_action(&action).unwrap();
        }
    }
}

#[test]
fn cardinal_all_start_squares_terminate_with_applicable_actions() {
    let mut catalog =
        vec![String::new(); usize::from(pieces::ALL.iter().map(|d| d.kind).max().unwrap()) + 1];
    for definition in pieces::ALL {
        catalog[usize::from(definition.kind)] = definition.key.into();
    }
    let calculate = pieces::definition(pieces::CARDINAL)
        .unwrap()
        .native_movement
        .unwrap();
    for side in [PLAYER, ENEMY] {
        for rank in 0..8 {
            for file in 0..8 {
                let origin = Position::new(file, rank);
                let mut board = Board::new(8, 8).unwrap();
                board
                    .set_catalog(
                        catalog.clone(),
                        vec!["white".into(), "black".into()],
                        vec![1, -1],
                    )
                    .unwrap();
                board
                    .set_piece(
                        origin,
                        Some(Piece {
                            kind: pieces::CARDINAL,
                            owner: side,
                            id: 1,
                        }),
                    )
                    .unwrap();
                for (position, kind, owner) in [
                    (Position::new(2, 2), pieces::BOUNCING_PAWN, 1 - side),
                    (Position::new(5, 5), PAWN, 1 - side),
                    (Position::new(6, 1), PAWN, side),
                ] {
                    if position != origin {
                        board
                            .set_piece(
                                position,
                                Some(Piece {
                                    kind,
                                    owner,
                                    id: 2 + position.file as u32,
                                }),
                            )
                            .unwrap();
                    }
                }
                let before = board.clone();
                for action in calculate(&board, origin).unwrap() {
                    let mut next = board.clone();
                    apply_default_action(&mut next, &action).unwrap();
                }
                assert_eq!(board, before);
            }
        }
    }
}
