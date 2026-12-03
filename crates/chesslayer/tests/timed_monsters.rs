use chesslayer::cards::CardTurnRule;
use chesslayer::content::{cards::CardKind, encounters::floor_one_beta, pieces};
use chesslayer::game::{Command, Game, SimulatorConfig};
use chesslayer::{
    battle_cell, battle_position, ActiveAbilityId, BattleAction, CombatEvent, Effect,
};

fn simulator(encounter_id: &str) -> Game {
    let encounter = floor_one_beta::definitions()
        .find(|encounter| encounter.id == encounter_id)
        .unwrap();
    Game::new_simulator(&SimulatorConfig {
        squad: "avenger".into(),
        encounter: encounter.index,
        seed: 17,
        deck: vec![CardKind::PawnOrder; 12],
        relics: vec![],
        upgrades: vec![],
    })
    .unwrap()
}

fn ability(from: usize, ability: ActiveAbilityId) -> Command {
    Command::EnemyAbilitySelected {
        from,
        ability,
        targets: vec![],
        copied_kind: None,
    }
}

fn movement(game: &Game, from: usize, to: usize) -> Command {
    let index = game
        .battle
        .battle_actions(battle_position(from).unwrap())
        .unwrap()
        .iter()
        .filter(|action| action.legacy_action().is_some())
        .position(|action| {
            matches!(action, BattleAction::Move(_)) && battle_cell(action.destination()) == to
        })
        .unwrap();
    Command::EnemyStepSelected {
        from: Some(from),
        index: Some(index),
    }
}

#[test]
fn guerrilla_opens_the_ring_for_two_plies_and_uses_real_movement() {
    let mut game = simulator("beta-1F-E02");
    game.dispatch(Command::EndTurn).unwrap();
    game.dispatch(ability(4, ActiveAbilityId::SpaceExpansion))
        .unwrap();
    assert_eq!(game.battle.subspace().unwrap().remaining, 2);
    assert_eq!(
        (game.battle.board.width(), game.battle.board.height()),
        (8, 8)
    );
    for cell in 0..100 {
        let at = battle_position(cell).unwrap();
        assert_eq!(battle_cell(at), cell);
        assert_eq!(game.battle.board.index(at), Some(cell));
    }

    let from = battle_position(4).unwrap();
    let outside = battle_position(69).unwrap();
    assert!(game
        .battle
        .apply_resolved_card_effect(&chesslayer::DefaultAction::one(
            chesslayer::ActionStep::new(from, outside, outside, Effect::Move)
        ))
        .is_err());
    assert_eq!(game.battle.piece_position(100).unwrap().0, from);

    game.dispatch(Command::EndTurn).unwrap();
    assert_eq!(game.battle.subspace().unwrap().remaining, 1);
    assert!(game.enemy_battle_recommendation().unwrap().is_some());
    let command = movement(&game, 4, 69);
    let mut restored = game.clone();
    restored.replay_command(command.clone()).unwrap();
    game.dispatch(command).unwrap();

    let returned = battle_position(3).unwrap();
    assert_eq!(game.battle.piece_position(100).unwrap().0, returned);
    assert_eq!(
        restored.battle.piece_position(100),
        game.battle.piece_position(100)
    );
    assert_eq!(restored.battle.combat_events, game.battle.combat_events);
    assert!(game.battle.subspace().is_none());
    assert!(!game.battle.board.contains(outside));
    assert!(game.battle.combat_events.iter().any(|event| matches!(
        event,
        CombatEvent::SpaceExpansion { actor_id: 100, remaining: 0, return_move: Some((from, to)) }
            if (*from, *to) == (outside, returned)
    )));
}

#[test]
fn guerrilla_moves_within_the_ring_and_captures_on_its_way_back() {
    let mut game = simulator("beta-1F-E02");
    game.dispatch(Command::EndTurn).unwrap();
    game.dispatch(ability(4, ActiveAbilityId::SpaceExpansion))
        .unwrap();
    game.dispatch(Command::EndTurn).unwrap();
    game.battle.grant_agility(100, 2);
    game.dispatch(movement(&game, 4, 69)).unwrap();

    let gun = battle_position(12).unwrap();
    let victim = battle_position(13).unwrap();
    for (id, kind, at) in [(701, pieces::RIFLEMAN, gun), (702, pieces::PAWN, victim)] {
        game.battle
            .board
            .set_piece(
                at,
                Some(chesslayer::Piece {
                    kind,
                    owner: chesslayer::PLAYER,
                    id,
                }),
            )
            .unwrap();
    }
    let outside = battle_position(69).unwrap();
    assert!(game.battle.hit_chance(gun, outside).is_none());
    assert!(game
        .battle
        .preview_actions(gun)
        .unwrap()
        .iter()
        .all(|action| { game.battle.board.contains_base(action.destination) }));
    assert!(game
        .battle
        .blast_preview(pieces::DRONE, battle_position(4).unwrap())
        .iter()
        .all(|&at| game.battle.board.contains_base(at)));
    game.dispatch(movement(&game, 69, 68)).unwrap();
    game.dispatch(movement(&game, 68, 12)).unwrap();
    assert_eq!(game.battle.piece_position(100).unwrap().0, gun);
    assert!(game.battle.piece_position(701).is_none());
    assert!(game.battle.subspace().is_none());
}

#[test]
fn the_world_preserves_card_piles_and_requires_an_unfrozen_player_turn() {
    let mut game = simulator("beta-1F-E03");
    game.cards.turn_rule = CardTurnRule::Standard;
    let extra = game.cards.hand.pop().unwrap();
    game.cards.draw.push(extra);
    let hand = game.cards.hand.clone();
    let draw = game.cards.draw.clone();
    let discard = game.cards.discard.clone();
    let card = hand[0].id;
    let e2 = battle_position(52).unwrap();
    let pawn = game.battle.board.piece_at(e2).unwrap().unwrap().id;
    game.dispatch(Command::EndTurn).unwrap();
    game.dispatch(ability(4, ActiveAbilityId::TimeStop))
        .unwrap();

    let mut world_cell = 4;
    for remaining in (1..=3).rev() {
        assert_eq!(game.battle.time_stop().unwrap().remaining, remaining);
        assert!(game.battle.battle_actions(e2).unwrap().is_empty());
        for action in [
            Command::Move {
                from: 52,
                to: 44,
                promotion: None,
            },
            Command::SpecialAction { from: 52, to: 44 },
            Command::UseAbility {
                from: 52,
                ability: ActiveAbilityId::TimeStop,
                targets: vec![],
            },
            Command::PlayCard {
                id: card,
                target: Some(pawn),
            },
            Command::ResolveEffect { target: pawn },
            Command::DeveloperSetUpgrade {
                id: pawn,
                target: 1,
            },
        ] {
            assert!(game.dispatch(action).is_err());
        }
        game.dispatch(Command::EndTurn).unwrap();
        assert_eq!(game.cards.hand, hand);
        assert_eq!(game.cards.draw, draw);
        assert_eq!(game.cards.discard, discard);
        assert!(game
            .dispatch(ability(world_cell, ActiveAbilityId::TimeStop))
            .is_err());
        if remaining == 1 {
            assert!(game.battle.time_stop().is_none());
        }
        let to = if world_cell == 4 { 3 } else { 4 };
        game.dispatch(movement(&game, world_cell, to)).unwrap();
        world_cell = to;
    }
    assert!(game.cards.hand.len() > hand.len());
    game.dispatch(Command::PlayCard {
        id: card,
        target: Some(pawn),
    })
    .unwrap();
    game.dispatch(Command::EndTurn).unwrap();
    game.dispatch(ability(world_cell, ActiveAbilityId::TimeStop))
        .unwrap();
    assert_eq!(game.battle.time_stop().unwrap().remaining, 3);
}
