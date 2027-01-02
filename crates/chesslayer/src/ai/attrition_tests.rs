use super::{evaluation::Evaluation, StandardTier};
use crate::{
    content::{pieces::WAREHOUSE, Rng},
    Battle, BattleOptions, BattleStart, Encounter, EnemyPiece, GameResult, PieceType, PlayerPiece,
    Position, KING, KNIGHT, PAWN, PLAYER, QUEEN, ROOK,
};

fn scene(players: &[(PieceType, Position)], enemies: &[(PieceType, Position)]) -> Battle {
    let players = players
        .iter()
        .enumerate()
        .map(|(index, &(kind, at))| PlayerPiece {
            id: index as u32 + 1,
            kind,
            origin: at,
            position: Some(at),
            moved: false,
            upgrades: vec![],
            persistent: if index == 0 { [("royal".into(), 1)].into() } else { Default::default() },
            random_abilities: vec![],
        })
        .collect();
    let enemies = enemies
        .iter()
        .enumerate()
        .map(|(index, &(kind, position))| EnemyPiece {
            id: index as u32 + 100,
            kind,
            position,
            stats_override: None,
        })
        .collect();
    let mut battle = Battle::with_options(
        BattleStart {
            players,
            encounter: Encounter {
                enemies,
                royal_id: 100,
                additional_royal_ids: vec![],
            },
        },
        BattleOptions::default(),
        &mut Rng::new(19),
    )
    .unwrap();
    battle.end_turn().unwrap();
    battle
}

#[test]
fn standard_takes_an_equal_defended_exchange() {
    let d6 = Position::new(3, 2);
    let h6 = Position::new(7, 2);
    let mut battle = scene(
        &[(KING, Position::new(0, 0)), (ROOK, d6), (ROOK, h6)],
        &[(KING, Position::new(6, 7)), (ROOK, Position::new(3, 4))],
    );
    let action = StandardTier::Elite
        .choose(&battle)
        .unwrap()
        .unwrap();
    battle.apply_battle_action(&action).unwrap();
    assert!(battle.piece_position(2).is_none(), "{action:?}");
    let reply = battle
        .battle_actions(h6)
        .unwrap()
        .into_iter()
        .find(|reply| reply.target() == d6)
        .unwrap();
    battle.apply_battle_action(&reply).unwrap();
    assert!(battle.piece_position(101).is_none());
    assert_eq!(battle.result, GameResult::Ongoing);
}

#[test]
fn standard_values_permanent_attrition_when_its_royal_cannot_escape() {
    let b8 = Position::new(1, 0);
    let b7 = Position::new(1, 1);
    let battle = scene(
        &[
            (KING, Position::new(7, 7)),
            (ROOK, b8),
            (QUEEN, Position::new(5, 3)),
            (PAWN, Position::new(2, 6)),
        ],
        &[
            (PAWN, b7),
            // This immobile ally blocks the royal pawn's advance.
            (WAREHOUSE, Position::new(1, 2)),
            (KNIGHT, Position::new(3, 4)),
        ],
    );
    let finish = |mut branch: Battle| {
        let reply = branch
            .battle_actions(b8)
            .unwrap()
            .into_iter()
            .find(|reply| reply.target() == b7)
            .unwrap();
        branch.apply_battle_action(&reply).unwrap();
        assert!(matches!(
            branch.result,
            GameResult::Win { winner: PLAYER, .. }
        ));
        branch
    };

    let evaluation = Evaluation::new(&battle, false, StandardTier::Normal);
    let mut unharmed = battle.clone();
    unharmed.end_turn().unwrap();
    let unchanged = evaluation.terminal(&finish(unharmed)).unwrap();
    assert_eq!(unchanged.total(), -super::evaluation::VICTORY_BONUS);
    assert_eq!(unchanged.player_loss, 0);

    let mut with_capture = battle.clone();
    let action = StandardTier::Elite
        .choose(&battle)
        .unwrap()
        .unwrap();
    with_capture.apply_battle_action(&action).unwrap();
    assert!(with_capture.piece_position(3).is_none(), "{action:?}");
    let with_capture = finish(with_capture);
    let with_loss = evaluation.terminal(&with_capture).unwrap();
    assert!(with_loss.total() > unchanged.total());
    assert_eq!(with_loss.total() - unchanged.total(), with_loss.persistent_player_loss);
    let with_revival = Evaluation::new(&battle, true, StandardTier::Normal).terminal(&with_capture).unwrap();
    assert_eq!(with_revival.total(), unchanged.total());

    let mut damaged = battle;
    damaged.set_health(3, 4, 4);
    let evaluation = Evaluation::new(&damaged, false, StandardTier::Normal);
    damaged.set_health(3, 1, 4);
    assert!(evaluation.player_loss(&damaged) > 0);
    damaged.end_turn().unwrap();
    assert_eq!(evaluation.terminal(&finish(damaged)).unwrap().total(), unchanged.total());
}

#[test]
fn nonroyal_enemy_sacrifices_rook_for_defended_minor_piece() {
    let d6 = Position::new(3, 2);
    let h6 = Position::new(7, 2);
    for tier in [StandardTier::Normal, StandardTier::Elite] {
        let mut battle = scene(
            &[(KING, Position::new(0, 0)), (KNIGHT, d6), (ROOK, h6)],
            &[(KING, Position::new(6, 7)), (ROOK, Position::new(3, 4))],
        );
        let action = tier.choose(&battle).unwrap().unwrap();
        battle.apply_battle_action(&action).unwrap();
        assert!(
            battle.piece_position(2).is_none(),
            "{tier:?}: non-royal rook should sacrifice to capture defended knight, got {action:?}"
        );
        assert_eq!(battle.result, GameResult::Ongoing);
    }
}

#[test]
fn enemy_royal_avoids_suicidal_capture_into_immediate_recapture() {
    let d6 = Position::new(3, 2);
    let h6 = Position::new(7, 2);
    let battle = scene(
        &[(KING, Position::new(0, 0)), (ROOK, d6), (ROOK, h6)],
        &[(ROOK, Position::new(3, 4))],
    );
    for tier in [StandardTier::Normal, StandardTier::Elite, StandardTier::Boss] {
        let action = tier.choose(&battle).unwrap().unwrap();
        assert_ne!(
            action.target(),
            d6,
            "{tier:?}: sole enemy royal must not suicide into defended rook, got {action:?}"
        );
    }
}
