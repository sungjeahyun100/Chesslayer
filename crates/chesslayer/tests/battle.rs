use chesslayer::content::Rng;
use chesslayer::*;
fn p(x: i32, y: i32) -> Position {
    Position::new(x, y)
}
fn player(id: u32, kind: u16, pos: Position) -> PlayerPiece {
    PlayerPiece {
        id,
        kind,
        origin: pos,
        position: Some(pos),
        moved: false,
        upgrades: vec!["veteran".into()],
        persistent: if id == 1 { [("royal".into(), 1)].into() } else { Default::default() },
        random_abilities: vec![],
    }
}
fn enemy(id: u32, kind: u16, pos: Position) -> EnemyPiece {
    EnemyPiece {
        id,
        kind,
        position: pos,
        stats_override: None,
    }
}
fn battle(players: Vec<PlayerPiece>, enemies: Vec<EnemyPiece>, royal: u32) -> Battle {
    Battle::new(BattleStart {
        players,
        encounter: Encounter {
            enemies,
            royal_id: royal,
            additional_royal_ids: vec![],
        },
    })
    .unwrap()
}
fn action(b: &Battle, from: Position, to: Position) -> DefaultAction {
    b.legal_actions(from)
        .unwrap()
        .into_iter()
        .find(|a| a.first.move_to == to)
        .unwrap()
}
#[test]
fn royal_status_follows_designated_instances_across_a_save() {
    let mut ordinary_king = player(2, KING, p(6, 7));
    let mut royal_pawn = player(1, PAWN, p(0, 7));
    ordinary_king.upgrades.clear();
    royal_pawn.upgrades.clear();
    let mut live = Battle::new(BattleStart {
        players: vec![ordinary_king, royal_pawn],
        encounter: Encounter {
            enemies: vec![
                enemy(100, ROOK, p(0, 0)),
                enemy(101, ROOK, p(2, 0)),
                enemy(102, KING, p(4, 0)),
            ],
            royal_id: 100,
            additional_royal_ids: vec![101],
        },
    })
    .unwrap();
    let mut restored = Battle::restore_state(live.export_state()).unwrap();
    assert_eq!(restored.export_state(), live.export_state());

    for battle in [&mut live, &mut restored] {
        assert_eq!(battle.king_id(), 1);
        for id in [1, 100, 101] {
            assert!(battle.is_royal_piece(id));
        }
        for id in [2, 102] {
            assert!(!battle.is_royal_piece(id));
        }
        battle.force_remove(&[2, 100, 102]).unwrap();
        assert_eq!(battle.result(), GameResult::Ongoing);
        battle.force_remove(&[101]).unwrap();
        assert!(matches!(battle.result(), GameResult::Win { winner: PLAYER, .. }));
    }
    assert_eq!(restored.export_state(), live.export_state());
}

#[test]
fn stale_public_action_is_rejected_without_changing_battle() {
    let mut b = battle(
        vec![player(1, KING, p(4, 7)), player(2, ROOK, p(0, 6))],
        vec![enemy(100, BISHOP, p(0, 3))],
        100,
    );
    let stale = action(&b, p(0, 6), p(0, 3));
    let blocker = b.board.piece_at(p(0, 3)).unwrap();
    b.board.set_piece(p(0, 3), None).unwrap();
    b.board.set_piece(p(0, 5), blocker).unwrap();
    let before = b.board.clone();
    assert_eq!(b.apply_piece_action(&stale), Err(Error::IllegalAction));
    assert_eq!(b.board, before);
    assert_eq!(b.turn, PLAYER);
    assert!(b.events().is_empty());
}
#[test]
fn roster_collision_and_persistence() {
    let roster = Battle::standard_roster();
    assert_eq!(roster.len(), 16);
    let victim = roster[8].clone();
    let b = battle(
        roster,
        vec![enemy(100, QUEEN, victim.position.unwrap())],
        100,
    );
    assert_eq!(b.player_pieces()[8].position, None);
    let next = battle(b.outcome(), vec![enemy(101, BISHOP, p(7, 0))], 101);
    assert_eq!(next.player_pieces()[8].position, None);
    assert_eq!(next.player_pieces()[8].upgrades, victim.upgrades);
    assert_eq!(next.result(), GameResult::Ongoing)
}
#[test]
fn nonking_royal_direct_capture_wins() {
    let mut b = battle(
        vec![player(1, KING, p(4, 7)), player(2, ROOK, p(0, 6))],
        vec![enemy(100, BISHOP, p(0, 3)), enemy(101, KING, p(7, 0))],
        100,
    );
    let m = action(&b, p(0, 6), p(0, 3));
    b.apply_piece_action(&m).unwrap();
    assert_eq!(
        b.result(),
        GameResult::Win {
            winner: PLAYER,
            reason: ResultReason::RoyalCaptured
        }
    );
    assert_eq!(b.player_pieces()[1].position, Some(p(0, 3)));
    assert_eq!(
        b.capture_records(),
        &[CaptureRecord {
            victim_id: 100,
            victim_kind: BISHOP,
            victim_layer: 0,
            victim_owner: ENEMY,
            captor_id: Some(2),
            captor_owner: Some(PLAYER),
            cause: CaptureCause::Movement,
        }]
    );
    assert!(b.player_pieces()[1].moved)
}

#[test]
fn ward_and_nonlethal_damage_do_not_add_capture_records() {
    let from = p(0, 6);
    let target = p(0, 3);
    let mut b = battle(
        vec![player(1, KING, p(4, 7)), player(2, ROOK, from)],
        vec![enemy(100, BISHOP, target)],
        100,
    );
    b.set_health(100, 2, 2);
    b.grant_ward(100).unwrap();
    for health in [2, 1] {
        let take = action(&b, from, target);
        b.apply_piece_action(&take).unwrap();
        assert_eq!(b.stats(100).health, health);
        assert!(b.capture_records().is_empty());
        b.end_turn().unwrap();
    }
    let take = action(&b, from, target);
    b.apply_piece_action(&take).unwrap();
    assert_eq!(b.capture_records().len(), 1);
    assert_eq!(b.capture_records()[0].victim_id, 100);
}

#[test]
fn rejected_card_rolls_back_earlier_capture_in_its_chain() {
    let from = p(0, 6);
    let first = p(0, 4);
    let royal = p(0, 2);
    let mut b = battle(
        vec![player(1, KING, p(4, 7)), player(2, ROOK, from)],
        vec![enemy(101, PAWN, first), enemy(100, BISHOP, royal)],
        100,
    );
    b.set_health(101, 4, 4);
    let mut effect = DefaultAction::one(ActionStep::new(from, first, first, Effect::Take));
    effect.continuation.push(ActionStep::new(first, royal, royal, Effect::Take));
    assert_eq!(b.apply_resolved_effect(&effect), Err(Error::ProtectedRoyal));
    assert!(b.capture_records().is_empty());
    assert_eq!(b.piece_position(101).unwrap().0, first);

    effect.continuation.clear();
    b.apply_resolved_effect(&effect).unwrap();
    assert_eq!(b.capture_records()[0].victim_id, 101);
    assert_eq!(b.capture_records()[0].cause, CaptureCause::Ability);
}

#[test]
fn self_destruct_records_every_victim_of_one_action() {
    use chesslayer::content::pieces::DRONE;
    let from = p(3, 4);
    let mut b = battle(
        vec![player(1, KING, p(4, 7)), player(2, DRONE, from)],
        vec![
            enemy(101, PAWN, p(4, 4)),
            enemy(102, PAWN, p(3, 3)),
            enemy(100, BISHOP, p(0, 0)),
        ],
        100,
    );
    b.use_drone_ability(from).unwrap();
    let records = b.capture_records();
    assert_eq!(
        records.iter().map(|record| record.victim_id).collect::<Vec<_>>(),
        [2, 101, 102]
    );
    assert!(records.iter().all(|record| {
        record.cause == CaptureCause::SelfDestruct
            && record.captor_id == Some(2)
            && record.captor_owner == Some(PLAYER)
    }));
}
#[test]
fn king_capture_loses_and_check_is_not_victory() {
    let mut b = battle(
        vec![player(1, KING, p(4, 4)), player(2, PAWN, p(0, 6))],
        vec![enemy(100, ROOK, p(4, 0)), enemy(101, KNIGHT, p(7, 0))],
        101,
    );
    assert_eq!(b.result(), GameResult::Ongoing);
    let m = action(&b, p(0, 6), p(0, 5));
    b.apply_piece_action(&m).unwrap();
    let m = action(&b, p(4, 0), p(4, 4));
    b.apply_piece_action(&m).unwrap();
    assert_eq!(
        b.result(),
        GameResult::Win {
            winner: ENEMY,
            reason: ResultReason::RoyalCaptured
        }
    )
}
#[test]
fn card_effect_keeps_turn() {
    let mut b = battle(
        vec![player(1, KING, p(4, 7)), player(2, ROOK, p(0, 6))],
        vec![enemy(100, QUEEN, p(7, 0))],
        100,
    );
    let effect = DefaultAction::one(ActionStep::new(p(0, 6), p(0, 5), p(0, 5), Effect::Move));
    b.apply_resolved_effect(&effect).unwrap();
    assert_eq!(b.turn, PLAYER);
    let m = action(&b, p(0, 5), p(0, 4));
    b.apply_piece_action(&m).unwrap();
    assert_eq!(b.turn, ENEMY)
}
#[test]
fn start_collision_with_king_loses() {
    let b = battle(
        vec![player(1, KING, p(4, 7))],
        vec![enemy(100, PAWN, p(4, 7))],
        100,
    );
    assert_eq!(
        b.result(),
        GameResult::Win {
            winner: ENEMY,
            reason: ResultReason::Counterattack
        }
    )
}
#[test]
fn overlapping_enemy_deployment_removes_only_the_ally() {
    let b = Battle::with_options(
        BattleStart {
            players: vec![
                player(1, KING, p(4, 7)),
                player(2, ROOK, p(0, 6)),
                player(3, KNIGHT, p(1, 6)),
            ],
            encounter: Encounter {
                enemies: vec![enemy(100, QUEEN, p(1, 6)), enemy(101, BISHOP, p(0, 6))],
                royal_id: 100,
                additional_royal_ids: vec![],
            },
        },
        BattleOptions::default(),
        &mut Rng::new(0),
    )
    .unwrap();
    assert_eq!(b.player_pieces()[1].position, None);
    assert_eq!(b.player_pieces()[2].position, None);
    assert_eq!(b.board.piece_at(p(0, 6)).unwrap().unwrap().id, 101);
    assert_eq!(b.board.piece_at(p(1, 6)).unwrap().unwrap().id, 100);
    assert_eq!(b.result(), GameResult::Ongoing);
    assert_eq!(b.events().len(), 2);
    assert!(b.events().iter().all(|event| event.contains("역습")));
}
#[test]
fn overlapping_royals_use_counterattack_rule() {
    let b = Battle::with_options(
        BattleStart {
            players: vec![player(1, KING, p(4, 7))],
            encounter: Encounter {
                enemies: vec![enemy(100, QUEEN, p(4, 7))],
                royal_id: 100,
                additional_royal_ids: vec![],
            },
        },
        BattleOptions::default(),
        &mut Rng::new(0),
    )
    .unwrap();
    assert_eq!(b.player_pieces()[0].position, None);
    assert_eq!(b.board.piece_at(p(4, 7)).unwrap().unwrap().id, 100);
    assert_eq!(
        b.result(),
        GameResult::Win {
            winner: ENEMY,
            reason: ResultReason::Counterattack
        }
    );
}
#[test]
fn orthodox_mate_position_does_not_end_battle() {
    let b = battle(
        vec![player(1, KING, p(0, 7))],
        vec![
            enemy(100, ROOK, p(0, 6)),
            enemy(101, ROOK, p(1, 6)),
            enemy(102, BISHOP, p(7, 0)),
        ],
        102,
    );
    assert_eq!(b.result(), GameResult::Ongoing);
    assert_eq!(b.phase(), Phase::Active);
}
