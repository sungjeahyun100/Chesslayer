use chesslayer::cards::CardTurnRule;
use chesslayer::content::{cards::CardKind, encounters::ENCOUNTERS, pieces};
use chesslayer::game::{Command, Game, SimulatorConfig};
use chesslayer::{
    battle_cell, battle_position, ActiveAbilityId, Battle, BattleAction, CombatEvent, Effect,
};

fn simulator(encounter_id: &str, seed: u32) -> Game {
    let encounter = ENCOUNTERS.iter()
        .find(|encounter| encounter.id == encounter_id)
        .unwrap();
    Game::new_simulator(&SimulatorConfig {
        squad: "avenger".into(),
        encounter: encounter.index,
        seed,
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

fn movement(battle: &Battle, from: usize, to: usize) -> (usize, BattleAction) {
    battle
        .battle_actions(battle_position(from).unwrap())
        .unwrap()
        .into_iter()
        .filter(|action| action.legacy_action().is_some())
        .enumerate()
        .find(|(_, action)| {
            matches!(action, BattleAction::Move(_)) && battle_cell(action.destination()) == to
        })
        .unwrap()
}

fn movement_command(game: &Game, from: usize, to: usize) -> Command {
    let (index, _) = movement(&game.battle, from, to);
    Command::EnemyStepSelected {
        from: Some(from),
        index: Some(index),
    }
}

#[test]
fn guerrilla_opens_the_ring_for_two_plies_and_uses_real_movement() {
    let mut game = simulator("mono-3F-E02", 17);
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
    let command = movement_command(&game, 4, 69);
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
    let mut game = simulator("mono-3F-E02", 17);
    game.dispatch(Command::EndTurn).unwrap();
    game.dispatch(ability(4, ActiveAbilityId::SpaceExpansion))
        .unwrap();
    game.dispatch(Command::EndTurn).unwrap();
    let mut battle = game.battle;
    battle.grant_agility(100, 2);
    let (_, enter) = movement(&battle, 4, 69);
    battle.apply_battle_action(&enter).unwrap();

    let gun = battle_position(12).unwrap();
    let victim = battle_position(13).unwrap();
    for (id, kind, at) in [(701, pieces::RIFLEMAN, gun), (702, pieces::PAWN, victim)] {
        battle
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
    assert!(battle.hit_chance(gun, outside).is_none());
    assert!(battle
        .preview_actions(gun)
        .unwrap()
        .iter()
        .all(|action| battle.board.contains_base(action.destination)));
    assert!(battle
        .blast_preview(pieces::DRONE, battle_position(4).unwrap())
        .iter()
        .all(|&at| battle.board.contains_base(at)));
    for (from, to) in [(69, 68), (68, 12)] {
        let (_, step) = movement(&battle, from, to);
        battle.apply_battle_action(&step).unwrap();
    }
    assert_eq!(battle.piece_position(100).unwrap().0, gun);
    assert!(battle.piece_position(701).is_none());
    assert!(battle.subspace().is_none());
}

#[test]
fn the_world_preserves_card_piles_and_requires_an_unfrozen_player_turn() {
    // This seed announces Time Stop both initially and after the required normal turn.
    let mut game = simulator("mono-3F-E03", 7);
    game.card_state_mut().unwrap().combat.turn_rule = CardTurnRule::Standard;
    let extra = game.card_state_mut().unwrap().combat.hand.pop().unwrap();
    game.card_state_mut().unwrap().combat.draw.push(extra);
    let hand = game.card_state().unwrap().combat.hand.clone();
    let draw = game.card_state().unwrap().combat.draw.clone();
    let discard = game.card_state().unwrap().combat.discard.clone();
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
        assert_eq!(game.card_state().unwrap().combat.hand, hand);
        assert_eq!(game.card_state().unwrap().combat.draw, draw);
        assert_eq!(game.card_state().unwrap().combat.discard, discard);
        assert!(game
            .dispatch(ability(world_cell, ActiveAbilityId::TimeStop))
            .is_err());
        if remaining == 1 {
            assert!(game.battle.time_stop().is_none());
        }
        let to = if world_cell == 4 { 3 } else { 4 };
        game.dispatch(movement_command(&game, world_cell, to))
            .unwrap();
        world_cell = to;
    }
    assert!(game.card_state().unwrap().combat.hand.len() > hand.len());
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
