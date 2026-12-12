use chesslayer::content::pieces::{
    CORPSE, GLUTTON_FOLLOWER, INVITING_FOLLOWER, PROCESSION_FOLLOWER,
};
use chesslayer::content::Rng;
use chesslayer::{
    Battle, BattleOptions, BattleStart, Encounter, EnemyPiece, Phase, PieceId, PieceType,
    PlayerPiece, Position, ENEMY, KING, PAWN, PLAYER,
};

fn at(file: i32, rank: i32) -> Position {
    Position::new(file, rank)
}

fn battle(
    allies: &[(PieceId, PieceType, Position)],
    enemies: &[(PieceId, PieceType, Position)],
) -> Battle {
    Battle::with_options(
        BattleStart {
            players: allies
                .iter()
                .map(|&(id, kind, position)| PlayerPiece {
                    id,
                    kind,
                    origin: position,
                    position: Some(position),
                    moved: false,
                    upgrades: vec![],
                    persistent: Default::default(),
                })
                .collect(),
            encounter: Encounter {
                enemies: enemies
                    .iter()
                    .map(|&(id, kind, position)| EnemyPiece { id, kind, position })
                    .collect(),
                royal_id: 100,
                additional_royal_ids: vec![],
            },
        },
        BattleOptions {
            actions_per_turn: 2,
            ..BattleOptions::default()
        },
        &mut Rng::new(0),
    )
    .unwrap()
}

fn move_piece(battle: &mut Battle, from: Position, to: Position) {
    let action = battle
        .legal_actions(from)
        .unwrap()
        .into_iter()
        .find(|action| action.first.move_to == to)
        .unwrap_or_else(|| panic!("expected a legal action from {from:?} to {to:?}"));
    battle.apply_piece_action(&action).unwrap();
}

#[test]
fn inviting_followers_each_have_one_use() {
    let mut battle = battle(
        &[
            (1, KING, at(7, 7)),
            (2, INVITING_FOLLOWER, at(1, 4)),
            (3, INVITING_FOLLOWER, at(6, 4)),
        ],
        &[
            (100, KING, at(7, 0)),
            (101, PAWN, at(2, 3)),
            (102, PAWN, at(5, 3)),
            (103, CORPSE, at(1, 3)),
            (104, CORPSE, at(6, 3)),
            (105, CORPSE, at(1, 2)),
        ],
    );

    for (file, target) in [(1, 101), (6, 102)] {
        move_piece(&mut battle, at(file, 4), at(file, 3));
        assert_eq!(battle.pending_choice().unwrap().targets, [target]);
        battle.resolve_choice(target).unwrap();
        assert_eq!(battle.status(target).hunger, 1);
        assert_eq!(battle.turn, ENEMY);
        battle.end_turn().unwrap();
    }

    move_piece(&mut battle, at(1, 3), at(1, 2));
    assert!(battle.pending_choice().is_none());
    assert_eq!(battle.status(101).hunger, 1);
    assert_eq!(battle.turn, ENEMY);
}

#[test]
fn inviting_first_corpse_spends_use_with_no_eligible_target() {
    let mut battle = battle(
        &[(1, KING, at(7, 7)), (2, INVITING_FOLLOWER, at(1, 5))],
        &[
            (100, KING, at(7, 0)),
            (101, PAWN, at(1, 1)),
            (102, CORPSE, at(1, 4)),
            (103, CORPSE, at(1, 3)),
        ],
    );

    move_piece(&mut battle, at(1, 5), at(1, 4));
    assert!(battle.pending_choice().is_none());
    battle.end_turn().unwrap();

    move_piece(&mut battle, at(1, 4), at(1, 3));
    assert!(battle.pending_choice().is_none());
    assert_eq!(battle.status(101).hunger, 0);
}

#[test]
fn last_rank_corpse_capture_waits_for_hunger_then_removal_choices() {
    let mut battle = battle(
        &[(1, KING, at(7, 7)), (2, INVITING_FOLLOWER, at(3, 1))],
        &[
            (100, KING, at(5, 0)),
            (101, PAWN, at(4, 1)),
            (102, PAWN, at(7, 3)),
            (103, CORPSE, at(3, 0)),
        ],
    );

    move_piece(&mut battle, at(3, 1), at(3, 0));
    assert_eq!(battle.turn, PLAYER);
    assert_eq!(battle.actions_left, 1);
    assert_eq!(battle.pending_choice().unwrap().targets, [101]);
    battle.resolve_choice(101).unwrap();
    assert_eq!(battle.status(101).hunger, 1);
    assert_eq!(battle.turn, PLAYER);
    assert_eq!(battle.pending_choice().unwrap().targets, [101, 102]);
    battle.resolve_choice(102).unwrap();
    assert!(battle.piece_position(102).is_none());
    assert!(battle.pending_choice().is_none());
    assert_eq!(battle.turn, ENEMY);
}

#[test]
fn enemy_invitation_prefers_distance_then_piece_id() {
    let mut battle = battle(
        &[
            (1, KING, at(3, 5)),
            (2, PAWN, at(1, 4)),
            (3, PAWN, at(4, 4)),
            (9, PAWN, at(2, 3)),
        ],
        &[
            (100, KING, at(7, 0)),
            (101, INVITING_FOLLOWER, at(3, 3)),
            (102, CORPSE, at(3, 4)),
        ],
    );

    battle.end_turn().unwrap();
    move_piece(&mut battle, at(3, 3), at(3, 4));
    assert_eq!(battle.status(3).hunger, 1);
    for other in [1, 2, 9] {
        assert_eq!(battle.status(other).hunger, 0);
    }
    assert!(battle.pending_choice().is_none());
    assert_eq!(battle.turn, PLAYER);
}

#[test]
fn invitation_consumes_a_removed_target_without_changing_hunger() {
    let mut battle = battle(
        &[(1, KING, at(7, 7)), (2, INVITING_FOLLOWER, at(3, 2))],
        &[
            (100, KING, at(7, 0)),
            (101, PAWN, at(4, 1)),
            (102, CORPSE, at(3, 1)),
        ],
    );

    move_piece(&mut battle, at(3, 2), at(3, 1));
    assert!(battle.resolve_choice(100).is_err());
    assert_eq!(battle.pending_choice().unwrap().targets, [101]);
    assert_eq!(battle.force_remove(&[101]).unwrap(), 1);

    battle.resolve_choice(101).unwrap();
    assert_eq!(battle.status(101).hunger, 0);
    assert!(battle.pending_choice().is_none());
    assert_eq!(battle.turn, ENEMY);
}

#[test]
fn enemy_last_rank_removal_uses_board_order_and_bypasses_ward_and_health() {
    let mut battle = battle(
        &[
            (1, KING, at(7, 7)),
            (2, PAWN, at(0, 4)),
            (9, PAWN, at(0, 3)),
        ],
        &[(100, KING, at(7, 0)), (101, PROCESSION_FOLLOWER, at(3, 6))],
    );
    battle.set_health(9, 3, 3);
    battle.grant_ward(9).unwrap();

    battle.end_turn().unwrap();
    let actions_left = battle.actions_left;
    move_piece(&mut battle, at(3, 6), at(3, 7));
    assert!(battle.piece_position(9).is_none());
    assert!(!battle.has_ward(9));
    assert!(battle.piece_position(2).is_some());
    assert!(battle.pending_choice().is_none());
    assert_eq!(battle.actions_left, actions_left - 1);
    assert_eq!(battle.turn, ENEMY);
}

#[test]
fn last_rank_choice_can_resolve_after_royal_capture() {
    let mut battle = battle(
        &[(1, KING, at(7, 7)), (2, PROCESSION_FOLLOWER, at(3, 1))],
        &[(100, KING, at(4, 0)), (101, PAWN, at(6, 0))],
    );

    move_piece(&mut battle, at(3, 1), at(4, 0));
    assert_eq!(battle.phase, Phase::Finished);
    assert_eq!(battle.pending_choice().unwrap().targets, [101]);
    battle.resolve_choice(101).unwrap();
    assert!(battle.piece_position(101).is_none());
}

#[test]
fn final_rank_ability_uses_the_resolved_board_position() {
    let mut battle = battle(
        &[(1, KING, at(7, 7)), (2, PROCESSION_FOLLOWER, at(3, 1))],
        &[
            (100, KING, at(7, 0)),
            (101, PAWN, at(4, 0)),
            (102, PAWN, at(6, 0)),
        ],
    );
    battle.set_health(101, 2, 2);
    battle.grant_ward(101).unwrap();

    for _ in 0..2 {
        move_piece(&mut battle, at(3, 1), at(4, 0));
        assert_eq!(battle.piece_position(2).unwrap().0, at(3, 1));
        assert!(battle.pending_choice().is_none());
    }
    battle.end_turn().unwrap();

    move_piece(&mut battle, at(3, 1), at(4, 0));
    assert_eq!(battle.pending_choice().unwrap().targets, [102]);
}

#[test]
fn glutton_corpse_reward_remains_after_spending_the_card_move_right() {
    let mut battle = battle(
        &[(1, KING, at(7, 7)), (2, GLUTTON_FOLLOWER, at(1, 4))],
        &[(100, KING, at(7, 0)), (101, CORPSE, at(1, 3))],
    );
    battle.enable_card_movement();
    battle.grant_move_rights(2, 1).unwrap();

    move_piece(&mut battle, at(1, 4), at(1, 3));
    assert!(battle.piece_position(101).is_none());
    assert_eq!(battle.stats(2).move_rights, 1);
    assert_eq!(battle.turn, PLAYER);
}

#[test]
fn corpse_rewards_share_a_trigger_but_keep_their_own_limits_and_budgets() {
    use chesslayer::content::{pieces::ECSTATIC_LORD, Relic};
    let mut battle = battle(
        &[
            (1, ECSTATIC_LORD, at(1, 6)),
            (2, GLUTTON_FOLLOWER, at(2, 5)),
        ],
        &[
            (100, KING, at(7, 0)),
            (101, CORPSE, at(2, 4)),
            (102, CORPSE, at(2, 3)),
            (103, CORPSE, at(2, 2)),
        ],
    );
    battle.configure_relics(&[
        Relic::EternalFeastBell,
        Relic::EmptyGoblet,
        Relic::SilverCutlery,
        Relic::CarnivalFlare,
    ]);
    battle.enable_card_movement();
    battle.grant_move_rights(2, 1).unwrap();
    move_piece(&mut battle, at(2, 5), at(2, 4));
    assert_eq!(battle.take_resource_effects(), (2, 2, 0));
    assert_eq!(battle.status(2).agility, 1);
    assert_eq!(battle.stats(2).move_rights, 1);

    move_piece(&mut battle, at(2, 4), at(2, 3));
    assert_eq!(battle.take_resource_effects(), (0, 0, 0));
    assert_eq!(battle.status(2).agility, 1);
    battle.end_turn().unwrap();
    battle.end_turn().unwrap();
    assert_eq!(battle.status(2).agility, 6);
    assert_eq!(battle.stats(2).move_rights, 0);

    battle.grant_move_rights(2, 1).unwrap();
    move_piece(&mut battle, at(2, 3), at(2, 2));
    assert_eq!(battle.take_resource_effects(), (2, 2, 0));
}
