use std::collections::BTreeSet;
use super::*;
use crate::{ActionStep, Effect};

const ACTOR: PieceId = 10;
const ALLIED_ROYAL: PieceId = 11;
const OPPOSING_ROYAL: PieceId = 12;
const VICTIM: PieceId = 13;
const ALLY: PieceId = 14;
const CORPSE: PieceId = 15;

fn at(file: i32, rank: i32) -> Position {
    Position::new(file, rank)
}

/// Fixtures describe an enemy-origin board, then rotate both axes for the other owner.
fn orient(owner: PlayerId, at: Position) -> Position {
    if owner == ENEMY {
        at
    } else {
        Position::new(7 - at.file, 7 - at.rank)
    }
}

fn setup(
    owner: PlayerId,
    kind: PieceType,
    from: Position,
    extras: &[(PieceId, PieceType, bool, Position)],
) -> Battle {
    let mut players = vec![];
    let mut enemies = vec![];
    for (id, kind, allied, position) in [
        (ALLIED_ROYAL, KING, true, at(7, 0)),
        (OPPOSING_ROYAL, KING, false, at(0, 7)),
        (ACTOR, kind, true, from),
    ]
    .into_iter()
    .chain(extras.iter().copied())
    {
        let position = orient(owner, position);
        if allied == (owner == PLAYER) {
            players.push(PlayerPiece {
                id,
                kind,
                origin: position,
                position: Some(position),
                moved: false,
                upgrades: vec![],
                persistent: BTreeMap::from([(
                    "royal".into(),
                    i32::from(matches!(id, ALLIED_ROYAL | OPPOSING_ROYAL)),
                )]),
                random_abilities: vec![],
            });
        } else {
            enemies.push(EnemyPiece { id, kind, position, stats_override: None });
        }
    }
    let mut battle = Battle::new(BattleStart {
        players,
        encounter: Encounter {
            enemies,
            royal_id: if owner == ENEMY {
                ALLIED_ROYAL
            } else {
                OPPOSING_ROYAL
            },
            additional_royal_ids: vec![],
        },
    })
    .unwrap();
    if owner == ENEMY {
        battle.end_turn().unwrap();
    } else if let Some((_, piece)) = battle.piece_position(ACTOR).filter(|(_, piece)| {
        battle
            .piece_definition(piece.kind)
            .is_some_and(|definition| definition.rolled_movement.is_some())
    }) {
        // The enemy has entered its first turn and rolled again after deployment.
        battle.roll_gambler_die(piece);
    }
    battle
}

fn normalized_moves(battle: &Battle, owner: PlayerId, from: Position) -> BTreeSet<String> {
    battle
        .legal_actions(orient(owner, from))
        .unwrap()
        .into_iter()
        .map(|action| {
            let steps: Vec<_> = action
                .steps()
                .map(|step| {
                    (
                        orient(owner, step.from),
                        orient(owner, step.take),
                        orient(owner, step.move_to),
                        step.effect,
                        &step.transition,
                    )
                })
                .collect();
            let route = action.route.as_ref().map(|route| {
                route
                    .iter()
                    .map(|&pos| orient(owner, pos))
                    .collect::<Vec<_>>()
            });
            format!("{steps:?} {route:?} {}", action.free_move)
        })
        .collect()
}

fn normalized_abilities(battle: &Battle, owner: PlayerId, from: Position) -> BTreeSet<String> {
    battle
        .ability_candidates(orient(owner, from))
        .unwrap()
        .into_iter()
        .map(|candidate| {
            let targets: BTreeSet<_> = candidate
                .targets
                .iter()
                .map(|&pos| battle_cell(orient(owner, pos)))
                .collect();
            let ordered: BTreeSet<Vec<_>> = candidate
                .ordered_targets
                .iter()
                .map(|selection| {
                    selection
                        .iter()
                        .map(|&pos| battle_cell(orient(owner, pos)))
                        .collect()
                })
                .collect();
            format!(
                "{:?} {:?} {} {} {targets:?} {ordered:?}",
                candidate.id, candidate.copied_kind, candidate.min_targets, candidate.max_targets
            )
        })
        .collect()
}

fn cast(
    battle: &mut Battle,
    owner: PlayerId,
    from: Position,
    ability: ActiveAbilityId,
    targets: &[Position],
) {
    let from = orient(owner, from);
    let action = AbilityAction {
        from,
        id: ability,
        targets: targets.iter().map(|&at| orient(owner, at)).collect(),
        copied_kind: None,
    };
    assert!(
        battle
            .ability_candidates(from)
            .unwrap()
            .iter()
            .any(|candidate| candidate.accepts(&action)),
        "{ability:?} at {from:?}"
    );
    battle
        .apply_battle_action(&BattleAction::Ability(action))
        .unwrap();
}

fn find_move(battle: &Battle, owner: PlayerId, from: Position, to: Position) -> BattleAction {
    battle
        .battle_actions(orient(owner, from))
        .unwrap()
        .into_iter()
        .find(|action| {
            matches!(action, BattleAction::Move(_)) && action.destination() == orient(owner, to)
        })
        .unwrap()
}

fn restored(battle: &Battle) -> Battle {
    let saved = battle.export_state();
    let json = serde_json::to_string(&saved).unwrap();
    let loaded = Battle::restore_state(crate::save::BattleSave::from_json(&json).unwrap()).unwrap();
    assert_eq!(loaded.export_state(), saved);
    loaded
}

fn execute_after_restore(battle: &mut Battle, execute: impl Fn(&mut Battle)) {
    let mut loaded = restored(battle);
    battle.combat_events.clear();
    execute(battle);
    execute(&mut loaded);
    assert_eq!(loaded.export_state(), battle.export_state());
    assert_eq!(loaded.combat_events(), battle.combat_events());
}

#[test]
fn all_registered_pieces_generate_mirrored_movement_and_targets() {
    let obstacles = [
        (VICTIM, PAWN, false, at(3, 4)),
        (ALLY, pieces::TEMPEST_PAWN, true, at(2, 2)),
        (CORPSE, pieces::CORPSE, false, at(4, 2)),
        (16, ROOK, false, at(5, 5)),
        (17, pieces::ELASTIC_BODY, true, at(4, 4)),
    ];
    for definition in pieces::registry().battle_definitions() {
        for (from, extras) in [(at(3, 1), [].as_slice()), (at(3, 3), obstacles.as_slice())] {
            let enemy = setup(ENEMY, definition.kind, from, extras);
            let player = setup(PLAYER, definition.kind, from, extras);
            assert_eq!(
                enemy.stats(ACTOR).health,
                player.stats(ACTOR).health,
                "{}",
                definition.key
            );
            if definition.kind == pieces::CORPSE {
                for battle in [&enemy, &player] {
                    let (_, corpse) = battle.piece_position(ACTOR).unwrap();
                    assert_eq!(corpse.owner, 2);
                    assert!(!battle.can_act(corpse));
                }
                continue;
            }
            assert_eq!(
                normalized_moves(&enemy, ENEMY, from),
                normalized_moves(&player, PLAYER, from),
                "{} at {from:?}",
                definition.key,
            );
            assert_eq!(
                normalized_abilities(&enemy, ENEMY, from),
                normalized_abilities(&player, PLAYER, from),
                "{} at {from:?}",
                definition.key,
            );
        }
    }
}

#[test]
fn the_world_freezes_only_the_opposing_side_and_restores_its_cooldown() {
    let from = at(3, 3);
    for owner in [ENEMY, PLAYER] {
        let mut battle = setup(owner, pieces::THE_WORLD, from, &[]);
        cast(&mut battle, owner, from, ActiveAbilityId::TimeStop, &[]);
        assert_eq!(battle.turn, 1 - owner);
        let opposing = orient(owner, at(0, 7));
        for remaining in (1..=3).rev() {
            assert_eq!(battle.time_stop().unwrap().remaining, remaining);
            assert!(battle.is_time_stopped(1 - owner));
            assert_eq!(battle.actions_left, 0);
            assert!(battle.battle_actions(opposing).unwrap().is_empty());
            let forged = BattleAction::Move(DefaultAction::one(ActionStep::new(
                opposing,
                orient(owner, at(1, 7)),
                orient(owner, at(1, 7)),
                Effect::Move,
            )));
            assert!(battle.apply_battle_action(&forged).is_err());
            execute_after_restore(&mut battle, |b| b.end_turn().unwrap());
            assert_eq!(battle.turn, owner);
            assert!(!battle.is_time_stopped(owner));
            assert!(!battle
                .battle_actions(orient(owner, from))
                .unwrap()
                .is_empty());
            assert!(!battle
                .ability_candidates(orient(owner, from))
                .unwrap()
                .iter()
                .any(|candidate| candidate.id == ActiveAbilityId::TimeStop));
            execute_after_restore(&mut battle, |b| b.end_turn().unwrap());
        }
        assert!(battle.time_stop().is_none());
        execute_after_restore(&mut battle, |b| b.end_turn().unwrap());
        cast(&mut battle, owner, from, ActiveAbilityId::TimeStop, &[]);
        assert_eq!(battle.time_stop().unwrap().remaining, 3);
    }
}

#[test]
fn guerrilla_enters_excludes_other_pieces_and_returns_symmetrically_after_restore() {
    let from = at(4, 0);
    let first = at(3, -1);
    let second = at(4, -1);
    for owner in [ENEMY, PLAYER] {
        let mut battle = setup(
            owner,
            pieces::DIMENSIONAL_GUERRILLA,
            from,
            &[
                (VICTIM, ROOK, false, at(6, 0)),
                (ALLY, ROOK, true, at(1, 0)),
            ],
        );
        cast(
            &mut battle,
            owner,
            from,
            ActiveAbilityId::SpaceExpansion,
            &[],
        );
        assert_eq!(battle.subspace().unwrap().remaining, 2);
        for (side, rook) in [(1 - owner, at(6, 0)), (owner, at(1, 0))] {
            assert_eq!(battle.turn, side);
            assert!(battle
                .battle_actions(orient(owner, rook))
                .unwrap()
                .iter()
                .all(|action| battle.board.contains_base(action.destination())));
            if side != owner {
                battle.end_turn().unwrap();
            }
        }
        let enter = find_move(&battle, owner, from, first);
        execute_after_restore(&mut battle, |b| b.apply_battle_action(&enter).unwrap());
        assert_eq!(
            battle.piece_position(ACTOR).unwrap().0,
            orient(owner, first)
        );
        assert_eq!(battle.subspace().unwrap().remaining, 1);
        battle.end_turn().unwrap();
        let move_outside = find_move(&battle, owner, first, second);
        execute_after_restore(&mut battle, |b| {
            b.apply_battle_action(&move_outside).unwrap()
        });
        assert!(battle.subspace().is_none());
        assert_eq!(
            battle.piece_position(ACTOR).unwrap().0,
            orient(owner, at(3, 0))
        );
    }
}

#[test]
fn emperor_and_commander_apply_their_passives_to_either_owner() {
    for owner in [ENEMY, PLAYER] {
        let from = at(3, 3);
        let to = at(3, 4);
        let mut emperor = setup(owner, pieces::EMPEROR, from, &[(VICTIM, ROOK, false, to)]);
        assert_eq!(emperor.initiative_turns_left() > 0, owner == PLAYER);
        assert_eq!(emperor.enemy_initiative_turns_left() > 0, owner == ENEMY);
        let capture = find_move(&emperor, owner, from, to);
        execute_after_restore(&mut emperor, |b| b.apply_battle_action(&capture).unwrap());
        assert_eq!(emperor.absorbed_kinds(ACTOR), [ROOK]);
        assert!(emperor.piece_position(VICTIM).is_none());
        emperor.end_turn().unwrap();
        find_move(&emperor, owner, to, at(3, 6));

        for kind in [pieces::VANGUARD_COMMANDER, pieces::MOUNTED_COMMANDER] {
            let mut commander = setup(owner, kind, from, &[]);
            assert_eq!(commander.actions_left, 2);
            let action = find_move(&commander, owner, from, to);
            commander.apply_battle_action(&action).unwrap();
            assert_eq!(commander.turn, owner);
            assert_eq!(commander.actions_left, 1);
            let action = find_move(&commander, owner, to, from);
            commander.apply_battle_action(&action).unwrap();
            assert_eq!(commander.turn, 1 - owner);
        }
    }
}

#[test]
fn dictator_keeps_independent_magazines_and_learned_moves_across_save() {
    for owner in [ENEMY, PLAYER] {
        let from = at(3, 3);
        let target = at(3, 4);
        let other = at(5, 5);
        let mut battle = setup(
            owner,
            pieces::TRIBAL_DICTATOR,
            from,
            &[
                (VICTIM, ROOK, false, target),
                (16, pieces::TRIBAL_DICTATOR, false, other),
            ],
        );
        assert_eq!(battle.stats(ACTOR).health, 5);
        cast(
            &mut battle,
            owner,
            from,
            ActiveAbilityId::BossShot,
            &[target],
        );
        assert!(battle.piece_position(VICTIM).is_none());
        assert_eq!(battle.absorbed_kinds(ACTOR), [ROOK]);
        assert_eq!(battle.stats(ACTOR).health, 6);
        assert_eq!(battle.bosses[&ACTOR].ammo, 1);
        assert_eq!(battle.bosses[&16].ammo, 2);
        assert!(!battle
            .ability_candidates(orient(owner, from))
            .unwrap()
            .iter()
            .any(|candidate| candidate.id == ActiveAbilityId::BossShot));
        let movement = find_move(&battle, owner, from, at(3, 5));
        execute_after_restore(&mut battle, |b| b.apply_battle_action(&movement).unwrap());
        assert_eq!(battle.turn, 1 - owner);
        assert_eq!(
            battle.piece_position(ACTOR).unwrap().0,
            orient(owner, at(3, 5))
        );
    }
}

#[test]
fn phoenix_layer_reacts_and_hatches_on_its_owners_turns() {
    let from = at(3, 3);
    for owner in [ENEMY, PLAYER] {
        let mut battle = setup(
            owner,
            pieces::NOVA_PHOENIX,
            from,
            &[(VICTIM, ROOK, false, at(3, 5))],
        );
        battle.set_health(ACTOR, 1, 4);
        battle.end_turn().unwrap();
        let attack = find_move(&battle, owner, at(3, 5), from);
        execute_after_restore(&mut battle, |b| b.apply_battle_action(&attack).unwrap());
        let piece = battle.piece_position(ACTOR).unwrap().1;
        assert_eq!(piece.owner, owner);
        assert_eq!(battle.hatch_turns_remaining(piece), Some(2));
        for _ in 0..3 {
            execute_after_restore(&mut battle, |b| b.end_turn().unwrap());
        }
        assert_eq!(battle.hatch_turns_remaining(piece), None);
        assert_eq!(battle.stats(ACTOR).health, 2);
    }
}

fn normalized_occupants(
    battle: &Battle,
    owner: PlayerId,
) -> BTreeMap<usize, (PieceId, PieceType, u16, i32, u32, serde_json::Value)> {
    battle
        .board
        .cells()
        .iter()
        .enumerate()
        .filter_map(|(index, occupant)| {
            let piece = (*occupant)?;
            let at = battle_cell(orient(owner, battle.board.position(index)?));
            let side = if piece.owner <= ENEMY {
                u16::from(piece.owner != owner)
            } else {
                2
            };
            let stats = battle.stats(piece.id);
            Some((
                at,
                (
                    piece.id,
                    piece.kind,
                    side,
                    stats.health,
                    stats.move_rights,
                    serde_json::to_value(battle.status(piece.id)).unwrap(),
                ),
            ))
        })
        .collect()
}

#[test]
fn each_registered_active_ability_executes_on_both_sides() {
    use ActiveAbilityId::*;
    let from = at(3, 3);
    let extras = [
        (VICTIM, PAWN, false, at(3, 4)),
        (ALLY, pieces::TEMPEST_PAWN, true, at(2, 2)),
        (CORPSE, pieces::CORPSE, false, at(4, 2)),
        (16, ROOK, false, at(5, 5)),
        (17, PAWN, true, at(4, 4)),
        (18, PAWN, false, at(1, 4)),
    ];
    for definition in pieces::registry().battle_definitions() {
        for active in definition.active_abilities_on_layer(definition.initial_layer) {
            let id = active.id();
            let run = |owner| {
                let mut battle = setup(owner, definition.kind, from, &extras);
                // Keep standard actions in the casting turn to inspect their immediate effects.
                battle.actions_per_turn = 2;
                battle.mechanics.enemy_actions = 2;
                battle.reset_turn_budget();
                if id == Feast {
                    let profile = crate::save::BattleRulesSave::expedition(false);
                    battle.rules = profile.rules();
                    battle.save_rules = Some(profile);
                }
                match id {
                    BossReload => battle.bosses.get_mut(&ACTOR).unwrap().ammo = 0,
                    CorpseThrow | Feast => {
                        battle
                            .apply_status_change(
                                ACTOR,
                                StatusChange::Grant(StatusId::CorpseBags, 1),
                            )
                            .unwrap();
                        battle
                            .apply_status_change(ALLY, StatusChange::Grant(StatusId::Blessing, 1))
                            .unwrap();
                    }
                    IgniteExplosives => battle
                        .apply_status_change(VICTIM, StatusChange::Grant(StatusId::Explosive, 1))
                        .unwrap(),
                    _ => {}
                }
                let source = orient(owner, from);
                let candidate = battle
                    .ability_candidates(source)
                    .unwrap()
                    .into_iter()
                    .find(|candidate| candidate.id == id)
                    .unwrap_or_else(|| {
                        panic!("{} {id:?} missing for side {owner}", definition.key)
                    });
                let normalized = |pos| battle_cell(orient(owner, pos));
                let targets = if candidate.ordered_targets.is_empty() {
                    let mut targets = candidate.targets;
                    targets.sort_by_key(|&pos| normalized(pos));
                    targets.truncate(candidate.min_targets);
                    targets
                } else {
                    candidate
                        .ordered_targets
                        .into_iter()
                        .min_by_key(|selection| {
                            selection
                                .iter()
                                .map(|&pos| normalized(pos))
                                .collect::<Vec<_>>()
                        })
                        .unwrap()
                };
                let targets: Vec<_> = targets.into_iter().map(|pos| orient(owner, pos)).collect();
                execute_after_restore(&mut battle, |b| cast(b, owner, from, id, &targets));
                if id == Feast {
                    assert_eq!(battle.stats(ALLY).free_moves, 1);
                    assert_eq!(battle.stats(17).free_moves, 0);
                    assert_eq!(battle.status(ACTOR).corpse_bags, 0);
                }
                while let Some(choice) = battle.pending_choice() {
                    let target = choice
                        .targets
                        .iter()
                        .copied()
                        .find(|&target| target == VICTIM)
                        .unwrap_or(choice.targets[0]);
                    battle.resolve_choice(target).unwrap();
                }
                battle
            };
            let enemy = run(ENEMY);
            let player = run(PLAYER);
            assert_eq!(
                normalized_occupants(&enemy, ENEMY),
                normalized_occupants(&player, PLAYER),
                "{} {id:?}",
                definition.key,
            );
            let summarize_cells = |battle: &Battle, owner| {
                battle
                    .cell_effects()
                    .map(|(cell, effect, _)| {
                        (
                            battle_cell(orient(owner, battle_position(cell).unwrap())),
                            effect.id.0,
                        )
                    })
                    .collect::<BTreeSet<_>>()
            };
            assert_eq!(
                summarize_cells(&enemy, ENEMY),
                summarize_cells(&player, PLAYER),
                "{} {id:?}",
                definition.key
            );
        }
    }
}

#[test]
fn stealth_visibility_is_relative_to_the_observer() {
    for owner in [ENEMY, PLAYER] {
        let from = at(3, 3);
        let mut battle = setup(
            owner,
            pieces::STEALTH_BISHOP,
            from,
            &[(VICTIM, ROOK, false, at(5, 5))],
        );
        assert!(battle.fog_for(1 - owner).hides_piece(ACTOR));
        assert!(!battle.fog_for(owner).hides_piece(ACTOR));
        battle
            .relocate_for_effect(VICTIM, orient(owner, at(3, 5)))
            .unwrap();
        assert!(!battle.fog_for(1 - owner).hides_piece(ACTOR));
    }
}

#[test]
fn inviting_follower_grants_hunger_to_the_same_target_once_per_battle() {
    let from = at(3, 3);
    let corpse_at = at(3, 4);
    for owner in [ENEMY, PLAYER] {
        let mut battle = setup(
            owner,
            pieces::INVITING_FOLLOWER,
            from,
            &[
                (CORPSE, pieces::CORPSE, false, corpse_at),
                (VICTIM, PAWN, false, at(4, 5)),
                (16, pieces::CORPSE, false, at(3, 5)),
            ],
        );
        let first = find_move(&battle, owner, from, corpse_at);
        execute_after_restore(&mut battle, |b| {
            b.apply_battle_action(&first).unwrap();
            if let Some(choice) = b.pending_choice() {
                assert_eq!(choice.targets, [VICTIM]);
                b.resolve_choice(VICTIM).unwrap();
            }
        });
        assert_eq!(battle.status(VICTIM).hunger, 1);
        battle.end_turn().unwrap();
        let second = find_move(&battle, owner, corpse_at, at(3, 5));
        execute_after_restore(&mut battle, |b| b.apply_battle_action(&second).unwrap());
        assert!(battle.pending_choice().is_none());
        assert_eq!(battle.status(VICTIM).hunger, 1);
    }
}

#[test]
fn dictator_executes_a_learned_ability_after_its_own_hook_turn() {
    let from = at(3, 3);
    let adjacent = at(3, 4);
    let attacking = at(5, 3);
    for owner in [ENEMY, PLAYER] {
        let mut battle = setup(
            owner,
            pieces::TRIBAL_DICTATOR,
            from,
            &[
                (VICTIM, pieces::TELEPORTER, false, adjacent),
                (16, ROOK, false, attacking),
            ],
        );
        battle.actions_per_turn = 2;
        battle.mechanics.enemy_actions = 2;
        battle.reset_turn_budget();
        battle.set_health(VICTIM, 1, 4);
        cast(
            &mut battle,
            owner,
            from,
            ActiveAbilityId::BossShot,
            &[adjacent],
        );
        assert_eq!(battle.absorbed_kinds(ACTOR), [pieces::TELEPORTER]);
        battle.end_turn().unwrap();
        let attack = find_move(&battle, owner, attacking, from);
        execute_after_restore(&mut battle, |b| {
            b.apply_battle_action(&attack).unwrap();
            assert_eq!(b.bosses[&ACTOR].hook, Some(16));
            b.end_turn().unwrap();
        });
        let hooked_at = battle.piece_position(16).unwrap().0;
        assert_ne!(hooked_at, orient(owner, attacking));
        assert_eq!(battle.bosses[&ACTOR].hook, None);
        let ability = AbilityAction {
            from: orient(owner, from),
            id: ActiveAbilityId::PositionShift,
            targets: vec![hooked_at],
            copied_kind: Some(pieces::TELEPORTER),
        };
        execute_after_restore(&mut battle, |b| {
            b.apply_battle_action(&BattleAction::Ability(ability.clone()))
                .unwrap();
        });
        assert_eq!(battle.piece_position(ACTOR).unwrap().0, hooked_at);
        assert_eq!(
            battle.piece_position(ACTOR).unwrap().1.kind,
            pieces::TRIBAL_DICTATOR
        );
        assert_eq!(battle.bosses[&ACTOR].ammo, 1);
    }
}

#[test]
fn double_king_uses_vanguard_steps_without_an_extra_action() {
    for owner in [PLAYER, ENEMY] {
        let from = at(3, 2);
        let mut battle = setup(owner, pieces::DOUBLE_KING, from, &[]);
        let mut commander = setup(owner, pieces::VANGUARD_COMMANDER, from, &[]);
        assert_eq!(normalized_moves(&battle, owner, from), normalized_moves(&commander, owner, from));
        for current in [&mut battle, &mut commander] {
            let action = find_move(current, owner, from, at(4, 4));
            current.apply_battle_action(&action).unwrap();
        }
        assert_ne!(battle.turn, owner);
        assert_eq!(commander.turn, owner);
    }
}

#[test]
fn guardsman_spends_turn_and_barrier_blocks_both_sides_and_survives_removal() {
    for owner in [PLAYER, ENEMY] {
        let from = at(3, 2);
        let wall = at(3, 3);
        let rook = at(3, 5);
        let mut battle = setup(owner, pieces::GUARDSMAN, from, &[
            (VICTIM, ROOK, false, rook),
            (16, KNIGHT, false, at(2, 4)),
        ]);
        cast(&mut battle, owner, from, ActiveAbilityId::BuildBarrier, &[wall]);
        assert_ne!(battle.turn, owner);
        let cell = orient(owner, wall);
        let barrier = battle.board.piece_at(cell).unwrap().unwrap();
        assert_eq!((barrier.kind, barrier.owner), (pieces::BARRIER, 2));
        let moves = battle.battle_actions(orient(owner, rook)).unwrap();
        assert!(moves.iter().any(|m| m.destination() == orient(owner, at(3, 4))));
        assert!(moves.iter().all(|m| m.destination() != cell && m.destination() != orient(owner, from)));
        // A knight can jump over the wall, but the rook may neither land on it nor pass.
        let _jump = find_move(&battle, owner, at(2, 4), from);
        assert!(battle.damage_area(&[cell], 100).unwrap().is_empty());
        assert_eq!(battle.stats(barrier.id).health, 1);
        assert_eq!(battle.force_remove(&[barrier.id]).unwrap(), 0);
        execute_after_restore(&mut battle, |b| b.end_turn().unwrap());
        assert!(battle.battle_actions(orient(owner, from)).unwrap().iter().all(|m| m.target() != cell));
        assert_eq!(battle.board.piece_at(cell).unwrap(), Some(barrier));
    }
}

#[test]
fn slime_splits_once_at_next_owner_start_with_remaining_stats() {
    for owner in [PLAYER, ENEMY] {
        let from = at(3, 3);
        let rook = at(3, 5);
        let mut battle = setup(owner, pieces::SLIME, from, &[(VICTIM, ROOK, false, rook)]);
        battle.end_turn().unwrap();
        let cell = orient(owner, from);
        battle.damage_area(&[cell], 2).unwrap();
        battle.damage_area(&[cell], 1).unwrap();
        // A real attack closes the opponent's turn, after two earlier hits.
        let attack = find_move(&battle, owner, rook, from);
        assert_eq!(battle.living(owner).len(), 2);
        execute_after_restore(&mut battle, |b| b.apply_battle_action(&attack).unwrap());
        assert_eq!(battle.turn, owner);
        let slimes: Vec<_> = battle.living(owner).into_iter()
            .filter(|(_, p)| p.kind == pieces::SLIME).collect();
        assert_eq!(slimes.len(), 2);
        for (pos, piece) in slimes {
            assert_eq!(battle.active_layer(piece), 0);
            let stats = battle.stats(piece.id);
            assert_eq!((stats.health, stats.max_health, stats.attack), (4, 8, 1));
            if piece.id != ACTOR {
                assert_eq!(pos, orient(owner, at(4, 4)));
            }
        }
        let movement = find_move(&battle, owner, from, at(5, 4));
        execute_after_restore(&mut battle, |b| b.apply_battle_action(&movement).unwrap());
        battle.end_turn().unwrap();
        assert_eq!(battle.living(owner).len(), 3);
    }
}

#[test]
fn surrounded_slime_consumes_split_and_lethal_hit_leaves_no_spawn() {
    for owner in [PLAYER, ENEMY] {
        let from = at(0, 0);
        let mut battle = setup(owner, pieces::SLIME, from, &[
            (ALLY, PAWN, true, at(1, 0)), (VICTIM, PAWN, false, at(0, 1)), (16, PAWN, true, at(1, 1)),
        ]);
        let cell = orient(owner, from);
        battle.damage_area(&[cell], 1).unwrap();
        battle.end_turn().unwrap();
        battle.end_turn().unwrap();
        assert_eq!(battle.active_layer(battle.piece_position(ACTOR).unwrap().1), 0);
        assert_eq!(battle.living(owner).len(), 4);
        battle.damage_area(&[cell], 7).unwrap();
        battle.end_turn().unwrap();
        battle.end_turn().unwrap();
        assert!(battle.living(owner).iter().all(|(_, p)| p.kind != pieces::SLIME));
    }
}

#[test]
fn monster_capture_hits_both_sides_once_and_runs_defeat_reactions() {
    for owner in [PLAYER, ENEMY] {
        let from = at(1, 2);
        let target = at(3, 3);
        let mut battle = setup(owner, pieces::MONSTER, from, &[
            (VICTIM, PAWN, false, target),
            (ALLY, PAWN, true, at(2, 2)),
            (16, PAWN, false, at(3, 2)),
            (17, PAWN, false, at(4, 2)),
            (18, PAWN, true, at(2, 3)),
            (19, PAWN, false, at(4, 3)),
            (20, PAWN, false, at(2, 4)),
            (21, PAWN, true, at(3, 4)),
            (22, PAWN, false, at(4, 4)),
            (23, PAWN, false, at(5, 4)),
        ]);
        battle.set_health(ALLY, 2, 2);
        battle.set_health(16, 2, 2);
        let mut nonlethal = battle.clone();
        nonlethal.set_health(VICTIM, 4, 4);
        let hit = find_move(&nonlethal, owner, from, target);
        nonlethal.apply_battle_action(&hit).unwrap();
        assert_eq!(nonlethal.stats(VICTIM).health, 1);
        assert_eq!(nonlethal.stats(ALLY).health, 2);
        let capture = find_move(&battle, owner, from, target);
        battle.apply_battle_action(&capture).unwrap();
        assert_eq!(battle.stats(ACTOR).health, 3);
        assert_eq!(battle.stats(ALLY).health, 1);
        assert_eq!(battle.stats(16).health, 1);
        assert!(battle.piece_position(VICTIM).is_none());
        for id in 17..=22 {
            assert!(battle.piece_position(id).is_none());
        }
        assert!(battle.piece_position(23).is_some());

        let mut chain = setup(owner, pieces::MONSTER, from, &[
            (VICTIM, PAWN, false, target),
            (16, pieces::WAREHOUSE, false, at(4, 4)),
            (17, PAWN, false, at(5, 4)),
        ]);
        chain.apply_battle_action(&find_move(&chain, owner, from, target)).unwrap();
        assert!(chain.piece_position(16).is_none() && chain.piece_position(17).is_none());
    }
}

#[test]
fn dancer_stacks_free_moves_until_its_owners_turn_ends() {
    for owner in [PLAYER, ENEMY] {
        let from = at(3, 3);
        let mut battle = setup(
            owner,
            pieces::ECSTATIC_DANCER,
            from,
            &[
                (CORPSE, pieces::CORPSE, false, at(4, 5)),
                (16, pieces::CORPSE, false, at(5, 3)),
            ],
        );
        let profile = crate::save::BattleRulesSave::expedition(false);
        battle.rules = profile.rules();
        battle.save_rules = Some(profile);
        battle.actions_per_turn = 3;
        battle.mechanics.enemy_actions = 3;
        battle.reset_turn_budget();
        let actor = battle.piece_position(ACTOR).unwrap().1;
        battle
            .set_mana(battle.move_mana_cost(actor).unwrap_or(0))
            .unwrap();
        for (start, end, remaining) in [
            (from, at(4, 5), 2),
            (at(4, 5), at(5, 3), 3),
            (at(5, 3), at(6, 5), 2),
        ] {
            let action = find_move(&battle, owner, start, end);
            execute_after_restore(&mut battle, |b| b.apply_battle_action(&action).unwrap());
            if battle.turn == owner {
                assert_eq!(battle.mana(), Some(0));
                assert_eq!(battle.stats(ACTOR).free_moves, remaining);
                assert_eq!(battle.move_mana_cost(actor), (owner == PLAYER).then_some(0));
            }
        }
        if battle.turn == owner {
            execute_after_restore(&mut battle, |b| b.end_turn().unwrap());
        }
        assert_eq!(battle.stats(ACTOR).free_moves, 0);
    }
}

#[test]
fn priest_choice_keeps_the_turn_and_grants_the_selected_ally_free_moves() {
    let from = at(3, 3);
    let corpse = at(4, 4);
    let mut battle = setup(
        PLAYER,
        pieces::LOCUST_HIGH_PRIEST,
        from,
        &[
            (CORPSE, pieces::CORPSE, false, corpse),
            (ALLY, ROOK, true, at(1, 1)),
        ],
    );
    let profile = crate::save::BattleRulesSave::expedition(false);
    battle.rules = profile.rules();
    battle.save_rules = Some(profile);
    battle.set_mana(4).unwrap();
    let capture = find_move(&battle, PLAYER, from, corpse);
    battle.apply_battle_action(&capture).unwrap();
    assert!(battle.pending_choice().unwrap().targets.contains(&ALLY));
    execute_after_restore(&mut battle, |b| b.resolve_choice(ALLY).unwrap());
    assert_eq!(battle.turn, PLAYER);
    assert_eq!(battle.stats(ALLY).free_moves, 2);
    assert_eq!(battle.stats(ACTOR).free_moves, 0);
    let action = find_move(&battle, PLAYER, at(1, 1), at(1, 2));
    execute_after_restore(&mut battle, |b| b.apply_battle_action(&action).unwrap());
    assert_eq!(battle.stats(ALLY).free_moves, 1);
}
