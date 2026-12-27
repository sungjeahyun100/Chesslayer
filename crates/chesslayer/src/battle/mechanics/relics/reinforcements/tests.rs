use super::*;
use crate::{
    game::{Game, Reward},
    map::NodeKind,
};

fn p(file: i32, rank: i32) -> Position {
    Position::new(file, rank)
}

fn play(battle: &mut Battle, from: Position, to: Position) {
    let movement = battle
        .legal_actions(from)
        .unwrap()
        .into_iter()
        .find(|a| a.first.move_to == to)
        .unwrap();
    battle.apply_piece_action(&movement).unwrap();
}

fn continue_after_save(battle: &mut Battle, next: impl Fn(&mut Battle)) {
    let mut restored = round_trip(battle);
    next(battle);
    next(&mut restored);
    assert_eq!(battle.export_state(), restored.export_state());
}

fn next_round(battle: &mut Battle) {
    battle.end_turn().unwrap();
    battle.end_turn().unwrap();
}

#[test]
fn cell_division_summons_free_unpromotable_pawn_outside_the_roster() {
    let mut b = expedition(
        &[(KING, 4, 7), (TEMPEST_PAWN, 2, 3), (ROOK, 7, 5)],
        &[(KING, 7, 0), (KNIGHT, 3, 2)],
        &[Relic::CellDivision],
    );
    play(&mut b, p(2, 3), p(3, 2));
    let pawn = b.board.piece_at(p(3, 1)).unwrap().unwrap();
    assert_eq!(pawn.kind, PAWN);
    assert_eq!(b.move_mana_cost(pawn), Some(0));
    assert!(b.mechanics.temporary_pieces.contains(&pawn.id));
    assert!(!b.outcome().iter().any(|piece| piece.id == pawn.id));
    let moves = b.legal_actions(p(3, 1)).unwrap();
    assert_eq!(moves.len(), 1);
    assert!(moves[0].first.transition.is_none());
    let mana = b.mana();
    continue_after_save(&mut b, |b| play(b, p(3, 1), p(3, 0)));
    assert_eq!(b.mana(), mana);
    assert_eq!(b.board.piece_at(p(3, 0)).unwrap(), Some(pawn));
    play(&mut b, p(7, 5), p(7, 0));
    assert_eq!(b.phase, Phase::Finished);
    assert!(b.piece_position(pawn.id).is_none());
    assert_eq!(b.capture_records().len(), 2);
}

#[test]
fn cell_division_uses_empty_cardinal_cells_in_order_and_stops_at_four() {
    let at = p(3, 3);
    let mut b = expedition(
        &[(KING, 4, 7), (PAWN, 3, 3)],
        &[(KING, 7, 0)],
        &[Relic::CellDivision],
    );
    let captor = b.board.piece_at(at).unwrap().unwrap();
    let split = |b: &mut Battle| {
        let victim = Piece {
            id: 200,
            kind: PAWN,
            owner: ENEMY,
        };
        b.resolve_reinforcement_capture(captor, victim, at, CaptureCause::Movement)
            .unwrap();
    };
    for cell in [p(3, 2), p(2, 3), p(4, 3), p(3, 4)] {
        split(&mut b);
        assert_eq!(b.board.piece_at(cell).unwrap().unwrap().kind, PAWN);
    }
    let id = b.board.piece_at(p(3, 2)).unwrap().unwrap().id;
    b.remove_nonroyals(&[id]).unwrap();
    split(&mut b);
    assert!(b.board.piece_at(p(3, 2)).unwrap().is_none());
    assert_eq!(b.mechanics.relic_state.split_pawns.len(), 4);

    let mut blocked = expedition(
        &[
            (KING, 4, 7),
            (PAWN, 2, 4),
            (ROOK, 3, 2),
            (ROOK, 2, 3),
            (ROOK, 4, 3),
            (ROOK, 3, 4),
        ],
        &[(KING, 7, 0), (BISHOP, 3, 3)],
        &[Relic::CellDivision],
    );
    play(&mut blocked, p(2, 4), at);
    assert!(blocked.mechanics.relic_state.split_pawns.is_empty());
}

#[test]
fn phantom_reinforcements_pause_then_reset_and_only_the_first_move_is_free() {
    let mut b = expedition(
        &[(KING, 4, 7), (ROOK, 1, 7)],
        &[(KING, 7, 0)],
        &[Relic::PhantomReinforcements],
    );
    play(&mut b, p(1, 7), a1());
    next_round(&mut b);
    assert_eq!(b.mechanics.relic_state.reinforcement_turns, 1);
    play(&mut b, a1(), p(1, 7));
    next_round(&mut b);
    assert_eq!(b.mechanics.relic_state.reinforcement_turns, 2);
    continue_after_save(&mut b, next_round);
    let rook = b.board.piece_at(a1()).unwrap().unwrap();
    assert_eq!(rook.kind, ROOK);
    assert_eq!(b.move_mana_cost(rook), Some(0));
    assert!(!b.outcome().iter().any(|piece| piece.id == rook.id));
    let mana = b.mana();
    continue_after_save(&mut b, |b| play(b, a1(), p(0, 6)));
    assert_eq!(b.mana(), mana);
    assert_eq!(b.move_mana_cost(rook), Some(3));
    for _ in 0..4 {
        next_round(&mut b);
        assert!(b.board.piece_at(a1()).unwrap().is_none());
    }
    next_round(&mut b);
    let second = b.board.piece_at(a1()).unwrap().unwrap();
    assert_ne!(rook.id, second.id);
    assert_eq!(b.move_mana_cost(second), Some(0));
    next_round(&mut b);
    assert_eq!(b.move_mana_cost(second), Some(3));
    play(&mut b, p(0, 6), p(0, 0));
    next_round(&mut b);
    play(&mut b, p(0, 0), p(7, 0));
    assert_eq!(b.phase, Phase::Finished);
    assert!(b.piece_position(rook.id).is_none() && b.piece_position(second.id).is_none());
}

#[test]
fn desperation_banner_respects_opening_blockers_and_awards_mana_after_reset() {
    let mut b = expedition(
        &[
            (KING, 4, 7),
            (TEMPEST_PAWN, 2, 5),
            (PAWN, 2, 6),
            (PAWN, 3, 6),
            (PAWN, 4, 6),
        ],
        &[
            (KING, 7, 0),
            (ROOK, 2, 0),
            (BISHOP, 3, 5),
            (pieces::BARRIER, 4, 5),
        ],
        &[Relic::DesperationBanner],
    );
    for (id, at) in [(2, p(2, 4)), (3, p(2, 6)), (4, p(3, 6)), (5, p(4, 6))] {
        assert_eq!(b.piece_position(id).unwrap().0, at);
        assert!(b.mechanics.relic_state.banner_pawns.contains(&id));
        assert!(!b.moved_ids.contains(&id));
    }
    let mana = b.mana().unwrap();
    b.mechanics.enemy_actions = 2;
    b.end_turn().unwrap();
    continue_after_save(&mut b, |b| play(b, p(2, 0), p(2, 4)));
    assert!(b.piece_position(2).is_none() && b.piece_position(101).is_none());
    let removal = b.capture_records().last().unwrap();
    assert_eq!(removal.cause, CaptureCause::SelfDestruct);
    assert_eq!(removal.captor_owner, None);
    assert_eq!(b.mechanics.relic_state.banner_mana, 1);
    continue_after_save(&mut b, |b| b.end_turn().unwrap());
    assert_eq!(b.mana(), Some(mana + 1));
}

#[test]
fn desperation_banner_spares_dynamic_royals_and_nonroyal_bosses() {
    for (enemies, id) in [
        (vec![(ROOK, 2, 3)], 100),
        (vec![(KING, 7, 0), (pieces::TRIBAL_DICTATOR, 2, 3)], 101),
    ] {
        let mut b = expedition(
            &[(KING, 4, 7), (PAWN, 2, 5)],
            &enemies,
            &[Relic::DesperationBanner],
        );
        let mana = b.mana();
        b.end_turn().unwrap();
        play(&mut b, p(2, 3), p(2, 4));
        assert_eq!(b.piece_position(id).unwrap().0, p(2, 4));
        assert_eq!(b.capture_records().len(), 1);
        assert_eq!(b.mechanics.relic_state.banner_mana, 0);
        assert_eq!(b.mana(), mana);
    }
}

#[test]
fn dress_code_is_seeded_excludes_the_royal_and_never_credits_a_capture() {
    let mut b = expedition(
        &[(KING, 4, 7)],
        &[
            (KNIGHT, 4, 0),
            (BISHOP, 2, 1),
            (TEMPEST_KNIGHT, 3, 1),
            (KNIGHT, 5, 1),
        ],
        &[Relic::DressCode],
    );
    continue_after_save(&mut b, Battle::apply_dress_code);
    assert!(b.piece_position(100).is_some());
    assert_eq!(b.living(ENEMY).len(), 2);
    assert!(b.capture_records().is_empty());
    assert_eq!(b.relic_victory_gold(5), 0);
    continue_after_save(&mut b, |b| b.end_turn().unwrap());
    assert_eq!(b.relic_victory_gold(14), 8);
}

#[test]
fn dress_code_only_reduces_ordinary_battle_rewards() {
    for (kind, index, gold) in [
        (NodeKind::Combat, 2, 8),
        (NodeKind::Elite, 6, 50),
        (NodeKind::Boss, 18, 100),
    ] {
        let mut game = Game::new(41).unwrap();
        game.grant_relic(Relic::DressCode);
        game.debug_enter_node(kind, Some(index)).unwrap();
        assert_eq!(
            game.battle.mechanics.relic_state.exiled,
            if kind == NodeKind::Combat { 2 } else { 0 }
        );
        game.debug_finish_battle(PLAYER).unwrap();
        assert_eq!(game.gold, gold);
        assert!(game
            .reward_offers()
            .iter()
            .all(|offer| !matches!(offer.reward, Reward::Recruit { .. })));
    }
}
