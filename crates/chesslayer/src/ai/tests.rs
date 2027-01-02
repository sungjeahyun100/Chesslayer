use super::{
    intent::WeightedIntent,
    standard::Standard,
    *,
};
use crate::{
    battle::{ENEMY, PLAYER},
    content::pieces,
    ActiveAbilityId, GameResult, Phase,
};

fn legal(battle: &Battle) -> Result<Vec<BattleAction>, Error> {
    Ok(super::legal(battle)?
        .into_iter()
        .map(|candidate| candidate.action().clone())
        .collect())
}
fn uses_ability(action: &BattleAction, id: ActiveAbilityId) -> bool {
    matches!(action, BattleAction::Ability(ability) if ability.id == id)
}
fn dictator_outcomes(
    battle: &Battle,
    action: &BattleAction,
) -> Result<Vec<(Battle, f64)>, Error> {
    let candidate = battle
        .generated_battle_actions(action.from())?
        .into_iter()
        .find(|candidate| candidate.action() == action)
        .unwrap();
    dictator::action_outcomes(&candidate).map(|(outcomes, _)| outcomes)
}
use crate::{
    battle::{BattleOptions, BattleStart, Encounter, EnemyPiece},
    content::{
        pieces::{KING, RIFLEMAN, UNICORN},
        Rng,
    },
};

fn scene(enemy_kind: u16, enemy_at: Position, king_at: Position) -> Battle {
    scene_with_options(enemy_kind, enemy_at, king_at, BattleOptions::default())
}

fn scene_with_options(
    enemy_kind: u16,
    enemy_at: Position,
    king_at: Position,
    options: BattleOptions,
) -> Battle {
    let mut players = Battle::standard_roster();
    for piece in &mut players {
        piece.position = None;
    }
    players[4].position = Some(king_at);
    let mut battle = Battle::with_options(
        BattleStart {
            players,
            encounter: Encounter {
                enemies: vec![EnemyPiece {
                    id: 100,
                    kind: enemy_kind,
                    position: enemy_at,
                    stats_override: None,
                }],
                royal_id: 100,
                additional_royal_ids: vec![],
            },
        },
        options,
        &mut Rng::new(5),
    )
    .unwrap();
    battle.end_turn().unwrap();
    battle
}

#[test]
fn monopiece_default_plans_each_opening_move() {
    let from = Position::new(3, 3);
    let target = Position::new(4, 4);
    let battle = scene_with_options(
        pieces::VANGUARD_COMMANDER,
        from,
        target,
        BattleOptions {
            actions_per_turn: 2,
            ..Default::default()
        },
    );
    let before = battle.search_hash();
    let plan = plan_intents(
        &battle,
        IntentPolicy::Uniform,
        IntentSeed {
            run_seed: 5,
            battle_id: [1, 0, 0, 0],
            round: 1,
        },
        &Default::default(),
    )
    .unwrap();
    assert_eq!(plan, vec![EnemyIntent::Move.into(); 2]);
    assert_eq!(battle.search_hash(), before);
}

#[test]
fn weighted_intents_require_a_legal_action_and_the_table_condition() {
    use std::collections::{BTreeMap, BTreeSet};

    const PLANT: EnemyIntent = EnemyIntent::Ability {
        ability: ActiveAbilityId::PlantExplosive,
    };
    let policy = IntentPolicy::Random(&[
        WeightedIntent {
            intent: PLANT,
            weight: 3,
            condition: Some(|_, round, last_used| {
                last_used.get(&ActiveAbilityId::PlantExplosive) != Some(&round)
            }),
        },
        WeightedIntent {
            intent: EnemyIntent::Move,
            weight: 1,
            condition: Some(|battle, round, _| battle.turn == ENEMY && round > 1),
        },
        WeightedIntent {
            intent: EnemyIntent::Ability {
                ability: ActiveAbilityId::IgniteExplosives,
            },
            weight: 100,
            condition: None,
        },
    ]);
    let mut battle = scene(pieces::KILLER_QUEEN, Position::new(3, 3), Position::new(4, 4));
    battle.end_turn().unwrap();
    let before = battle.search_hash();
    let last_used = BTreeMap::from([(ActiveAbilityId::PlantExplosive, 1)]);
    let draw_plan = |run_seed, round, history: &BTreeMap<ActiveAbilityId, u32>| {
        plan_intents(
            &battle,
            policy,
            IntentSeed {
                run_seed,
                battle_id: [1, 2, 10, 0],
                round,
            },
            history,
        )
        .unwrap()
    };
    let mut drawn = BTreeSet::new();
    for seed in 0..32 {
        assert_eq!(draw_plan(seed, 1, &BTreeMap::new()), [PLANT.into()]);
        assert_eq!(draw_plan(seed, 1, &last_used), [EnemyIntent::Wait.into()]);
        let plan = draw_plan(seed, 2, &last_used);
        assert_eq!(plan, draw_plan(seed, 2, &last_used));
        drawn.insert(plan[0].intent);
    }
    assert_eq!(drawn, BTreeSet::from([PLANT, EnemyIntent::Move]));
    assert_eq!(battle.search_hash(), before);
}

#[test]
fn killer_queen_search_can_plant_and_ignite_a_surviving_royal() {
    let from = Position::new(3, 3);
    let target = Position::new(4, 4);
    let mut battle = scene(pieces::KILLER_QUEEN, from, target);
    battle.enable_move_rights();
    battle.set_health(battle.king_id, 4, 4);
    let choose = |battle: &Battle, ability| {
        StandardTier::Normal
            .choose_for_turn(battle, false, Some(&[EnemyIntent::Ability { ability }.into()]))
            .unwrap()
            .unwrap()
    };
    let plant = choose(&battle, ActiveAbilityId::PlantExplosive);
    assert!(uses_ability(&plant, ActiveAbilityId::PlantExplosive), "{plant:?}");
    battle.apply_battle_action(&plant).unwrap();
    battle.end_turn().unwrap();
    let ignite = choose(&battle, ActiveAbilityId::IgniteExplosives);
    assert!(uses_ability(&ignite, ActiveAbilityId::IgniteExplosives), "{ignite:?}");
    battle.apply_battle_action(&ignite).unwrap();
    assert!(matches!(battle.result, GameResult::Win { winner: ENEMY, .. }));
}

fn dictator_scene(king: Position, targets: &[(u16, Position)], allies: Vec<EnemyPiece>) -> Battle {
    let mut players = Battle::standard_roster();
    for player in &mut players {
        player.position = None;
    }
    players[4].position = Some(king);
    for (index, &(kind, at)) in targets.iter().enumerate() {
        players[index].kind = kind;
        players[index].position = Some(at);
    }
    let mut enemies = vec![EnemyPiece {
        id: 100,
        kind: pieces::TRIBAL_DICTATOR,
        position: Position::new(3, 3),
        stats_override: None,
    }];
    enemies.extend(allies);
    let mut battle = Battle::new(BattleStart {
        players,
        encounter: Encounter {
            enemies,
            royal_id: 100,
            additional_royal_ids: vec![],
        },
    })
    .unwrap();
    battle.end_turn().unwrap();
    battle
}

#[test]
fn encounter_policy_respects_tier_doctrine_and_royal_override() {
    use crate::{
        content::encounters::{encounter, DICTATOR_BOSS},
        map::NodeKind,
    };
    let normal = encounter(0);
    for (node, tier) in [
        (NodeKind::Combat, StandardTier::Normal),
        (NodeKind::Elite, StandardTier::Elite),
        (NodeKind::Boss, StandardTier::Boss),
    ] {
        assert_eq!(
            EnemyPolicy::for_encounter(&normal, node, pieces::registry()),
            EnemyPolicy::Standard(tier)
        );
    }
    let dictator = encounter(DICTATOR_BOSS);
    assert_eq!(
        EnemyPolicy::for_encounter(&dictator, NodeKind::Combat, pieces::registry()),
        EnemyPolicy::TribalDictator
    );
}

#[test]
fn dictator_uses_spread_and_enumerates_independent_actual_hits() {
    let targets = [
        (pieces::QUEEN, Position::new(1, 1)),
        (pieces::ROOK, Position::new(3, 1)),
        (pieces::BISHOP, Position::new(5, 1)),
    ];
    let mut battle = dictator_scene(Position::new(7, 6), &targets, vec![]);
    let movement = legal(&battle)
        .unwrap()
        .into_iter()
        .find(Battle::boss_battle_action_is_movement)
        .unwrap();
    battle.forfeit_boss_battle_action(&movement).unwrap();
    let action = legal(&battle).unwrap().into_iter()
        .find(|action| uses_ability(action, ActiveAbilityId::BossShot)
            && battle.boss_battle_shot_area(action).1.len() == 3)
        .unwrap();
    assert_eq!(battle.boss_battle_shot_area(&action).1.len(), 3);
    let outcomes = dictator_outcomes(&battle, &action).unwrap();
    assert_eq!(outcomes.len(), 8);
    assert!((outcomes.iter().map(|(_, p)| p).sum::<f64>() - 1.0).abs() < 1e-9);
    let mut live = battle.clone();
    live.apply_battle_action(&action).unwrap();
    assert!(
        outcomes
            .iter()
            .any(|(next, _)| next.search_hash() == live.search_hash()),
        "a simulated outcome must match the actual board, statuses and RNG progression"
    );
    for (_, at) in targets {
        let hit_probability: f64 = outcomes
            .iter()
            .filter(|(next, _)| next.board.piece_at(at).unwrap().is_none())
            .map(|(_, p)| p)
            .sum();
        assert!(
            (hit_probability - f64::from(battle.hit_chance(action.from(), at).unwrap()) / 100.0)
                .abs()
                < 1e-9
        );
    }
}

#[test]
fn dictator_projects_learned_actions_with_two_distinct_slots() {
    let mut battle = dictator_scene(
        Position::new(7, 6),
        &[(RIFLEMAN, Position::new(2, 3))],
        vec![],
    );
    for _ in 0..4 {
        battle.remove_nonroyals(&[100]).unwrap();
    }
    battle.remove_nonroyals(&[1]).unwrap();
    let actions = legal(&battle).unwrap();
    assert_eq!(actions, battle.boss_battle_action_candidates());
    assert!(actions.iter().any(|action| matches!(
        action,
        BattleAction::Ability(ability) if ability.copied_kind == Some(RIFLEMAN)
    ) || matches!(action, BattleAction::Move(movement)
        if movement.first.transition.as_deref().is_some_and(|tag| tag.starts_with("boss_copy:"))
    )));
    let action = actions
        .into_iter()
        .find(Battle::boss_battle_action_is_movement)
        .unwrap();
    for (next, _) in dictator_outcomes(&battle, &action).unwrap() {
        assert_eq!(next.turn, ENEMY);
        let remaining = legal(&next).unwrap();
        assert!(!remaining.is_empty());
        assert!(remaining
            .iter()
            .all(|a| !Battle::boss_battle_action_is_movement(a)));
        for (finished, _) in dictator_outcomes(&next, &remaining[0]).unwrap() {
            assert_eq!(finished.turn, PLAYER);
        }
    }
}

#[test]
fn dictator_search_projects_damage_and_hook_before_the_reply() {
    let mut battle = dictator_scene(
        Position::new(7, 6),
        &[(pieces::ROOK, Position::new(3, 5))],
        vec![],
    );
    battle.end_turn().unwrap();
    let attack = battle
        .battle_actions(Position::new(3, 5))
        .unwrap()
        .into_iter()
        .find(|a| a.target() == Position::new(3, 3))
        .unwrap();
    let mut live = battle.clone();
    live.apply_battle_action(&attack).unwrap();
    let outcomes = dictator_outcomes(&battle, &attack).unwrap();
    assert_eq!(outcomes.len(), 1);
    let next = &outcomes[0].0;
    assert_eq!(next.search_hash(), live.search_hash());
    assert_eq!(next.boss().unwrap().hp, 4);
    assert_eq!(next.boss().unwrap().hook, None);
    assert_ne!(next.piece_position(1).unwrap().0, Position::new(3, 5));
    assert_eq!(next.turn, ENEMY);
}

#[test]
fn fairy_move_comes_from_legal_generator() {
    let battle = scene(UNICORN, Position::new(4, 0), Position::new(7, 7));
    let action = StandardTier::Normal
        .choose(&battle)
        .unwrap()
        .unwrap();
    assert!(battle
        .battle_actions(action.from())
        .unwrap()
        .contains(&action));
    assert_eq!(
        battle.board.piece_at(action.from()).unwrap().unwrap().kind,
        UNICORN
    );
    let mut next = battle.clone();
    next.apply_battle_action(&action).unwrap();
}

#[test]
fn likely_shot_at_king_is_preferred() {
    let battle = scene(RIFLEMAN, Position::new(4, 3), Position::new(4, 5));
    assert_eq!(
        battle
            .board
            .piece_at(Position::new(4, 5))
            .unwrap()
            .unwrap()
            .kind,
        KING
    );
    let action = StandardTier::Elite.choose(&battle).unwrap().unwrap();
    assert!(uses_ability(&action, ActiveAbilityId::Shoot));
    assert_eq!(action.target(), Position::new(4, 5));
    assert_eq!(battle.hit_chance(action.from(), action.target()), Some(90));
}

#[test]
fn search_playouts_accept_original_elite_and_boss_fights() {
    for index in [4, 13, 19, 27, 35] {
        let mut battle = Battle::new(BattleStart {
            players: Battle::standard_roster(),
            encounter: crate::content::encounters::encounter(index),
        })
        .unwrap();
        let mut actions = 0;
        for _ in 0..24 {
            if battle.phase != Phase::Active {
                break;
            }
            let evaluation = evaluation::Evaluation::new(&battle, false, StandardTier::Normal);
            let Some(action) = Search::new(
                Budget {
                    nodes: 50,
                    turns: 2,
                },
                Standard::new(&evaluation),
            )
            .choose(&battle)
            .unwrap() else {
                battle.end_turn().unwrap();
                continue;
            };
            let action = action.into_action();
            battle.apply_battle_action(&action).unwrap();
            actions += 1;
        }
        assert!(
            actions > 0,
            "{}",
            crate::content::encounters::encounter_definition(index).unwrap().id
        );
    }
}

#[test]
fn boss_material_scores_equal_damage_symmetrically_below_a_certain_win() {
    use analysis::{PositionAnalysis, SCALE};
    use evaluation::Evaluation;

    let mut battle = scene(pieces::KING, Position::new(0, 0), Position::new(7, 7));
    let king = battle.king_id;
    battle.set_health(100, 4, 4);
    battle.set_health(king, 4, 4);
    let boss = Evaluation::new(&battle, false, StandardTier::Boss);
    let normal = Evaluation::new(&battle, false, StandardTier::Normal);
    let intact = boss.evaluate(&battle, PositionAnalysis::default());
    battle.set_health(100, 1, 4);
    battle.set_health(king, 1, 4);
    let damaged = boss.evaluate(&battle, PositionAnalysis::default());
    assert!(damaged.player_loss > 0);
    assert!(damaged.player_loss > intact.enemy_remaining_power - damaged.enemy_remaining_power);
    let attrition = normal.evaluate(&battle, PositionAnalysis::default());
    assert!(attrition.player_loss > damaged.player_loss);
    assert!(attrition.enemy_remaining_power < damaged.enemy_remaining_power);

    let best_position = PositionAnalysis {
        tactical: SCALE + SCALE / 5,
        access: SCALE,
        mobility: SCALE,
        space: SCALE,
        risk: 0,
        boss_exposed: false,
    };
    assert_eq!(battle.result, GameResult::Ongoing);
    let score = boss.evaluate(&battle, best_position);
    assert_eq!(score.tactical, SCALE / 4);
    assert!(score.total() <= 2 * SCALE);
    assert!(2 * SCALE < standard::CERTAIN_WIN_FLOOR);
}

#[test]
fn boss_early_survival_bias_multiplies_risk_penalty_when_exposed() {
    use analysis::{PositionAnalysis, SCALE};
    use evaluation::{early_survival_bias, Evaluation};

    let mut battle = scene(pieces::KING, Position::new(4, 0), Position::new(4, 7));
    assert!(early_survival_bias(&battle));
    let boss_eval = Evaluation::new(&battle, false, StandardTier::Boss);
    let exposed = || PositionAnalysis {
        risk: SCALE,
        boss_exposed: true,
        ..PositionAnalysis::default()
    };
    let safe = || PositionAnalysis {
        risk: SCALE,
        boss_exposed: false,
        ..PositionAnalysis::default()
    };
    // Weights::BOSS.risk is 45; 2.5x is 112 (45 * 5 / 2 = 112).
    assert_eq!(boss_eval.evaluate(&battle, exposed()).risk, SCALE * 112 / 100);
    assert_eq!(boss_eval.evaluate(&battle, safe()).risk, SCALE * 45 / 100);

    // Advance past round 3 with no surviving escorts -> bias turns off.
    for _ in 0..3 {
        battle.end_turn().unwrap();
        battle.end_turn().unwrap();
    }
    assert!(battle.current_round() > 3);
    assert!(!early_survival_bias(&battle));
    assert_eq!(boss_eval.evaluate(&battle, exposed()).risk, SCALE * 45 / 100);

    // Normal/Elite still protect an exposed enemy royal (20 * 3 = 60 vs 20).
    let normal_eval = Evaluation::new(&battle, false, StandardTier::Normal);
    assert_eq!(normal_eval.evaluate(&battle, exposed()).risk, SCALE * 60 / 100);
    assert_eq!(normal_eval.evaluate(&battle, safe()).risk, SCALE * 20 / 100);
}

fn intent_scene(enemies: Vec<EnemyPiece>, players: Vec<(u32, u16, Position)>) -> Battle {
    let player_pieces = players
        .into_iter()
        .enumerate()
        .map(|(i, (id, kind, at))| crate::PlayerPiece {
            id,
            kind,
            origin: at,
            position: Some(at),
            moved: false,
            upgrades: vec![],
            persistent: if i == 0 {
                [("royal".into(), 1)].into()
            } else {
                Default::default()
            },
            random_abilities: vec![],
        })
        .collect();
    Battle::with_options(
        BattleStart {
            players: player_pieces,
            encounter: Encounter {
                royal_id: enemies[0].id,
                additional_royal_ids: vec![],
                enemies,
            },
        },
        BattleOptions::default(),
        &mut Rng::new(7),
    )
    .unwrap()
}

fn plan_first(battle: &Battle, kind: u16) -> EnemyIntent {
    let policy = pieces::registry().definition(kind).unwrap().enemy_intents.unwrap();
    plan_intents(
        battle,
        policy,
        IntentSeed {
            run_seed: 1,
            battle_id: [1, 2, 3, 4],
            round: 1,
        },
        &std::collections::BTreeMap::new(),
    )
    .unwrap()[0]
        .intent
}

#[test]
fn boss_intent_policies_prioritize_signature_gimmicks() {
    use crate::content::pieces::{KILLER_QUEEN, PAWN, ROOK, TELEPORTER, THE_HAND, THE_WORLD};

    // Killer Queen: no explosive on board -> plant first.
    let kq_plant = intent_scene(
        vec![EnemyPiece {
            id: 100,
            kind: KILLER_QUEEN,
            position: Position::new(4, 3),
            stats_override: None,
        }],
        vec![
            (1, KING, Position::new(4, 7)),
            (2, PAWN, Position::new(4, 4)),
        ],
    );
    assert_eq!(
        plan_first(&kq_plant, KILLER_QUEEN),
        EnemyIntent::Ability {
            ability: ActiveAbilityId::PlantExplosive
        }
    );

    // Killer Queen: explosive already planted covering 2+ player pieces -> ignite first.
    let mut kq_ignite = intent_scene(
        vec![EnemyPiece {
            id: 100,
            kind: KILLER_QUEEN,
            position: Position::new(4, 0),
            stats_override: None,
        }],
        vec![
            (1, KING, Position::new(4, 7)),
            (2, PAWN, Position::new(4, 4)),
            (3, PAWN, Position::new(4, 5)),
        ],
    );
    kq_ignite.plant_explosive(Position::new(4, 4)).unwrap();
    assert_eq!(
        plan_first(&kq_ignite, KILLER_QUEEN),
        EnemyIntent::Ability {
            ability: ActiveAbilityId::IgniteExplosives
        }
    );

    // The Hand: adjacent player -> Annihilation; non-adjacent player -> SpaceErasure.
    let hand_close = intent_scene(
        vec![EnemyPiece {
            id: 100,
            kind: THE_HAND,
            position: Position::new(4, 3),
            stats_override: None,
        }],
        vec![
            (1, KING, Position::new(4, 7)),
            (2, PAWN, Position::new(4, 4)),
        ],
    );
    assert_eq!(
        plan_first(&hand_close, THE_HAND),
        EnemyIntent::Ability {
            ability: ActiveAbilityId::Annihilation
        }
    );
    let hand_far = intent_scene(
        vec![EnemyPiece {
            id: 100,
            kind: THE_HAND,
            position: Position::new(4, 2),
            stats_override: None,
        }],
        vec![
            (1, KING, Position::new(4, 7)),
            (2, PAWN, Position::new(4, 5)),
        ],
    );
    assert_eq!(
        plan_first(&hand_far, THE_HAND),
        EnemyIntent::Ability {
            ability: ActiveAbilityId::SpaceErasure
        }
    );

    // The World: player in range and TimeStop ready -> TimeStop.
    let world = intent_scene(
        vec![EnemyPiece {
            id: 100,
            kind: THE_WORLD,
            position: Position::new(4, 3),
            stats_override: None,
        }],
        vec![
            (1, KING, Position::new(4, 7)),
            (2, PAWN, Position::new(4, 5)),
        ],
    );
    assert_eq!(
        plan_first(&world, THE_WORLD),
        EnemyIntent::Ability {
            ability: ActiveAbilityId::TimeStop
        }
    );

    // Teleporter: damaged with back-rank escort -> PositionShift.
    let mut teleporter = intent_scene(
        vec![
            EnemyPiece {
                id: 100,
                kind: TELEPORTER,
                position: Position::new(4, 3),
                stats_override: None,
            },
            EnemyPiece {
                id: 101,
                kind: ROOK,
                position: Position::new(0, 0),
                stats_override: None,
            },
        ],
        vec![(1, KING, Position::new(4, 7))],
    );
    teleporter.set_health(100, 2, 4);
    assert_eq!(
        plan_first(&teleporter, TELEPORTER),
        EnemyIntent::Ability {
            ability: ActiveAbilityId::PositionShift
        }
    );
}

#[test]
fn boss_budget_completes_five_turns_in_a_sparse_position() {
    let battle = scene(pieces::KING, Position::new(0, 0), Position::new(7, 7));
    let diagnostic = StandardTier::Boss.diagnose(&battle, false, None).unwrap();
    assert_eq!(diagnostic["search"]["depth"], 5, "{diagnostic}");
    assert_eq!(diagnostic["search"]["budget_exhausted"], false);
}

#[test]
fn evolved_boss_does_not_self_destruct_on_the_opening_turn() {
    use crate::game::{Command, Game, SimulatorConfig};
    use crate::save::SearchTicket;

    let encounter = crate::content::encounters::ENCOUNTERS
        .iter()
        .find(|encounter| encounter.id == "plain-2F-B01")
        .unwrap();
    // Seed 5 assigned SelfDestruct under the previous default policy.
    let mut game = Game::new_simulator(&SimulatorConfig {
        encounter: encounter.index,
        seed: 5,
        relics: vec![],
        upgrades: vec![],
    }).unwrap();
    game.dispatch(Command::EndTurn).unwrap();
    let blast = super::legal(&game.battle).unwrap().into_iter()
        .find(|a| uses_ability(a.action(), ActiveAbilityId::SelfDestruct))
        .unwrap();
    let drone = game.battle.board.piece_at(blast.action().from()).unwrap().unwrap();
    assert_eq!(drone.kind, pieces::TACTICAL_NUKE_DRONE);
    let mut exploded = game.battle.clone();
    exploded.apply_battle_action(blast.action()).unwrap();
    for piece in game.battle.board.cells().iter().flatten().filter(|p| p.owner == PLAYER) {
        assert_eq!(game.battle.piece_position(piece.id), exploded.piece_position(piece.id));
        assert_eq!(game.battle.stats(piece.id).health, exploded.stats(piece.id).health);
    }
    assert!(exploded.piece_position(drone.id).is_none());

    let request = game.battle_search_request(SearchTicket {
        session_id: 1, revision: 1, request_id: 1,
    }).unwrap();
    assert_eq!(request.remaining_intents, None);
    let command = game.enemy_battle_recommendation().unwrap().unwrap();
    assert!(!matches!(command, Command::EnemyAbilitySelected { ability: ActiveAbilityId::SelfDestruct, .. }));
    game.dispatch(command).unwrap();
    assert!(game.battle.piece_position(drone.id).is_some());
    assert_eq!(game.battle.turn, PLAYER);
}

#[test]
fn immediate_king_capture_beats_greedy_queen_capture_first() {
    use crate::content::pieces::{KING, QUEEN};

    // Multi-action Elite turn: enemy queen can capture player queen and then king,
    // or capture player king immediately. Must win immediately without delay.
    let mut elite_battle = intent_scene(
        vec![EnemyPiece {
            id: 100,
            kind: QUEEN,
            position: Position::new(3, 3),
            stats_override: None,
        }],
        vec![
            (1, KING, Position::new(3, 5)),
            (2, QUEEN, Position::new(5, 3)),
        ],
    );
    elite_battle.end_turn().unwrap();
    elite_battle.actions_left = 2;
    let action = StandardTier::Elite.choose(&elite_battle).unwrap().unwrap();
    let mut next = elite_battle.clone();
    next.apply_battle_action(&action).unwrap();
    assert!(
        matches!(next.result, GameResult::Win { winner: ENEMY, .. }),
        "expected immediate king capture on elite multi-action turn, got {action:?}"
    );

    // Boss single-action turn (deeper search): still must capture king immediately.
    let mut boss_battle = intent_scene(
        vec![EnemyPiece {
            id: 100,
            kind: QUEEN,
            position: Position::new(3, 3),
            stats_override: None,
        }],
        vec![
            (1, KING, Position::new(3, 5)),
            (2, QUEEN, Position::new(5, 3)),
        ],
    );
    boss_battle.end_turn().unwrap();
    let action = StandardTier::Boss.choose(&boss_battle).unwrap().unwrap();
    let mut next = boss_battle.clone();
    next.apply_battle_action(&action).unwrap();
    assert!(
        matches!(next.result, GameResult::Win { winner: ENEMY, .. }),
        "expected immediate king capture on boss turn, got {action:?}"
    );
}

#[test]
fn high_chance_king_shot_beats_certain_queen_capture() {
    use crate::content::pieces::{KING, QUEEN, RIFLEMAN, ROOK};

    let mut battle = intent_scene(
        vec![
            EnemyPiece {
                id: 100,
                kind: KING,
                position: Position::new(0, 7),
                stats_override: None,
            },
            EnemyPiece {
                id: 101,
                kind: RIFLEMAN,
                position: Position::new(4, 3),
                stats_override: None,
            },
            EnemyPiece {
                id: 102,
                kind: ROOK,
                position: Position::new(1, 4),
                stats_override: None,
            },
        ],
        vec![
            (1, KING, Position::new(4, 5)),
            (2, QUEEN, Position::new(1, 2)),
        ],
    );
    battle.end_turn().unwrap();
    assert_eq!(battle.hit_chance(Position::new(4, 3), Position::new(4, 5)), Some(90));
    for tier in [StandardTier::Normal, StandardTier::Elite, StandardTier::Boss] {
        let action = tier.choose(&battle).unwrap().unwrap();
        assert!(
            uses_ability(&action, ActiveAbilityId::Shoot) && action.target() == Position::new(4, 5),
            "{tier:?} should take 90% king shot over certain queen capture, got {action:?}"
        );
    }
}

#[test]
fn warded_and_multi_hp_king_pressure_is_valued() {
    use crate::content::pieces::{KING, PAWN, ROOK};
    use evaluation::Evaluation;

    // Ward stripping on the player royal gives substantial positive player_loss.
    let mut warded = intent_scene(
        vec![
            EnemyPiece {
                id: 100,
                kind: KING,
                position: Position::new(0, 7),
                stats_override: None,
            },
            EnemyPiece {
                id: 101,
                kind: ROOK,
                position: Position::new(4, 3),
                stats_override: None,
            },
        ],
        vec![(1, KING, Position::new(4, 5))],
    );
    warded.grant_ward(1).unwrap();
    warded.end_turn().unwrap();
    for tier in [StandardTier::Normal, StandardTier::Boss] {
        let eval = Evaluation::new(&warded, false, tier);
        let mut stripped = warded.clone();
        let strike = stripped
            .battle_actions(Position::new(4, 3))
            .unwrap()
            .into_iter()
            .find(|a| a.target() == Position::new(4, 5))
            .unwrap();
        stripped.apply_battle_action(&strike).unwrap();
        assert!(!stripped.has_ward(1));
        assert!(
            eval.player_loss(&stripped) > 0,
            "{tier:?} should value stripping player royal ward"
        );
        let chosen = tier.choose(&warded).unwrap().unwrap();
        assert_eq!(
            chosen.target(),
            Position::new(4, 5),
            "{tier:?} should attack the warded player royal, got {chosen:?}"
        );
    }

    // Multi-HP King damage is valued strictly higher than identical Pawn damage.
    let mut multi_hp = intent_scene(
        vec![EnemyPiece {
            id: 100,
            kind: KING,
            position: Position::new(0, 7),
            stats_override: None,
        }],
        vec![
            (1, KING, Position::new(4, 7)),
            (2, PAWN, Position::new(2, 7)),
        ],
    );
    multi_hp.set_health(1, 3, 3);
    multi_hp.set_health(2, 3, 3);
    for tier in [StandardTier::Normal, StandardTier::Boss] {
        let eval = Evaluation::new(&multi_hp, false, tier);
        let mut hurt_king = multi_hp.clone();
        hurt_king.set_health(1, 2, 3);
        let mut hurt_pawn = multi_hp.clone();
        hurt_pawn.set_health(2, 2, 3);
        assert!(
            eval.player_loss(&hurt_king) > eval.player_loss(&hurt_pawn),
            "{tier:?} should value damaging multi-HP king more than pawn"
        );
    }
}

#[test]
fn monopiece_intent_allows_immediate_king_capture_in_search() {
    let battle = scene(pieces::KILLER_QUEEN, Position::new(3, 3), Position::new(4, 4));
    for slot in [
        EnemyIntent::Wait.into(),
        EnemyIntent::Ability {
            ability: ActiveAbilityId::PlantExplosive,
        }
        .into(),
    ] {
        let action = StandardTier::Normal
            .choose_for_turn(&battle, false, Some(&[slot]))
            .unwrap()
            .unwrap();
        let mut next = battle.clone();
        next.apply_battle_action(&action).unwrap();
        assert!(
            matches!(next.result, GameResult::Win { winner: ENEMY, .. }),
            "expected immediate win overriding {slot:?}, got {action:?}"
        );
    }
}
