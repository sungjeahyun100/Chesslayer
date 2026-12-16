use chesslayer::cards::CardTurnRule;
use chesslayer::content::{cards::CardKind, encounters::ENCOUNTERS, pieces};
use chesslayer::game::{Command, EnemyIntentView, ExpeditionDebugConfig, Game, SimulatorConfig};
use chesslayer::{
    battle_cell, battle_position, ActiveAbilityId, Battle, BattleAction, CombatEvent, Effect,
    Piece, ENEMY, PLAYER,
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
        .filter(|action| action.indexed_action().is_some())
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

fn after_expansion() -> Game {
    let mut game = simulator("mono-3F-E02", 17);
    game.dispatch(Command::EndTurn).unwrap();
    game.dispatch(ability(4, ActiveAbilityId::SpaceExpansion))
        .unwrap();
    game
}

#[test]
fn guerrilla_has_two_moves_after_casting_and_returns_once_on_collapse() {
    let mut game = after_expansion();
    assert_eq!(game.battle.subspace().unwrap().remaining, 2);
    assert_eq!(
        (game.battle.board.width(), game.battle.board.height()),
        (8, 8)
    );
    let ring = game.snapshot().subspace.unwrap().cells;
    let expected = (-1..=8).flat_map(|rank| {
        (-1..=8)
            .filter(move |file| matches!(file, -1 | 8) || matches!(rank, -1 | 8))
            .map(move |file| (file, rank))
    });
    assert!(ring.iter().map(|c| (c.file, c.rank)).eq(expected));
    assert!(ring.iter().map(|c| c.cell).eq(64..100));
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
    assert_eq!(game.battle.subspace().unwrap().remaining, 2);
    game.dispatch(movement_command(&game, 4, 68)).unwrap();
    assert_eq!(game.battle.turn, PLAYER);
    assert_eq!(game.battle.subspace().unwrap().remaining, 1);
    assert!(game
        .inspect_enemy(68)
        .unwrap()
        .moves
        .iter()
        .any(|m| m.to == 69));
    game.dispatch(Command::EndTurn).unwrap();
    assert_eq!(game.battle.subspace().unwrap().remaining, 1);
    let command = movement_command(&game, 68, 69);
    let mut restored = Game::restore_state(game.export_state()).unwrap();
    restored.dispatch(command.clone()).unwrap();
    game.dispatch(command).unwrap();

    let returned = battle_position(3).unwrap();
    assert_eq!(game.battle.piece_position(100).unwrap().0, returned);
    assert_eq!(
        restored.battle.piece_position(100),
        game.battle.piece_position(100)
    );
    assert_eq!(restored.battle.combat_events(), game.battle.combat_events());
    assert!(game.battle.subspace().is_none());
    assert!(!game.battle.board.contains(outside));
    assert_eq!(game.battle.board.cells().len(), 64);
    let occupants = game.battle.board.cells().iter().flatten();
    assert_eq!(occupants.filter(|p| p.id == 100).count(), 1);
    assert!(game.battle.combat_events().iter().any(|event| matches!(
        event,
        CombatEvent::SpaceExpansion { actor_id: 100, remaining: 0, return_move: Some((from, to)) }
            if (*from, *to) == (outside, returned)
    )));
}

#[test]
fn collapse_waits_for_a_playable_vacancy_instead_of_losing_the_guerrilla() {
    let mut game = after_expansion();
    game.dispatch(Command::EndTurn).unwrap();
    game.dispatch(movement_command(&game, 4, 69)).unwrap();
    let mut battle = game.battle;
    let mut mask: Vec<_> = battle
        .board
        .base_cells()
        .iter()
        .map(Option::is_some)
        .collect();
    battle.board.set_playable_mask(Some(mask.clone())).unwrap();
    battle.end_turn().unwrap();
    battle.end_turn().unwrap();
    assert_eq!(battle.subspace().unwrap().remaining, 0);
    assert_eq!(
        battle.piece_position(100).unwrap().0,
        battle_position(69).unwrap()
    );
    mask[5] = true;
    battle.board.set_playable_mask(Some(mask)).unwrap();
    battle.end_turn().unwrap();
    assert!(battle.subspace().is_none());
    assert_eq!(
        battle.piece_position(100).unwrap().0,
        battle_position(5).unwrap()
    );
}

#[test]
fn guerrilla_ai_follows_its_announcements_and_shelters_for_a_player_turn() {
    let mut game = simulator("mono-3F-E02", 17);
    assert!(matches!(
        game.snapshot().enemy_intents.as_slice(),
        [EnemyIntentView::Ability {
            ability: ActiveAbilityId::SpaceExpansion,
            ..
        }]
    ));
    game.dispatch(Command::EndTurn).unwrap();
    game.dispatch(Command::EnemyStep).unwrap();
    assert_eq!(game.battle.subspace().unwrap().remaining, 2);

    // Threaten e8 before the announced move, then try the same attack after entry.
    let queen = Piece {
        id: 701,
        kind: pieces::QUEEN,
        owner: PLAYER,
    };
    game.battle
        .board
        .set_piece(battle_position(12).unwrap(), Some(queen))
        .unwrap();
    game.battle.grant_move_rights(701, 1).unwrap();
    assert!(game.snapshot().moves.iter().any(|m| m.from == 12 && m.to == 4));

    for remaining in [2, 1] {
        assert_eq!(game.snapshot().enemy_intents, [EnemyIntentView::Move]);
        game.dispatch(Command::EndTurn).unwrap();
        assert_eq!(game.battle.subspace().unwrap().remaining, remaining);
        let before = game.battle.piece_position(100).unwrap().0;
        let command = game.enemy_battle_recommendation().unwrap().unwrap();
        assert!(
            matches!(command, Command::EnemyStepSelected { from: Some(cell), .. }
            if cell == battle_cell(before))
        );
        game.dispatch(command).unwrap();
        assert_eq!(game.battle.turn, PLAYER);
        let at = game.battle.piece_position(100).unwrap().0;
        if remaining == 2 {
            assert!(game.battle.board.contains(at) && !game.battle.board.contains_base(at));
            assert_eq!(game.snapshot().subspace.unwrap().remaining, 1);
            assert_eq!(game.inspect_enemy(battle_cell(at)).unwrap().piece_id, 100);
            game.battle.grant_move_rights(701, 1).unwrap();
            let moves = game.snapshot().moves;
            assert!(moves.iter().any(|m| m.from == 12));
            assert!(moves.iter().all(|m| m.to < 64));
            assert!(game
                .dispatch(Command::Move {
                    from: 12,
                    to: battle_cell(at),
                    promotion: None,
                })
                .is_err());
            assert_eq!(game.battle.piece_position(100).unwrap().0, at);
        } else {
            assert!(game.battle.board.contains_base(at));
            assert!(game.battle.subspace().is_none());
        }
    }
}

#[test]
fn guerrilla_skips_expansion_when_its_next_move_cannot_reach_the_ring() {
    let mut game = after_expansion();
    for (from, to) in [(4, 21), (21, 28)] {
        game.dispatch(Command::EndTurn).unwrap();
        game.dispatch(movement_command(&game, from, to)).unwrap();
    }
    assert!(game.battle.subspace().is_none());
    assert_eq!(game.snapshot().enemy_intents, [EnemyIntentView::Move]);
}

#[test]
fn a_preexisting_explosive_cannot_be_ignited_until_the_guerrilla_returns() {
    let mut game = after_expansion();
    let queen = battle_position(3).unwrap();
    let ally = Piece {
        id: 701,
        kind: pieces::KILLER_QUEEN,
        owner: PLAYER,
    };
    game.battle.board.set_piece(queen, Some(ally)).unwrap();
    game.dispatch(Command::UseAbility {
        copied_kind: None,
        from: 3,
        ability: ActiveAbilityId::PlantExplosive,
        targets: vec![4],
    })
    .unwrap();
    game.dispatch(Command::EndTurn).unwrap();
    game.dispatch(movement_command(&game, 4, 69)).unwrap();
    let ignite = Command::UseAbility {
        copied_kind: None,
        from: 3,
        ability: ActiveAbilityId::IgniteExplosives,
        targets: vec![3],
    };
    assert!(game.dispatch(ignite.clone()).is_err());
    assert!(game.battle.status(100).explosive);
    game.dispatch(Command::EndTurn).unwrap();
    game.dispatch(movement_command(&game, 69, 13)).unwrap();
    game.dispatch(ignite).unwrap();
    assert!(game.battle.piece_position(100).is_none());
}

#[test]
fn guerrilla_evades_moves_shots_and_chain_explosions_then_captures_on_return() {
    let mut game = after_expansion();
    game.dispatch(Command::EndTurn).unwrap();
    game.dispatch(movement_command(&game, 4, 69)).unwrap();
    let mut battle = game.battle;
    assert_eq!(battle.turn, PLAYER);
    let outside = battle_position(69).unwrap();
    assert_eq!(battle.piece_position(100).unwrap().0, outside);

    let gun = battle_position(12).unwrap();
    let victim = battle_position(13).unwrap();
    let queen = battle_position(5).unwrap();
    let drone = battle_position(3).unwrap();
    for (id, kind, at) in [
        (701, pieces::RIFLEMAN, gun),
        (702, pieces::PAWN, victim),
        (703, pieces::QUEEN, queen),
        (704, pieces::DRONE, drone),
        (705, pieces::WAREHOUSE, battle_position(4).unwrap()),
    ] {
        let ally = Piece {
            kind,
            owner: PLAYER,
            id,
        };
        battle.board.set_piece(at, Some(ally)).unwrap();
    }
    battle.grant_move_rights(703, 1).unwrap();
    let actions = battle.battle_actions(queen).unwrap();
    assert!(!actions.is_empty());
    assert!(actions
        .iter()
        .all(|a| battle.board.contains_base(a.destination())));
    let capture = chesslayer::DefaultAction::one(chesslayer::ActionStep::new(
        queen,
        outside,
        outside,
        Effect::TakeMove,
    ));
    assert!(battle.apply_piece_action(&capture).is_err());
    assert!(battle.apply_resolved_card_effect(&capture).is_err());
    assert!(battle.hit_chance(gun, outside).is_none());
    assert!(battle
        .ability_candidates(gun)
        .unwrap()
        .iter()
        .all(|a| !a.targets.contains(&outside)));
    assert!(battle
        .blast_preview(pieces::DRONE, battle_position(4).unwrap())
        .iter()
        .all(|&at| battle.board.contains_base(at)));
    let hp = battle.stats(100).health;
    battle.use_drone_ability(drone).unwrap();
    assert!(battle.piece_position(705).is_none());
    assert_eq!(battle.piece_position(100).unwrap().0, outside);
    assert_eq!(battle.stats(100).health, hp);

    battle.end_turn().unwrap();
    let (_, step) = movement(&battle, 69, 13);
    battle.apply_battle_action(&step).unwrap();
    assert_eq!(battle.piece_position(100).unwrap().0, victim);
    assert!(battle.piece_position(702).is_none());
    assert!(battle.subspace().is_none());
    assert!(matches!(
        battle.combat_events().last(),
        Some(CombatEvent::SpaceExpansion {
            remaining: 0,
            return_move: None,
            ..
        })
    ));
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
            Command::UseAbility {
                copied_kind: None,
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

#[test]
fn player_guerrilla_in_hero_mode_can_expand_enter_and_collapse_subspace() {
    let config: ExpeditionDebugConfig = serde_json::from_value(serde_json::json!({
        "squad": "hero",
        "seed": 17,
        "floor": 1,
        "roster": {
            "upsert": [
                {
                    "id": 900,
                    "kind": pieces::DIMENSIONAL_GUERRILLA,
                    "position": { "file": 0, "rank": 7 }
                }
            ]
        }
    }))
    .unwrap();
    let mut game = Game::new_expedition_debugger(&config).unwrap();
    game.dispatch(Command::SelectNode { id: 0 }).unwrap();

    let snapshot = game.snapshot();
    let space_expansion = snapshot
        .abilities
        .iter()
        .find(|ability| ability.piece_id == 900 && ability.id == ActiveAbilityId::SpaceExpansion)
        .expect("player dimensional guerrilla exposes space_expansion");
    assert_eq!(space_expansion.min_targets, 0);
    assert_eq!(space_expansion.max_targets, 0);
    assert!(space_expansion.targets.is_empty());

    game.dispatch(Command::UseAbility {
        copied_kind: None,
        from: 56,
        ability: ActiveAbilityId::SpaceExpansion,
        targets: vec![],
    })
    .unwrap();
    assert_eq!(game.battle.subspace().unwrap().remaining, 2);
    assert_eq!(game.battle.turn, ENEMY);

    while game.battle.turn == ENEMY {
        game.dispatch(Command::EnemyStep).unwrap();
    }
    assert_eq!(game.battle.subspace().unwrap().remaining, 2);

    let after_enemy = game.snapshot();
    let subspace_move = after_enemy
        .moves
        .iter()
        .find(|m| m.from == 56 && m.to >= 64)
        .expect("player guerrilla can enter subspace on its next turn")
        .to;
    game.dispatch(Command::Move {
        from: 56,
        to: subspace_move,
        promotion: None,
    })
    .unwrap();
    assert_eq!(
        battle_cell(game.battle.piece_position(900).unwrap().0),
        subspace_move
    );

    game.dispatch(Command::EndTurn).unwrap();
    while game.battle.turn == ENEMY {
        game.dispatch(Command::EnemyStep).unwrap();
    }
    assert_eq!(game.battle.subspace().unwrap().remaining, 1);
    assert_eq!(
        battle_cell(game.battle.piece_position(900).unwrap().0),
        subspace_move
    );

    game.dispatch(Command::EndTurn).unwrap();
    while game.battle.turn == ENEMY {
        game.dispatch(Command::EnemyStep).unwrap();
    }
    assert!(game.battle.subspace().is_none());
    assert_eq!(game.battle.board.cells().len(), 64);
    let returned = battle_cell(game.battle.piece_position(900).unwrap().0);
    assert!(returned < 64);
}

#[test]
fn player_world_keeps_hero_commands_available_and_ai_skips_frozen_turns() {
    let config: ExpeditionDebugConfig = serde_json::from_value(serde_json::json!({
        "squad": "hero",
        "seed": 17,
        "floor": 1,
        "roster": { "upsert": [
            { "id": 900, "kind": pieces::THE_WORLD, "position": { "file": 0, "rank": 7 } }
        ]}
    }))
    .unwrap();
    let mut game = Game::new_expedition_debugger(&config).unwrap();
    game.dispatch(Command::SelectNode { id: 0 }).unwrap();
    assert!(game.snapshot().abilities.iter().any(|ability| {
        ability.piece_id == 900 && ability.id == ActiveAbilityId::TimeStop
    }));
    game.dispatch(Command::UseAbility {
        from: 56,
        ability: ActiveAbilityId::TimeStop,
        targets: vec![],
        copied_kind: None,
    })
    .unwrap();
    for remaining in (1..=3).rev() {
        assert_eq!(game.battle.turn, ENEMY);
        assert_eq!(game.snapshot().time_stop.unwrap().remaining, remaining);
        assert_eq!(game.snapshot().enemy_intents, [EnemyIntentView::Wait]);
        assert!(game.enemy_battle_recommendation().unwrap().is_none());
        let mut restored = Game::restore_state(game.export_state()).unwrap();
        for next in [&mut game, &mut restored] {
            next.dispatch(Command::EnemyStep).unwrap();
            assert_eq!(next.battle.turn, PLAYER);
            assert!(next.snapshot().moves.iter().any(|movement| movement.from == 56));
            assert!(next.snapshot().abilities.iter().all(|ability| ability.id != ActiveAbilityId::TimeStop));
            next.dispatch(Command::EndTurn).unwrap();
        }
        assert_eq!(game.export_state(), restored.export_state());
    }
    assert!(game.battle.time_stop().is_none());
}
