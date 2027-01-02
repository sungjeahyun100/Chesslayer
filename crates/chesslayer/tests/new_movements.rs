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
        stats_override: None,
    }];
    if side == PLAYER {
        players[8].kind = kind;
        players[8].position = Some(square(side, 0, 0));
    } else {
        enemies.push(EnemyPiece {
            id: 101,
            kind,
            position: square(side, 0, 0),
            stats_override: None,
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
            battle.enable_move_rights();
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
fn elastic_body_makes_reflections_free_in_mana_movement() {
    let mut players = Battle::standard_roster();
    for piece in &mut players {
        piece.position = None;
    }
    players[4].position = Some(Position::new(7, 7));
    players[8].kind = pieces::BOUNCING_ROOK;
    let from = square(PLAYER, 0, 0);
    players[8].position = Some(from);
    let wall_at = square(PLAYER, 0, 1);
    players[9].kind = pieces::ELASTIC_BODY;
    players[9].position = Some(wall_at);
    let reflect_to = square(PLAYER, 1, 0);
    let plain_to = square(PLAYER, 0, -1);

    let mut battle = Battle::with_rules(
        BattleStart {
            players,
            encounter: Encounter {
                enemies: vec![EnemyPiece {
                    id: 100,
                    kind: KING,
                    position: Position::new(7, 0),
                    stats_override: None,
                }],
                royal_id: 100,
                additional_royal_ids: vec![],
            },
        },
        BattleOptions::default(),
        &mut content::Rng::new(0),
        pieces::registry(),
        content::upgrades::upgrade_tree(),
        BattleRules {
            player_movement: PlayerMovement::ManaByKind(|kind| {
                if kind == pieces::ELASTIC_BODY { 1 } else { 3 }
            }),
            mana: Some(ManaPolicy {
                initial: 4,
                turn_start: ManaRecovery::Reset(4),
            }),
            ability_mana_cost: None,
        },
    )
    .unwrap();
    battle.set_mana(0).unwrap();
    let legal = battle.battle_actions(from).unwrap();
    assert!(
        legal
            .iter()
            .any(|action| action.destination() == reflect_to),
        "reflection off ELASTIC_BODY must remain legal at 0 mana"
    );
    assert!(
        !legal.iter().any(|action| action.destination() == plain_to),
        "ordinary move must be unavailable at 0 mana"
    );
    let reflect = legal
        .into_iter()
        .find(|action| action.destination() == reflect_to)
        .unwrap();
    battle.apply_battle_action(&reflect).unwrap();
    assert_eq!(battle.mana(), Some(0));
    assert_eq!(battle.board.piece_at(reflect_to).unwrap().unwrap().id, 9);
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

    battle.enable_move_rights();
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
    assert_reflection_routes_terminate(pieces::CARDINAL);
}

fn block_other_casts(battle: &mut Battle, side: PlayerId, allowed: (i32, i32)) {
    for &(x, y) in pieces::movement::ALL_DIRECTIONS {
        if (x, y) != allowed {
            put(battle, side, x, y, PAWN, side);
        }
    }
}

#[test]
fn cult_leader_reflects_orthogonally_at_an_ally_and_the_board_edge() {
    for side in [PLAYER, ENEMY] {
        for wall in [pieces::BOUNCING_PAWN, pieces::ELASTIC_BODY] {
            let mut battle = scene(pieces::CULT_LEADER, side);
            block_other_casts(&mut battle, side, (0, 1));
            put(&mut battle, side, -1, 2, PAWN, side);
            put(&mut battle, side, 0, 3, wall, side);
            let route: Vec<_> = [
                (0, 0),
                (0, 1),
                (0, 2),
                (1, 2),
                (2, 2),
                (3, 2),
                (4, 2),
                (4, 1),
            ]
            .map(|(x, y)| square(side, x, y))
            .into();
            let actions = battle.legal_actions(route[0]).unwrap();
            assert!(!actions
                .iter()
                .any(|a| a.first.move_to == square(side, 0, 3)));
            let action = actions
                .iter()
                .find(|a| a.route.as_ref() == Some(&route))
                .expect("two reflections in the same orthogonal route");
            assert_eq!(action.free_move, wall == pieces::ELASTIC_BODY);
            execute(&mut battle, route[0], *route.last().unwrap());
        }
    }
}

#[test]
fn cult_leader_reflects_twice_on_a_diagonal_route() {
    for side in [PLAYER, ENEMY] {
        let mut battle = scene(pieces::CULT_LEADER, side);
        block_other_casts(&mut battle, side, (1, 1));
        put(&mut battle, side, 2, 0, PAWN, side);
        put(&mut battle, side, 2, 2, pieces::BOUNCING_PAWN, side);
        put(&mut battle, side, -1, 3, pieces::BOUNCING_PAWN, side);
        let route: Vec<_> = [(0, 0), (1, 1), (0, 2), (1, 3)]
            .map(|(x, y)| square(side, x, y))
            .into();
        assert!(battle
            .legal_actions(route[0])
            .unwrap()
            .iter()
            .any(|a| a.route.as_ref() == Some(&route)));
        execute(&mut battle, route[0], route[3]);
    }
}

#[test]
fn cult_leader_captures_enemy_reflectors_and_stops_at_any_occupant() {
    for side in [PLAYER, ENEMY] {
        let from = square(side, 0, 0);
        let target = square(side, 0, 2);
        for kind in [pieces::BOUNCING_PAWN, pieces::ELASTIC_BODY] {
            let mut battle = scene(pieces::CULT_LEADER, side);
            block_other_casts(&mut battle, side, (0, 1));
            put(&mut battle, side, 0, 2, kind, 1 - side);
            assert_eq!(
                moves(&battle, from),
                HashSet::from([square(side, 0, 1), target])
            );
            execute(&mut battle, from, target);
        }

        let mut battle = scene(pieces::CULT_LEADER, side);
        block_other_casts(&mut battle, side, (0, 1));
        put(&mut battle, side, 0, 2, PAWN, side);
        assert_eq!(moves(&battle, from), HashSet::from([square(side, 0, 1)]));
    }
}

#[test]
fn cult_leader_all_start_squares_terminate_with_applicable_actions() {
    assert_reflection_routes_terminate(pieces::CULT_LEADER);
}

fn assert_reflection_routes_terminate(kind: PieceType) {
    let mut catalog =
        vec![String::new(); usize::from(pieces::ALL.iter().map(|d| d.kind).max().unwrap()) + 1];
    for definition in pieces::ALL {
        catalog[usize::from(definition.kind)] = definition.key.into();
    }
    let calculate = pieces::definition(kind).unwrap().native_movement.unwrap();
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
                            kind,
                            owner: side,
                            id: 1,
                        }),
                    )
                    .unwrap();
                for (position, kind, owner) in [
                    (Position::new(2, 2), pieces::BOUNCING_PAWN, 1 - side),
                    (Position::new(3, 3), pieces::ELASTIC_BODY, side),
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
                let actions = calculate(&board, origin).unwrap();
                assert!(actions.len() <= 8 * 8 * 8 * 4 * 2);
                for action in actions {
                    let mut next = board.clone();
                    apply_default_action(&mut next, &action).unwrap();
                }
                assert_eq!(board, before);
            }
        }
    }
}

fn last_move_event(battle: &Battle) -> (Vec<Position>, Vec<BouncePoint>) {
    battle
        .combat_events()
        .iter()
        .rev()
        .find_map(|event| match event {
            CombatEvent::ActionResolved {
                action_id: ActionId::Move,
                path,
                bounces,
                ..
            } => Some((path.clone(), bounces.clone())),
            _ => None,
        })
        .expect("expected ActionResolved move event")
}

fn execute_and_get_event(battle: &mut Battle, from: Position, to: Position) -> (Vec<Position>, Vec<BouncePoint>) {
    execute(battle, from, to);
    last_move_event(battle)
}

#[test]
fn all_nine_bouncing_pieces_record_edge_and_wall_bounce_metadata() {
    struct Case {
        kind: PieceType,
        name: &'static str,
        edge_to: (i32, i32),
        edge_bounce_at: (i32, i32),
        wall_at: (i32, i32),
        wall_bounce_at: (i32, i32),
        wall_to: (i32, i32),
    }
    let cases = [
        Case {
            kind: pieces::BOUNCING_ROOK,
            name: "bouncing_rook",
            edge_to: (2, 4),
            edge_bounce_at: (0, 4),
            wall_at: (0, 2),
            wall_bounce_at: (0, 1),
            wall_to: (2, 1),
        },
        Case {
            kind: pieces::BOUNCING_BISHOP,
            name: "bouncing_bishop",
            edge_to: (-2, 4),
            edge_bounce_at: (-3, 3),
            wall_at: (2, 2),
            wall_bounce_at: (1, 1),
            wall_to: (0, 2),
        },
        Case {
            kind: pieces::BOUNCING_QUEEN,
            name: "bouncing_queen",
            edge_to: (2, 4),
            edge_bounce_at: (0, 4),
            wall_at: (0, 2),
            wall_bounce_at: (0, 1),
            wall_to: (2, 1),
        },
        Case {
            kind: pieces::BOUNCING_KNIGHTRIDER,
            name: "bouncing_knightrider",
            edge_to: (4, 3),
            edge_bounce_at: (2, 4),
            wall_at: (2, 4),
            wall_bounce_at: (1, 2),
            wall_to: (3, 1),
        },
        Case {
            kind: pieces::BOUNCING_TEMPEST_ROOK,
            name: "bouncing_tempest_rook",
            edge_to: (-3, 2),
            edge_bounce_at: (-3, -1),
            wall_at: (4, 1),
            wall_bounce_at: (3, 1),
            wall_to: (3, 2),
        },
        Case {
            kind: pieces::BOUNCING_TEMPEST_BISHOP,
            name: "bouncing_tempest_bishop",
            edge_to: (-1, 4),
            edge_bounce_at: (-3, 2),
            wall_at: (4, 3),
            wall_bounce_at: (3, 2),
            wall_to: (1, 4),
        },
        Case {
            kind: pieces::BOUNCING_TEMPEST_QUEEN,
            name: "bouncing_tempest_queen",
            edge_to: (2, 4),
            edge_bounce_at: (-1, 4),
            wall_at: (3, 1),
            wall_bounce_at: (2, 1),
            wall_to: (2, 2),
        },
        Case {
            kind: pieces::CARDINAL,
            name: "cardinal",
            edge_to: (-2, 4),
            edge_bounce_at: (-3, 3),
            wall_at: (2, 2),
            wall_bounce_at: (1, 1),
            wall_to: (2, 0),
        },
        Case {
            kind: pieces::CULT_LEADER,
            name: "cult_leader",
            edge_to: (-3, -1),
            edge_bounce_at: (-3, 0),
            wall_at: (0, 2),
            wall_bounce_at: (0, 1),
            wall_to: (2, 1),
        },
    ];

    for case in cases {
        let from = square(PLAYER, 0, 0);

        // Edge bounce
        let mut battle = scene(case.kind, PLAYER);
        let to = square(PLAYER, case.edge_to.0, case.edge_to.1);
        let (path, bounces) = execute_and_get_event(&mut battle, from, to);
        assert_eq!(path.first(), Some(&from), "{} edge path start", case.name);
        assert_eq!(path.last(), Some(&to), "{} edge path end", case.name);
        assert_eq!(
            bounces,
            vec![BouncePoint {
                at: square(PLAYER, case.edge_bounce_at.0, case.edge_bounce_at.1),
                wall: None,
                surface: BounceSurface::Edge,
            }],
            "{} edge bounce mismatch (path={path:?})",
            case.name
        );

        // Allied bouncing_pawn and elastic_body bounces
        for (wall_kind, expected_surface) in [
            (pieces::BOUNCING_PAWN, BounceSurface::WallPiece),
            (pieces::ELASTIC_BODY, BounceSurface::FreeWallPiece),
        ] {
            let mut battle = scene(case.kind, PLAYER);
            let wall_pos = square(PLAYER, case.wall_at.0, case.wall_at.1);
            put(&mut battle, PLAYER, case.wall_at.0, case.wall_at.1, wall_kind, PLAYER);
            let to = square(PLAYER, case.wall_to.0, case.wall_to.1);
            let (path, bounces) = execute_and_get_event(&mut battle, from, to);
            assert_eq!(path.first(), Some(&from), "{} wall path start", case.name);
            assert_eq!(path.last(), Some(&to), "{} wall path end", case.name);
            assert_eq!(
                bounces,
                vec![BouncePoint {
                    at: square(PLAYER, case.wall_bounce_at.0, case.wall_bounce_at.1),
                    wall: Some(wall_pos),
                    surface: expected_surface,
                }],
                "{} {:?} bounce mismatch (path={path:?})",
                case.name,
                expected_surface
            );
        }
    }
}

#[test]
fn multi_bounce_routes_record_every_bounce_in_order() {
    // Cardinal: d4 -> c5 -> b6 -> a7 (edge bounce) -> b8 (edge bounce) -> c7
    let mut battle = scene(pieces::CARDINAL, PLAYER);
    let from = square(PLAYER, 0, 0);
    let to = square(PLAYER, -1, 3);
    let (path, bounces) = execute_and_get_event(&mut battle, from, to);
    assert_eq!(
        path,
        vec![
            square(PLAYER, 0, 0),
            square(PLAYER, -1, 1),
            square(PLAYER, -2, 2),
            square(PLAYER, -3, 3),
            square(PLAYER, -2, 4),
            square(PLAYER, -1, 3),
        ]
    );
    assert_eq!(
        bounces,
        vec![
            BouncePoint {
                at: square(PLAYER, -3, 3),
                wall: None,
                surface: BounceSurface::Edge,
            },
            BouncePoint {
                at: square(PLAYER, -2, 4),
                wall: None,
                surface: BounceSurface::Edge,
            },
        ]
    );

    // Cult leader: d4 -> e5 -> [bouncing_pawn at f6] -> d6 -> [bouncing_pawn at c7] -> e7
    let mut battle = scene(pieces::CULT_LEADER, PLAYER);
    block_other_casts(&mut battle, PLAYER, (1, 1));
    put(&mut battle, PLAYER, 2, 0, PAWN, PLAYER);
    put(&mut battle, PLAYER, 2, 2, pieces::BOUNCING_PAWN, PLAYER);
    put(&mut battle, PLAYER, -1, 3, pieces::BOUNCING_PAWN, PLAYER);
    let to = square(PLAYER, 1, 3);
    let (path, bounces) = execute_and_get_event(&mut battle, from, to);
    assert_eq!(
        path,
        vec![
            square(PLAYER, 0, 0),
            square(PLAYER, 1, 1),
            square(PLAYER, 0, 2),
            square(PLAYER, 1, 3),
        ]
    );
    assert_eq!(
        bounces,
        vec![
            BouncePoint {
                at: square(PLAYER, 1, 1),
                wall: Some(square(PLAYER, 2, 2)),
                surface: BounceSurface::WallPiece,
            },
            BouncePoint {
                at: square(PLAYER, 0, 2),
                wall: Some(square(PLAYER, -1, 3)),
                surface: BounceSurface::WallPiece,
            },
        ]
    );
}

#[test]
fn straight_moves_edge_starts_and_non_bouncing_turns_have_empty_bounces() {
    // Non-bouncing bending pieces
    for (kind, to_xy) in [
        (pieces::HOOK, (2, 1)),
        (pieces::TENGU, (2, 2)),
        (pieces::TEMPEST_ROOK, (2, 1)),
    ] {
        let mut battle = scene(kind, PLAYER);
        let from = square(PLAYER, 0, 0);
        let to = square(PLAYER, to_xy.0, to_xy.1);
        let (_, bounces) = execute_and_get_event(&mut battle, from, to);
        assert!(bounces.is_empty(), "piece {kind} must have empty bounces");
    }

    // Bouncing piece stopping BEFORE bounce
    let mut battle = scene(pieces::BOUNCING_ROOK, PLAYER);
    let from = square(PLAYER, 0, 0);
    let edge_square = square(PLAYER, 0, 4);
    let (_, bounces) = execute_and_get_event(&mut battle, from, edge_square);
    assert!(bounces.is_empty(), "stopping at edge without bouncing must have empty bounces");

    // Bouncing piece starting ON a board edge moving straight along the file must prefer 0-bounce straight route
    let mut players = Battle::standard_roster();
    for piece in &mut players {
        piece.position = None;
    }
    players[4].position = Some(Position::new(7, 7));
    let edge_origin = Position::new(3, 0);
    players[8].kind = pieces::BOUNCING_ROOK;
    players[8].position = Some(edge_origin);
    let mut battle = Battle::new(BattleStart {
        players,
        encounter: Encounter {
            enemies: vec![EnemyPiece {
                id: 100,
                kind: KING,
                position: Position::new(7, 0),
                stats_override: None,
            }],
            royal_id: 100,
            additional_royal_ids: vec![],
        },
    })
    .unwrap();
    let (_, bounces) = execute_and_get_event(&mut battle, edge_origin, Position::new(3, 3));
    assert!(bounces.is_empty(), "straight move from board edge must have empty bounces");
}

#[test]
fn emperor_absorbing_bouncing_piece_records_bounces_automatically() {
    let mut battle = scene(pieces::EMPEROR, PLAYER);
    battle.enable_move_rights();
    battle.grant_move_rights(9, 2).unwrap();
    let from = square(PLAYER, 0, 0);
    let capture_at = square(PLAYER, 0, 1);
    put(&mut battle, PLAYER, 0, 1, pieces::BOUNCING_ROOK, ENEMY);
    execute(&mut battle, from, capture_at);
    let to = square(PLAYER, 2, 4);
    let (path, bounces) = execute_and_get_event(&mut battle, capture_at, to);
    assert_eq!(path.last(), Some(&to));
    assert_eq!(
        bounces,
        vec![BouncePoint {
            at: square(PLAYER, 0, 4),
            wall: None,
            surface: BounceSurface::Edge,
        }]
    );
}

#[test]
fn snapshot_serializes_bounce_surfaces_and_omits_empty_bounces() {
    use chesslayer::game::{Command, Game, SimulatorConfig};

    let config = SimulatorConfig {
        encounter: 0,
        seed: 17,
        relics: vec![],
        upgrades: vec![],
    };
    let mut game = Game::new_simulator(&config).unwrap();
    let from = Position::new(3, 4);
    let wall_pos = Position::new(3, 2);
    let to = Position::new(5, 3);
    game.battle.board.set_piece(from, Some(Piece { id: 90, kind: pieces::BOUNCING_ROOK, owner: PLAYER })).unwrap();
    game.battle.board.set_piece(wall_pos, Some(Piece { id: 91, kind: pieces::ELASTIC_BODY, owner: PLAYER })).unwrap();
    game.battle.board.set_piece(Position::new(3, 3), None).unwrap();
    game.battle.board.set_piece(Position::new(4, 3), None).unwrap();
    game.battle.board.set_piece(to, None).unwrap();
    game.dispatch(Command::Move {
        from: battle_cell(from),
        to: battle_cell(to),
        promotion: None,
    })
    .unwrap();
    let snap = serde_json::to_value(game.snapshot()).unwrap();
    let event = snap["combat_events"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["kind"] == "action_resolved" && e["action_id"] == "move")
        .expect("action_resolved move event");
    assert_eq!(
        event["bounces"],
        serde_json::json!([{
            "cell": battle_cell(Position::new(3, 3)),
            "wall": battle_cell(wall_pos),
            "surface": "elastic_body",
        }])
    );

    // Non-bouncing move omits `bounces`
    let mut game2 = Game::new_simulator(&config).unwrap();
    game2.battle.board.set_piece(Position::new(0, 6), None).unwrap();
    let king_from = Position::new(4, 7);
    let king_to = Position::new(4, 6);
    game2.battle.board.set_piece(king_to, None).unwrap();
    game2.dispatch(Command::Move {
        from: battle_cell(king_from),
        to: battle_cell(king_to),
        promotion: None,
    })
    .unwrap();
    let snap2 = serde_json::to_value(game2.snapshot()).unwrap();
    let event2 = snap2["combat_events"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["kind"] == "action_resolved" && e["action_id"] == "move")
        .expect("action_resolved move event");
    assert!(event2.get("bounces").is_none(), "empty bounces should be skipped in JSON");
}
